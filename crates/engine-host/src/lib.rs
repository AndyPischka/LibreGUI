// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! The engine process: runs LibreOffice and answers the GUI over stdin/stdout.

use std::collections::VecDeque;
use std::error::Error;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use protocol::{CalcRequest, DocKind, Edit, MouseKind, PaneKind, Reply, Request};

mod calc;

pub use lok::ignore_display_scaling;
pub mod extensions;
mod files;
mod helper;
mod inspect;
mod payload;
mod review;
mod slides;

pub use files::{DesignThumbnail, app_dir, presentation_design_thumbnail, presentation_designs};
use files::{Profile, WorkDir};
use review::Review;
use slides::Slides;
pub use slides::decode_png;

#[cfg(windows)]
const DEFAULT_PROGRAM: &str = r"C:\Program Files\LibreOffice\program";
#[cfg(target_os = "macos")]
const DEFAULT_PROGRAM: &str = "/Applications/LibreOffice.app/Contents/Frameworks";
#[cfg(not(any(windows, target_os = "macos")))]
const DEFAULT_PROGRAM: &str = "/usr/lib/libreoffice/program";

/// LibreOffice's library directory; `LOK_PROGRAM_PATH` overrides the default.
pub fn program_dir() -> PathBuf {
    std::env::var_os("LOK_PROGRAM_PATH")
        .map_or_else(|| PathBuf::from(DEFAULT_PROGRAM), PathBuf::from)
}

/// Installs the helper for standalone engine examples and probes.
#[doc(hidden)]
pub fn install_helper(program: &Path, profile: &Path) -> io::Result<()> {
    helper::install(program, profile)
}

enum Input {
    Request(Request),
    Event(u32, lok::Event),
    Closed,
}

/// The flag that asks a program to serve as the engine process.
pub const ENGINE_FLAG: &str = "--engine";
/// Calc draws as on a screen of 96 DPI (ADR 0006); only its engine gets it.
pub const IGNORE_DISPLAY_SCALING_FLAG: &str = "--ignore-display-scaling";

/// Serves as the engine when the command line asks for it and never returns
/// then; without the flag, returns at once. `--ignore-display-scaling` is
/// applied before LibreOffice is loaded.
pub fn serve_if_asked() {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().as_deref() != Some(std::ffi::OsStr::new(ENGINE_FLAG)) {
        return;
    }
    if arguments.any(|argument| argument == IGNORE_DISPLAY_SCALING_FLAG) {
        ignore_display_scaling();
    }
    serve();
}

/// Serves until the GUI closes stdin, then ends the process.
pub fn serve() -> ! {
    let code = match run() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("engine: {error}");
            1
        }
    };
    lok::exit_process(code)
}

/// Takes over a standard descriptor: returns a private file for it and puts
/// `replacement` in its place.
///
/// # Safety
/// Both descriptors must be open, and no other thread may be using them.
unsafe fn take_descriptor(standard: i32, replacement: i32) -> io::Result<File> {
    unsafe {
        let private = libc::dup(standard);
        if private < 0 || libc::dup2(replacement, standard) < 0 {
            return Err(io::Error::last_os_error());
        }
        #[cfg(windows)]
        {
            use std::os::windows::io::{FromRawHandle, RawHandle};
            let handle = libc::get_osfhandle(private) as RawHandle;
            Ok(File::from_raw_handle(handle))
        }
        #[cfg(not(windows))]
        {
            use std::os::fd::FromRawFd;
            Ok(File::from_raw_fd(private))
        }
    }
}

/// Keeps the protocol pipes to ourselves. LibreOffice gets an empty input and
/// writes its output to stderr.
///
/// The input matters too: on Windows, loading a document can otherwise block
/// until our pending read on the same pipe returns.
fn claim_pipes() -> io::Result<(File, File)> {
    let null = if cfg!(windows) { c"NUL" } else { c"/dev/null" };
    // SAFETY: only the standard descriptors of our own process and one we open
    // here, before any other thread exists.
    unsafe {
        let empty = libc::open(null.as_ptr(), libc::O_RDONLY);
        if empty < 0 {
            return Err(io::Error::last_os_error());
        }
        let input = take_descriptor(0, empty)?;
        libc::close(empty);
        let output = take_descriptor(1, 2)?;
        Ok((input, output))
    }
}

fn read_requests(input: File, sender: Sender<Input>) {
    let mut input = io::BufReader::new(input);
    while let Ok(Some(request)) = protocol::read(&mut input) {
        if sender.send(Input::Request(request)).is_err() {
            return;
        }
    }
    let _ = sender.send(Input::Closed);
}

