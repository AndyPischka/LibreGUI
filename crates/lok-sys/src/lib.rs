// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Hand-written bindings for the LibreOfficeKit C API.
//!
//! Mirrors `include/LibreOfficeKit/LibreOfficeKit.h` of libreoffice-26.8.4.1.
//! Every table entry after `nSize` is a function pointer, so the layout is
//! defined by the order of the entries; `tests/layout.rs` checks that order
//! against the header. Entries we do not call yet are typed as [`Unused`];
//! give one its real signature before calling it.
//!
//! 26.8 also removed entries from the middle of both tables. In older versions
//! the entries after them sit further back, see [`old_offset`].

use std::ffi::{c_char, c_int, c_long, c_uchar, c_void};
use std::mem::{offset_of, size_of};
use std::path::Path;

/// A table entry without a transcribed signature. Never call it.
pub type Unused = Option<unsafe extern "C" fn()>;

pub type Callback = unsafe extern "C" fn(kind: c_int, payload: *const c_char, data: *mut c_void);

pub const TILEMODE_RGBA: c_int = 0;
pub const TILEMODE_BGRA: c_int = 1;
/// `LOK_DOCTYPE_PRESENTATION`.
pub const DOCTYPE_PRESENTATION: c_int = 2;

/// `LOK_FEATURE_PART_IN_INVALIDATION_CALLBACK` in `LibreOfficeKitEnums.h`.
pub const FEATURE_PART_IN_INVALIDATION_CALLBACK: u64 = 1 << 2;
/// `LOK_FEATURE_NO_TILED_ANNOTATIONS`.
pub const FEATURE_NO_TILED_ANNOTATIONS: u64 = 1 << 3;

macro_rules! enum_values {
    ($module:ident, $enum_name:literal, $prefix:literal { $($name:ident = $value:literal,)* }) => {
        pub mod $module {
            $(pub const $name: std::ffi::c_int = $value;)*

            /// Name of the C enum and the values used here, for `tests/layout.rs`.
            pub const C_ENUM: &str = $enum_name;
            pub const VALUES: &[(&str, std::ffi::c_int)] =
                &[$((concat!($prefix, stringify!($name)), $value)),*];
        }
    };
}

enum_values!(callback, "LibreOfficeKitCallbackType", "LOK_CALLBACK_" {
    INVALIDATE_TILES = 0,
    INVALIDATE_VISIBLE_CURSOR = 1,
    TEXT_SELECTION = 2,
    GRAPHIC_SELECTION = 6,
    CURSOR_VISIBLE = 5,
    STATE_CHANGED = 8,
    SEARCH_NOT_FOUND = 12,
    DOCUMENT_SIZE_CHANGED = 13,
    SET_PART = 14,
    SEARCH_RESULT_SELECTION = 15,
    WINDOW = 36,
    CONTEXT_MENU = 23,
    REDLINE_TABLE_SIZE_CHANGED = 30,
    REDLINE_TABLE_ENTRY_MODIFIED = 31,
    COMMENT = 32,
    CONTEXT_CHANGED = 39,
    CELL_CURSOR = 17,
    CELL_FORMULA = 19,
    INVALIDATE_HEADER = 33,
    CELL_ADDRESS = 34,
    VALIDITY_LIST_BUTTON = 37,
    CELL_AUTO_FILL_AREA = 43,
    INVALIDATE_SHEET_GEOMETRY = 50,
    CALC_FUNCTION_LIST = 47,
    TOOLTIP = 71,
});

enum_values!(key_event, "LibreOfficeKitKeyEventType", "LOK_KEYEVENT_" {
    KEYINPUT = 0,
    KEYUP = 1,
});

enum_values!(text_input, "LibreOfficeKitExtTextInputType", "LOK_EXT_" {
    TEXTINPUT = 0,
    TEXTINPUT_END = 2,
});

enum_values!(window_action, "LibreOfficeKitWindowAction", "LOK_WINDOW_" {
    CLOSE = 0,
});

enum_values!(graphic_selection, "LibreOfficeKitSetGraphicSelectionType", "LOK_SETGRAPHICSELECTION_" {
    START = 0,
    END = 1,
});

enum_values!(mouse_event, "LibreOfficeKitMouseEventType", "LOK_MOUSEEVENT_" {
    MOUSEBUTTONDOWN = 0,
    MOUSEBUTTONUP = 1,
    MOUSEMOVE = 2,
});

#[repr(C)]
pub struct Office {
    pub class: *const OfficeClass,
}

#[repr(C)]
pub struct Document {
    pub class: *const DocumentClass,
}

macro_rules! class {
    ($name:ident { $($field:ident : $ty:ty,)* }) => {
        #[repr(C)]
        #[allow(non_snake_case)]
        pub struct $name {
            pub nSize: usize,
            $(pub $field: $ty,)*
        }

        impl $name {
            /// Table entries in declaration order, without `nSize`.
            pub const FIELDS: &[&str] = &[$(stringify!($field)),*];
        }
    };
}

