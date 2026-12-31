// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Safe wrapper around LibreOfficeKit.

mod ui_thread;

use std::ffi::{CStr, CString, c_char, c_int, c_long, c_void};
use std::fmt;
use std::marker::PhantomData;
use std::mem::offset_of;
use std::path::Path;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use lok_sys::{DocumentClass, OfficeClass};
use url::Url;

#[cfg(windows)]
mod dpi;
#[cfg(windows)]
mod virtual_device;

pub use lok_sys::{callback, graphic_selection, key_event, mouse_event, text_input, window_action};

#[derive(Debug)]
pub enum Error {
    AlreadyInitialised,
    InvalidPath,
    /// Text for LibreOffice must not contain NUL.
    InvalidText,
    Load(String),
    InitFailed,
    /// LibreOffice's Windows window thread could not be attached or disappeared.
    WindowThreadUnavailable,
    /// A call could not be posted to LibreOffice's Windows window thread.
    WindowThreadPostFailed,
    /// The window thread dropped a job without returning its result.
    WindowThreadDisconnected,
    /// A posted job did not return before the controlled deadline.
    WindowThreadTimeout,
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
            Error::WindowThreadUnavailable => {
                write!(f, "LibreOffice's window thread is unavailable")
            }
            Error::WindowThreadPostFailed => {
                write!(f, "could not post a call to LibreOffice's window thread")
            }
            Error::WindowThreadDisconnected => {
                write!(
                    f,
                    "LibreOffice's window thread dropped a call without a result"
                )
            }
            Error::WindowThreadTimeout => {
                write!(
                    f,
                    "LibreOffice's window thread did not answer a call in time"
                )
            }
            Error::Unsupported(name) => write!(f, "this LibreOffice does not provide {name}"),
            Error::LibreOffice(e) => write!(f, "LibreOffice: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Whether the loaded LibreOffice is older than 26.8, which moved entries of its
/// function tables. There is one LibreOffice per process.
static OLD_TABLES: AtomicBool = AtomicBool::new(false);
/// See [`ignore_display_scaling`]: what was asked for, and what holds.
static IGNORE_SCALING: AtomicBool = AtomicBool::new(false);
static SCALING_IGNORED: AtomicBool = AtomicBool::new(false);

/// The options for loading a document, `old` being a LibreOffice before 26.8.
fn load_options(language: &str, old: bool) -> String {
    let mut options = Vec::new();
    if !language.is_empty() {
        options.push(format!("Language={language}"));
    }
    // Without the form factor, LibreOffice before 26.8 does not report the
    // arguments of the function being typed into a cell. 26.8 no longer knows
    // the option and would hand it to the import filter.
    if old {
        options.push("DeviceFormFactor=desktop".to_owned());
    }
    options.join(",")
}

/// Reads from `getVersionInfo`'s JSON whether the version precedes 26.8.
fn has_old_tables(version_info: &str) -> Option<bool> {
    let (_, rest) = version_info.split_once("\"ProductVersion\"")?;
    let mut numbers = rest.split('"').nth(1)?.split('.');
    let major: u32 = numbers.next()?.parse().ok()?;
    let minor: u32 = numbers.next()?.parse().ok()?;
    Some((major, minor) < (26, 8))
}

/// Returns a table entry if the running LibreOffice has it.
macro_rules! entry {
    ($object:expr, $class:ident, $field:ident) => {{
        // SAFETY: the object pointer and its table are valid while the wrapper lives.
        let class: *const $class = unsafe { (*$object.as_ptr()).class };
        let size = unsafe { ptr::addr_of!((*class).nSize).read() };
        let ours = offset_of!($class, $field);
        let offset = if OLD_TABLES.load(Ordering::Relaxed) {
            lok_sys::old_offset(ours, $class::REMOVED_BEFORE)
        } else {
            ours
        };
        let function = if offset < size {
            // SAFETY: the entry lies within the table's `nSize`.
            unsafe {
                ptr::addr_of!((*class).$field)
                    .byte_add(offset - ours)
                    .read()
            }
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

/// Makes LibreOffice draw as on a screen of 96 DPI, whatever Windows is set
/// to, so that [`density`] is 1. Call it before [`Office::new`].
///
/// Calc needs this: it enlarges the cells of a tile by the density but not the
/// text that is being typed. Only the engine of Calc asks for this.
pub fn ignore_display_scaling() {
    IGNORE_SCALING.store(true, Ordering::Relaxed);
}

/// How much larger than requested LibreOffice draws: the system's DPI / 96.
///
/// Writer assumes that its off-screen devices have 96 DPI, but on Windows they
/// have the system DPI. With display scaling every tile would be enlarged by
/// that ratio, leaving gaps between neighbouring tiles.
pub fn density() -> f64 {
    if SCALING_IGNORED.load(Ordering::Relaxed) {
        return 1.0;
    }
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
        let boot = std::time::Instant::now();
        let trace = |stage: &str, since: std::time::Instant| {
            if std::env::var_os("LIBREGUI_TRACE").is_some() {
                eprintln!("TRACE {stage}: {:?}", since.elapsed());
            }
        };

        #[cfg(windows)]
        if IGNORE_SCALING.load(Ordering::Relaxed) {
            match dpi::answer_96(program_dir) {
                Ok(()) => SCALING_IGNORED.store(true, Ordering::Relaxed),
                Err(missing) => eprintln!("typed text may be misplaced: {missing}"),
            }
        }

        // SAFETY: guarded to run once; the caller chooses the installation.
        // This hook is the unavoidable bootstrap exception on Windows: it
        // creates the window thread that `attach` discovers below. It is the
        // only call before attachment; failed attachment is followed only by
        // the ADR-approved `Office::drop` cleanup.
        let raw = unsafe { lok_sys::init(program_dir, &install, &profile) }
            .map_err(|e| Error::Load(e.to_string()))?;
        trace("lok_sys::init", boot);
        let raw = NonNull::new(raw).ok_or(Error::InitFailed)?;
        let office = Self { raw };
        let stage = std::time::Instant::now();
        ui_thread::attach()?;
        trace("window thread attach", stage);
        #[cfg(windows)]
        if let Err(missing) = virtual_device::redirect() {
            eprintln!("spreadsheets will stay black: {missing}");
        }
        // `getVersionInfo` sits before every entry that ever moved, so it can
        // be called to find out where the others are.
        let version = office.version_info()?;
        let old = has_old_tables(&version).ok_or(Error::Unsupported("a readable version"))?;
        OLD_TABLES.store(old, Ordering::Relaxed);
        // Without this feature LibreOffice tags repaint requests with an
        // invalid part number and then discards all of them.
        let set = entry!(office.raw, OfficeClass, setOptionalFeatures)?;
        // We show comments ourselves. Left to draw them, LibreOffice also puts
        // a quotation of the comment into every reply to it, at least before
        // 26.8 and on macOS.
        let features =
            lok_sys::FEATURE_PART_IN_INVALIDATION_CALLBACK | lok_sys::FEATURE_NO_TILED_ANNOTATIONS;
        let stage = std::time::Instant::now();
        ui_thread::run(|| unsafe { set(office.raw.as_ptr(), features) })?;
        trace("optional features", stage);
        Ok(office)
    }

    /// Takes a string allocated by LibreOffice and frees it there.
    fn take_string(&self, raw: *mut c_char) -> Result<Option<String>, Error> {
        if raw.is_null() {
            return Ok(None);
        }
        // Keep the old behavior for a LibreOffice without `freeError`.
        let free = entry!(self.raw, OfficeClass, freeError).ok();
        let text = ui_thread::run(|| unsafe {
            // SAFETY: non-null, NUL-terminated string owned by us until freed.
            let text = CStr::from_ptr(raw).to_string_lossy().into_owned();
            if let Some(free) = free {
                free(raw);
            }
            text
        })?;
        Ok(Some(text))
    }

    fn error_message(&self) -> Result<Option<String>, Error> {
        let get = match entry!(self.raw, OfficeClass, getError) {
            Ok(get) => get,
            Err(Error::Unsupported(_)) => return Ok(None),
            Err(error) => return Err(error),
        };
        let raw = ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })?;
        Ok(self.take_string(raw)?.filter(|message| !message.is_empty()))
    }

    fn last_error(&self) -> Error {
        match self.error_message() {
            Ok(message) => Error::LibreOffice(message.unwrap_or_else(|| "unknown error".into())),
            Err(error) => error,
        }
    }

    /// JSON describing the LibreOffice version.
    pub fn version_info(&self) -> Result<String, Error> {
        let get = entry!(self.raw, OfficeClass, getVersionInfo)?;
        let raw = ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })?;
        self.take_string(raw)?.ok_or_else(|| self.last_error())
    }

    pub fn load(&self, path: &Path) -> Result<Document<'_>, Error> {
        self.load_in(path, "")
    }

