// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Makes spreadsheets visible on Windows.
//!
//! LibreOffice 26.8 draws a tile into a virtual device that is to use our
//! buffer. On Windows it cannot, and Writer and Impress then set the size of
//! the device themselves. Calc does not: its device stays one pixel large and
//! every tile black. This sends the function Calc calls to the one that sets
//! the size. LibreOffice copies the pixels to our buffer afterwards anyway.

use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

/// VirtualDevice::SetOutputSizePixelScaleOffsetAndLOKBuffer(
///     const Size&, double, const Point&, sal_uInt8*)
const FROM: &std::ffi::CStr =
    c"?SetOutputSizePixelScaleOffsetAndLOKBuffer@VirtualDevice@@QEAA_NAEBVSize@@NAEBVPoint@@PEAE@Z";
/// VirtualDevice::SetOutputSizePixel(const Size&, bool bErase, bool bAlphaMaskTransparent)
const TO: &std::ffi::CStr = c"?SetOutputSizePixel@VirtualDevice@@QEAA_NAEBVSize@@_N1@Z";

/// Must run after LibreOffice is loaded and before the first tile. The error
/// names what this version of LibreOffice lacks; only Calc needs it.
#[cfg(target_arch = "x86_64")]
pub fn redirect() -> Result<(), &'static str> {
    // SAFETY: both addresses come from the loaded library; the first two
    // parameters are the same, so the jump keeps them in their registers. The
    // function is longer than the jump written over it, and nobody runs it:
    // no document is open yet.
    unsafe {
        let library = GetModuleHandleA(c"mergedlo.dll".as_ptr().cast());
        if library.is_null() {
            return Err("mergedlo.dll");
        }
        let from = GetProcAddress(library, FROM.as_ptr().cast());
        let from = from.ok_or("SetOutputSizePixelScaleOffsetAndLOKBuffer")? as *mut u8;
        let to = GetProcAddress(library, TO.as_ptr().cast());
        let to = to.ok_or("SetOutputSizePixel")? as usize;
        // mov r8d, 1 (erase); xor r9d, r9d; mov rax, <to>; jmp rax
        let mut code = vec![0x41u8, 0xB8, 1, 0, 0, 0, 0x45, 0x31, 0xC9, 0x48, 0xB8];
        code.extend(to.to_le_bytes());
        code.extend([0xFF, 0xE0]);
        let mut old = 0;
        if VirtualProtect(from.cast(), code.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
            return Err("VirtualProtect");
        }
        std::ptr::copy_nonoverlapping(code.as_ptr(), from, code.len());
        VirtualProtect(from.cast(), code.len(), old, &mut old);
        FlushInstructionCache(GetCurrentProcess(), from.cast(), code.len());
    }
    Ok(())
}

#[cfg(not(target_arch = "x86_64"))]
pub fn redirect() -> Result<(), &'static str> {
    Err("a 64-bit x86 processor")
}
