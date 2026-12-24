//! The other windows: console mode, the overlay over a game, and the small corner display.
use ties_core::lang::tr;
use crate::{borderless, lock, App, Prefs};
use std::{sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{window::Color, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW};

/// Where test windows go.
pub const FAR: f64 = -6000.0;
/// Every window of ours shares one web engine, so they must all start it the same way.
fn build<'a>(app: &'a AppHandle, label: &str, page: &str, title: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let b = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into())).title(title).additional_browser_args(&args(app)).decorations(false).visible(false);
    match crate::sandbox_web() { Some(d) => b.data_directory(d), None => b }
}
pub fn args(app: &AppHandle) -> String { app.config().app.windows[0].additional_browser_args.clone().unwrap_or_default() + &crate::test_port("TIES_UI_PORT") }
pub fn main(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let b = WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?.additional_browser_args(&args(app));
    let b = match crate::sandbox_web() { Some(d) => b.data_directory(d), None => b };
    if crate::quiet() { b.position(FAR, 0.0).focused(false).skip_taskbar(true) } else { b }.build()
}
pub fn show_main(app: &AppHandle) {
    let Some(w) = app.get_window("main") else { return };
    let _ = w.show();
    if crate::quiet() { return; }
    let _ = w.unminimize();
    // Whatever happened to the window before: it must end up where it can be seen.
    if let Ok(h) = w.hwnd().map(|h| h.0 as windows_sys::Win32::Foundation::HWND) { unsafe {
        if IsWindowVisible(h) == 0 { ShowWindow(h, SW_SHOW); }
        if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); }
        if borderless::off_screen(h) { let _ = w.center(); }
    } }
    let _ = w.set_focus();
}
/// Back to the desktop window from wherever: console mode ends, its full-screen browser goes out of sight (what plays there goes on).
pub fn to_desktop(app: &AppHandle) {
    show_main(app);
    if let Some(c) = console(app) { let _ = c.destroy(); }
    crate::browser::leave_big(app);
}

// ---------- console ----------
pub fn console(app: &AppHandle) -> Option<WebviewWindow> { app.get_webview_window("console") }
#[tauri::command(async)]
pub fn console_open(app: AppHandle) -> Result<(), String> {
    if let Some(w) = console(&app) { let _ = w.unminimize(); let _ = w.show(); return w.set_focus().map_err(|e| e.to_string()); }
    let mut b = build(&app, "console", "console.html", tr("Ties Tweaker Konsol")).background_color(Color(0, 0, 0, 255));
    if crate::quiet() { return b.inner_size(1280.0, 720.0).position(FAR, 0.0).focused(false).skip_taskbar(true).build().map(|_| ()).map_err(|e| e.to_string()); }
    // Opens on the screen the main window is on.
    if let Some(p) = app.get_window("main").and_then(|w| { let s = w.scale_factor().ok()?; Some(w.outer_position().ok()?.to_logical::<f64>(s)) }) { b = b.position(p.x, p.y); }
    b.fullscreen(true).build().map(|_| ()).map_err(|e| e.to_string())
}
/// Called by the page once it is drawn, so no white or half-built screen is ever seen.
#[tauri::command(async)]
pub fn console_ready(app: AppHandle) {
    if let Some(w) = console(&app) { let _ = w.show(); if !crate::quiet() { let _ = w.set_fullscreen(true); let _ = w.set_focus(); } }
    if let Some(m) = app.get_window("main") { let _ = m.hide(); }
}
#[tauri::command(async)]
pub fn console_close(app: AppHandle) { to_desktop(&app); }
/// The page plays its closing animation first when it is on screen.
pub fn console_toggle(app: &AppHandle) {
    match console(app) { Some(w) if w.is_focused().unwrap_or(false) => { let _ = app.emit_to("console", "leave", ()); } _ => { let _ = console_open(app.clone()); } }
}

/// The screen of ours the user is looking at instead of the desktop: the overlay over a game, or console mode.
pub fn on_top(app: &AppHandle) -> Option<tauri::Window> { ["overlay", "console"].iter().filter_map(|l| app.get_window(l)).find(|w| w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false)) }

