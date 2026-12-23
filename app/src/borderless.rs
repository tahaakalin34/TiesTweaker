//! Makes a windowed game fill the screen without a frame, so the overlay can sit on top of it. Only the window is changed,
//! from the outside, the way any window manager would. Games with anti-cheat are never touched: the caller filters them.
use windows_sys::Win32::{Foundation::{HWND, LPARAM, RECT}, Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL}, UI::{Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN}, WindowsAndMessaging::*}};

#[derive(PartialEq, Debug, Clone, Copy)]
pub enum Outcome { /** no window yet, try again */ Wait, Done, Already, Refused }

/// The game's biggest visible window.
pub fn main_window(pid: u32) -> Option<HWND> {
    struct Best(u32, HWND, i64);
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> i32 {
        let (b, mut pid, mut r): (&mut Best, u32, RECT) = (&mut *(out as *mut Best), 0, std::mem::zeroed());
        GetWindowThreadProcessId(w, &mut pid);
        if pid == b.0 && IsWindowVisible(w) != 0 && IsIconic(w) == 0 && GetWindow(w, GW_OWNER).is_null() && GetWindowRect(w, &mut r) != 0 {
            let area = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
            if area > b.2 { (b.1, b.2) = (w, area); }
        }
        1
    }
    let mut b = Best(pid, std::ptr::null_mut(), 300 * 200); // splash screens and hidden helpers are smaller
    unsafe { EnumWindows(Some(each), &mut b as *mut _ as LPARAM) };
    (!b.1.is_null()).then_some(b.1)
}
pub fn monitor_of(w: HWND) -> RECT {
    if crate::quiet() { let x = crate::screens::FAR as i32; return RECT { left: x, top: 0, right: x + 1920, bottom: 1080 }; }
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m);
        m.rcMonitor
    }
}
/// Left on a screen that is no longer there.
pub fn off_screen(w: HWND) -> bool { unsafe { MonitorFromWindow(w, MONITOR_DEFAULTTONULL).is_null() } }
/// The part of that screen the taskbar leaves free.
pub fn work_area(w: HWND) -> RECT {
    unsafe {
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..std::mem::zeroed() };
        GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m);
        m.rcWork
    }
}
/// A game in real exclusive full screen: nothing can be drawn over it.
pub fn exclusive() -> bool { let mut s = 0; unsafe { SHQueryUserNotificationState(&mut s) == 0 && s == QUNS_RUNNING_D3D_FULL_SCREEN } }

pub fn apply(pid: u32) -> Outcome {
    let Some(w) = main_window(pid) else { return Outcome::Wait };
    unsafe {
        const FRAME: isize = (WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU) as isize;
        let (style, m, mut r) = (GetWindowLongPtrW(w, GWL_STYLE), monitor_of(w), std::mem::zeroed::<RECT>());
        GetWindowRect(w, &mut r);
        let fills = (r.left, r.top, r.right, r.bottom) == (m.left, m.top, m.right, m.bottom);
        if style & (WS_CAPTION as isize) != WS_CAPTION as isize && fills { return Outcome::Already; }
        SetWindowLongPtrW(w, GWL_STYLE, style & !FRAME);
        SetWindowPos(w, HWND_TOP, m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOZORDER);
        GetWindowRect(w, &mut r);
        if GetWindowLongPtrW(w, GWL_STYLE) & (WS_CAPTION as isize) == WS_CAPTION as isize || (r.left, r.right) != (m.left, m.right) { Outcome::Refused } else { Outcome::Done }
    }
}
