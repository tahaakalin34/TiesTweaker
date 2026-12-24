//! Starts this same program through the Windows admin prompt and waits for it.
use ties_core::lang::tr;
use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr::null_mut};

type Ptr = *mut c_void;

#[repr(C)]
struct ExecInfo {
    size: u32, mask: u32, window: Ptr, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16,
    show: i32, instance: Ptr, idlist: Ptr, class: *const u16, class_key: Ptr, hotkey: u32, icon: Ptr, process: Ptr,
}
#[link(name = "shell32")]
extern "system" { fn ShellExecuteExW(info: *mut ExecInfo) -> i32; }
#[link(name = "kernel32")]
extern "system" {
    fn WaitForSingleObject(h: Ptr, ms: u32) -> u32;
    fn GetExitCodeProcess(h: Ptr, code: *mut u32) -> i32;
    fn CloseHandle(h: Ptr) -> i32;
}

pub const FAILED: &str = "Yönetici yardımcısı işi tamamlayamadı";

/// `args` are fixed words, catalog ids or numbers, so they never need quoting.
pub fn run(args: &[&str], max_seconds: u32) -> Result<(), String> {
    // Tests write to a throwaway key, so they need no rights, and nobody would be there to answer the prompt.
    if crate::quiet() { return match args[1] { "set" | "undo" | "boot" if crate::sandbox_web().is_some() => crate::elevated(&args[1..].iter().map(|a| a.to_string()).collect::<Vec<_>>()), _ => Err(tr(FAILED).into()) }; }
    let exe: Vec<u16> = std::env::current_exe().map_err(|e| e.to_string())?.as_os_str().encode_wide().chain([0]).collect();
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, params) = (wide("runas"), wide(&args.join(" ")));
    const KEEP_PROCESS: u32 = 0x40;
    const CANCELLED: i32 = 1223;
    let mut info = ExecInfo {
        size: std::mem::size_of::<ExecInfo>() as u32, mask: KEEP_PROCESS, window: null_mut(), verb: verb.as_ptr(), file: exe.as_ptr(), params: params.as_ptr(), dir: null_mut(),
        show: 0, instance: null_mut(), idlist: null_mut(), class: null_mut(), class_key: null_mut(), hotkey: 0, icon: null_mut(), process: null_mut(),
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            let e = std::io::Error::last_os_error();
            return Err(if e.raw_os_error() == Some(CANCELLED) { tr("Yönetici izni verilmedi, hiçbir şey değişmedi").into() } else { e.to_string() });
        }
        if info.process.is_null() { return Err(tr("Yardımcı başlatılamadı").into()); }
        let mut code = 1;
        let waited = WaitForSingleObject(info.process, max_seconds * 1000);
        GetExitCodeProcess(info.process, &mut code);
        CloseHandle(info.process);
        if waited == 0 && code == 0 { Ok(()) } else { Err(tr(FAILED).into()) }
    }
}
