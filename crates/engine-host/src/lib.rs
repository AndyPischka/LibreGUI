//! The engine process: runs LibreOffice and answers the GUI over stdin/stdout.

use std::error::Error;
use std::fs::File;
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread;

use protocol::{Area, Reply, Request, TILE_PX};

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

/// The directory for per-user application data.
fn data_dir() -> PathBuf {
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let home = |rest| var("HOME").map(|home| home.join(rest));
    let dir = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| home(".local/share"))
    };
    dir.unwrap_or_else(std::env::temp_dir)
}

/// A user profile of our own, so the user's LibreOffice settings stay untouched.
fn profile_dir() -> io::Result<PathBuf> {
    std::path::absolute(data_dir().join("LibreGui").join("lok-profile"))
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

    let office = match profile_dir()
        .map_err(|e| e.to_string())
        .and_then(|profile| lok::Office::new(&program_dir(), &profile).map_err(|e| e.to_string()))
    {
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

    let mut open: Option<(u32, lok::Document)> = None;
    for input in &inputs {
        let reply = match input {
            Input::Closed => break,
            Input::Request(Request::Open { doc, path }) => {
                // Close the previous document before loading the next one.
                drop(open.take());
                match load(&office, &path, doc, &sender) {
                    Ok((document, width, height)) => {
                        open = Some((doc, document));
                        Some(Reply::Opened { doc, width, height })
                    }
                    Err(e) => Some(Reply::Failed {
                        doc,
                        message: e.to_string(),
                    }),
                }
            }
            Input::Request(Request::Tile { doc, tile, area }) => match &open {
                Some((current, document)) if *current == doc => {
                    let area = lok::Area {
                        x: area.x,
                        y: area.y,
                        width: area.width,
                        height: area.height,
                    };
                    let pixels = document.paint_tile(TILE_PX, TILE_PX, area)?;
                    Some(Reply::Tile { doc, tile, pixels })
                }
                _ => None,
            },
            Input::Event(doc, event) => match &open {
                Some((current, document)) if *current == doc => match event.kind {
                    lok::callback::INVALIDATE_TILES => Some(Reply::Invalidated {
                        doc,
                        area: parse_invalidation(&event.payload),
                    }),
                    lok::callback::DOCUMENT_SIZE_CHANGED => {
                        let (width, height) = document.size()?;
                        Some(Reply::Resized { doc, width, height })
                    }
                    _ => None,
                },
                _ => None,
            },
        };
        if let Some(reply) = reply {
            protocol::write(&mut out, &reply)?;
        }
    }
    drop(open);
    drop(office);
    Ok(())
}

fn load<'office>(
    office: &'office lok::Office,
    path: &std::path::Path,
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

/// The payload is "x, y, width, height, ..." or starts with "EMPTY", meaning all.
fn parse_invalidation(payload: &str) -> Option<Area> {
    let mut numbers = payload.split(',').map(|n| n.trim().parse::<i32>().ok());
    let mut next = || numbers.next().flatten();
    Some(Area {
        x: next()?,
        y: next()?,
        width: next()?,
        height: next()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalidation_payloads() {
        let area = Area {
            x: 284,
            y: 1418,
            width: 12239,
            height: 653,
        };
        assert_eq!(
            parse_invalidation("284, 1418, 12239, 653, 0, 0"),
            Some(area)
        );
        assert_eq!(parse_invalidation("EMPTY, 0, 0"), None);
        assert_eq!(parse_invalidation("EMPTY"), None);
    }
}
