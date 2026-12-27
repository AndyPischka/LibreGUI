// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Safe wrapper around LibreOfficeKit.

use std::ffi::{CStr, CString, c_char, c_int, c_long, c_void};
use std::fmt;
use std::marker::PhantomData;
use std::mem::offset_of;
use std::path::Path;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use lok_sys::{DocumentClass, OfficeClass};
use url::Url;

pub use lok_sys::{callback, graphic_selection, key_event, mouse_event, text_input, window_action};

#[derive(Debug)]
pub enum Error {
    AlreadyInitialised,
    InvalidPath,
    /// Text for LibreOffice must not contain NUL.
    InvalidText,
    Load(String),
    InitFailed,
    /// This LibreOffice version lacks the function.
    Unsupported(&'static str),
    LibreOffice(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::AlreadyInitialised => {
                write!(f, "LibreOfficeKit was already initialised in this process")
            }
            Error::InvalidText => write!(f, "text contains a NUL character"),
            Error::InvalidPath => {
                write!(f, "path cannot be passed to LibreOffice (must be absolute)")
            }
            Error::Load(e) => write!(f, "could not load LibreOffice: {e}"),
            Error::InitFailed => write!(f, "LibreOfficeKit initialisation returned null"),
            Error::Unsupported(name) => write!(f, "this LibreOffice does not provide {name}"),
            Error::LibreOffice(e) => write!(f, "LibreOffice: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Returns a table entry if the running LibreOffice is new enough to have it.
macro_rules! entry {
    ($object:expr, $class:ident, $field:ident) => {{
        // SAFETY: the object pointer and its table are valid while the wrapper lives.
        let class: *const $class = unsafe { (*$object.as_ptr()).class };
        let size = unsafe { ptr::addr_of!((*class).nSize).read() };
        let function = if offset_of!($class, $field) < size {
            unsafe { ptr::addr_of!((*class).$field).read() }
        } else {
            None
        };
        function.ok_or(Error::Unsupported(stringify!($field)))
    }};
}

fn file_url(path: &Path) -> Result<CString, Error> {
    let url = Url::from_file_path(path).map_err(|()| Error::InvalidPath)?;
    CString::new(url.as_str()).map_err(|_| Error::InvalidPath)
}

/// Ends the process after LibreOffice has been used. Use this instead of
/// returning from `main`; drop documents and the [`Office`] first.
///
/// On Windows a normal exit can hang while the LibreOffice DLLs are unloaded,
/// leaving a process behind that cannot be killed. Terminating skips that step.
pub fn exit_process(code: i32) -> ! {
    use std::io::Write as _;
    // Nothing else flushes Rust's buffers once the process is terminated.
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        // SAFETY: terminating the current process has no memory safety requirements.
        unsafe { TerminateProcess(GetCurrentProcess(), code as u32) };
    }
    std::process::exit(code)
}

/// How much larger than requested LibreOffice draws.
///
/// Writer assumes that its off-screen devices have 96 DPI, but on Windows they
/// have the system DPI. With display scaling every tile would be enlarged by
/// that ratio, leaving gaps between neighbouring tiles.
fn render_scale() -> f64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
        // SAFETY: no preconditions.
        f64::from(unsafe { GetDpiForSystem() }) / 96.0
    }
    #[cfg(not(windows))]
    1.0
}

/// The LibreOffice instance of this process. Not `Send`: stay on one thread.
pub struct Office {
    raw: NonNull<lok_sys::Office>,
}

impl Office {
    /// `program_dir` is LibreOffice's `program` directory; `profile_dir` holds a
    /// separate user profile so the user's own settings stay untouched.
    pub fn new(program_dir: &Path, profile_dir: &Path) -> Result<Self, Error> {
        static INITIALISED: AtomicBool = AtomicBool::new(false);
        if INITIALISED.swap(true, Ordering::SeqCst) {
            return Err(Error::AlreadyInitialised);
        }

        let install = program_dir.to_str().ok_or(Error::InvalidPath)?;
        let install = CString::new(install).map_err(|_| Error::InvalidPath)?;
        let profile = file_url(profile_dir)?;

        // SAFETY: guarded to run once; the caller chooses the installation.
        let raw = unsafe { lok_sys::init(program_dir, &install, &profile) }
            .map_err(|e| Error::Load(e.to_string()))?;
        let raw = NonNull::new(raw).ok_or(Error::InitFailed)?;
        let office = Self { raw };
        // Without this feature LibreOffice tags repaint requests with an
        // invalid part number and then discards all of them.
        let set = entry!(office.raw, OfficeClass, setOptionalFeatures)?;
        let features = lok_sys::FEATURE_PART_IN_INVALIDATION_CALLBACK;
        unsafe { set(office.raw.as_ptr(), features) };
        Ok(office)
    }

