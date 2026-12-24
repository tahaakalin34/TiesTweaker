//! What Windows does when a setting was never written down. Newer versions switch some things on by themselves and leave no value
//! behind, so "nothing is stored" does not mean "off". These ask Windows itself, and never change anything.
use crate::ffi;
use std::sync::OnceLock;

/// Hardware accelerated GPU scheduling, as the graphics kernel runs it now. None = no card says anything about it.
pub fn hags() -> Option<bool> {
    let mut list = [ffi::KmtAdapter::default(); 16];
    let mut e = ffi::KmtEnum { count: 16, list: list.as_mut_ptr() };
    if unsafe { ffi::D3DKMTEnumAdapters2(&mut e) } != 0 { return None; }
    let mut out = None;
    for a in &list[..(e.count as usize).min(16)] {
        // KMTQAITYPE_WDDM_2_7_CAPS: bit 0 supported, bit 1 enabled.
        let mut caps = 0u32;
        let q = ffi::KmtQuery { adapter: a.handle, kind: 70, data: (&mut caps as *mut u32).cast(), size: 4 };
        unsafe {
            if ffi::D3DKMTQueryAdapterInfo(&q) == 0 && caps & 1 != 0 { out = Some(out == Some(true) || caps & 2 != 0); }
            ffi::D3DKMTCloseAdapter(&a.handle);
        }
    }
    out
}

/// The versions whose own files were read to learn the two answers below.
fn known() -> bool { crate::scan::windows_build() >= 26100 }

/// Variable refresh rate for games that do not ask for it: dxgi.dll starts from "on" and only a stored value changes that.
pub fn vrr() -> bool { known() }

/// Optimisations for windowed games. The default is in Windows' DirectX database, which is updated on its own and may differ per PC.
pub fn windowed() -> bool {
    static KNOWN: OnceLock<bool> = OnceLock::new();
    *KNOWN.get_or_init(|| known() && unsafe {
        // The same question dxgi.dll asks when a game starts: entry 105 of this library, configuration 5, lowest bit. No answer = on.
        type Ask = unsafe extern "system" fn(i32, ffi::Ptr, ffi::Ptr, ffi::Ptr, *mut u32, *mut u32) -> i32;
        let none = std::ptr::null_mut();
        let lib = ffi::LoadLibraryExW(ffi::wide("directxdatabasehelper.dll").as_ptr(), none, 0x800); // System32 only
        if lib.is_null() { return false; }
        let f = ffi::GetProcAddress(lib, 105 as *const u8);
        if f.is_null() { return false; }
        let (mut v, mut size) = (0u32, 4u32);
        std::mem::transmute::<*const std::ffi::c_void, Ask>(f)(5, none, none, none, &mut v, &mut size) < 0 || v & 1 != 0
    })
}

/// Memory integrity is running right now.
pub fn memory_integrity() -> Option<bool> {
    let mut b = [8u32, 0]; // SYSTEM_CODEINTEGRITY_INFORMATION
    (unsafe { ffi::NtQuerySystemInformation(103, b.as_mut_ptr().cast(), 8, std::ptr::null_mut()) } == 0).then_some(b[1] & 0x400 != 0)
}

#[cfg(test)]
mod tests {
    /// Prints what this PC says; `cargo test live -- --ignored --nocapture`.
    #[test] #[ignore]
    fn here() { println!("hags {:?} vrr {} windowed {} integrity {:?}", super::hags(), super::vrr(), super::windowed(), super::memory_integrity()); }
}