fn trace(stage: &str, since: Instant) {
    if std::env::var_os("LIBREGUI_TRACE").is_some() {
        eprintln!("TRACE {stage}: {:?}", since.elapsed());
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let boot = Instant::now();
    let (input, mut out) = claim_pipes()?;
    let (sender, inputs) = mpsc::channel();
    let reader = sender.clone();
    thread::spawn(move || read_requests(input, reader));

    let profile = Profile::claim();
    trace("profile claimed", boot);
    let office = match profile
        .as_ref()
        .map_err(|e| e.to_string())
        .and_then(|profile| {
            let program = program_dir();
            // Without it only page and paragraph measures are missing.
            let helper = Instant::now();
            if let Err(e) = helper::install(&program, &profile.directory) {
                eprintln!("engine: helper extension: {e}");
            }
            if let Err(e) = extensions::sync(&program, &profile.directory, &extensions::store()) {
                eprintln!("engine: extensions: {e}");
            }
            trace("helper install", helper);
            let office = Instant::now();
            let result = lok::Office::new(&program, &profile.directory).map_err(|e| e.to_string());
            trace("Office new", office);
            result
        }) {
        Ok(office) => office,
        Err(message) => {
            protocol::write(
                &mut out,
                &Reply::Fatal {
                    message: message.clone(),
                },
            )?;
            return Err(message.into());
        }
    };
    protocol::write(&mut out, &Reply::Ready)?;
    trace("Ready written", boot);

    let work = WorkDir::create()?;
    trace("work directory", boot);
    let mut open: Option<(u32, lok::Document)> = None;
    let mut copy_generation: Option<(u32, lok::CopyGeneration)> = None;
    let mut clipboard: Option<(u32, Vec<lok::ClipboardData>)> = None;
    let mut review = Review::default();
    let mut slides = Slides::default();
    let mut sheets = calc::State::default();
    // LibreOffice does not announce every notes/master geometry change as a
    // document resize. Remember the kind and mode so a context change can
    // supply it and tile painting need not query both for every tile.
    let mut edit_mode = 0;
    let mut presentation = false;
    // A presentation's fonts and slide list wait until its first tile is done.
    let mut initial = None;
    // Keys, clicks or commands may still be in LibreOffice's queue.
    let mut queued = false;
    // One of them is a command, or a key that LibreOffice turns into one.
    let mut commanded = false;
    let mut shortcut = false;
    // View settings for every document loaded.
    let mut options = String::from("{}");
    // Only Calc says how numbers are written; Writer leaves it to the system.
    let mut locale = String::new();
    // A non-tile request encountered while collecting a batch keeps its place.
    let mut deferred = VecDeque::new();
    loop {
        let input = match deferred.pop_front() {
            Some(input) => Some(input),
            None => match review.deadline() {
                Some(due) => {
                    let wait = due.saturating_duration_since(Instant::now());
                    match inputs.recv_timeout(wait) {
                        Ok(input) => Some(input),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                None => match inputs.recv() {
                    Ok(input) => Some(input),
                    Err(_) => break,
                },
            },
        };
        if let Some((_, document)) = &open {
            document.reclaim_view()?;
        }
        let Some(input) = input else {
            match &open {
                Some((doc, document)) => {
                    if initial.is_some() {
                        // Do not let review metadata overtake the first paint.
                        // Re-arm without querying so the deadline cannot spin.
                        review.touch();
                    } else {
                        for reply in review.check(*doc, document) {
                            protocol::write(&mut out, &reply)?;
                        }
                    }
                    // Hiding a slide, for one, is not announced. Initial
                    // metadata must not overtake the first visible tile.
                    if initial.is_none() {
                        if let Some(reply) = slides.check(*doc, document) {
                            protocol::write(&mut out, &reply)?;
                        }
                        if let Some((width, height)) = slides.resized(document) {
                            let reply = Reply::Resized {
                                doc: *doc,
                                width,
                                height,
                                pages: pages(document),
                            };
                            protocol::write(&mut out, &reply)?;
                        }
                    }
                }
                None => review = Review::default(),
            }
            continue;
        };
        // LibreOffice runs keys, clicks and commands later, from a queue of
        // its own. Commands, saving and what else looks at the document must
        // not overtake them; nor may keys and clicks overtake a command, which
        // LibreOffice can put off once more. Among themselves shortcuts, such
        // as the arrow keys, keep their order.
        let types = matches!(
            &input,
            Input::Request(Request::Edit {
                edit: Edit::Key { .. }
                    | Edit::Compose(_)
                    | Edit::Commit(_)
                    | Edit::Mouse { .. }
                    | Edit::Duplicate(_),
                ..
            })
        );
        let waits = !types
            && matches!(
                &input,
                Input::Request(
                    Request::Edit { .. }
                        | Request::Save { .. }
                        | Request::Backup { .. }
                        | Request::Query { .. }
                        | Request::ClipboardFormats { .. }
                        | Request::PasteContents { .. }
                        | Request::Export { .. }
                        | Request::FormulaSource { .. }
                        | Request::Formula { .. }
                        | Request::PaneData { .. }
                        | Request::Sidebar { .. }
                        // Switching sheets or calling the helper must not
                        // take what is typed to another sheet.
                        | Request::Calc {
                            request: CalcRequest::Ask { .. } | CalcRequest::Sheet(_),
                            ..
                        }
                )
            );
        let is_shortcut = matches!(
            &input,
            Input::Request(Request::Edit { edit: Edit::Key { code, .. }, .. })
                if runs_as_command(*code)
        );
        if (waits && queued || types && (commanded || shortcut && !is_shortcut))
            && let Some((_, document)) = &open
        {
            queued = ask(document, &work, c"libregui:flush").is_none();
            commanded = false;
            shortcut = false;
        }
        shortcut |= is_shortcut;
        commanded |= matches!(
            &input,
            Input::Request(Request::Edit {
                edit: Edit::Command(_)
                    | Edit::CommandWith { .. }
                    | Edit::Cut
                    | Edit::InsertImage(_),
                ..
            })
        );
        // Waiting before the first command of a document also makes sure that
        // commands reach it, see the helper.
        queued |= types
            || commanded
            || matches!(
                &input,
                Input::Request(
                    Request::Open { .. }
                        | Request::New { .. }
                        | Request::Calc {
                            request: CalcRequest::New { .. },
                            ..
                        }
                )
            );
        match &input {
            Input::Request(
                Request::Open { .. }
                | Request::New { .. }
                | Request::Calc {
                    request: CalcRequest::New { .. },
                    ..
                },
            ) => {
                sheets = calc::State::default();
                review = Review::default();
                slides = Slides::default();
                clipboard = None;
                initial = None;
                edit_mode = 0;
                presentation = false;
                review.touch();
            }
            Input::Request(Request::Edit { .. }) => review.touch(),
            Input::Event(_, event)
                if matches!(
                    event.kind,
                    lok::callback::COMMENT
                        | lok::callback::REDLINE_TABLE_SIZE_CHANGED
                        | lok::callback::REDLINE_TABLE_ENTRY_MODIFIED
                        | lok::callback::DOCUMENT_SIZE_CHANGED
                ) =>
            {
                review.touch();
            }
            _ => {}
        }
        let flush = match &input {
            Input::Request(
                Request::SlideInfo { doc }
                | Request::ShowInfo { doc }
                | Request::Save { doc, .. }
                | Request::Edit { doc, .. }
                | Request::Export { doc, .. }
                | Request::Backup { doc, .. }
                | Request::Query { doc }
                | Request::ClipboardFormats { doc }
                | Request::PasteContents { doc, .. }
                | Request::FormulaSource { doc }
                | Request::Formula { doc, .. }
                | Request::PaneData { doc, .. }
                | Request::Inspect { doc },
            ) => Some(*doc),
            _ => None,
        }
        .filter(|doc| initial == Some(*doc));
        if let Some(doc) = flush {
            if let Some(document) = current(&open, doc) {
                for reply in initial_metadata(document, doc, &mut slides) {
                    protocol::write(&mut out, &reply)?;
                }
            }
            initial = None;
        }
        let reply = match input {
            Input::Closed => break,
            Input::Request(Request::Author { name }) => {
                let name = json_string(&name);
                options = format!(r#"{{".uno:Author":{{"type":"string","value":{name}}}}}"#);
                if let Some((_, document)) = &open {
                    document.initialize_for_rendering(&options)?;
                }
                None
            }
            Input::Request(Request::Open { doc, path }) => {
                // Close the previous document before loading the next one.
                drop(open.take());
                copy_generation = None;
                let copy = work.copy_of(doc, &path);
                Some(load(
                    &office,
                    copy,
                    doc,
                    &options,
                    &locale,
                    &sender,
                    &mut open,
                    &mut copy_generation,
                ))
            }
            Input::Request(Request::New {
                doc,
                kind,
                language,
                design,
            }) => {
                // Validate and copy before giving up the current document.
                let empty = match (kind, design) {
                    (DocKind::Text, Some(_)) => Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "a presentation design requires a presentation",
                    )),
                    (DocKind::Text, None) => work.empty_document(doc, &language),
                    (DocKind::Slides, Some(name)) => work.presentation_design(doc, &name),
                    (DocKind::Slides, None) => work.empty_presentation(doc, &language),
                };
                match empty {
                    Ok(file) => {
                        drop(open.take());
                        copy_generation = None;
                        Some(load(
                            &office,
                            Ok(file),
                            doc,
                            &options,
                            &locale,
                            &sender,
                            &mut open,
                            &mut copy_generation,
                        ))
                    }
                    Err(error) => Some(Reply::Failed {
                        doc,
                        message: error.to_string(),
                    }),
                }
            }
            Input::Request(Request::Calc {
                request: CalcRequest::Language(tag),
                ..
            }) => {
                locale = tag;
                None
            }
            Input::Request(Request::Calc {
                doc,
                request:
                    CalcRequest::New {
                        language: own,
                        sheet,
                    },
            }) => {
                drop(open.take());
                let empty = work.empty_sheet(doc, &own, &sheet);
                Some(load(
                    &office,
                    empty,
                    doc,
                    &options,
                    &locale,
                    &sender,
                    &mut open,
                    &mut copy_generation,
                ))
            }
            Input::Request(Request::Calc { doc, request }) => {
                if let Some(document) = current(&open, doc) {
                    match sheets.request(document, &work, request) {
                        Ok(replies) => {
                            for reply in replies {
                                protocol::write(&mut out, &Reply::Calc { doc, reply })?;
                            }
                        }
                        Err(e) => eprintln!("engine: {e}"),
                    }
                }
                None
            }
            Input::Request(Request::Tile { doc, tile, area }) if presentation && edit_mode == 0 => {
                match current(&open, doc) {
                    Some(document) => {
                        let mut requests = vec![(tile, lok_area(area))];
                        while let Ok(input) = inputs.try_recv() {
                            match input {
                                Input::Request(Request::Tile {
                                    doc: next,
                                    tile,
                                    area,
                                }) if next == doc => {
                                    requests.push((tile, lok_area(area)));
                                }
                                other => {
                                    deferred.push_back(other);
                                    break;
                                }
                            }
                        }
                        let parts: Vec<(i32, lok::Area)> = requests
                            .iter()
                            .map(|(tile, area)| (tile.part as i32, *area))
                            .collect();
                        let stage = Instant::now();
                        let images = document.paint_part_tiles(
                            &parts,
                            protocol::TILE_PX,
                            protocol::TILE_PX,
                        )?;
                        trace(&format!("paint batch {} tiles", requests.len()), stage);
                        let last = requests.len().saturating_sub(1);
                        let mut reply = None;
                        for (index, ((tile, _), pixels)) in
                            requests.into_iter().zip(images).enumerate()
                        {
                            let next = Reply::Tile { doc, tile, pixels };
                            if index == last {
                                reply = Some(next);
                            } else {
                                protocol::write(&mut out, &next)?;
                            }
                        }
                        reply
                    }
                    None => None,
                }
            }
            Input::Request(Request::Tile { doc, tile, area }) => match current(&open, doc) {
                Some(document) => {
                    let pixels = slides::paint(
                        document,
                        tile.part,
                        lok_area(area),
                        presentation && edit_mode == 0,
                    )?;
                    Some(Reply::Tile { doc, tile, pixels })
                }
                None => None,
            },
            Input::Request(Request::Thumbnail {
                doc,
                part,
                width,
                height,
            }) => match current(&open, doc) {
                Some(document) => slides::thumbnail(document, doc, part, width, height)?,
                None => None,
            },
            Input::Request(Request::Picture {
                doc,
                part,
                width,
                height,
            }) => match current(&open, doc) {
                Some(document) => slides::picture(document, &work, doc, part, width, height),
                None => None,
            },
            Input::Request(Request::SlideInfo { doc }) => current(&open, doc).map(|document| {
                let part = document.part().unwrap_or(0) as u32;
                let json = ask(document, &work, c"libregui:ask-slide").unwrap_or_default();
                Reply::SlideInfo { doc, part, json }
            }),
            Input::Request(Request::ShowInfo { doc }) => current(&open, doc).map(|document| {
                let json = ask(document, &work, c"libregui:ask-show").unwrap_or_default();
                Reply::ShowInfo { doc, json }
            }),
            Input::Request(Request::Edit { doc, edit }) => match current(&open, doc) {
                // A refused command must not end the engine.
                Some(document) => {
                    let generation = copy_generation
                        .as_ref()
                        .filter(|(number, _)| *number == doc)
                        .map(|(_, generation)| generation);
                    apply(document, doc, edit, &work, generation).unwrap_or_else(|e| {
                        eprintln!("engine: {e}");
                        None
                    })
                }
                None => None,
            },
            Input::Request(Request::Save { doc, path }) => current(&open, doc).map(|document| {
                let lost = inspect::losses(document, &work, &path);
                let error = work.save(document, doc, &path).err();
                Reply::Saved {
                    doc,
                    path,
                    error,
                    lost,
                }
            }),
            Input::Request(Request::Inspect { doc }) => current(&open, doc).map(|document| {
                let missing = inspect::missing_fonts(&office, document, &work);
                Reply::Inspected { doc, missing }
            }),
            Input::Request(Request::Backup {
                doc,
                path,
                generation,
            }) => current(&open, doc).map(|document| {
                let error = files::backup(document, &path).err();
                Reply::BackedUp {
                    doc,
                    error,
                    generation,
                    // Still set when the flush helper did not answer.
                    flushed: !queued,
                }
            }),
            Input::Request(Request::Query { doc }) => {
                current(&open, doc).and_then(|document| query(document, &work, doc))
            }
            Input::Request(Request::ClipboardFormats { doc }) => {
                current(&open, doc).map(|document| clipboard_formats(document, doc, &mut clipboard))
            }
            Input::Request(Request::PasteContents { doc, mime }) => current(&open, doc)
                .map(|document| paste_contents(document, doc, &mime, &mut clipboard)),
            Input::Request(Request::Export { doc, path }) => current(&open, doc).map(|document| {
                let error = work.export(document, doc, &path).err();
                Reply::Exported { doc, path, error }
            }),
            Input::Request(Request::FormulaSource { doc }) => current(&open, doc).map(|document| {
                let result = ask_with(document, &work, c"libregui:ask-formula", "{}")
                    .ok_or_else(|| "the formula helper did not answer".to_owned());
                Reply::FormulaSource {
                    doc,
                    json: result.clone().unwrap_or_default(),
                    error: result.err(),
                }
            }),
            Input::Request(Request::Formula { doc, id, source }) => {
                current(&open, doc).map(|document| {
                    let command: &std::ffi::CStr = if id.is_some() {
                        c"libregui:set-formula"
                    } else {
                        c"libregui:insert-formula"
                    };
                    let mut arguments = serde_json::json!({
                        "Formula": {"type": "string", "value": source},
                    });
                    if let Some(id) = &id {
                        arguments["Id"] = serde_json::json!({
                            "type": "string", "value": id,
                        });
                    }
                    let result = helper_mutation(document, &work, command, &arguments.to_string());
                    Reply::Formula {
                        doc,
                        id,
                        json: result.clone().unwrap_or_default(),
                        error: result.err(),
                    }
                })
            }
            Input::Request(Request::Sidebar { doc, action }) => {
                current(&open, doc).map(|document| {
                    let arguments = serde_json::json!({
                        "Action": {"type": "string", "value": action},
                    });
                    let command = c"libregui:sidebar";
                    let json = ask_with(document, &work, command, &arguments.to_string())
                        // The GUI waits for an answer to every question.
                        .unwrap_or_else(|| unanswered(&action));
                    Reply::Sidebar { doc, json }
                })
            }
            Input::Request(Request::PaneData {
                doc,
                pane,
                part,
                generation,
            }) => current(&open, doc).map(|document| {
                let command: &std::ffi::CStr = match pane {
                    PaneKind::Outline => c"libregui:ask-outline",
                    PaneKind::Objects => c"libregui:ask-objects",
                };
                let actual_part = document.part().unwrap_or(0) as u32;
                // Never tag another slide's rows with the requested position.
                // The GUI will retry if the slide changed before this request.
                let json = if actual_part == part {
                    ask(document, &work, command).unwrap_or_default()
                } else {
                    String::new()
                };
                Reply::PaneData {
                    doc,
                    pane,
                    part: actual_part,
                    generation,
                    json,
                }
            }),
            Input::Event(doc, event) => match current(&open, doc) {
                Some(document) if document.is_spreadsheet() => {
                    match sheets.notification(document, &event)? {
                        Some(replies) => {
                            for reply in replies {
                                protocol::write(&mut out, &Reply::Calc { doc, reply })?;
                            }
                            None
                        }
                        None => notification(document, doc, event)?,
                    }
                }
                Some(document) => {
                    if event.kind == lok::callback::CONTEXT_CHANGED
                        && document.is_presentation().unwrap_or(false)
                    {
                        let mode = document.edit_mode().unwrap_or(0);
                        if mode != edit_mode {
                            edit_mode = mode;
                            let (width, height) = document.size()?;
                            protocol::write(
                                &mut out,
                                &Reply::Resized {
                                    doc,
                                    width,
                                    height,
                                    pages: pages(document),
                                },
                            )?;
                        }
                    }
                    if initial.is_none()
                        && matches!(
                            event.kind,
                            lok::callback::SET_PART | lok::callback::DOCUMENT_SIZE_CHANGED
                        )
                        && let Some(reply) = slides.check(doc, document)
                    {
                        protocol::write(&mut out, &reply)?;
                    }
                    notification(document, doc, event)?
                }
                None => None,
            },
        };
        if let Some(reply) = reply {
            let opened = match reply {
                Reply::Opened { doc, kind, .. } => current(&open, doc).map(|document| {
                    let stage = Instant::now();
                    edit_mode = document.edit_mode().unwrap_or(0);
                    trace("edit mode", stage);
                    presentation = kind == DocKind::Slides;
                    if kind == DocKind::Slides {
                        initial = Some(doc);
                    }
                    (doc, document, kind)
                }),
                _ => None,
            };
            if let Some(copied) = copied_reply(&reply) {
                protocol::write(&mut out, &copied)?;
            }
            protocol::write(&mut out, &reply)?;
            if let Some((doc, document, _)) = &opened
                && document.is_spreadsheet()
            {
                for reply in sheets.changes(document)? {
                    protocol::write(&mut out, &Reply::Calc { doc: *doc, reply })?;
                }
            }
            if let Some((doc, document, DocKind::Text)) = opened {
                for reply in initial_metadata(document, doc, &mut slides) {
                    protocol::write(&mut out, &reply)?;
                }
            }
        }
    }
    drop(open);
    drop(work);
    drop(office);
    Ok(())
}

fn lok_area(area: protocol::Area) -> lok::Area {
    lok::Area {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    }
}

/// Whether LibreOffice may look for a command behind a key, which it then runs
/// later. Characters and a plain Enter go straight into the document.
fn runs_as_command(code: i32) -> bool {
    /// `com.sun.star.awt.Key.RETURN`
    const RETURN: i32 = 1280;
    !matches!(code, 0 | RETURN)
}

/// The open document, if the request is meant for it.
fn current<'a, 'office>(
    open: &'a Option<(u32, lok::Document<'office>)>,
    doc: u32,
) -> Option<&'a lok::Document<'office>> {
    open.as_ref()
        .filter(|(number, _)| *number == doc)
        .map(|(_, document)| document)
}

/// Fonts and slide metadata that were deferred while the first slide paints.
fn initial_metadata(document: &lok::Document, doc: u32, slides: &mut Slides) -> Vec<Reply> {
    let mut replies = Vec::with_capacity(2);
    if let Ok(json) = document.command_values(c".uno:CharFontName") {
        replies.push(Reply::Fonts { doc, json });
    }
    if let Some(reply) = slides.check(doc, document) {
        replies.push(reply);
    }
    // Only remembers the size the document was opened with.
    slides.resized(document);
    replies
}

#[allow(clippy::too_many_arguments)]
fn load<'office>(
    office: &'office lok::Office,
    file: io::Result<PathBuf>,
    doc: u32,
    options: &str,
    language: &str,
    sender: &Sender<Input>,
    open: &mut Option<(u32, lok::Document<'office>)>,
    copy_generation: &mut Option<(u32, lok::CopyGeneration)>,
) -> Reply {
    let stage = Instant::now();
    let result = file.map_err(|e| e.to_string()).and_then(|file| {
        start(office, &file, doc, options, language, sender).map_err(|e| e.to_string())
    });
    trace("start through size", stage);
    match result {
        Ok((document, width, height, generation)) => {
            let stage = Instant::now();
            let kind = match document.is_presentation() {
                Ok(true) => DocKind::Slides,
                _ => DocKind::Text,
            };
            trace("document kind", stage);
            // Normal slides use the document rectangle directly. Enumerating
            // every page before the first tile only delays that paint; special
            // view changes supply their own rectangles later.
            let pages = if kind == DocKind::Text {
                pages(&document)
            } else {
                Vec::new()
            };
            let stage = Instant::now();
            let part = if kind == DocKind::Slides {
                document.part().unwrap_or(0).max(0) as u32
            } else {
                0
            };
            trace("document part", stage);
            *copy_generation = (kind == DocKind::Slides).then_some((doc, generation));
            *open = Some((doc, document));
            Reply::Opened {
                doc,
                kind,
                width,
                height,
                pages,
                part,
            }
        }
        Err(message) => Reply::Failed { doc, message },
    }
}

fn query(document: &lok::Document, work: &WorkDir, doc: u32) -> Option<Reply> {
    let json = ask(document, work, c"libregui:query")?;
    Some(Reply::Info { doc, json })
}

fn clipboard_formats(
    document: &lok::Document,
    doc: u32,
    cache: &mut Option<(u32, Vec<lok::ClipboardData>)>,
) -> Reply {
    match document.clipboard(None) {
        Ok(data) => {
            let formats = data
                .iter()
                .map(|format| protocol::ClipboardFormat {
                    mime: format.mime.clone(),
                    size: format.bytes.len(),
                })
                .collect();
            *cache = Some((doc, data));
            Reply::ClipboardFormats {
                doc,
                formats,
                error: None,
            }
        }
        Err(error) => {
            *cache = None;
            Reply::ClipboardFormats {
                doc,
                formats: Vec::new(),
                error: Some(error.to_string()),
            }
        }
    }
}

fn paste_contents(
    document: &lok::Document,
    doc: u32,
    mime: &str,
    cache: &mut Option<(u32, Vec<lok::ClipboardData>)>,
) -> Reply {
    let mut attempted = false;
    let result = (|| {
        let Some((cached_doc, cached)) = cache.as_ref() else {
            return Err("query the clipboard before pasting".to_owned());
        };
        if *cached_doc != doc {
            return Err("clipboard query belongs to another document".to_owned());
        }
        let expected = cached
            .iter()
            .find(|format| format.mime == mime)
            .ok_or_else(|| "clipboard format was not queried".to_owned())?;
        let requested = vec![mime.to_owned()];
        let actual = document
            .clipboard(Some(&requested))
            .map_err(|error| error.to_string())?;
        let actual = actual
            .first()
            .filter(|format| format.mime == mime)
            .ok_or_else(|| "clipboard format is unavailable".to_owned())?;
        if actual.bytes != expected.bytes {
            return Err("clipboard changed after the query".to_owned());
        }
        attempted = true;
        document
            .paste_bytes(mime, &actual.bytes)
            .map_err(|error| error.to_string())
    })();
    *cache = None;
    Reply::PasteContents {
        doc,
        error: result.err(),
        attempted,
    }
}

/// Asks the helper extension, which answers through a file.
/// The request given back as its answer, marked as failed.
fn unanswered(action: &str) -> String {
    let mut answer: serde_json::Value = serde_json::from_str(action).unwrap_or_default();
    if let Some(object) = answer.as_object_mut() {
        object.insert("Error".into(), "LibreOffice did not answer".into());
    }
    answer.to_string()
}

fn ask(document: &lok::Document, work: &WorkDir, command: &std::ffi::CStr) -> Option<String> {
    ask_with(document, work, command, "{}")
}

/// Asks with additional UNO arguments and a unique answer file.
pub(crate) fn ask_with(
    document: &lok::Document,
    work: &WorkDir,
    command: &std::ffi::CStr,
    arguments: &str,
) -> Option<String> {
    let file = work.query_file();
    let _ = std::fs::remove_file(&file);
    let mut values = serde_json::from_str::<serde_json::Value>(arguments)
        .ok()
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    values.insert(
        "File".into(),
        serde_json::json!({"type": "string", "value": file.to_string_lossy()}),
    );
    document
        .post_command_with(command, &serde_json::Value::Object(values).to_string())
        .ok()?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if let Ok(json) = std::fs::read_to_string(&file) {
            let _ = std::fs::remove_file(&file);
            return Some(json);
        }
        thread::sleep(Duration::from_millis(5));
    }
    None
}