class!(OfficeClass {
    destroy: Option<unsafe extern "C" fn(*mut Office)>,
    documentLoad: Option<unsafe extern "C" fn(*mut Office, *const c_char) -> *mut Document>,
    getError: Option<unsafe extern "C" fn(*mut Office) -> *mut c_char>,
    documentLoadWithOptions: Option<
        unsafe extern "C" fn(*mut Office, *const c_char, *const c_char) -> *mut Document,
    >,
    freeError: Option<unsafe extern "C" fn(*mut c_char)>,
    registerCallback: Option<unsafe extern "C" fn(*mut Office, Callback, *mut c_void)>,
    getFilterTypes: Unused,
    setOptionalFeatures: Option<unsafe extern "C" fn(*mut Office, u64)>,
    setDocumentPassword: Unused,
    getVersionInfo: Option<unsafe extern "C" fn(*mut Office) -> *mut c_char>,
    runMacro: Unused,
    signDocument: Unused,
    runLoop: Unused,
    setOption: Unused,
    dumpState: Unused,
    extractRequest: Unused,
    trimMemory: Unused,
    startURP: Unused,
    stopURP: Unused,
    joinThreads: Unused,
    startThreads: Unused,
    setForkedChild: Unused,
    extractDocumentStructureRequest: Unused,
    registerAnyInputCallback: Unused,
    getDocsCount: Unused,
    registerFileSaveDialogCallback: Unused,
});

class!(DocumentClass {
    destroy: Option<unsafe extern "C" fn(*mut Document)>,
    saveAs: Option<unsafe extern "C" fn(*mut Document, *const c_char, *const c_char, *const c_char) -> c_int>,
    getDocumentType: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    getParts: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    getPartPageRectangles: Option<unsafe extern "C" fn(*mut Document) -> *mut c_char>,
    getPart: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    setPart: Option<unsafe extern "C" fn(*mut Document, c_int)>,
    getPartName: Option<unsafe extern "C" fn(*mut Document, c_int) -> *mut c_char>,
    setPartMode: Unused,
    paintTile: Option<unsafe extern "C" fn(*mut Document, *mut c_uchar, c_int, c_int, c_int, c_int, c_int, c_int)>,
    getTileMode: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    getDocumentSize: Option<unsafe extern "C" fn(*mut Document, *mut c_long, *mut c_long)>,
    initializeForRendering: Option<unsafe extern "C" fn(*mut Document, *const c_char)>,
    registerCallback: Option<unsafe extern "C" fn(*mut Document, Callback, *mut c_void)>,
    postKeyEvent: Option<unsafe extern "C" fn(*mut Document, c_int, c_int, c_int)>,
    postMouseEvent: Option<unsafe extern "C" fn(*mut Document, c_int, c_int, c_int, c_int, c_int, c_int)>,
    postUnoCommand: Option<unsafe extern "C" fn(*mut Document, *const c_char, *const c_char, bool)>,
    setTextSelection: Unused,
    getTextSelection: Option<unsafe extern "C" fn(*mut Document, *const c_char, *mut *mut c_char) -> *mut c_char>,
    paste: Option<unsafe extern "C" fn(*mut Document, *const c_char, *const c_char, usize) -> bool>,
    setGraphicSelection: Option<unsafe extern "C" fn(*mut Document, c_int, c_int, c_int)>,
    resetSelection: Unused,
    getCommandValues: Option<unsafe extern "C" fn(*mut Document, *const c_char) -> *mut c_char>,
    setClientZoom: Option<unsafe extern "C" fn(*mut Document, c_int, c_int, c_int, c_int)>,
    setClientVisibleArea: Option<unsafe extern "C" fn(*mut Document, c_int, c_int, c_int, c_int)>,
    createView: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    destroyView: Option<unsafe extern "C" fn(*mut Document, c_int)>,
    setView: Option<unsafe extern "C" fn(*mut Document, c_int)>,
    getView: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    getViewsCount: Unused,
    renderFont: Unused,
    getPartHash: Unused,
    // Document, buffer, part, mode, canvas width and height in pixels, then
    // x, y, width and height of the area in twips.
    paintPartTile: Option<unsafe extern "C" fn(*mut Document, *mut c_uchar, c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int)>,
    getViewIds: Unused,
    setOutlineState: Unused,
    paintWindow: Option<unsafe extern "C" fn(*mut Document, std::ffi::c_uint, *mut c_uchar, c_int, c_int, c_int, c_int)>,
    postWindow: Option<unsafe extern "C" fn(*mut Document, std::ffi::c_uint, c_int, *const c_char)>,
    postWindowKeyEvent: Unused,
    postWindowMouseEvent: Option<unsafe extern "C" fn(*mut Document, std::ffi::c_uint, c_int, c_int, c_int, c_int, c_int, c_int)>,
    setViewLanguage: Unused,
    postWindowExtTextInputEvent: Option<unsafe extern "C" fn(*mut Document, std::ffi::c_uint, c_int, *const c_char)>,
    getPartInfo: Option<unsafe extern "C" fn(*mut Document, c_int) -> *mut c_char>,
    paintWindowDPI: Unused,
    insertCertificate: Unused,
    addCertificate: Unused,
    getSignatureState: Unused,
    renderShapeSelection: Unused,
    postWindowGestureEvent: Unused,
    createViewWithOptions: Unused,
    // 0 takes the part out of the selection, 1 adds it, 2 toggles it.
    selectPart: Option<unsafe extern "C" fn(*mut Document, c_int, c_int)>,
    moveSelectedParts: Option<unsafe extern "C" fn(*mut Document, c_int, bool)>,
    resizeWindow: Unused,
    getClipboard: Option<unsafe extern "C" fn(*mut Document, *const *const c_char, *mut usize, *mut *mut *mut c_char, *mut *mut usize, *mut *mut *mut c_char) -> c_int>,
    setClipboard: Unused,
    getSelectionType: Unused,
    removeTextContext: Unused,
    renderFontOrientation: Unused,
    paintWindowForView: Unused,
    completeFunction: Unused,
    setWindowTextSelection: Unused,
    sendFormFieldEvent: Unused,
    setBlockedCommandList: Unused,
    renderSearchResult: Unused,
    sendContentControlEvent: Unused,
    getSelectionTypeAndText: Unused,
    getDataArea: Unused,
    getEditMode: Option<unsafe extern "C" fn(*mut Document) -> c_int>,
    setViewTimezone: Unused,
    setAccessibilityState: Unused,
    getA11yFocusedParagraph: Unused,
    getA11yCaretPosition: Unused,
    setViewReadOnly: Unused,
    getPresentationInfo: Unused,
    createSlideRenderer: Unused,
    postSlideshowCleanup: Unused,
    renderNextSlideLayer: Unused,
    setViewOption: Unused,
    setColorPreviewState: Unused,
});

