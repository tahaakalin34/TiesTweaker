//! Sites shown by the user's own browser, and their own Discord, inside the frame of the overlay. Edge, Chrome and the like lock their
//! sign-ins to themselves; so instead of asking for a second sign-in, that browser opens the site itself, in a window of its own without
//! tabs, and that window lies behind the hole in our panel. No cookie or password is read.
use ties_core::lang::{tf, tr};
use crate::{accounts, apps, browser, lock, media, outside, Prefs};
use std::{os::windows::process::CommandExt, path::Path, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Manager, Url};
use windows_sys::{w, Win32::{Foundation::{HWND, POINT, RECT}, Graphics::Gdi::{ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, RGN_DIFF}, UI::WindowsAndMessaging::*}};

/// How a borrowed window stood before, to give it back that way.
#[derive(Clone, Copy)]
struct Before { place: WINDOWPLACEMENT, seen: bool }
#[derive(Clone)]
struct Guest { site: String, url: String, by: String, /** 0 = still opening */ window: isize, /** a program the user had already: given back, never closed */ borrowed: Option<Before> }
static ALL: Mutex<Vec<Guest>> = Mutex::new(vec![]);
/// The one in the overlay's frame, and where: in pixels of the screen. None = out of sight.
static FRONT: Mutex<String> = Mutex::new(String::new());
static HOLE: Mutex<(Option<[i32; 4]>, Option<Instant>)> = Mutex::new((None, None));
/// The one that fills the screen in console mode; there the gamepad moves the mouse.
static BIG: AtomicIsize = AtomicIsize::new(0);
/// The window that lies behind the hole now.
static IN: AtomicIsize = AtomicIsize::new(0);

const EXES: &[(&str, &str)] = &[("Microsoft Edge", "msedge.exe"), ("Chrome", "chrome.exe"), ("Brave", "brave.exe"), ("Opera", "opera.exe"), ("Opera GX", "opera.exe"), ("Vivaldi", "vivaldi.exe")];
/// The browser the user linked, when it is one that keeps its sign-ins to itself.
pub fn linked() -> Option<&'static str> { let b = Prefs::load().browser_from; EXES.iter().find(|e| e.0 == b).map(|e| e.0) }
/// Who should show this address: the linked browser's name, or "Discord" for the installed program.
fn host_for(u: &Url) -> Option<(String, String)> {
    let site = media::site_of(u.as_str());
    if site == "Discord" && discord().is_some() { return Some((site, "Discord".into())); }
    accounts::via(&site).map(|b| (site, b.into()))
}
pub fn exe_of(name: &str) -> Option<String> {
    let file = EXES.iter().find(|e| e.0 == name)?.1;
    let fits = |p: &str| Path::new(p).file_name().is_some_and(|n| n.eq_ignore_ascii_case(file)) && (file != "opera.exe" || p.contains("GX") == (name == "Opera GX"));
    if let Some(o) = outside::open().into_iter().find(|o| fits(&o.exe)) { return Some(o.exe); }
    ties_core::programs::app_path(file).filter(|p| fits(p) && Path::new(p).is_file())
}

// ---------- Discord ----------
fn discord() -> Option<Option<isize>> {
    if let Some(w) = outside::of_program(DISCORD).first() { return Some(Some(*w)); }
    if crate::quiet() { return None; }
    static HAVE: Mutex<Option<(bool, Instant)>> = Mutex::new(None);
    let mut h = lock(&HAVE);
    if h.is_none_or(|h| h.1.elapsed().as_secs() > 60) { *h = Some((discord_app().is_some(), Instant::now())); }
    h.is_some_and(|h| h.0).then_some(None)
}
const DISCORD: &[&str] = &["discord.exe", "discordptb.exe", "discordcanary.exe"];
fn discord_app() -> Option<String> { apps::list_apps().ok()?.into_iter().find(|a| a.name == "Discord").map(|a| a.id) }