/// Runs a mutating helper command and waits for its separate answer.
/// Unlike `ask_with`, this uses `Result`, not `File`, so the helper retains its
/// normal undo context for the mutation.
fn helper_mutation(
    document: &lok::Document,
    work: &WorkDir,
    command: &std::ffi::CStr,
    arguments: &str,
) -> Result<String, String> {
    let file = work.query_file();
    let _ = std::fs::remove_file(&file);
    let mut values =
        serde_json::from_str::<serde_json::Value>(arguments).map_err(|error| error.to_string())?;
    let object = values
        .as_object_mut()
        .ok_or_else(|| "formula arguments are not an object".to_owned())?;
    object.insert(
        "Result".into(),
        serde_json::json!({"type": "string", "value": file.to_string_lossy()}),
    );
    document
        .post_command_with(command, &values.to_string())
        .map_err(|error| error.to_string())?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(5) {
        if let Ok(json) = std::fs::read_to_string(&file) {
            let _ = std::fs::remove_file(&file);
            return Ok(json);
        }
        thread::sleep(Duration::from_millis(5));
    }
    Err("the helper did not answer".to_owned())
}

fn json_string(text: &str) -> String {
    let mut json = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => json.extend(['\\', c]),
            c if c < ' ' => json.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => json.push(c),
        }
    }
    json.push('"');
    json
}

