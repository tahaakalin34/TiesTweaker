//! Small desktop chores: tray icon, one copy at a time, file picker, opening a folder.
use ties_core::lang::tr;
use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path, ptr::{null, null_mut}};
use tauri::{menu::{Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, AppHandle};

type Ptr = *mut c_void;
#[repr(C)]
struct OpenFile {
    size: u32, owner: Ptr, instance: Ptr, filter: *const u16, custom: *mut u16, max_custom: u32, filter_index: u32, file: *mut u16, max_file: u32,
    file_title: *mut u16, max_title: u32, dir: *const u16, title: *const u16, flags: u32, offset: u16, ext: u16, def_ext: *const u16, data: isize,
    hook: Ptr, template: *const u16, reserved: Ptr, reserved2: u32, flags_ex: u32,
}
const _: () = assert!(std::mem::size_of::<OpenFile>() == 152);
#[link(name = "comdlg32")]
extern "system" { fn GetOpenFileNameW(o: *mut OpenFile) -> i32; }
#[link(name = "shell32")]
extern "system" { fn ShellExecuteW(w: Ptr, verb: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize; }
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attr: Ptr, owner: i32, name: *const u16) -> Ptr;
    fn CreateEventW(attr: Ptr, manual: i32, set: i32, name: *const u16) -> Ptr;
    fn SetEvent(h: Ptr) -> i32;
    fn WaitForSingleObject(h: Ptr, ms: u32) -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> Ptr;
    fn ShowWindow(w: Ptr, how: i32) -> i32;
    fn SetForegroundWindow(w: Ptr) -> i32;
    fn AllowSetForegroundWindow(pid: u32) -> i32;
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Rung by a second start. The window library must show the window itself: shown behind its back, it goes on believing it is hidden.
static BELL: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// Two copies would fight over the same profiles. A second start only asks the first one to come forward.
pub fn first_instance(sandbox: Option<&str>) -> bool {
    let name = wide(&format!("Local\\TiesTweaker{}", sandbox.unwrap_or("").replace('\\', "-")));
    let first = unsafe { !CreateMutexW(null_mut(), 0, name.as_ptr()).is_null() } && std::io::Error::last_os_error().raw_os_error() != Some(183);
    let bell = unsafe { CreateEventW(null_mut(), 0, 0, wide(&format!("Local\\TiesTweakerBell{}", sandbox.unwrap_or("").replace('\\', "-"))).as_ptr()) };
    if first { BELL.store(bell as isize, std::sync::atomic::Ordering::Relaxed); } else if !bell.is_null() { unsafe { AllowSetForegroundWindow(u32::MAX); SetEvent(bell); } }
    first
}
pub fn listen(app: AppHandle) {
    let bell = BELL.load(std::sync::atomic::Ordering::Relaxed);
    if bell != 0 { std::thread::spawn(move || while unsafe { WaitForSingleObject(bell as Ptr, u32::MAX) } == 0 { crate::screens::to_desktop(&app); }); }
}

pub fn pick_exe() -> Option<String> {
    let (filter, title, mut file) = (wide("Oyun (*.exe)\0*.exe\0"), wide(tr("Oyunun exe dosyasını seç")), [0u16; 1024]);
    const EXPLORER: u32 = 0x80000; const MUST_EXIST: u32 = 0x1800; const KEEP_DIR: u32 = 0x8; const NO_READONLY: u32 = 0x4;
    let mut o = OpenFile {
        size: 152, owner: unsafe { FindWindowW(null(), wide("Ties Tweaker").as_ptr()) }, instance: null_mut(), filter: filter.as_ptr(), custom: null_mut(), max_custom: 0, filter_index: 1,
        file: file.as_mut_ptr(), max_file: 1024, file_title: null_mut(), max_title: 0, dir: null(), title: title.as_ptr(), flags: EXPLORER | MUST_EXIST | KEEP_DIR | NO_READONLY,
        offset: 0, ext: 0, def_ext: null(), data: 0, hook: null_mut(), template: null(), reserved: null_mut(), reserved2: 0, flags_ex: 0,
    };
    let ok = unsafe { GetOpenFileNameW(&mut o) } != 0;
    let s = String::from_utf16_lossy(&file[..file.iter().position(|c| *c == 0).unwrap_or(0)]);
    (ok && s.to_lowercase().ends_with(".exe")).then_some(s)
}

fn shell(verb: &str, what: &std::ffi::OsStr) -> Result<(), String> {
    let p: Vec<u16> = what.encode_wide().chain([0]).collect();
    if unsafe { ShellExecuteW(null_mut(), wide(verb).as_ptr(), p.as_ptr(), null(), null(), 1) } > 32 { Ok(()) } else { Err(tr("Açılamadı ya da izin verilmedi").into()) }
}
/// Starts a game or a program the way a double click would. `target` comes from our own lists, never from a page.
pub fn start(target: &str, args: &str, dir: &str) -> Result<(), String> {
    let (t, a, d) = (wide(target), wide(args), wide(dir));
    if unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), t.as_ptr(), a.as_ptr(), if dir.is_empty() { null() } else { d.as_ptr() }, 1) } > 32 { Ok(()) } else { Err(tr("Açılamadı ya da izin verilmedi").into()) }
}
/// Shows a file in its folder, selected.
pub fn reveal(file: &str) -> Result<(), String> {
    if !Path::new(file).is_file() { return Err(tr("Dosya yerinde yok, taşınmış ya da silinmiş").into()); }
    start("explorer.exe", &format!("/select,\"{file}\""), "")
}
/// Moves a file to the recycle bin.
pub fn recycle(file: &str) -> Result<(), String> {
    use windows::{core::PCWSTR, Win32::UI::Shell::*};
    let from: Vec<u16> = file.encode_utf16().chain([0, 0]).collect();
    let mut o = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(from.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16, ..Default::default() };
    if unsafe { SHFileOperationW(&mut o) } == 0 && !Path::new(file).exists() { Ok(()) } else { Err(tr("Dosya silinemedi, başka bir program kullanıyor olabilir").into()) }
}
/// Puts a file on the clipboard, the way Explorer does.
pub fn copy_file(file: &str) -> Result<(), String> {
    use windows::Win32::{Foundation::HANDLE, System::{DataExchange::*, Memory::*, Ole::CF_HDROP}, UI::Shell::DROPFILES};
    if !Path::new(file).is_file() { return Err(tr("Dosya yerinde yok, taşınmış ya da silinmiş").into()); }
    let names: Vec<u16> = file.encode_utf16().chain([0, 0]).collect();
    unsafe {
        let head = size_of::<DROPFILES>();
        let m = GlobalAlloc(GMEM_MOVEABLE, head + names.len() * 2).map_err(|e| e.message())?;
        let p = GlobalLock(m) as *mut u8;
        (p as *mut DROPFILES).write_unaligned(DROPFILES { pFiles: head as u32, fWide: true.into(), ..Default::default() });
        std::ptr::copy_nonoverlapping(names.as_ptr() as *const u8, p.add(head), names.len() * 2);
        let _ = GlobalUnlock(m);
        OpenClipboard(None).map_err(|_| tr("Pano meşgul, tekrar dene"))?;
        let done = EmptyClipboard().and_then(|_| SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(m.0))));
        let _ = CloseClipboard();
        done.map(|_| ()).map_err(|e| e.message())
    }
}
pub fn front(w: Ptr) { unsafe { ShowWindow(w, 5); SetForegroundWindow(w); } }
pub fn open(dir: &Path) -> Result<(), String> { shell("explore", dir.as_os_str()) }
/// Starts an installer. Windows asks for permission itself.
pub fn run(exe: &Path) -> Result<(), String> { shell("open", exe.as_os_str()) }
/// Only called with our own fixed addresses.
pub fn open_page(url: &'static str) -> Result<(), String> { shell("open", url.as_ref()) }

/// The tray has its own entry for console mode, so this always means the desktop window, also when a console was left behind.
fn show(app: &AppHandle) { let a = app.clone(); std::thread::spawn(move || crate::screens::to_desktop(&a)); }
fn menu<M: tauri::Manager<tauri::Wry>>(app: &M) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    Menu::with_items(app, &[&item("open", tr("Ties Tweaker'ı aç"))?, &item("console", tr("Konsol modu"))?, &item("quit", tr("Çık"))?])
}
/// After the language changed.
pub fn tray_words(app: &AppHandle) { if let (Some(t), Ok(m)) = (app.tray_by_id("main"), menu(app)) { let _ = t.set_menu(Some(m)); } }
pub fn tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = menu(app)?;
    let mut t = TrayIconBuilder::with_id("main").tooltip("Ties Tweaker").menu(&menu).show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() { "quit" => app.exit(0), "console" => { let a = app.clone(); std::thread::spawn(move || crate::screens::console_open(a)); } _ => show(app) })
        .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { show(t.app_handle()) });
    if let Some(i) = app.default_window_icon() { t = t.icon(i.clone()); }
    t.build(app)?;
    Ok(())
}