    /// Loads with the numbers, dates and messages of `language`, such as
    /// "de-DE". It then holds for all of LibreOffice.
    pub fn load_in(&self, path: &Path, language: &str) -> Result<Document<'_>, Error> {
        let url = file_url(path)?;
        let options = load_options(language, OLD_TABLES.load(Ordering::Relaxed));
        let raw = if options.is_empty() {
            let load = entry!(self.raw, OfficeClass, documentLoad)?;
            ui_thread::run(|| unsafe { load(self.raw.as_ptr(), url.as_ptr()) })?
        } else {
            let options = CString::new(options).map_err(|_| Error::InvalidText)?;
            let load = entry!(self.raw, OfficeClass, documentLoadWithOptions)?;
            ui_thread::run(|| unsafe { load(self.raw.as_ptr(), url.as_ptr(), options.as_ptr()) })?
        };
        self.finish_load(raw)
    }

    fn finish_load(&self, raw: *mut lok_sys::Document) -> Result<Document<'_>, Error> {
        match NonNull::new(raw) {
            Some(raw) => {
                let get = entry!(raw, DocumentClass, getView)?;
                // The view LibreOffice has just made for this document.
                let view = ui_thread::run(|| unsafe { get(raw.as_ptr()) })?;
                Ok(Document {
                    raw,
                    office: self,
                    view,
                    activated: AtomicBool::new(false),
                    _not_send: PhantomData,
                })
            }
            None => Err(self.last_error()),
        }
    }
}