/// Without them the GUI shows the whole document as one page.
fn pages(document: &lok::Document) -> Vec<protocol::Area> {
    document
        .page_rectangles()
        .map(|text| payload::areas(&text))
        .unwrap_or_default()
}

fn start<'office>(
    office: &'office lok::Office,
    path: &Path,
    doc: u32,
    options: &str,
    language: &str,
    sender: &Sender<Input>,
) -> Result<(lok::Document<'office>, i32, i32, lok::CopyGeneration), lok::Error> {
    let stage = Instant::now();
    let document = office.load_in(path, language)?;
    trace("documentLoad", stage);
    // Subscribe first: initialising makes LibreOffice report the states of the
    // commands, from its own thread, and what nobody hears is not repeated.
    let stage = Instant::now();
    let (events, generation) = document.subscribe_with_copy_generation()?;
    trace("subscribe", stage);
    let stage = Instant::now();
    document.initialize_for_rendering(options)?;
    trace("initializeForRendering", stage);
    let sender = sender.clone();
    thread::spawn(move || {
        for event in events {
            if sender.send(Input::Event(doc, event)).is_err() {
                return;
            }
        }
    });
    let stage = Instant::now();
    let (width, height) = document.size()?;
    trace("document size", stage);
    Ok((document, width, height, generation))
}

