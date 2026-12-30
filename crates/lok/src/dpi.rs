// SPDX-License-Identifier: MPL-2.0 OR LGPL-3.0-or-later
// This file is part of LibreGUI. You may use it under the terms of the
// MPL 2.0 or the LGPL 3.0 or later, see the LICENSE files.

//! Tells LibreOffice on Windows that the screen has 96 DPI.
//!
//! With display scaling LibreOffice draws everything off screen larger by the
//! scaling. Calc enlarges the cells that way but not the text being typed, which
//! then lands far from its cell. Declaring the process DPI unaware changes
//! nothing, so LibreOffice's question is answered here: the imports of
//! `GetDeviceCaps` in the two libraries that ask are pointed at
//! [`device_caps`].

use std::ffi::{CStr, c_void};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use windows_sys::Win32::Graphics::Gdi::{
    DT_RASDISPLAY, GetDeviceCaps, HDC, LOGPIXELSX, LOGPIXELSY, TECHNOLOGY,
};
use windows_sys::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};

unsafe extern "system" fn device_caps(device: HDC, index: i32) -> i32 {
    // SAFETY: the arguments are passed on as they came.
    let value = unsafe { GetDeviceCaps(device, index) };
    if index != LOGPIXELSX as i32 && index != LOGPIXELSY as i32 {
        return value;
    }
    // Printers keep their resolution, or pages would print at the wrong size.
    // SAFETY: the same device, asked what kind it is.
    let kind = unsafe { GetDeviceCaps(device, TECHNOLOGY as i32) };
    if kind == DT_RASDISPLAY as i32 {
        96
    } else {
        value
    }
}

/// Must run before LibreOffice starts, as it keeps what it was told. The error
/// names what this version of LibreOffice lacks.
pub fn answer_96(program: &Path) -> Result<(), &'static str> {
    // The display plugin asks for the resolution of the screen.
    redirect(&program.join("vclplug_winlo.dll"))?;
    redirect(&program.join("mergedlo.dll"))
}

fn redirect(path: &Path) -> Result<(), &'static str> {
    let library: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: the path ends in a zero. LibreOffice loads the same library a
    // moment later; it stays loaded.
    let base = unsafe {
        LoadLibraryExW(
            library.as_ptr(),
            std::ptr::null_mut(),
            LOAD_WITH_ALTERED_SEARCH_PATH,
        )
    };
    if base.is_null() {
        return Err("a library of LibreOffice");
    }
    // SAFETY: `base` is a loaded 64-bit library.
    let slot = unsafe { import(base.cast(), c"gdi32.dll", c"GetDeviceCaps") };
    let slot = slot.ok_or("an import of GetDeviceCaps")?;
    let size = size_of::<usize>();
    let mut old = 0;
    // SAFETY: `slot` is one entry of the import table, which only the loader
    // writes. Nothing of LibreOffice runs yet.
    unsafe {
        if VirtualProtect(slot.cast(), size, PAGE_READWRITE, &mut old) == 0 {
            return Err("VirtualProtect");
        }
        slot.write(device_caps as *const () as usize);
        VirtualProtect(slot.cast(), size, old, &mut old);
    }
    Ok(())
}

/// The entry of the import table of the library at `base` that holds the
/// address of `function` from `from`.
///
/// # Safety
///
/// `base` must be the start of a loaded PE32+ image.
unsafe fn import(base: *const u8, from: &CStr, function: &CStr) -> Option<*mut usize> {
    // SAFETY: the offsets are those of the PE format, and everything they lead
    // to is part of the loaded image.
    unsafe {
        let at = |offset: usize| base.add(offset);
        let number = |offset: usize| at(offset).cast::<u32>().read_unaligned() as usize;
        // The new header, its optional header, and in that the second directory.
        let header = number(0x3C);
        let mut library = number(header + 24 + 112 + 8);
        if library == 0 {
            return None;
        }
        // Descriptors of 20 bytes: names, two others, name of the library,
        // addresses.
        while number(library + 12) != 0 {
            let name = CStr::from_ptr(at(number(library + 12)).cast());
            let names = number(library);
            let addresses = number(library + 16);
            library += 20;
            if !name.to_bytes().eq_ignore_ascii_case(from.to_bytes()) || names == 0 {
                continue;
            }
            for index in 0.. {
                let entry = at(names + index * 8).cast::<u64>().read_unaligned();
                if entry == 0 {
                    break;
                }
                // Imports by number have the highest bit set and no name.
                if entry >> 63 != 0 {
                    continue;
                }
                // Two bytes of a hint precede the name.
                let imported = CStr::from_ptr(at(entry as usize + 2).cast());
                if imported == function {
                    let slot = at(addresses + index * 8) as *mut c_void;
                    return Some(slot.cast());
                }
            }
        }
        None
    }
}