impl OfficeClass {
    /// Our entries that had a removed one before them: `sendDialogEvent`.
    pub const REMOVED_BEFORE: &[usize] = &[offset_of!(OfficeClass, setOption)];
}

impl DocumentClass {
    /// Our entries that had a removed one before them: `sendDialogEvent` and
    /// `setAllowChangeComments`.
    pub const REMOVED_BEFORE: &[usize] = &[
        offset_of!(DocumentClass, renderFontOrientation),
        offset_of!(DocumentClass, getPresentationInfo),
    ];
}

/// Where a LibreOffice older than 26.8 keeps the table entry that 26.8 has at
/// `offset`. `removed_before` is the class's `REMOVED_BEFORE`.
///
/// The result is past the older table's `nSize` for an entry it does not have.
pub fn old_offset(offset: usize, removed_before: &[usize]) -> usize {
    let removed = removed_before.iter().filter(|&&next| offset >= next);
    offset + removed.count() * size_of::<Unused>()
}

type Hook =
    unsafe extern "C" fn(install_path: *const c_char, profile_url: *const c_char) -> *mut Office;

/// Loads LibreOffice from its `program` directory and calls `libreofficekit_hook_2`.
///
/// On Windows this is the bootstrap exception to window-thread dispatch: the
/// hook creates the window thread that the safe wrapper attaches to next. The
/// caller must complete that attachment before making any other LOK call,
/// apart from cleanup after a failed attachment.
///
/// The library stays loaded until the process exits.
///
/// # Safety
/// Runs foreign initialisation code. Call at most once per process, with
/// `program_dir` pointing to a trusted LibreOffice installation.
pub unsafe fn init(
    program_dir: &Path,
    install_path: &std::ffi::CStr,
    profile_url: &std::ffi::CStr,
) -> Result<*mut Office, libloading::Error> {
    // Small or missing sofficeapp.dll means a merged build, as in LibreOfficeKitInit.h.
    let (app, merged) = if cfg!(windows) {
        ("sofficeapp.dll", "mergedlo.dll")
    } else if cfg!(target_os = "macos") {
        ("libsofficeapp.dylib", "libmergedlo.dylib")
    } else {
        ("libsofficeapp.so", "libmergedlo.so")
    };
    let app = program_dir.join(app);
    let library = match app.metadata() {
        Ok(meta) if meta.len() > 1000 => app,
        _ => program_dir.join(merged),
    };

    unsafe {
        #[cfg(windows)]
        let library: libloading::Library = {
            use libloading::os::windows::{LOAD_WITH_ALTERED_SEARCH_PATH, Library};
            // Resolve dependent DLLs next to the library, not next to our exe.
            Library::load_with_flags(&library, LOAD_WITH_ALTERED_SEARCH_PATH)?.into()
        };
        #[cfg(not(windows))]
        let library = libloading::Library::new(&library)?;

        let library = std::mem::ManuallyDrop::new(library);
        let hook: libloading::Symbol<Hook> = library.get(b"libreofficekit_hook_2\0")?;
        Ok(hook(install_path.as_ptr(), profile_url.as_ptr()))
    }
}