// ---------- opening ----------
pub fn alive(w: isize) -> bool { w != 0 && unsafe { IsWindow(w as HWND) } != 0 }
fn send(w: isize, msg: u32, l: isize) { unsafe { PostMessageW(w as HWND, msg, w as usize, l); } }
/// A browser's window without tabs carries the address it was made for in its name for the taskbar.
fn made_for(w: isize, host: &str) -> bool { outside::app_id(w).is_some_and(|i| i.contains(host)) }
/// Every browser window without tabs that was made for `host`, seen or not.
fn windows_of(host: &str, had: &[isize]) -> Vec<isize> {
    unsafe extern "system" fn each(w: HWND, out: isize) -> i32 {
        let mut n = [0u16; 40];
        let l = GetClassNameW(w, n.as_mut_ptr(), 40);
        if String::from_utf16_lossy(&n[..l.max(0) as usize]).starts_with("Chrome_WidgetWin") && GetWindow(w, GW_OWNER).is_null() { (*(out as *mut Vec<isize>)).push(w as isize); }
        1
    }
    let mut v: Vec<isize> = vec![];
    unsafe { EnumWindows(Some(each), &mut v as *mut _ as isize); }
    if !host.is_empty() { v.retain(|w| !had.contains(w) && made_for(*w, host)); }
    v
}
/// Lets that browser open `url` in a window of its own and catches it before it is seen: it comes back veiled.
pub fn fetch(by: &str, url: &Url) -> Result<isize, String> {
    let exe = exe_of(by).ok_or_else(|| tf("{0} bulunamadı", &[&by]))?;
    let host = url.host_str().unwrap_or_default().to_string();
    let had = windows_of("", &[]);
    let before = unsafe { GetForegroundWindow() };
    let mut c = std::process::Command::new(&exe);
    // Tests never reach the user's own browser: they bring one with a profile of its own.
    if crate::quiet() { c.arg(format!("--user-data-dir={}", std::env::var("TIES_EDGE_PROFILE").map_err(|_| tr("Testler tarayıcı açmaz"))?)).args(["--no-first-run", "--mute-audio", "--disable-features=CalculateNativeWinOcclusion"]); }
    c.arg(format!("--app={url}")).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(4));
        let Some(w) = windows_of(&host, &had).first().copied() else { continue };
        // The browser shows its window a moment after making it, and may set its style again then.
        let shown = Instant::now() + Duration::from_millis(900);
        let mut seen = false;
        while Instant::now() < shown {
            veil(w); hush(w);
            seen |= unsafe { IsWindowVisible(w as HWND) } != 0;
            if seen && unsafe { GetForegroundWindow() } == w as HWND && !crate::quiet() { unsafe { SetForegroundWindow(before); } }
            std::thread::sleep(Duration::from_millis(if seen { 25 } else { 3 }));
        }
        return Ok(w);
    }
    Err(tf("{0} bu sayfayı açmadı", &[&by]))
}
fn is_veiled(w: isize) -> bool { unsafe { GetWindowLongPtrW(w as HWND, GWL_EXSTYLE) as u32 & VEIL == VEIL } }
const VEIL: u32 = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
/// Cannot be seen, clicked or found in the taskbar, but the browser goes on drawing it: a hidden window's page would stand still.
pub fn veil(w: isize) {
    unsafe {
        let (h, is) = (w as HWND, GetWindowLongPtrW(w as HWND, GWL_EXSTYLE) as u32);
        SetPropW(h, w!("TiesGuest"), 1 as _);
        if is & VEIL == VEIL && is & WS_EX_APPWINDOW == 0 { let (mut a, mut f) = (255u8, 0u32); if GetLayeredWindowAttributes(h, std::ptr::null_mut(), &mut a, &mut f) != 0 && a == 0 { return; } }
        let seen = IsWindowVisible(h) != 0;
        SetWindowLongPtrW(h, GWL_EXSTYLE, ((is | VEIL) & !WS_EX_APPWINDOW) as isize);
        SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
        // The taskbar only notices when a window goes and comes back.
        if seen { ShowWindow(h, SW_HIDE); ShowWindow(h, SW_SHOWNOACTIVATE); }
    }
}
/// The browser's own bubbles ("Translate this page?") belong to its window and must not be seen without it.
pub fn hush(w: isize) {
    unsafe extern "system" fn each(c: HWND, w: isize) -> i32 { if GetWindow(c, GW_OWNER) as isize == w && IsWindowVisible(c) != 0 { ShowWindow(c, SW_HIDE); } 1 }
    unsafe { EnumWindows(Some(each), w); }
}
/// To be seen again: in our panel (`ours`, not in the taskbar), or as a window like any other.
fn unveil(w: isize, ours: bool) {
    unsafe {
        let (h, is) = (w as HWND, GetWindowLongPtrW(w as HWND, GWL_EXSTYLE) as u32);
        let want = if ours { (is | WS_EX_TOOLWINDOW) & !(WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_APPWINDOW) } else { is & !VEIL };
        if is == want { return; }
        if !ours { ShowWindow(h, SW_HIDE); }
        SetWindowLongPtrW(h, GWL_EXSTYLE, want as isize);
        SetWindowPos(h, std::ptr::null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}
/// Windows a crashed run left behind, unseen: they carry our mark.
pub fn sweep() { for w in windows_of("", &[]) { if !unsafe { GetPropW(w as HWND, w!("TiesGuest")) }.is_null() { send(w, WM_CLOSE, 0); } } }
fn borrow() -> Result<(isize, Before), String> {
    let mut w = discord().flatten();
    let seen = w.is_some();
    if w.is_none() {
        apps::launch_app(discord_app().ok_or(tr("Discord bulunamadı"))?)?;
        let end = Instant::now() + Duration::from_secs(30); // it may update itself first
        while w.is_none() && Instant::now() < end { std::thread::sleep(Duration::from_millis(200)); w = outside::of_program(DISCORD).first().copied(); }
    }
    let w = w.ok_or(tr("Discord açılmadı"))?;
    let mut place: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
    unsafe { GetWindowPlacement(w as HWND, &mut place); }
    Ok((w, Before { place, seen }))
}
fn put(g: Guest) { let mut a = lock(&ALL); a.retain(|x| x.site != g.site); a.push(g); }
fn get(site: &str) -> Option<Guest> { lock(&ALL).iter().find(|g| g.site == site).cloned() }
fn drop_site(site: &str) { lock(&ALL).retain(|g| g.site != site); let mut f = lock(&FRONT); if *f == site { f.clear(); } }
/// The window for this address: the one that is there, or a new one.
fn window_for(site: &str, by: &str, u: &Url) -> Result<Guest, String> {
    let old = get(site).filter(|g| alive(g.window));
    if let Some(g) = &old { if by == "Discord" || site == "Spotify" || (u.path() == "/" && u.query().is_none()) || g.url == u.as_str() { return Ok(g.clone()); } }
    put(Guest { site: site.into(), url: u.to_string(), by: by.into(), window: 0, borrowed: None });
    let made = if by == "Discord" { borrow().map(|(w, b)| (w, Some(b))) } else { fetch(by, u).map(|w| (w, None)) };
    match made {
        Ok((window, borrowed)) => {
            if let Some(o) = old { send(o.window, WM_CLOSE, 0); }
            let g = Guest { site: site.into(), url: u.to_string(), by: by.into(), window, borrowed };
            put(g.clone());
            Ok(g)
        }
        Err(e) => { drop_site(site); if let Some(o) = old { put(o); } Err(e) }
    }
}
/// Shows an address in the overlay's frame. False = not ours, the built-in browser does it.
pub fn dock(app: &AppHandle, u: &Url) -> Result<bool, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let Some((site, by)) = host_for(u) else { return Ok(false) };
    let _one = lock(&ONE);
    leave(app, &site);
    if get(&site).is_none_or(|g| !alive(g.window)) { put(Guest { site: site.clone(), url: u.to_string(), by: by.clone(), window: 0, borrowed: None }); }
    *lock(&FRONT) = site.clone();
    browser::tell(app);
    if let Err(e) = window_for(&site, &by, u) {
        drop_site(&site);
        // A browser that cannot do this: the page still opens, in ours.
        if by == "Discord" { browser::tell(app); return Err(e); }
        eprintln!("{e}");
        return Ok(false);
    }
    BIG.store(0, Relaxed);
    lay(app); keep(app); browser::tell(app);
    Ok(true)
}
/// Opens an address as an ordinary window of that browser, or filling the screen in console mode.
pub fn free(app: &AppHandle, u: &Url, big: bool) -> Result<bool, String> {
    let Some((site, by)) = host_for(u) else { return Ok(false) };
    let g = match window_for(&site, &by, u) { Ok(g) => g, Err(e) => { eprintln!("{e}"); return Ok(false); } };
    { let mut f = lock(&FRONT); if *f == site { f.clear(); } }
    loose(g.window); if g.borrowed.is_none() { unveil(g.window, false); }
    unsafe { ShowWindow(g.window as HWND, if crate::quiet() { SW_SHOWNOACTIVATE } else if big { SW_SHOWMAXIMIZED } else { SW_SHOWNORMAL }); if !crate::quiet() { SetForegroundWindow(g.window as HWND); } }
    BIG.store(if big { g.window } else { 0 }, Relaxed);
    keep(app); browser::tell(app);
    Ok(true)
}

// ---------- the frame ----------
pub fn state() -> Option<browser::Dock> {
    let f = lock(&FRONT).clone();
    get(&f).map(|g| browser::Dock::guest(&g.site, &g.url, &g.by, g.window == 0))
}
/// Whether the frame holds a guest at all; then `place` belongs to it.
pub fn front() -> bool { !lock(&FRONT).is_empty() }
/// Where the overlay's page wants it, in that page's own units. No size = out of sight.
pub fn place(app: &AppHandle, x: f64, y: f64, w: f64, h: f64) {
    let hole = (w >= 40.0 && h >= 40.0 && [x, y, w, h].iter().all(|n| n.is_finite())).then(|| {
        let win = app.get_window("overlay")?;
        let (k, mut p) = (win.scale_factor().ok()?, POINT { x: 0, y: 0 });
        unsafe { ClientToScreen(win.hwnd().ok()?.0 as HWND, &mut p); }
        let n = |v: f64| (v * k).round() as i32;
        Some([p.x + n(x), p.y + n(y), n(w), n(h)])
    }).flatten();
    *lock(&HOLE) = (hole, hole.is_none().then(Instant::now));
    lay(app);
}
/// Where the page itself is inside a browser's window, without title bar and edges: left, top, right, bottom.
fn inner(w: isize) -> [i32; 4] {
    unsafe extern "system" fn each(c: HWND, out: isize) -> i32 {
        let mut n = [0u16; 40];
        let l = GetClassNameW(c, n.as_mut_ptr(), 40);
        if String::from_utf16_lossy(&n[..l.max(0) as usize]) != "Chrome_RenderWidgetHostHWND" { return 1; }
        // The largest is the page; it may call itself hidden while the browser draws it.
        let (mut r, big): (RECT, &mut RECT) = (std::mem::zeroed(), &mut *(out as *mut RECT));
        GetWindowRect(c, &mut r);
        if (r.right - r.left) * (r.bottom - r.top) > (big.right - big.left) * (big.bottom - big.top) { *big = r; }
        1
    }
    unsafe {
        let (mut c, mut o): (RECT, RECT) = std::mem::zeroed();
        EnumChildWindows(w as HWND, Some(each), &mut c as *mut _ as isize);
        GetWindowRect(w as HWND, &mut o);
        let e = [c.left - o.left, c.top - o.top, o.right - c.right, o.bottom - c.bottom];
        // Nothing found, or a page that has not grown to its size yet.
        if c.right <= c.left || e.iter().any(|n| !(-3..=160).contains(n)) { [0; 4] } else { e.map(|n| n.max(0)) }
    }
}
/// The hole in the overlay: there the mouse reaches what lies behind it. None = whole again.
fn pierce(over: isize, hole: Option<[i32; 4]>) {
    static WAS: Mutex<(isize, Option<[i32; 4]>)> = Mutex::new((0, None));
    let mut was = lock(&WAS);
    if *was == (over, hole) { return; }
    *was = (over, hole);
    unsafe {
        let Some([x, y, w, h]) = hole else { SetWindowRgn(over as HWND, std::ptr::null_mut(), 1); return };
        let mut r: RECT = std::mem::zeroed();
        GetWindowRect(over as HWND, &mut r);
        let (all, cut) = (CreateRectRgn(0, 0, r.right - r.left, r.bottom - r.top), CreateRectRgn(x - r.left, y - r.top, x - r.left + w, y - r.top + h));
        CombineRgn(all, all, cut, RGN_DIFF);
        DeleteObject(cut);
        SetWindowRgn(over as HWND, all, 1); // the system keeps it
    }
}
fn overlay(app: &AppHandle) -> Option<isize> { app.get_window("overlay").and_then(|o| o.hwnd().ok()).map(|h| h.0 as isize) }
/// Is `w` above `over`? A click brings it up.
fn above(w: isize, over: isize) -> bool { let mut n = over as HWND; for _ in 0..400 { n = unsafe { GetWindow(n, GW_HWNDPREV) }; if n.is_null() { return false; } if n as isize == w { return true; } } false }
/// Lays the window behind the hole in the panel, so its title bar is under the panel, or puts it out of sight.
fn lay(app: &AppHandle) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let over = overlay(app);
    let (g, hole) = (get(&lock(&FRONT).clone()).filter(|g| alive(g.window)), lock(&HOLE).0);
    let (Some(g), Some([x, y, wide, high]), Some(over)) = (&g, hole, over) else {
        if let Some(o) = over { pierce(o, None); }
        let w = IN.load(Relaxed);
        if alive(w) && g.is_some_and(|g| g.window == w) { unsafe { if IsWindowVisible(w as HWND) != 0 { ShowWindow(w as HWND, SW_HIDE); } } }
        return;
    };
    let w = g.window as HWND;
    unsafe {
        if IN.swap(g.window, Relaxed) != g.window && g.borrowed.is_some() {
            // It may have been moved since: it goes back to where it is now.
            let mut p: WINDOWPLACEMENT = std::mem::zeroed(); p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            if GetWindowPlacement(w, &mut p) != 0 { if let Some(b) = lock(&ALL).iter_mut().find(|x| x.site == g.site).and_then(|x| x.borrowed.as_mut()) { b.place = p; } }
        }
        if IsIconic(w) != 0 || IsZoomed(w) != 0 { ShowWindow(w, SW_SHOWNOACTIVATE); }
        for _ in 0..2 {
            let e = if g.borrowed.is_some() { [0; 4] } else { inner(g.window) };
            let want = [x - e[0], y - e[1], x + wide + e[2], y + high + e[3]];
            let mut is: RECT = std::mem::zeroed();
            GetWindowRect(w, &mut is);
            let moved = [is.left, is.top, is.right, is.bottom] != want;
            // Programs have a smallest size; without asking them, they take the panel's.
            if moved || IsWindowVisible(w) == 0 || above(g.window, over) || GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST == 0 { SetWindowPos(w, over as HWND, want[0], want[1], want[2] - want[0], want[3] - want[1], SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSENDCHANGING); }
            if !moved { break; }
        }
        if g.borrowed.is_none() { unveil(g.window, true); }
    }
    pierce(over, hole);
}
/// An ordinary window again: on its own, no longer on top.
fn loose(w: isize) { let _ = IN.compare_exchange(w, 0, Relaxed, Relaxed); unsafe { if GetWindowLongPtrW(w as HWND, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0 { SetWindowPos(w as HWND, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
/// Out of the user's way without losing it: a borrowed window goes back to where it was, a browser's plays on unseen.
fn rest(g: &Guest) {
    if !alive(g.window) || (IN.load(Relaxed) != g.window && g.borrowed.is_some()) { return; }
    unsafe {
        let w = g.window as HWND;
        ShowWindow(w, SW_HIDE); loose(g.window);
        let Some(b) = g.borrowed else { return };
        let mut p = b.place;
        p.showCmd = match p.showCmd as i32 { SW_SHOWMINIMIZED => SW_SHOWMINNOACTIVE, SW_SHOWMAXIMIZED => SW_SHOWMAXIMIZED, _ => SW_SHOWNOACTIVATE } as u32;
        if !b.seen { p.showCmd = SW_SHOWMINNOACTIVE as u32; }
        SetWindowPlacement(w, &p);
        // Behind everything: it must not come up over the game.
        SetWindowPos(w, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}
/// A page that runs unseen for the panel's own player; looked after like the others.
pub fn unseen(site: &str, url: &Url, by: &str, window: isize) { put(Guest { site: site.into(), url: url.to_string(), by: by.into(), window, borrowed: None }); }
/// Another browser was picked, or none: the page with the old one's account goes.
pub fn forget_unseen() { if let Some((w, _)) = unseen_window("Spotify") { send(w, WM_CLOSE, 0); drop_site("Spotify"); } }
pub fn unseen_window(site: &str) -> Option<(isize, String)> { get(site).filter(|g| alive(g.window)).map(|g| (g.window, g.by)) }
/// Something else takes the frame. Music and Discord go on, a video is closed: two at once is only noise.
pub fn leave(app: &AppHandle, next: &str) {
    let f = std::mem::take(&mut *lock(&FRONT));
    if f.is_empty() || f == next { return; }
    let Some(g) = get(&f) else { return };
    if g.borrowed.is_some() || f == "Spotify" { rest(&g); } else { if alive(g.window) { send(g.window, WM_CLOSE, 0); } drop_site(&f); }
    lay(app);
}
pub fn act(app: &AppHandle, action: &str) -> Result<(), String> {
    let g = get(&lock(&FRONT).clone()).ok_or(tr("Bu sayfa kapanmış"))?;
    match action {
        "close" => { lock(&FRONT).clear(); if g.borrowed.is_some() { rest(&g); } else if alive(g.window) { send(g.window, WM_CLOSE, 0); } drop_site(&g.site); }
        "back" => back_in(g.window),
        // The whole window, with its own title bar, for the user to move about.
        "window" => { lock(&FRONT).clear(); rest(&g); if alive(g.window) { if g.borrowed.is_none() { unveil(g.window, false); } unsafe { ShowWindow(g.window as HWND, SW_SHOWNOACTIVATE); if !crate::quiet() { SetForegroundWindow(g.window as HWND); } } } if g.borrowed.is_some() { drop_site(&g.site); } }
        _ => return Err(tr("Geçersiz istek").into()),
    }
    lay(app); // the panel is whole again at once: clicks must not fall through it
    browser::tell(app);
    Ok(())
}
/// The small window over a game: here the browser's own window, on top in its corner, with its own bar to move and close it.
pub fn corner(app: &AppHandle, m: RECT, k: f64) -> Result<(), String> {
    let g = get(&lock(&FRONT).clone()).filter(|g| alive(g.window)).ok_or(tr("Bu sayfa kapanmış"))?;
    lock(&FRONT).clear();
    let p = Prefs::load();
    let (w, h, gap) = ((p.pop_width as f64 * k) as i32, (p.pop_width as f64 * k * 9.0 / 16.0) as i32 + (40.0 * k) as i32, (16.0 * k) as i32);
    let (x, y) = (if p.pop_corner.ends_with('l') { m.left + gap } else { m.right - w - gap }, if p.pop_corner.starts_with('t') { m.top + gap } else { m.bottom - h - gap });
    loose(g.window); unveil(g.window, true);
    unsafe { SetWindowPos(g.window as HWND, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
    lay(app); // the panel is whole again at once: clicks must not fall through it
    browser::tell(app);
    Ok(())
}
fn back_in(w: isize) { send(w, WM_APPCOMMAND, 1 << 16); }

// ---------- console mode ----------
pub fn driven() -> bool { let b = BIG.load(Relaxed); b != 0 && unsafe { GetForegroundWindow() } as isize == b }
/// True = the gamepad's button was for the guest.
pub fn big_back() -> bool { let d = driven(); if d { back_in(BIG.load(Relaxed)); } d }
pub fn big_hide() { let b = BIG.swap(0, Relaxed); if alive(b) { unsafe { ShowWindow(b as HWND, SW_HIDE); } } }

// ---------- looking after them ----------
/// The site behind a song that plays in one of these windows: they have no tabs to look it up in.
pub fn site_of_title(title: &str) -> Option<&'static str> {
    let g = lock(&ALL).clone();
    let s = g.into_iter().filter(|g| g.borrowed.is_none() && alive(g.window)).find(|g| { let mut b = [0u16; 400]; let n = unsafe { GetWindowTextW(g.window as HWND, b.as_mut_ptr(), 400) }; !title.is_empty() && String::from_utf16_lossy(&b[..n.max(0) as usize]).contains(title) })?.site;
    accounts::name(&s)
}
pub fn is_guest(w: isize) -> bool { lock(&ALL).iter().any(|g| g.window == w) }
/// The browser may move or redraw its window by itself, and the user may close it. Runs only while there is one.
pub fn look_after(app: &AppHandle) { keep(app); }
fn keep(app: &AppHandle) {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(true, Relaxed) { return; }
    let app = app.clone();
    std::thread::spawn(move || loop {
        if let Some((w, _)) = unseen_window("Spotify") { if is_veiled(w) { hush(w); } }
        // A click brings the window up, over the panel's edge: that is put right before it is noticed.
        for _ in 0..8 { std::thread::sleep(Duration::from_millis(25)); let (w, o) = (IN.load(Relaxed), overlay(&app).unwrap_or(0)); if w != 0 && o != 0 && lock(&HOLE).0.is_some() && above(w, o) { lay(&app); } }
        let gone: Vec<String> = lock(&ALL).iter().filter(|g| g.window != 0 && !alive(g.window)).map(|g| g.site.clone()).collect();
        for s in &gone { drop_site(s); }
        crate::spot::tidy();
        if !gone.is_empty() { lay(&app); browser::tell(&app); }
        if lock(&ALL).is_empty() { ON.store(false, Relaxed); if lock(&ALL).is_empty() || ON.swap(true, Relaxed) { return; } }
        let since = { let h = lock(&HOLE); if h.0.is_some() { None } else { h.1 } };
        // The overlay has been closed for a moment, not just moving: no window stays hidden, whatever happens to this program.
        if since.is_some_and(|t| t.elapsed() > Duration::from_millis(1200)) { if let Some(g) = get(&lock(&FRONT).clone()) { rest(&g); } } else { lay(&app); }
    });
}
/// This program ends: borrowed windows go back, ours close.
pub fn quit() {
    for g in std::mem::take(&mut *lock(&ALL)) { if g.borrowed.is_some() { rest(&g); } else if alive(g.window) { send(g.window, WM_CLOSE, 0); } }
}