impl Drop for Office {
    fn drop(&mut self) {
        if let Ok(destroy) = entry!(self.raw, OfficeClass, destroy) {
            // Not on LibreOffice's thread, whose end this waits for.
            unsafe { destroy(self.raw.as_ptr()) };
        }
    }
}

pub struct Document<'office> {
    raw: NonNull<lok_sys::Document>,
    office: &'office Office,
    view: c_int,
    activated: AtomicBool,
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

/// One non-empty clipboard flavor. Binary data stays inside the engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardData {
    pub mime: String,
    pub bytes: Vec<u8>,
}

/// A notification from LibreOffice; `kind` is one of [`callback`].
#[derive(Debug, Clone)]
pub struct Event {
    pub kind: c_int,
    pub payload: String,
    /// The Copy transaction active when LibreOffice entered this callback.
    /// Zero identifies an ordinary, non-Copy notification.
    pub copy_generation: u64,
}

#[derive(Debug, Default)]
struct CopyState {
    next: AtomicU64,
    active: AtomicU64,
}

/// Tags callbacks which belong to one engine Copy transaction.
#[derive(Clone, Debug, Default)]
pub struct CopyGeneration {
    state: Arc<CopyState>,
}

/// Ends the Copy generation even when a command or helper answer fails.
pub struct ActiveCopy<'a> {
    generation: &'a CopyGeneration,
}

impl CopyGeneration {
    /// Starts one Copy transaction. Only the engine's run loop calls this.
    pub fn begin(&self) -> ActiveCopy<'_> {
        let generation = self.state.next.fetch_add(1, Ordering::SeqCst) + 1;
        self.state.active.store(generation, Ordering::SeqCst);
        ActiveCopy { generation: self }
    }
}

impl Drop for ActiveCopy<'_> {
    fn drop(&mut self) {
        self.generation.state.active.store(0, Ordering::SeqCst);
    }
}

struct Callback {
    sender: Sender<Event>,
    copies: CopyGeneration,
}

/// Runs on LibreOffice's threads.
unsafe extern "C" fn forward_event(kind: c_int, payload: *const c_char, data: *mut c_void) {
    // SAFETY: `data` is the callback leaked in `subscribe`; payload is NUL-terminated or null.
    let callback = unsafe { &*data.cast::<Callback>() };
    // Sample before any allocation or conversion: this is the callback-entry tag.
    let copy_generation = callback.copies.state.active.load(Ordering::SeqCst);
    let payload = if payload.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(payload) }
            .to_string_lossy()
            .into_owned()
    };
    // The receiver may be gone already; then nobody is interested.
    let _ = callback.sender.send(Event {
        kind,
        payload,
        copy_generation,
    });
}

/// Largest canvas edge in pixels that `paint_tile` accepts.
pub const MAX_CANVAS: u32 = 8192;

/// How often [`Document::activate_view`] tries to give Impress its view back.
const ACTIVATIONS: usize = 5;

/// Whether the answer of `getPartInfo` is about a selected slide.
fn is_selected(info: &str) -> bool {
    info.split_once("\"selected\":")
        .is_some_and(|(_, value)| value.trim_start_matches([' ', '"']).starts_with('1'))
}