    /// Takes a string allocated by LibreOffice and frees it there.
    fn take_string(&self, raw: *mut c_char) -> Option<String> {
        if raw.is_null() {
            return None;
        }
        // SAFETY: non-null, NUL-terminated string owned by us until freed.
        let text = unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned();
        if let Ok(free) = entry!(self.raw, OfficeClass, freeError) {
            unsafe { free(raw) };
        }
        Some(text)
    }

    fn error_message(&self) -> Option<String> {
        let get = entry!(self.raw, OfficeClass, getError).ok()?;
        self.take_string(unsafe { get(self.raw.as_ptr()) })
            .filter(|message| !message.is_empty())
    }

    fn last_error(&self) -> Error {
        let message = self.error_message();
        Error::LibreOffice(message.unwrap_or_else(|| "unknown error".into()))
    }

    /// JSON describing the LibreOffice version.
    pub fn version_info(&self) -> Result<String, Error> {
        let get = entry!(self.raw, OfficeClass, getVersionInfo)?;
        self.take_string(unsafe { get(self.raw.as_ptr()) })
            .ok_or_else(|| self.last_error())
    }

    pub fn load(&self, path: &Path) -> Result<Document<'_>, Error> {
        let url = file_url(path)?;
        let load = entry!(self.raw, OfficeClass, documentLoad)?;
        let raw = unsafe { load(self.raw.as_ptr(), url.as_ptr()) };
        match NonNull::new(raw) {
            Some(raw) => Ok(Document {
                raw,
                office: self,
                _not_send: PhantomData,
            }),
            None => Err(self.last_error()),
        }
    }
}

impl Drop for Office {
    fn drop(&mut self) {
        if let Ok(destroy) = entry!(self.raw, OfficeClass, destroy) {
            unsafe { destroy(self.raw.as_ptr()) };
        }
    }
}

pub struct Document<'office> {
    raw: NonNull<lok_sys::Document>,
    office: &'office Office,
    _not_send: PhantomData<*mut ()>,
}

/// A region of the document, in twips (1/1440 inch).
#[derive(Debug, Clone, Copy)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A notification from LibreOffice; `kind` is one of [`callback`].
#[derive(Debug, Clone)]
pub struct Event {
    pub kind: c_int,
    pub payload: String,
}

/// Runs on LibreOffice's threads.
unsafe extern "C" fn forward_event(kind: c_int, payload: *const c_char, data: *mut c_void) {
    // SAFETY: `data` is the sender leaked in `subscribe`; payload is NUL-terminated or null.
    let sender = unsafe { &*data.cast::<Sender<Event>>() };
    let payload = if payload.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(payload) }
            .to_string_lossy()
            .into_owned()
    };
    // The receiver may be gone already; then nobody is interested.
    let _ = sender.send(Event { kind, payload });
}

/// Largest canvas edge in pixels that `paint_tile` accepts.
pub const MAX_CANVAS: u32 = 8192;