fn flush(document: &lok::Document, work: &WorkDir) -> Result<(), String> {
    ask(document, work, c"libregui:flush")
        .map(|_| ())
        .ok_or_else(|| "the flush helper did not answer".to_owned())
}

/// Reads or restores XModifiable without creating an undo step.
fn modified(
    document: &lok::Document,
    work: &WorkDir,
    restore: Option<bool>,
) -> Result<bool, String> {
    let arguments = match restore {
        Some(value) => serde_json::json!({
            "Modified": {"type": "boolean", "value": value},
        })
        .to_string(),
        None => "{}".to_owned(),
    };
    let json = ask_with(document, work, c"libregui:modified", &arguments)
        .ok_or_else(|| "the modified helper did not answer".to_owned())?;
    let value: serde_json::Value =
        serde_json::from_str(&json).map_err(|error| error.to_string())?;
    value["Modified"]
        .as_bool()
        .ok_or_else(|| "the modified helper answer has no Modified flag".to_owned())
}

fn first_error(slot: &mut Option<String>, result: Result<(), String>) {
    if slot.is_none() {
        *slot = result.err();
    }
}

/// Copy is read-only, but some LibreOffice versions emit spurious ModifiedStatus
/// transitions. Tag their callbacks at entry, restore XModifiable, and report the
/// authoritative pre-Copy state only after the transaction has ended.
fn copy_presentation(
    document: &lok::Document,
    doc: u32,
    work: &WorkDir,
    generation: Option<&lok::CopyGeneration>,
    text: Option<String>,
) -> Reply {
    let mut prior_modified = None;
    let mut dispatched = false;
    let mut error = None;

    // Quiesce earlier asynchronous work before capturing the state to restore.
    first_error(&mut error, flush(document, work));
    if error.is_none() {
        match modified(document, work, None) {
            Ok(modified) => prior_modified = Some(modified),
            Err(failure) => error = Some(failure),
        }
    }
    let Some(generation) = generation else {
        if error.is_none() {
            error = Some("the Copy callback generation is unavailable".to_owned());
        }
        return Reply::CopyFinished {
            doc,
            prior_modified,
            dispatched,
            error,
            text,
        };
    };

    if error.is_none() {
        dispatched = true;
        let transaction = {
            // The guard ends the generation on every return path. Callback entry,
            // not this thread's later queue delivery, determines the tag.
            let _active = generation.begin();
            let mut failure = None;
            first_error(
                &mut failure,
                document
                    .post_command(c".uno:Copy")
                    .map_err(|error| error.to_string()),
            );
            first_error(&mut failure, flush(document, work));
            if let Some(prior) = prior_modified {
                first_error(
                    &mut failure,
                    modified(document, work, Some(prior)).map(|_| ()),
                );
            }
            first_error(&mut failure, flush(document, work));
            match failure {
                Some(error) => Err(error),
                None => Ok(()),
            }
        };
        first_error(&mut error, transaction);
    }

    Reply::CopyFinished {
        doc,
        prior_modified,
        dispatched,
        error,
        text,
    }
}