// ---------- overlay ----------
/// Is the overlay what the user is looking at?
pub fn over(app: &AppHandle) -> bool { app.get_window("overlay").is_some_and(|w| w.is_visible().unwrap_or(false)) }
/// What was in front before the overlay, to hand the keyboard back to it.
static BEFORE: AtomicIsize = AtomicIsize::new(0);
pub fn overlay_toggle(app: &AppHandle) {
    if let Some(w) = app.get_window("overlay") { if w.is_visible().unwrap_or(false) { let _ = app.emit_to("overlay", "leave", ()); return; } }
    let front = unsafe { GetForegroundWindow() };
    BEFORE.store(front as isize, Relaxed);
    if let Some(w) = app.get_window("overlay") { place(app, &w); return; }
    // Built the first time it is asked for: until then it costs nothing.
    let _ = build(app, "overlay", "overlay.html", "Ties Overlay").transparent(true).background_color(Color(0, 0, 0, 0)).shadow(false).always_on_top(true).skip_taskbar(true).resizable(false).build();
}
/// `Window`, not `WebviewWindow`: Tauri no longer finds it by that name while a page is open inside it.
fn place(app: &AppHandle, w: &tauri::Window) {
    if crate::quiet() { let _ = w.set_size(PhysicalSize::new(1920u32, 1080u32)); let _ = w.set_position(PhysicalPosition::new(FAR as i32, 0)); let _ = w.show(); let _ = app.emit_to("overlay", "enter", false); return; }
    let m = borderless::monitor_of(BEFORE.load(Relaxed) as _);
    let _ = w.set_position(PhysicalPosition::new(m.left, m.top));
    let _ = w.set_size(PhysicalSize::new((m.right - m.left) as u32, (m.bottom - m.top) as u32));
    let _ = w.show(); let _ = w.set_always_on_top(true); let _ = w.set_focus();
    if let Some(v) = app.get_webview("overlay") { let _ = v.set_focus(); }
    let _ = app.emit_to("overlay", "enter", borderless::exclusive());
}
/// The overlay's page starts again in another language while nobody asked for the overlay.
static UNASKED: AtomicBool = AtomicBool::new(false);
/// Our other pages start again to speak the new language. The main one does so itself.
pub fn speak(app: &AppHandle) {
    if app.get_window("overlay").is_some_and(|w| !w.is_visible().unwrap_or(false)) { UNASKED.store(true, Relaxed); }
    for l in ["console", "overlay", "hud", "webbar", "popbar"] { if let Some(w) = app.get_webview(l) { let _ = w.eval("location.reload()"); } }
}
#[tauri::command(async)]
pub fn overlay_ready(app: AppHandle) { if UNASKED.swap(false, Relaxed) { return; } if let Some(w) = app.get_window("overlay") { place(&app, &w); } }
#[tauri::command(async)]
pub fn overlay_close(app: AppHandle, keep_focus: bool) {
    let before = BEFORE.load(Relaxed) as windows_sys::Win32::Foundation::HWND;
    if !keep_focus { unsafe { if IsWindow(before) != 0 { SetForegroundWindow(before); } } }
    if let Some(w) = app.get_window("overlay") { let _ = w.hide(); }
}
#[tauri::command(async)]
pub fn overlay_open(app: AppHandle) { overlay_toggle(&app); }