impl Document<'_> {
    /// Must be called once before the first `paint_tile`. `options` is a JSON
    /// object of view settings such as ".uno:Author", or "{}". UNO commands
    /// activate the view lazily, so painting need not create a temporary view.
    pub fn initialize_for_rendering(&self, options: &str) -> Result<(), Error> {
        let init = entry!(self.raw, DocumentClass, initializeForRendering)?;
        let options = CString::new(options).map_err(|_| Error::InvalidText)?;
        ui_thread::run(|| unsafe { init(self.raw.as_ptr(), options.as_ptr()) })?;
        Ok(())
    }

    /// Delivers LibreOffice's notifications for this document. A second call
    /// replaces the first subscription.
    pub fn subscribe(&self) -> Result<Receiver<Event>, Error> {
        self.subscribe_with_copy_generation()
            .map(|(events, _)| events)
    }

    /// Also returns the handle used to tag one Copy transaction at callback entry.
    pub fn subscribe_with_copy_generation(
        &self,
    ) -> Result<(Receiver<Event>, CopyGeneration), Error> {
        let register = entry!(self.raw, DocumentClass, registerCallback)?;
        let (sender, receiver) = mpsc::channel();
        let copies = CopyGeneration::default();
        // Leaked on purpose: LibreOffice's threads may still hold the pointer.
        let data = Box::into_raw(Box::new(Callback {
            sender,
            copies: copies.clone(),
        }));
        ui_thread::run(|| unsafe { register(self.raw.as_ptr(), forward_event, data.cast()) })?;
        Ok((receiver, copies))
    }

    /// Queues a key event; `kind` is one of [`key_event`]. Pass the Unicode code
    /// point for text, or a `com.sun.star.awt.Key` code for other keys.
    pub fn post_key(&self, kind: c_int, char_code: c_int, key_code: c_int) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postKeyEvent)?;
        ui_thread::run(|| unsafe { post(self.raw.as_ptr(), kind, char_code, key_code) })?;
        Ok(())
    }

    /// Queues text from an input method. [`text_input::TEXTINPUT`] shows or
    /// replaces the composition, [`text_input::TEXTINPUT_END`] commits it.
    /// Unlike key events this carries any Unicode character.
    pub fn post_text(&self, kind: c_int, text: &str) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postWindowExtTextInputEvent)?;
        let text = CString::new(text).map_err(|_| Error::InvalidText)?;
        // Window 0 is the document itself.
        ui_thread::run(|| unsafe { post(self.raw.as_ptr(), 0, kind, text.as_ptr()) })?;
        Ok(())
    }

    /// Replaces the selection with UTF-8 plain text.
    pub fn paste_text(&self, text: &str) -> Result<(), Error> {
        self.paste_bytes("text/plain;charset=utf-8", text.as_bytes())
    }

    /// Replaces the selection with one binary clipboard flavor.
    pub fn paste_bytes(&self, mime: &str, data: &[u8]) -> Result<(), Error> {
        let paste = entry!(self.raw, DocumentClass, paste)?;
        let mime = CString::new(mime).map_err(|_| Error::InvalidText)?;
        let ok = ui_thread::run(|| unsafe {
            paste(
                self.raw.as_ptr(),
                mime.as_ptr(),
                data.as_ptr().cast(),
                data.len(),
            )
        })?;
        if ok {
            Ok(())
        } else {
            Err(self.office.last_error())
        }
    }

    /// Reads non-empty clipboard flavors, or only `mimes` when supplied.
    /// LibreOffice allocates every returned array and string; `freeError`
    /// releases all of them in its own C runtime, including on failures.
    pub fn clipboard(&self, mimes: Option<&[String]>) -> Result<Vec<ClipboardData>, Error> {
        const MAX_FORMATS: usize = 256;
        const MAX_BYTES: usize = 64 * 1024 * 1024;

        self.activate_view()?;
        let get = entry!(self.raw, DocumentClass, getClipboard)?;
        let free = entry!(self.office.raw, OfficeClass, freeError)?;
        let owned: Vec<CString> = mimes
            .unwrap_or_default()
            .iter()
            .map(|mime| CString::new(mime.as_str()).map_err(|_| Error::InvalidText))
            .collect::<Result<_, _>>()?;
        let mut pointers: Vec<*const c_char> = owned.iter().map(|mime| mime.as_ptr()).collect();
        pointers.push(ptr::null());
        // A null list means every flavor; a list containing only null means
        // none. These are different inputs in the C API.
        let requested = if mimes.is_some() {
            pointers.as_ptr()
        } else {
            ptr::null()
        };

        struct Allocation {
            count: usize,
            mimes: *mut *mut c_char,
            sizes: *mut usize,
            streams: *mut *mut c_char,
            free: unsafe extern "C" fn(*mut c_char),
        }
        impl Drop for Allocation {
            fn drop(&mut self) {
                // SAFETY: these are the arrays returned by getClipboard. Each
                // element and array is released exactly once in LO's runtime.
                unsafe {
                    for index in 0..self.count {
                        let mime = *self.mimes.add(index);
                        if !mime.is_null() {
                            (self.free)(mime);
                        }
                        let stream = *self.streams.add(index);
                        if !stream.is_null() {
                            (self.free)(stream);
                        }
                    }
                    if !self.sizes.is_null() {
                        (self.free)(self.sizes.cast());
                    }
                    if !self.mimes.is_null() {
                        (self.free)(self.mimes.cast());
                    }
                    if !self.streams.is_null() {
                        (self.free)(self.streams.cast());
                    }
                }
            }
        }
        enum Read {
            Data(Vec<ClipboardData>),
            Failed,
            Invalid(&'static str),
        }

        let read = ui_thread::run(|| unsafe {
            let mut count = 0;
            let mut out_mimes = ptr::null_mut();
            let mut out_sizes = ptr::null_mut();
            let mut out_streams = ptr::null_mut();
            let ok = get(
                self.raw.as_ptr(),
                requested,
                &mut count,
                &mut out_mimes,
                &mut out_sizes,
                &mut out_streams,
            );
            let _allocation = Allocation {
                count,
                mimes: out_mimes,
                sizes: out_sizes,
                streams: out_streams,
                free,
            };
            if ok == 0 {
                return Read::Failed;
            }
            if count > MAX_FORMATS {
                return Read::Invalid("too many clipboard formats");
            }
            let mut formats = Vec::new();
            let mut total = 0usize;
            for index in 0..count {
                let mime = *out_mimes.add(index);
                if mime.is_null() {
                    return Read::Invalid("missing clipboard MIME type");
                }
                let mime = CStr::from_ptr(mime).to_string_lossy().into_owned();
                let size = *out_sizes.add(index);
                let stream = *out_streams.add(index);
                if size == 0 || stream.is_null() {
                    continue;
                }
                total = total.saturating_add(size);
                if total > MAX_BYTES {
                    return Read::Invalid("clipboard data is too large");
                }
                let bytes = std::slice::from_raw_parts(stream.cast::<u8>(), size).to_vec();
                formats.push(ClipboardData { mime, bytes });
            }
            Read::Data(formats)
        })?;
        match read {
            Read::Data(formats) => Ok(formats),
            Read::Failed => Err(self.office.last_error()),
            Read::Invalid(message) => Err(Error::LibreOffice(message.into())),
        }
    }

    /// The possible values of a command such as ".uno:CharFontName", as JSON.
    pub fn command_values(&self, command: &CStr) -> Result<String, Error> {
        self.activate_view()?;
        let get = entry!(self.raw, DocumentClass, getCommandValues)?;
        let values = ui_thread::run(|| unsafe { get(self.raw.as_ptr(), command.as_ptr()) })?;
        self.office
            .take_string(values)?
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
        ui_thread::run(|| unsafe {
            post(self.raw.as_ptr(), kind, x, y, clicks, buttons, modifiers)
        })?;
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
        ui_thread::run(|| unsafe { set(self.raw.as_ptr(), kind, x, y) })?;
        Ok(())
    }

    fn post(&self, command: &CStr, arguments: *const c_char) -> Result<(), Error> {
        self.activate_view()?;
        let post = entry!(self.raw, DocumentClass, postUnoCommand)?;
        ui_thread::run(|| unsafe { post(self.raw.as_ptr(), command.as_ptr(), arguments, false) })?;
        match self.office.error_message()? {
            Some(message) => Err(Error::LibreOffice(message)),
            None => Ok(()),
        }
    }

    /// The selected text as UTF-8, or `None` without a text selection.
    pub fn selected_text(&self) -> Result<Option<String>, Error> {
        let get = entry!(self.raw, DocumentClass, getTextSelection)?;
        let mime = c"text/plain;charset=utf-8";
        let text =
            ui_thread::run(|| unsafe { get(self.raw.as_ptr(), mime.as_ptr(), ptr::null_mut()) })?;
        self.office.take_string(text)
    }

    /// Makes this document's view the current one again. An extension may open
    /// a document of its own, such as the data sheet of a chart; painting and
    /// commands would then go there.
    pub fn reclaim_view(&self) -> Result<(), Error> {
        let get = entry!(self.raw, DocumentClass, getView)?;
        let set = entry!(self.raw, DocumentClass, setView)?;
        ui_thread::run(|| unsafe {
            if get(self.raw.as_ptr()) != self.view {
                set(self.raw.as_ptr(), self.view);
            }
        })?;
        Ok(())
    }

    /// Makes this document's view the active frame, which UNO commands need.
    ///
    /// On Windows the hidden document window never gets activated by itself, so
    /// [`Document::post_command`] fails. LibreOffice only activates a frame when
    /// the view *changes*, hence the short-lived second view.
    ///
    /// Now and then Impress takes the second view for its own and has none when
    /// that is gone: it then reports the first slide as the current one for
    /// good and none as selected. Another change of views repairs this.
    pub fn activate_view(&self) -> Result<(), Error> {
        if self.activated.load(Ordering::Acquire) {
            return Ok(());
        }
        let get = entry!(self.raw, DocumentClass, getView)?;
        let set = entry!(self.raw, DocumentClass, setView)?;
        let create = entry!(self.raw, DocumentClass, createView)?;
        let destroy = entry!(self.raw, DocumentClass, destroyView)?;
        for _ in 0..ACTIVATIONS {
            ui_thread::run(|| unsafe {
                let view = get(self.raw.as_ptr());
                let temporary = create(self.raw.as_ptr());
                set(self.raw.as_ptr(), view);
                destroy(self.raw.as_ptr(), temporary);
            })?;
            if !self.is_presentation()? || is_selected(&self.part_info(self.part()?)?) {
                break;
            }
        }
        self.activated.store(true, Ordering::Release);
        Ok(())
    }

    /// The pages of a text document as "x, y, width, height; ..." in twips.
    pub fn page_rectangles(&self) -> Result<String, Error> {
        let get = entry!(self.raw, DocumentClass, getPartPageRectangles)?;
        let pages = ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })?;
        self.office
            .take_string(pages)?
            .ok_or_else(|| self.office.last_error())
    }

    /// Whether this is a spreadsheet, whose parts are its sheets.
    pub fn is_spreadsheet(&self) -> bool {
        const SPREADSHEET: c_int = 1;
        let Ok(get) = entry!(self.raw, DocumentClass, getDocumentType) else {
            return false;
        };
        ui_thread::run(|| unsafe { get(self.raw.as_ptr()) }).is_ok_and(|kind| kind == SPREADSHEET)
    }

    /// Tells LibreOffice what is on screen; Page Down moves by that much.
    pub fn set_visible_area(&self, area: Area) -> Result<(), Error> {
        let set = entry!(self.raw, DocumentClass, setClientVisibleArea)?;
        ui_thread::run(|| unsafe {
            set(self.raw.as_ptr(), area.x, area.y, area.width, area.height)
        })?;
        Ok(())
    }

    /// Width and height in twips.
    pub fn size(&self) -> Result<(i32, i32), Error> {
        let get = entry!(self.raw, DocumentClass, getDocumentSize)?;
        let (mut width, mut height): (c_long, c_long) = (0, 0);
        ui_thread::run(|| unsafe { get(self.raw.as_ptr(), &mut width, &mut height) })?;
        // c_long is 32 bits on Windows but 64 bits on Linux and macOS.
        #[allow(clippy::unnecessary_cast)]
        Ok((width as i32, height as i32))
    }

    /// Renders `area` into a `width` x `height` image and returns RGBA bytes.
    pub fn paint_tile(&self, width: u32, height: u32, area: Area) -> Result<Vec<u8>, Error> {
        // Ask for a correspondingly larger region; see [`density`].
        let enlarge = density();
        let size = (
            (f64::from(area.width) * enlarge).round() as i32,
            (f64::from(area.height) * enlarge).round() as i32,
        );
        self.paint(width, height, (area.x, area.y), size)
    }

    fn paint(
        &self,
        width: u32,
        height: u32,
        position: (i32, i32),
        size: (i32, i32),
    ) -> Result<Vec<u8>, Error> {
        assert!(
            (1..=MAX_CANVAS).contains(&width) && (1..=MAX_CANVAS).contains(&height),
            "canvas size out of range"
        );
        let paint = entry!(self.raw, DocumentClass, paintTile)?;
        let mode = entry!(self.raw, DocumentClass, getTileMode)?;
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        // SAFETY: the buffer holds width * height * 4 bytes as paintTile requires.
        let tile_mode = ui_thread::run(|| unsafe {
            paint(
                self.raw.as_ptr(),
                pixels.as_mut_ptr(),
                width as i32,
                height as i32,
                position.0,
                position.1,
                size.0,
                size.1,
            );
            mode(self.raw.as_ptr())
        })?;
        if tile_mode == lok_sys::TILEMODE_BGRA {
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
        }
        Ok(pixels)
    }

    /// Whether this is a presentation rather than a text document.
    pub fn is_presentation(&self) -> Result<bool, Error> {
        let get = entry!(self.raw, DocumentClass, getDocumentType)?;
        Ok(ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })? == lok_sys::DOCTYPE_PRESENTATION)
    }

    /// How many slides there are.
    pub fn parts(&self) -> Result<i32, Error> {
        let get = entry!(self.raw, DocumentClass, getParts)?;
        ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })
    }

    /// The slide being edited, counted from 0.
    pub fn part(&self) -> Result<i32, Error> {
        let get = entry!(self.raw, DocumentClass, getPart)?;
        ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })
    }

    pub fn set_part(&self, part: i32) -> Result<(), Error> {
        let set = entry!(self.raw, DocumentClass, setPart)?;
        ui_thread::run(|| unsafe { set(self.raw.as_ptr(), part) })?;
        Ok(())
    }

    /// 0 for slides; other values for the notes and the masters.
    pub fn edit_mode(&self) -> Result<i32, Error> {
        let get = entry!(self.raw, DocumentClass, getEditMode)?;
        ui_thread::run(|| unsafe { get(self.raw.as_ptr()) })
    }

    pub fn part_name(&self, part: i32) -> Result<String, Error> {
        let get = entry!(self.raw, DocumentClass, getPartName)?;
        let name = ui_thread::run(|| unsafe { get(self.raw.as_ptr(), part) })?;
        self.office
            .take_string(name)?
            .ok_or_else(|| self.office.last_error())
    }

    /// JSON with "visible", "selected", "width", "height" and more.
    pub fn part_info(&self, part: i32) -> Result<String, Error> {
        let get = entry!(self.raw, DocumentClass, getPartInfo)?;
        let info = ui_thread::run(|| unsafe { get(self.raw.as_ptr(), part) })?;
        self.office
            .take_string(info)?
            .ok_or_else(|| self.office.last_error())
    }

    pub fn select_part(&self, part: i32, selected: bool) -> Result<(), Error> {
        let select = entry!(self.raw, DocumentClass, selectPart)?;
        ui_thread::run(|| unsafe { select(self.raw.as_ptr(), part, selected.into()) })?;
        Ok(())
    }

    /// Moves the selected slides behind the slide `after`; -1 is the start.
    /// LibreOffice ends the process for a slide that does not exist.
    pub fn move_selected_parts(&self, after: i32) -> Result<(), Error> {
        let count = self.parts()?;
        let after = after.clamp(-1, count - 1);
        let r#move = entry!(self.raw, DocumentClass, moveSelectedParts)?;
        ui_thread::run(|| unsafe { r#move(self.raw.as_ptr(), after, false) })?;
        Ok(())
    }

    /// Like [`Document::paint_tile`], for any slide.
    pub fn paint_part_tile(
        &self,
        part: i32,
        width: u32,
        height: u32,
        area: Area,
    ) -> Result<Vec<u8>, Error> {
        let mut pixels = self.paint_part_tiles(&[(part, area)], width, height)?;
        Ok(pixels.remove(0))
    }

    /// Paints several slide areas in one window-thread job. Apart from saving
    /// dispatch latency, this keeps the order of a batch submitted by the GUI.
    pub fn paint_part_tiles(
        &self,
        requests: &[(i32, Area)],
        width: u32,
        height: u32,
    ) -> Result<Vec<Vec<u8>>, Error> {
        assert!(
            (1..=MAX_CANVAS).contains(&width) && (1..=MAX_CANVAS).contains(&height),
            "canvas size out of range"
        );
        let paint = entry!(self.raw, DocumentClass, paintPartTile)?;
        let mode = entry!(self.raw, DocumentClass, getTileMode)?;
        let mut images: Vec<Vec<u8>> = requests
            .iter()
            .map(|_| vec![0u8; width as usize * height as usize * 4])
            .collect();
        // As in `paint_tile`.
        let enlarge = density();
        // SAFETY: every buffer holds width * height * 4 bytes as required.
        let tile_mode = ui_thread::run(|| unsafe {
            for ((part, area), pixels) in requests.iter().zip(images.iter_mut()) {
                let tile_width = (f64::from(area.width) * enlarge).round() as i32;
                let tile_height = (f64::from(area.height) * enlarge).round() as i32;
                paint(
                    self.raw.as_ptr(),
                    pixels.as_mut_ptr(),
                    *part,
                    // The slides themselves, not their notes.
                    0,
                    width as i32,
                    height as i32,
                    area.x,
                    area.y,
                    tile_width,
                    tile_height,
                );
            }
            mode(self.raw.as_ptr())
        })?;
        if tile_mode == lok_sys::TILEMODE_BGRA {
            for pixels in &mut images {
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2);
                }
            }
        }
        Ok(images)
    }

    /// Like [`Document::paint_tile`] for a square tile of a spreadsheet. `edge`
    /// is its size in LibreOffice's units, see `protocol::tile_edge`. Calc
    /// enlarges the position as well, so tiles are counted instead of measured.
    ///
    /// Calc leaves the grid lines out of the last row and column of pixels it
    /// paints, so an eighth more is painted and cut off. For that to keep the
    /// scale, `pixels` and `edge` must be multiples of 8.
    pub fn paint_sheet_tile(
        &self,
        pixels: u32,
        edge: i32,
        (column, row): (u32, u32),
    ) -> Result<Vec<u8>, Error> {
        let (x, y) = (column as i32 * edge, row as i32 * edge);
        let (canvas, area) = (pixels + pixels / 8, edge + edge / 8);
        let mut painted = self.paint(canvas, canvas, (x, y), (area, area))?;
        let (line, wide) = (pixels as usize * 4, canvas as usize * 4);
        for row in 1..pixels as usize {
            painted.copy_within(row * wide..row * wide + line, row * line);
        }
        painted.truncate(pixels as usize * line);
        Ok(painted)
    }

    /// The scale in which positions of the cursor are reported.
    pub fn set_client_zoom(&self, pixels: u32, edge: i32) -> Result<(), Error> {
        let set = entry!(self.raw, DocumentClass, setClientZoom)?;
        ui_thread::run(|| unsafe {
            set(self.raw.as_ptr(), pixels as i32, pixels as i32, edge, edge)
        })?;
        Ok(())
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
        let tile_mode = ui_thread::run(|| unsafe {
            paint(
                self.raw.as_ptr(),
                window,
                pixels.as_mut_ptr(),
                0,
                0,
                width as i32,
                height as i32,
            );
            mode(self.raw.as_ptr())
        })?;
        if tile_mode == lok_sys::TILEMODE_BGRA {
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
        ui_thread::run(|| unsafe { post(self.raw.as_ptr(), window, kind, x, y, 1, buttons, 0) })?;
        Ok(())
    }

    pub fn close_window(&self, window: u32) -> Result<(), Error> {
        let post = entry!(self.raw, DocumentClass, postWindow)?;
        ui_thread::run(|| unsafe {
            post(self.raw.as_ptr(), window, window_action::CLOSE, ptr::null())
        })?;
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
        let ok = ui_thread::run(|| unsafe {
            save(
                self.raw.as_ptr(),
                url.as_ptr(),
                format.as_ptr(),
                options.as_ptr(),
            )
        })?;
        if ok != 0 {
            Ok(())
        } else {
            Err(self.office.last_error())
        }
    }
}