fn paste_and_position(
    document: &lok::Document,
    work: &WorkDir,
    area: protocol::Area,
) -> Result<(), String> {
    document
        .post_command(c".uno:Paste")
        .map_err(|error| error.to_string())?;
    flush(document, work)?;
    let arguments = format!(
        r#"{{"TransformPosX":{{"type":"long","value":{}}},"TransformPosY":{{"type":"long","value":{}}}}}"#,
        area.x, area.y
    );
    document
        .post_command_with(c".uno:TransformDialog", &arguments)
        .map_err(|error| error.to_string())?;
    flush(document, work)
}

fn duplicate_presentation(
    document: &lok::Document,
    doc: u32,
    work: &WorkDir,
    generation: Option<&lok::CopyGeneration>,
    area: protocol::Area,
    text: Option<String>,
) -> Reply {
    let mut reply = copy_presentation(document, doc, work, generation, text);
    let copied = matches!(
        &reply,
        Reply::CopyFinished {
            dispatched: true,
            error: None,
            ..
        }
    );
    if copied
        && let Err(failure) = paste_and_position(document, work, area)
        && let Reply::CopyFinished {
            dispatched, error, ..
        } = &mut reply
    {
        *dispatched = true;
        *error = Some(failure);
    }
    reply
}

/// `com.sun.star.awt.Key.DOWN` with the modifier Alt.
const ALT_DOWN: i32 = 1024 | 0x4000;