// ---------- corner display ----------
/// A line shown for a moment after a media shortcut, so a press is answered even inside a game.
static SAID: Mutex<Option<(String, Instant)>> = Mutex::new(None);
fn wanted(app: &AppHandle) -> bool { Prefs::load().hud && !lock(&app.state::<App>().live).is_empty() }
pub fn flash(app: &AppHandle, text: &str) {
    *lock(&SAID) = Some((text.chars().take(120).collect(), Instant::now()));
    match app.get_webview_window("hud") {
        Some(w) => { let _ = app.emit_to("hud", "say", text); corner(&w, unsafe { GetForegroundWindow() }); let _ = w.show(); }
        None => small(app, unsafe { GetForegroundWindow() }),
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2600));
        if lock(&SAID).as_ref().is_some_and(|s| s.1.elapsed() < Duration::from_millis(2500)) || wanted(&app) { return; }
        if let Some(w) = app.get_webview_window("hud") { let _ = w.hide(); }
    });
}
fn corner(w: &WebviewWindow, near: windows_sys::Win32::Foundation::HWND) {
    let m = borderless::monitor_of(near);
    let width = w.outer_size().map(|s| s.width as i32).unwrap_or(420);
    let _ = w.set_position(PhysicalPosition::new(m.right - width - 16, m.top + 16));
}
fn small(app: &AppHandle, near: windows_sys::Win32::Foundation::HWND) {
    let Ok(w) = build(app, "hud", "overlay.html#hud", tr("Ties Gösterge")).transparent(true).background_color(Color(0, 0, 0, 0)).shadow(false).always_on_top(true).skip_taskbar(true).focusable(false).focused(false).resizable(false).inner_size(460.0, 84.0).build() else { return };
    let _ = w.set_ignore_cursor_events(true);
    corner(&w, near);
}
// ---------- receipt ----------
/// The receipt waiting to be shown in the corner.
static SLIP: Mutex<Option<u64>> = Mutex::new(None);
/// A small window of its own, bottom right, that never takes the keyboard. It goes away by itself.
pub fn receipt(app: &AppHandle, id: u64) {
    *lock(&SLIP) = Some(id);
    if app.get_webview_window("receipt").is_some() { let _ = app.emit_to("receipt", "next", id); return; }
    let b = build(app, "receipt", "receipt.html", tr("Ties Seans Fişi")).transparent(true).background_color(Color(0, 0, 0, 0)).shadow(false).always_on_top(true).skip_taskbar(true).focused(false).resizable(false).inner_size(380.0, 640.0);
    let _ = if crate::quiet() { b.position(FAR, 0.0) } else { b }.build();
}
/// Called twice: first for the number, then with the height the drawn receipt needs.
#[tauri::command(async)]
pub fn receipt_ready(app: AppHandle, height: Option<f64>) -> Option<u64> {
    if let (Some(w), Some(h)) = (app.get_webview_window("receipt"), height) {
        let _ = w.set_size(tauri::LogicalSize::new(380.0, h.clamp(100.0, 1000.0)));
        if !crate::quiet() {
            let (work, size) = (borderless::work_area(unsafe { GetForegroundWindow() }), { let k = w.scale_factor().unwrap_or(1.0); ((380.0 * k) as i32, (h.clamp(100.0, 1000.0) * k) as i32) });
            let _ = w.set_position(PhysicalPosition::new(work.right - size.0, (work.bottom - size.1).max(work.top)));
        }
        let _ = w.show();
    }
    *lock(&SLIP)
}
#[tauri::command(async)]
pub fn receipt_close(app: AppHandle) { if let Some(w) = app.get_webview_window("receipt") { let _ = w.destroy(); } }
/// "Büyüt" on the small receipt: the page of receipts, in the main window.
#[tauri::command(async)]
pub fn receipt_open(app: AppHandle, id: u64) { let _ = app.emit_to("main", "goto", format!("sessions/{id}")); show_main(&app); receipt_close(app); }

/// On while a game runs and the user wants it. The mouse goes straight through it.
pub fn hud(app: &AppHandle) {
    let pid = lock(&app.state::<App>().live).values().next().map(|g| g.0);
    let want = Prefs::load().hud && pid.is_some();
    match (app.get_webview_window("hud"), want) {
        (Some(w), false) => { let _ = w.destroy(); }
        (None, true) => {
            let Some(game) = pid.and_then(borderless::main_window) else { return };
            small(app, game);
        }
        _ => {}
    }
}
#[tauri::command(async)]
pub fn hud_ready(app: AppHandle) -> Option<String> {
    if let Some(w) = app.get_webview_window("hud") { let _ = w.show(); }
    lock(&SAID).as_ref().filter(|s| s.1.elapsed() < Duration::from_secs(3)).map(|s| s.0.clone())
}
