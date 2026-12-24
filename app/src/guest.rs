//! Sites shown by the user's own browser, and their own Discord, inside the frame of the overlay. Edge, Chrome and the like lock their
//! sign-ins to themselves; so instead of asking for a second sign-in, that browser opens the site itself, in a window of its own without
//! tabs, and that window is laid over the hole in our frame. No cookie, password or page content is read: we only move a window.
use ties_core::lang::{tf, tr};
use crate::{accounts, apps, browser, lock, media, outside, Prefs};
use std::{os::windows::process::CommandExt, path::Path, sync::{atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Manager, Url};
use windows_sys::Win32::{Foundation::{HWND, POINT, RECT}, Graphics::Gdi::{ClientToScreen, CreateRectRgn, GetWindowRgnBox, SetWindowRgn}, UI::WindowsAndMessaging::*};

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

const EXES: &[(&str, &str)] = &[("Microsoft Edge", "msedge.exe"), ("Chrome", "chrome.exe"), ("Brave", "brave.exe"), ("Opera", "opera.exe"), ("Opera GX", "opera.exe"), ("Vivaldi", "vivaldi.exe")];
/// The browser the user linked, when it is one that keeps its sign-ins to itself.
pub fn linked() -> Option<&'static str> { let b = Prefs::load().browser_from; EXES.iter().find(|e| e.0 == b).map(|e| e.0) }
/// Who should show this address: the linked browser's name, or "Discord" for the installed program.
fn host_for(u: &Url) -> Option<(String, String)> {
    let site = media::site_of(u.as_str());
    if site == "Discord" && discord().is_some() { return Some((site, "Discord".into())); }
    accounts::via(&site).map(|b| (site, b.into()))
}
fn exe_of(name: &str) -> Option<String> {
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
fn alive(w: isize) -> bool { w != 0 && unsafe { IsWindow(w as HWND) } != 0 }
fn send(w: isize, msg: u32, l: isize) { unsafe { PostMessageW(w as HWND, msg, w as usize, l); } }
/// A browser's window without tabs carries the address it was made for in its name for the taskbar.
fn made_for(w: isize, host: &str) -> bool { outside::app_id(w).is_some_and(|i| i.contains(host)) }
/// Lets that browser open `url` in a window of its own and waits for it.
fn fetch(by: &str, url: &Url) -> Result<isize, String> {
    let exe = exe_of(by).ok_or_else(|| tf("{0} bulunamadı", &[&by]))?;
    let host = url.host_str().unwrap_or_default().to_string();
    let had: Vec<isize> = outside::open().iter().map(|o| o.window).collect();
    let mut c = std::process::Command::new(&exe);
    // Tests never reach the user's own browser: they bring one with a profile of its own.
    if crate::quiet() { c.arg(format!("--user-data-dir={}", std::env::var("TIES_EDGE_PROFILE").map_err(|_| tr("Testler tarayıcı açmaz"))?)).args(["--no-first-run", "--mute-audio", "--disable-features=CalculateNativeWinOcclusion"]); }
    c.arg(format!("--app={url}")).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    let end = Instant::now() + Duration::from_secs(12);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(60));
        if let Some(o) = outside::open().into_iter().find(|o| !had.contains(&o.window) && made_for(o.window, &host)) { return Ok(o.window); }
    }
    #[cfg(debug_assertions)] for o in outside::open() { eprintln!("WIN {} {:?} {}", o.window, outside::app_id(o.window), o.exe); }
    Err(tf("{0} bu sayfayı açmadı", &[&by]))
}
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
    leave(&site);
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
    loose(g.window);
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
/// Lays the window over the hole: above the overlay, cut to the page, or out of sight.
fn lay(app: &AppHandle) {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let Some(g) = get(&lock(&FRONT).clone()).filter(|g| alive(g.window)) else { return };
    let (w, hole) = (g.window as HWND, lock(&HOLE).0);
    let Some([x, y, wide, high]) = hole else { unsafe { if IsWindowVisible(w) != 0 && IsIconic(w) == 0 && (owner(g.window) != 0 || g.borrowed.is_none()) { ShowWindow(w, SW_HIDE); } } return };
    let Some(over) = app.get_window("overlay").and_then(|o| o.hwnd().ok()).map(|h| h.0 as isize) else { return };
    unsafe {
        // A window that belongs to the overlay always stays above it, whichever of the two is clicked.
        if owner(g.window) != over {
            // It may have been moved since: it goes back to where it is now.
            if g.borrowed.is_some() { let mut p: WINDOWPLACEMENT = std::mem::zeroed(); p.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32; if GetWindowPlacement(w, &mut p) != 0 { if let Some(b) = lock(&ALL).iter_mut().find(|x| x.site == g.site).and_then(|x| x.borrowed.as_mut()) { b.place = p; } } }
            SetWindowLongPtrW(w, GWLP_HWNDPARENT, over);
        }
        if IsIconic(w) != 0 || IsZoomed(w) != 0 { ShowWindow(w, SW_SHOWNOACTIVATE); }
        for _ in 0..2 {
            let e = if g.borrowed.is_some() { [0; 4] } else { inner(g.window) };
            let want = RECT { left: x - e[0], top: y - e[1], right: x + wide + e[2], bottom: y + high + e[3] };
            let mut is: RECT = std::mem::zeroed();
            GetWindowRect(w, &mut is);
            let moved = [is.left, is.top, is.right, is.bottom] != [want.left, want.top, want.right, want.bottom];
            if moved || IsWindowVisible(w) == 0 { SetWindowPos(w, HWND_TOPMOST, want.left, want.top, want.right - want.left, want.bottom - want.top, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
            let mut cut: RECT = std::mem::zeroed();
            let has = GetWindowRgnBox(w, &mut cut) != 0;
            if !has || [cut.left, cut.top, cut.right, cut.bottom] != [e[0], e[1], e[0] + wide, e[1] + high] { SetWindowRgn(w, CreateRectRgn(e[0], e[1], e[0] + wide, e[1] + high), 1); }
            if !moved { break; }
        }
    }
}
fn owner(w: isize) -> isize { unsafe { GetWindow(w as HWND, GW_OWNER) as isize } }
/// An ordinary window again: whole, on its own, no longer on top.
fn loose(w: isize) { if owner(w) != 0 || has_cut(w) { unsafe { SetWindowLongPtrW(w as HWND, GWLP_HWNDPARENT, 0); SetWindowRgn(w as HWND, std::ptr::null_mut(), 1); SetWindowPos(w as HWND, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
fn has_cut(w: isize) -> bool { unsafe { let mut r: RECT = std::mem::zeroed(); GetWindowRgnBox(w as HWND, &mut r) != 0 } }
/// Out of the user's way without losing it: a borrowed window goes back to where it was, a browser's waits in the taskbar and plays on.
fn rest(g: &Guest) {
    if !alive(g.window) || (owner(g.window) == 0 && (g.borrowed.is_some() || unsafe { IsWindowVisible(g.window as HWND) } != 0)) { return; }
    unsafe {
        let w = g.window as HWND;
        ShowWindow(w, SW_HIDE); loose(g.window);
        match g.borrowed {
            Some(b) => {
                let mut p = b.place;
                p.showCmd = match p.showCmd as i32 { SW_SHOWMINIMIZED => SW_SHOWMINNOACTIVE, SW_SHOWMAXIMIZED => SW_SHOWMAXIMIZED, _ => SW_SHOWNOACTIVATE } as u32;
                if !b.seen { p.showCmd = SW_SHOWMINNOACTIVE as u32; }
                SetWindowPlacement(w, &p);
            }
            None => { ShowWindow(w, SW_SHOWMINNOACTIVE); }
        }
        // Behind everything: it must not come up over the game.
        SetWindowPos(w, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}
/// Something else takes the frame. Music and Discord go on, a video is closed: two at once is only noise.
pub fn leave(next: &str) {
    let f = std::mem::take(&mut *lock(&FRONT));
    if f.is_empty() || f == next { return; }
    let Some(g) = get(&f) else { return };
    if g.borrowed.is_some() || f == "Spotify" { rest(&g); } else { if alive(g.window) { send(g.window, WM_CLOSE, 0); } drop_site(&f); }
}
pub fn act(app: &AppHandle, action: &str) -> Result<(), String> {
    let g = get(&lock(&FRONT).clone()).ok_or(tr("Bu sayfa kapanmış"))?;
    match action {
        "close" => { lock(&FRONT).clear(); if g.borrowed.is_some() { rest(&g); } else if alive(g.window) { send(g.window, WM_CLOSE, 0); } drop_site(&g.site); }
        "back" => back_in(g.window),
        // The whole window, with its own title bar, for the user to move about.
        "window" => { lock(&FRONT).clear(); rest(&g); if alive(g.window) { unsafe { ShowWindow(g.window as HWND, SW_SHOWNOACTIVATE); if !crate::quiet() { SetForegroundWindow(g.window as HWND); } } } if g.borrowed.is_some() { drop_site(&g.site); } }
        _ => return Err(tr("Geçersiz istek").into()),
    }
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
    loose(g.window);
    unsafe { SetWindowPos(g.window as HWND, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
    browser::tell(app);
    Ok(())
}
fn back_in(w: isize) { send(w, WM_APPCOMMAND, 1 << 16); }

// ---------- console mode ----------
pub fn driven() -> bool { let b = BIG.load(Relaxed); b != 0 && unsafe { GetForegroundWindow() } as isize == b }
/// True = the gamepad's button was for the guest.
pub fn big_back() -> bool { let d = driven(); if d { back_in(BIG.load(Relaxed)); } d }
pub fn big_hide() { let b = BIG.swap(0, Relaxed); if alive(b) { unsafe { ShowWindow(b as HWND, SW_SHOWMINNOACTIVE); } } }

// ---------- looking after them ----------
/// The site behind a song that plays in one of these windows: they have no tabs to look it up in.
pub fn site_of_title(title: &str) -> Option<&'static str> {
    let g = lock(&ALL).clone();
    let s = g.into_iter().filter(|g| g.borrowed.is_none() && alive(g.window)).find(|g| { let mut b = [0u16; 400]; let n = unsafe { GetWindowTextW(g.window as HWND, b.as_mut_ptr(), 400) }; !title.is_empty() && String::from_utf16_lossy(&b[..n.max(0) as usize]).contains(title) })?.site;
    accounts::name(&s)
}
pub fn is_guest(w: isize) -> bool { lock(&ALL).iter().any(|g| g.window == w) }
/// The browser may move or redraw its window by itself, and the user may close it. Runs only while there is one.
fn keep(app: &AppHandle) {
    static ON: AtomicBool = AtomicBool::new(false);
    if ON.swap(true, Relaxed) { return; }
    let app = app.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(200));
        let gone: Vec<String> = lock(&ALL).iter().filter(|g| g.window != 0 && !alive(g.window)).map(|g| g.site.clone()).collect();
        for s in &gone { drop_site(s); }
        if !gone.is_empty() { browser::tell(&app); }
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