impl Document<'_> {
    /// Must be called once before the first `paint_tile`. `options` is a JSON
    /// object of view settings such as ".uno:Author", or "{}".
    pub fn initialize_for_rendering(&self, options: &str) -> Result<(), Error> {
        let init = entry!(self.raw, DocumentClass, initializeForRendering)?;
        let options = CString::new(options).map_err(|_| Error::InvalidText)?;
        unsafe { init(self.raw.as_ptr(), options.as_ptr()) };
        self.activate_view()
    }

    /// Delivers LibreOffice's notifications for this document. A second call
    /// replaces the first subscription.
    pub fn subscribe(&self) -> Result<Receiver<Event>, Error> {
        let register = entry!(self.raw, DocumentClass, registerCallback)?;
        let (sender, receiver) = mpsc::channel();
        // Leaked on purpose: LibreOffice's threads may still hold the pointer.
        let data = Box::into_raw(Box::new(sender));
        unsafe { register(self.raw.as_ptr(), forward_event, data.cast()) };
        Ok(receiver)
    }

    /// Queues a key event; `kind` is one of [`key_event`]. Pass the Unicode code
    /// point for text, or a `com.sun.star.awt.Key` code for other keys.
    pub fn post_key(&self, kind: c_int, char_code: c_int, key_code: c_int) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postKeyEvent)?;
        unsafe { post(self.raw.as_ptr(), kind, char_code, key_code) };
        Ok(())
    }

    /// Queues text from an input method. [`text_input::TEXTINPUT`] shows or
    /// replaces the composition, [`text_input::TEXTINPUT_END`] commits it.
    /// Unlike key events this carries any Unicode character.
    pub fn post_text(&self, kind: c_int, text: &str) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postWindowExtTextInputEvent)?;
        let text = CString::new(text).map_err(|_| Error::InvalidText)?;
        // Window 0 is the document itself.
        unsafe { post(self.raw.as_ptr(), 0, kind, text.as_ptr()) };
        Ok(())
    }

    /// Replaces the selection with UTF-8 plain text.
    pub fn paste_text(&self, text: &str) -> Result<(), Error> {
        let paste = entry!(self.raw, DocumentClass, paste)?;
        let mime = c"text/plain;charset=utf-8";
        let ok = unsafe {
            paste(
                self.raw.as_ptr(),
                mime.as_ptr(),
                text.as_ptr().cast(),
                text.len(),
            )
        };
        if ok {
            Ok(())
        } else {
            Err(self.office.last_error())
        }
    }

    /// The possible values of a command such as ".uno:CharFontName", as JSON.
    pub fn command_values(&self, command: &CStr) -> Result<String, Error> {
        let get = entry!(self.raw, DocumentClass, getCommandValues)?;
        let values = unsafe { get(self.raw.as_ptr(), command.as_ptr()) };
        self.office
            .take_string(values)
            .ok_or_else(|| self.office.last_error())
    }

    /// Queues a mouse event at a position in twips; `kind` is one of [`mouse_event`].
    pub fn post_mouse(
        &self,
        kind: c_int,
        (x, y): (i32, i32),
        clicks: c_int,
        buttons: c_int,
        modifiers: c_int,
    ) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postMouseEvent)?;
        unsafe { post(self.raw.as_ptr(), kind, x, y, clicks, buttons, modifiers) };
        Ok(())
    }

    /// Queues a UNO command such as ".uno:Bold".
    pub fn post_command(&self, command: &CStr) -> Result<(), Error> {
        self.post(command, ptr::null())
    }

    /// Like [`Document::post_command`], with arguments such as
    /// `{"FontHeight.Height":{"type":"float","value":"12"}}`.
    pub fn post_command_with(&self, command: &CStr, arguments: &str) -> Result<(), Error> {
        let arguments = CString::new(arguments).map_err(|_| Error::InvalidText)?;
        self.post(command, arguments.as_ptr())
    }

    /// Drags a handle of the selected image or frame; positions are in twips
    /// and `kind` is one of [`graphic_selection`].
    pub fn set_graphic_selection(&self, kind: c_int, (x, y): (i32, i32)) -> Result<(), Error> {
        let set = entry!(self.raw, DocumentClass, setGraphicSelection)?;
        unsafe { set(self.raw.as_ptr(), kind, x, y) };
        Ok(())
    }

    fn post(&self, command: &CStr, arguments: *const c_char) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postUnoCommand)?;
        unsafe { post(self.raw.as_ptr(), command.as_ptr(), arguments, false) };
        match self.office.error_message() {
            Some(message) => Err(Error::LibreOffice(message)),
            None => Ok(()),
        }
    }

    /// The selected text as UTF-8, or `None` without a text selection.
    pub fn selected_text(&self) -> Result<Option<String>, Error> {
        let get = entry!(self.raw, DocumentClass, getTextSelection)?;
        let mime = c"text/plain;charset=utf-8";
        let text = unsafe { get(self.raw.as_ptr(), mime.as_ptr(), ptr::null_mut()) };
        Ok(self.office.take_string(text))
    }

    /// Makes this document's view the active frame, which UNO commands need.
    ///
    /// On Windows the hidden document window never gets activated by itself, so
    /// [`Document::post_command`] fails. LibreOffice only activates a frame when
    /// the view *changes*, hence the short-lived second view.
    pub fn activate_view(&self) -> Result<(), Error> {
        let get = entry!(self.raw, DocumentClass, getView)?;
        let set = entry!(self.raw, DocumentClass, setView)?;
        let create = entry!(self.raw, DocumentClass, createView)?;
        let destroy = entry!(self.raw, DocumentClass, destroyView)?;
        unsafe {
            let view = get(self.raw.as_ptr());
            let temporary = create(self.raw.as_ptr());
            set(self.raw.as_ptr(), view);
            destroy(self.raw.as_ptr(), temporary);
        }
        Ok(())
    }

    /// The pages of a text document as "x, y, width, height; ..." in twips.
    pub fn page_rectangles(&self) -> Result<String, Error> {
        let get = entry!(self.raw, DocumentClass, getPartPageRectangles)?;
        let pages = unsafe { get(self.raw.as_ptr()) };
        self.office
            .take_string(pages)
            .ok_or_else(|| self.office.last_error())
    }

    /// Width and height in twips.
    pub fn size(&self) -> Result<(i32, i32), Error> {
        let get = entry!(self.raw, DocumentClass, getDocumentSize)?;
        let (mut width, mut height): (c_long, c_long) = (0, 0);
        unsafe { get(self.raw.as_ptr(), &mut width, &mut height) };
        // c_long is 32 bits on Windows but 64 bits on Linux and macOS.
        #[allow(clippy::unnecessary_cast)]
        Ok((width as i32, height as i32))
    }

    /// Renders `area` into a `width` x `height` image and returns RGBA bytes.
    pub fn paint_tile(&self, width: u32, height: u32, area: Area) -> Result<Vec<u8>, Error> {
        assert!(
            (1..=MAX_CANVAS).contains(&width) && (1..=MAX_CANVAS).contains(&height),
            "canvas size out of range"
        );
        let paint = entry!(self.raw, DocumentClass, paintTile)?;
        let mode = entry!(self.raw, DocumentClass, getTileMode)?;
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        // Ask for a correspondingly larger region; see `render_scale`.
        let enlarge = render_scale();
        let tile_width = (f64::from(area.width) * enlarge).round() as i32;
        let tile_height = (f64::from(area.height) * enlarge).round() as i32;
        // SAFETY: the buffer holds width * height * 4 bytes as paintTile requires.
        unsafe {
            paint(
                self.raw.as_ptr(),
                pixels.as_mut_ptr(),
                width as i32,
                height as i32,
                area.x,
                area.y,
                tile_width,
                tile_height,
            );
        }
        if unsafe { mode(self.raw.as_ptr()) } == lok_sys::TILEMODE_BGRA {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(pixels)
    }

    /// Renders a dialog or popup announced by [`callback::WINDOW`] as RGBA.
    pub fn paint_window(&self, window: u32, width: u32, height: u32) -> Result<Vec<u8>, Error> {
        assert!(
            (1..=MAX_CANVAS).contains(&width) && (1..=MAX_CANVAS).contains(&height),
            "canvas size out of range"
        );
        let paint = entry!(self.raw, DocumentClass, paintWindow)?;
        let mode = entry!(self.raw, DocumentClass, getTileMode)?;
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        // SAFETY: the buffer holds width * height * 4 bytes as paintWindow requires.
        unsafe {
            paint(
                self.raw.as_ptr(),
                window,
                pixels.as_mut_ptr(),
                0,
                0,
                width as i32,
                height as i32,
            );
        }
        if unsafe { mode(self.raw.as_ptr()) } == lok_sys::TILEMODE_BGRA {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(pixels)
    }

    /// Like [`Document::post_mouse`], in the pixels of a window.
    pub fn post_window_mouse(
        &self,
        window: u32,
        kind: c_int,
        (x, y): (i32, i32),
        buttons: c_int,
    ) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postWindowMouseEvent)?;
        unsafe { post(self.raw.as_ptr(), window, kind, x, y, 1, buttons, 0) };
        Ok(())
    }

    pub fn close_window(&self, window: u32) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postWindow)?;
        unsafe { post(self.raw.as_ptr(), window, window_action::CLOSE, ptr::null()) };
        Ok(())
    }

    /// Saves a copy; `format` is an extension such as "odt". The document
    /// stays connected to its file and stays marked as modified.
    pub fn save_copy(&self, path: &Path, format: &str) -> Result<(), Error> {
        self.save_with(path, format, c"")
    }

    /// Like "Save as": the document now belongs to `path` and counts as
    /// unmodified.
    pub fn save_as(&self, path: &Path, format: &str) -> Result<(), Error> {
        self.save_with(path, format, c"TakeOwnership")
    }

    fn save_with(&self, path: &Path, format: &str, options: &CStr) -> Result<(), Error> {
        let url = file_url(path)?;
        let format = CString::new(format).map_err(|_| Error::InvalidPath)?;
        let save = entry!(self.raw, DocumentClass, saveAs)?;
        let ok = unsafe {
            save(
                self.raw.as_ptr(),
                url.as_ptr(),
                format.as_ptr(),
                options.as_ptr(),
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(self.office.last_error())
        }
    }
}

impl Drop for Document<'_> {
    fn drop(&mut self) {
        if let Ok(destroy) = entry!(self.raw, DocumentClass, destroy) {
            unsafe { destroy(self.raw.as_ptr()) };
        }
    }
}