impl Drop for Document<'_> {
    fn drop(&mut self) {
        if let Ok(destroy) = entry!(self.raw, DocumentClass, destroy)
            && let Err(error) = ui_thread::run(|| unsafe { destroy(self.raw.as_ptr()) })
        {
            // `Drop` cannot return the error. Report it and never retry the
            // destruction on the caller's thread.
            eprintln!("lok: could not destroy document on LibreOffice's window thread: {error}");
        }
    }
}

#[cfg(test)]
mod version_tests {
    use super::{has_old_tables, load_options};

    #[test]
    fn a_selected_slide_is_recognized() {
        use super::is_selected;

        assert!(is_selected(
            r#"{ "visible": 1, "selected": 1, "width": 33867 }"#
        ));
        assert!(is_selected(r#"{"selected":"1"}"#));
        assert!(!is_selected(
            r#"{ "visible": 1, "selected": 0, "width": 1 }"#
        ));
        assert!(!is_selected(r#"{ "visible": 1 }"#));
    }

    #[test]
    fn only_an_older_libreoffice_is_told_the_form_factor() {
        assert_eq!(load_options("", false), "");
        assert_eq!(load_options("de-DE", false), "Language=de-DE");
        assert_eq!(load_options("", true), "DeviceFormFactor=desktop");
        let both = "Language=de-DE,DeviceFormFactor=desktop";
        assert_eq!(load_options("de-DE", true), both);
    }

    #[test]
    fn the_version_decides_the_table_layout() {
        let info = |version: &str| {
            format!(r#"{{ "ProductName": "LibreOffice", "ProductVersion": "{version}" }}"#)
        };
        assert_eq!(has_old_tables(&info("26.2")), Some(true));
        assert_eq!(has_old_tables(&info("7.6")), Some(true));
        assert_eq!(has_old_tables(&info("26.8")), Some(false));
        assert_eq!(has_old_tables(&info("27.2")), Some(false));
        assert_eq!(has_old_tables("{}"), None);
    }
}

#[cfg(test)]
mod copy_tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn callback_generation_is_monotonic_and_ends_with_the_guard() {
        let (sender, receiver) = mpsc::channel();
        let copies = CopyGeneration::default();
        let mut callback = Box::new(Callback {
            sender,
            copies: copies.clone(),
        });
        let payload = CString::new("ModifiedStatus=true").expect("static payload");
        let mut forward = || unsafe {
            forward_event(
                callback::STATE_CHANGED,
                payload.as_ptr(),
                (&mut *callback as *mut Callback).cast(),
            );
            receiver
                .recv_timeout(Duration::from_secs(1))
                .expect("forwarded event")
                .copy_generation
        };

        assert_eq!(forward(), 0);
        {
            let _active = copies.begin();
            assert_eq!(forward(), 1);
        }
        assert_eq!(forward(), 0);
        {
            let _active = copies.begin();
            assert_eq!(forward(), 2);
        }
        assert_eq!(forward(), 0);
    }
}