fn apply(
    document: &lok::Document,
    doc: u32,
    edit: Edit,
    work: &WorkDir,
    copy_generation: Option<&lok::CopyGeneration>,
) -> Result<Option<Reply>, lok::Error> {
    use lok::{key_event, mouse_event, text_input};
    let command = |name: &str| match std::ffi::CString::new(name) {
        Ok(name) => document.post_command(&name),
        Err(_) => Err(lok::Error::InvalidText),
    };
    match edit {
        // Alt+Down opens a list, which would never return. The GUI has its own.
        Edit::Key { code, .. } if document.is_spreadsheet() && code == ALT_DOWN => {}
        Edit::Key { character, code } => {
            document.post_key(key_event::KEYINPUT, character, code)?;
            document.post_key(key_event::KEYUP, character, code)?;
        }
        Edit::Compose(text) => document.post_text(text_input::TEXTINPUT, &text)?,
        Edit::Commit(text) => {
            document.post_text(text_input::TEXTINPUT, &text)?;
            document.post_text(text_input::TEXTINPUT_END, &text)?;
        }
        // LibreOffice would ask how to import it, and its dialog never returns.
        // The GUI sends such text to the helper instead.
        Edit::Paste(text) if document.is_spreadsheet() && text.contains('\n') => {
            eprintln!("engine: several lines cannot be pasted into a spreadsheet");
        }
        Edit::Paste(text) => document.paste_text(&text)?,
        Edit::Mouse {
            kind,
            x,
            y,
            clicks,
            modifiers,
        } => {
            let kind = match kind {
                MouseKind::Down => mouse_event::MOUSEBUTTONDOWN,
                MouseKind::Up => mouse_event::MOUSEBUTTONUP,
                MouseKind::Move => mouse_event::MOUSEMOVE,
            };
            // 1 is the left button.
            document.post_mouse(kind, (x, y), clicks, 1, modifiers)?;
        }
        Edit::ContextMenu { x, y } => {
            // 4 is the right button.
            for kind in [mouse_event::MOUSEBUTTONDOWN, mouse_event::MOUSEBUTTONUP] {
                document.post_mouse(kind, (x, y), 1, 4, 0)?;
            }
        }
        Edit::InsertImage(path) => {
            let Ok(url) = url::Url::from_file_path(&path) else {
                return Err(lok::Error::InvalidText);
            };
            let name = json_string(url.as_str());
            let arguments = format!(r#"{{"FileName":{{"type":"string","value":{name}}}}}"#);
            document.post_command_with(c".uno:InsertGraphic", &arguments)?;
        }
        Edit::Command(name) if name == ".uno:Copy" && copy_generation.is_some() => {
            return Ok(Some(copy_presentation(
                document,
                doc,
                work,
                copy_generation,
                None,
            )));
        }
        Edit::Command(name) => command(&name)?,
        Edit::CommandWith { name, arguments }
            if matches!(
                name.as_str(),
                "libregui:pasteformat" | "libregui:pasteanimation"
            ) =>
        {
            let command = std::ffi::CString::new(name).map_err(|_| lok::Error::InvalidText)?;
            let result = helper_mutation(document, work, &command, &arguments).and_then(|json| {
                let value: serde_json::Value =
                    serde_json::from_str(&json).map_err(|error| error.to_string())?;
                value["Changed"]
                    .as_bool()
                    .ok_or_else(|| "the helper answer has no Changed flag".to_owned())
            });
            return Ok(Some(Reply::HelperMutated {
                doc,
                changed: result.as_ref().ok().copied().unwrap_or(false),
                error: result.err(),
            }));
        }
        Edit::CommandWith { name, arguments } => match std::ffi::CString::new(name) {
            Ok(name) => document.post_command_with(&name, &arguments)?,
            Err(_) => return Err(lok::Error::InvalidText),
        },
        Edit::Handle { release, x, y } => {
            let kind = match release {
                false => lok::graphic_selection::START,
                true => lok::graphic_selection::END,
            };
            document.set_graphic_selection(kind, (x, y))?;
        }
        Edit::ShowSlide(part) => document.set_part(part as i32)?,
        Edit::SelectSlides(chosen) => {
            for part in 0..document.parts()? {
                document.select_part(part, chosen.contains(&(part as u32)))?;
            }
        }
        Edit::MoveSlides(after) => document.move_selected_parts(after)?,
        Edit::Duplicate(area) => {
            let text = document
                .selected_text()
                .ok()
                .flatten()
                .filter(|text| !text.is_empty());
            return Ok(Some(duplicate_presentation(
                document,
                doc,
                work,
                copy_generation,
                area,
                text,
            )));
        }
        Edit::Copy => {
            let text = document
                .selected_text()
                .ok()
                .flatten()
                .filter(|text| !text.is_empty());
            if copy_generation.is_some() {
                return Ok(Some(copy_presentation(
                    document,
                    doc,
                    work,
                    copy_generation,
                    text,
                )));
            }
            command(".uno:Copy")?;
            return Ok(text.map(|text| Reply::Copied { doc, text }));
        }
        Edit::Cut => {
            let text = document
                .selected_text()
                .ok()
                .flatten()
                .filter(|text| !text.is_empty());
            // Cut is a real mutation and never enters the Copy transaction.
            command(".uno:Cut")?;
            return Ok(text.map(|text| Reply::Copied { doc, text }));
        }
    }
    Ok(None)
}

fn copied_reply(reply: &Reply) -> Option<Reply> {
    match reply {
        Reply::CopyFinished {
            doc,
            dispatched: true,
            error: None,
            text: Some(text),
            ..
        } => Some(Reply::Copied {
            doc: *doc,
            text: text.clone(),
        }),
        _ => None,
    }
}

fn state_reply(doc: u32, command: String, value: String, copy_generation: u64) -> Option<Reply> {
    if command == "ModifiedStatus" && copy_generation != 0 {
        return None;
    }
    Some(match command.as_str() {
        "ModifiedStatus" => Reply::Modified {
            doc,
            modified: value == "true",
        },
        _ => Reply::State {
            doc,
            command,
            value,
        },
    })
}

fn notification(
    document: &lok::Document,
    doc: u32,
    event: lok::Event,
) -> Result<Option<Reply>, lok::Error> {
    use lok::callback;
    let text = event.payload.as_str();
    Ok(match event.kind {
        callback::INVALIDATE_TILES => Some(Reply::Invalidated {
            doc,
            part: payload::part(text),
            area: payload::area(text),
        }),
        callback::DOCUMENT_SIZE_CHANGED => {
            let (width, height) = document.size()?;
            let pages = pages(document);
            Some(Reply::Resized {
                doc,
                width,
                height,
                pages,
            })
        }
        callback::INVALIDATE_VISIBLE_CURSOR => {
            payload::cursor(text).map(|area| Reply::Cursor { doc, area })
        }
        callback::CURSOR_VISIBLE => Some(Reply::CursorVisible {
            doc,
            visible: text == "true",
        }),
        callback::TEXT_SELECTION => Some(Reply::Selection {
            doc,
            areas: payload::areas(text),
        }),
        callback::STATE_CHANGED => payload::state(text)
            .and_then(|(command, value)| state_reply(doc, command, value, event.copy_generation)),
        callback::CONTEXT_CHANGED => text
            .split_whitespace()
            .last()
            .map(|context| Reply::Context {
                doc,
                context: context.to_owned(),
            }),
        callback::GRAPHIC_SELECTION => Some(Reply::Graphic {
            doc,
            area: payload::area(text),
            object: payload::object(text),
        }),
        callback::SEARCH_NOT_FOUND => Some(Reply::SearchNotFound { doc }),
        callback::CONTEXT_MENU => Some(Reply::Menu {
            doc,
            json: text.to_owned(),
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_copy_tagged_modified_status_is_filtered() {
        assert!(
            state_reply(3, "ModifiedStatus".into(), "true".into(), 9).is_none(),
            "a late Copy callback remains tagged"
        );
        assert!(matches!(
            state_reply(3, "ModifiedStatus".into(), "true".into(), 0),
            Some(Reply::Modified {
                doc: 3,
                modified: true
            })
        ));
        assert!(matches!(
            state_reply(3, ".uno:Copy".into(), "true".into(), 9),
            Some(Reply::State { doc: 3, command, .. }) if command == ".uno:Copy"
        ));
    }

    #[test]
    fn copied_text_requires_successful_dispatch() {
        let finished = |dispatched, error: Option<String>| Reply::CopyFinished {
            doc: 3,
            prior_modified: Some(false),
            dispatched,
            error,
            text: Some("new clipboard".into()),
        };
        assert!(matches!(
            copied_reply(&finished(true, None)),
            Some(Reply::Copied { doc: 3, text }) if text == "new clipboard"
        ));
        for reply in [
            finished(false, None),
            finished(false, Some("before dispatch".into())),
            finished(true, Some("after dispatch".into())),
        ] {
            assert!(copied_reply(&reply).is_none());
        }
    }
}
