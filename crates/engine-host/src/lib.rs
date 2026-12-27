//! The engine process: runs LibreOffice and answers the GUI over stdin/stdout.

use std::error::Error;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::thread;

use protocol::{Edit, MouseKind, Reply, Request, TILE_PX};

mod files;
mod payload;

pub use files::app_dir;
use files::{Profile, WorkDir};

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

enum Input {
    Request(Request),
    Event(u32, lok::Event),
    Closed,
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

fn run() -> Result<(), Box<dyn Error>> {
    let (input, mut out) = claim_pipes()?;
    let (sender, inputs) = mpsc::channel();
    let reader = sender.clone();
    thread::spawn(move || read_requests(input, reader));

    let profile = Profile::claim();
    let office = match profile
        .as_ref()
        .map_err(|e| e.to_string())
        .and_then(|profile| {
            lok::Office::new(&program_dir(), &profile.directory).map_err(|e| e.to_string())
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

    let work = WorkDir::create()?;
    let mut open: Option<(u32, lok::Document)> = None;
    for input in &inputs {
        let reply = match input {
            Input::Closed => break,
            Input::Request(Request::Open { doc, path }) => {
                // Close the previous document before loading the next one.
                drop(open.take());
                let copy = work.copy_of(doc, &path);
                Some(load(&office, copy, doc, &sender, &mut open))
            }
            Input::Request(Request::New { doc, language }) => {
                drop(open.take());
                let empty = work.empty_document(doc, &language);
                Some(load(&office, empty, doc, &sender, &mut open))
            }
            Input::Request(Request::Tile { doc, tile, area }) => match current(&open, doc) {
                Some(document) => {
                    let area = lok::Area {
                        x: area.x,
                        y: area.y,
                        width: area.width,
                        height: area.height,
                    };
                    let pixels = document.paint_tile(TILE_PX, TILE_PX, area)?;
                    Some(Reply::Tile { doc, tile, pixels })
                }
                None => None,
            },
            Input::Request(Request::Edit { doc, edit }) => match current(&open, doc) {
                // A refused command must not end the engine.
                Some(document) => apply(document, doc, edit).unwrap_or_else(|e| {
                    eprintln!("engine: {e}");
                    None
                }),
                None => None,
            },
            Input::Request(Request::Save { doc, path }) => current(&open, doc).map(|document| {
                let error = work.save(document, doc, &path).err();
                Reply::Saved { doc, path, error }
            }),
            Input::Request(Request::Backup { doc, path }) => current(&open, doc).map(|document| {
                let error = files::backup(document, &path).err();
                Reply::BackedUp { doc, error }
            }),
            Input::Event(doc, event) => match current(&open, doc) {
                Some(document) => notification(document, doc, event)?,
                None => None,
            },
        };
        if let Some(reply) = reply {
            protocol::write(&mut out, &reply)?;
        }
    }
    drop(open);
    drop(work);
    drop(office);
    Ok(())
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

fn load<'office>(
    office: &'office lok::Office,
    file: io::Result<PathBuf>,
    doc: u32,
    sender: &Sender<Input>,
    open: &mut Option<(u32, lok::Document<'office>)>,
) -> Reply {
    let result = file
        .map_err(|e| e.to_string())
        .and_then(|file| start(office, &file, doc, sender).map_err(|e| e.to_string()));
    match result {
        Ok((document, width, height)) => {
            let pages = pages(&document);
            *open = Some((doc, document));
            Reply::Opened {
                doc,
                width,
                height,
                pages,
            }
        }
        Err(message) => Reply::Failed { doc, message },
    }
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
    sender: &Sender<Input>,
) -> Result<(lok::Document<'office>, i32, i32), lok::Error> {
    let document = office.load(path)?;
    document.initialize_for_rendering()?;
    let events = document.subscribe()?;
    let sender = sender.clone();
    thread::spawn(move || {
        for event in events {
            if sender.send(Input::Event(doc, event)).is_err() {
                return;
            }
        }
    });
    let (width, height) = document.size()?;
    Ok((document, width, height))
}

fn apply(document: &lok::Document, doc: u32, edit: Edit) -> Result<Option<Reply>, lok::Error> {
    use lok::{key_event, mouse_event, text_input};
    let command = |name: &str| match std::ffi::CString::new(name) {
        Ok(name) => document.post_command(&name),
        Err(_) => Err(lok::Error::InvalidText),
    };
    match edit {
        Edit::Key { character, code } => {
            document.post_key(key_event::KEYINPUT, character, code)?;
            document.post_key(key_event::KEYUP, character, code)?;
        }
        Edit::Compose(text) => document.post_text(text_input::TEXTINPUT, &text)?,
        Edit::Commit(text) => {
            document.post_text(text_input::TEXTINPUT, &text)?;
            document.post_text(text_input::TEXTINPUT_END, &text)?;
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
        Edit::Command(name) => command(&name)?,
        Edit::Copy | Edit::Cut => {
            let Some(text) = document.selected_text()?.filter(|text| !text.is_empty()) else {
                return Ok(None);
            };
            // LibreOffice's own clipboard keeps the formatting.
            command(match edit {
                Edit::Cut => ".uno:Cut",
                _ => ".uno:Copy",
            })?;
            return Ok(Some(Reply::Copied { doc, text }));
        }
    }
    Ok(None)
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
        callback::STATE_CHANGED => {
            text.strip_prefix(".uno:ModifiedStatus=")
                .map(|value| Reply::Modified {
                    doc,
                    modified: value == "true",
                })
        }
        _ => None,
    })
}
