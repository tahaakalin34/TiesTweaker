//! The built-in browser: our own bar on top, web pages below, each tab its own web view. Pages live in their own profile and
//! can never call the app (see `main.rs`, which refuses every call that does not come from our own pages).
//! Ads are blocked by uBlock Origin Lite, taken unmodified from its official releases and checked against the published hash.
use ties_core::lang::tr;
use crate::{base, lock, Prefs};
use serde::Serialize;
use std::{fs, os::windows::process::CommandExt, path::PathBuf, process::Command, sync::{atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::Relaxed}, Mutex}};
use tauri::{webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder}, window::{Color, WindowBuilder}, AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, Url, WebviewUrl, Window};
use webview2_com::{BrowserExtensionEnableCompletedHandler, ContainsFullScreenElementChangedEventHandler, Microsoft::Web::WebView2::Win32::*, ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler};
use windows::core::Interface;
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

#[derive(Serialize, Clone)]
pub struct Tab { label: String, title: String, url: String, loading: bool, /** opened without the blocker */ plain: bool }
#[derive(Default)]
pub struct Web {
    tabs: Mutex<Vec<Tab>>, active: Mutex<String>, next: AtomicU32,
    /// A video fills the screen: hide the bar.
    full: AtomicBool,
    /// Opened from console mode: full screen, bigger bar, gamepad moves the mouse.
    big: AtomicBool, hwnd: std::sync::atomic::AtomicIsize,
    blocker: Mutex<String>, opening: Mutex<()>,
    /// The tab shown in the player at the side of the main window, and whether its video fills that place.
    docked: Mutex<String>, filled: AtomicBool,
    /// That video has the whole screen: the main window is full screen and the page gives it all the room.
    wide: AtomicBool,
    /// That place is in the overlay over a game, not at the side of the main window. And how wide it is there.
    over: AtomicBool, room: AtomicU32,
    /// The theme's colours, for pages shown in the overlay.
    paint: Mutex<String>,
    /// The tab in the small window over a game, whether its video fills it, and whether the mouse is over it.
    popped: Mutex<String>, pop_filled: AtomicBool, pop_mouse: AtomicBool,
}
impl Web { pub fn driven(&self) -> bool { crate::guest::driven() || self.big.load(Relaxed) && self.hwnd.load(Relaxed) != 0 && unsafe { GetForegroundWindow() } as isize == self.hwnd.load(Relaxed) } }

#[derive(Serialize, Clone)]
pub struct View { tabs: Vec<Tab>, active: String, big: bool, block: bool, /** empty = ready, otherwise what is happening */ blocker: String }
fn view(app: &AppHandle) -> View {
    let w = app.state::<Web>();
    let away = [lock(&w.docked).clone(), lock(&w.popped).clone()];
    let v = View { tabs: lock(&w.tabs).iter().filter(|t| !away.contains(&t.label)).cloned().collect(), active: lock(&w.active).clone(), big: w.big.load(Relaxed), block: Prefs::load().block_ads, blocker: lock(&w.blocker).clone() };
    v
}
pub fn tell(app: &AppHandle) { let _ = app.emit_to("webbar", "web", view(app)); let _ = app.emit("dock", dock_state(app.clone())); let _ = app.emit("pop", pop_state(app.clone())); }
#[tauri::command(async)]
pub fn web_state(app: AppHandle) -> View { view(&app) }

/// What was typed: an address if it looks like one, otherwise a search.
pub fn address(text: &str) -> Option<Url> {
    let t = text.trim();
    if t.is_empty() { return None; }
    let web = |u: Url| (["http", "https"].contains(&u.scheme()) && u.host_str().is_some_and(|h| !h.ends_with("tauri.localhost"))).then_some(u);
    if t.starts_with("http://") || t.starts_with("https://") { return Url::parse(t).ok().and_then(web); }
    if !t.contains(char::is_whitespace) && t.contains('.') && !t.ends_with('.') { if let Some(u) = Url::parse(&format!("https://{t}")).ok().and_then(web) { return Some(u); } }
    Url::parse_with_params("https://duckduckgo.com/", [("q", t)]).ok()
}
/// Spotify closes accounts that block its ads, so its pages always open without the blocker.
fn plain(u: &Url) -> bool { u.host_str().is_some_and(|h| h == "spotify.com" || h.ends_with(".spotify.com")) }

const BAR: f64 = 82.0;
fn layout(app: &AppHandle) {
    let (Some(win), w) = (app.get_window("web"), app.state::<Web>()) else { return };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else { return };
    let s = size.to_logical::<f64>(scale);
    // The window has no frame, so a thin edge stays free for resizing it with the mouse.
    let (full, big) = (w.full.load(Relaxed), w.big.load(Relaxed));
    let edge = if full || big || win.is_maximized().unwrap_or(false) || win.is_fullscreen().unwrap_or(false) { 0.0 } else { 4.0 };
    let bar = if full { 0.0 } else if big { BAR * 1.35 } else { BAR };
    let (width, active, away) = ((s.width - 2.0 * edge).max(1.0), lock(&w.active).clone(), [lock(&w.docked).clone(), lock(&w.popped).clone()]);
    if let Some(b) = app.get_webview("webbar") {
        if full { let _ = b.hide(); } else { let _ = b.set_position(LogicalPosition::new(edge, edge)); let _ = b.set_size(LogicalSize::new(width, bar)); let _ = b.set_zoom(if big { 1.35 } else { 1.0 }); let _ = b.show(); }
    }
    let tabs = lock(&w.tabs).clone();
    for t in tabs {
        if away.contains(&t.label) { continue; }
        let Some(v) = app.get_webview(&t.label) else { continue };
        if t.label == active {
            let _ = v.set_position(LogicalPosition::new(edge, edge + bar)); let _ = v.set_size(LogicalSize::new(width, (s.height - bar - 2.0 * edge).max(1.0))); let _ = v.show();
        } else { let _ = v.hide(); }
    }
}
pub fn resized(app: &AppHandle) { layout(app); }
pub fn closed(app: &AppHandle) { let w = app.state::<Web>(); let away = [lock(&w.docked).clone(), lock(&w.popped).clone()]; lock(&w.tabs).retain(|t| away.contains(&t.label)); lock(&w.active).clear(); w.hwnd.store(0, Relaxed); w.full.store(false, Relaxed); w.big.store(false, Relaxed); }

fn window(app: &AppHandle, big: bool) -> tauri::Result<Window> {
    let w = app.state::<Web>();
    w.big.store(big, Relaxed);
    // While tabs are only parked here, the window exists but was never shown; it opens like a new one.
    if let Some(win) = app.get_window("web") { win.show()?; if !crate::quiet() { win.unminimize()?; win.set_fullscreen(big)?; win.set_focus()?; } layout(app); tell(app); return Ok(win); }
    make(app, big, true)
}
fn make(app: &AppHandle, big: bool, show: bool) -> tauri::Result<Window> {
    let w = app.state::<Web>();
    let win = WindowBuilder::new(app, "web").visible(show).title(tr("Ties Tarayıcı")).inner_size(1200.0, 820.0).min_inner_size(520.0, 400.0).decorations(false).background_color(Color(0, 0, 0, 255));
    let win = if crate::quiet() { win.position(crate::screens::FAR, 0.0).focused(false).skip_taskbar(true) } else { win.fullscreen(big) }.build()?;
    w.hwnd.store(win.hwnd()?.0 as isize, Relaxed);
    let mut bar = WebviewBuilder::new("webbar", WebviewUrl::App("browser.html".into())).additional_browser_args(&crate::screens::args(app));
    if let Some(d) = crate::sandbox_web() { bar = bar.data_directory(d); }
    win.add_child(bar, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1200.0, BAR))?;
    layout(app);
    Ok(win)
}

/// Spotify has a profile of its own, without the blocker.
pub fn profile(bare: bool) -> PathBuf { base().join(if bare { "browser-plain" } else { "browser" }) }
/// Everything that uses a profile must start its web engine the same way.
pub fn page_args(bare: bool) -> String { format!("--disable-features=msWebOOUI,msPdfOOUI --autoplay-policy=no-user-gesture-required{}", crate::test_port(if bare { "TIES_PLAIN_PORT" } else { "TIES_PAGE_PORT" })) }
/// A page that is open in that profile.
pub fn any_page(app: &AppHandle, bare: bool) -> Option<tauri::Webview> { let l = lock(&app.state::<Web>().tabs).iter().find(|t| t.plain == bare).map(|t| t.label.clone())?; app.get_webview(&l) }
/// Every open page with its address.
pub fn pages(app: &AppHandle) -> Vec<(tauri::Webview, String)> { let t: Vec<_> = lock(&app.state::<Web>().tabs).iter().map(|t| (t.label.clone(), t.url.clone())).collect(); t.into_iter().filter_map(|(l, u)| Some((app.get_webview(&l)?, u))).collect() }

/// Takes the place of an empty page, so "back" never leads there.
fn go(v: &tauri::Webview, url: &Url) { let _ = v.eval(format!("location.replace({})", serde_json::Value::from(url.as_str()))); }
fn ready() { for _ in 0..160 { if UP.load(Relaxed) == 2 { return; } std::thread::sleep(std::time::Duration::from_millis(50)); } }
fn dock_window(app: &AppHandle) -> &'static str { if app.state::<Web>().over.load(Relaxed) { "overlay" } else { "main" } }
fn add_tab(app: &AppHandle, url: Url) -> Result<(), String> { new_tab(app, url, Place::Window) }
/// Where a page lives: a tab of the browser window, the player at the side of the main window (or its place in the overlay), or the small window over a game.
#[derive(Clone, Copy, PartialEq)]
enum Place { Window, Side, Pop }
fn place_of(app: &AppHandle, label: &str) -> Place { if is_docked(app, label) { Place::Side } else if is_popped(app, label) { Place::Pop } else { Place::Window } }
fn new_tab(app: &AppHandle, url: Url, place: Place) -> Result<(), String> {
    let side = place == Place::Side;
    let win = app.get_window(match place { Place::Side => dock_window(app), Place::Pop => "pop", Place::Window => "web" }).ok_or(tr("Tarayıcı kapalı"))?;
    let w = app.state::<Web>();
    let (label, bare) = (format!("page-{}", w.next.fetch_add(1, Relaxed)), plain(&url));
    lock(&w.tabs).push(Tab { label: label.clone(), title: url.host_str().unwrap_or(tr("Yeni sekme")).into(), url: url.to_string(), loading: true, plain: bare });
    if side { clear_dock(app); *lock(&w.docked) = label.clone(); } else if place == Place::Pop { clear_pop(app); *lock(&w.popped) = label.clone(); } else { *lock(&w.active) = label.clone(); }
    let change = |app: &AppHandle, label: &str, f: &dyn Fn(&mut Tab)| { if let Some(t) = lock(&app.state::<Web>().tabs).iter_mut().find(|t| t.label == label) { f(t); } tell(app); };
    let (a1, a2, a3) = (app.clone(), app.clone(), app.clone());
    let (l1, l2, l3) = (label.clone(), label.clone(), label.clone());
    // Loading the blocker cuts off whatever the pages are fetching. So it is loaded once, and pages wait for it on an empty page.
    let wait = !bare && UP.load(Relaxed) != 2 && Prefs::load().block_ads && folder().join("manifest.json").is_file();
    let (wanted, later, tries) = (url.clone(), url.clone(), AtomicU32::new(0));
    let mut b = WebviewBuilder::new(&label, WebviewUrl::External(if wait { "about:blank".parse().unwrap() } else { url })).data_directory(profile(bare))
        .additional_browser_args(&page_args(bare)) // keeps SmartScreen on, unlike our own windows
        .initialization_script(if bare { "" } else { HOOK })
        .on_navigation(move |u| {
            if u.host_str().is_some_and(|h| h.ends_with("tauri.localhost")) || !["http", "https", "about", "blob", "data"].contains(&u.scheme()) { return false; }
            if plain(u) && !bare { let (a, u, l) = (a1.clone(), u.clone(), l1.clone()); std::thread::spawn(move || { let p = place_of(&a, &l); let _ = new_tab(&a, u, p); }); return false; }
            true
        })
        .on_new_window(move |u, f| {
            // Small pop-ups are sign-in windows that must be able to talk to the page that opened them.
            if f.size().is_some() { return NewWindowResponse::Allow; }
            let (a, l) = (a2.clone(), l2.clone());
            if address(u.as_str()).is_some() { std::thread::spawn(move || {
                // At the side there are no tabs: the page takes the place of the one it came from.
                if place_of(&a, &l) != Place::Window { if let Some(v) = a.get_webview(&l) { let _ = v.navigate(u); } } else { let _ = add_tab(&a, u); }
            }); }
            NewWindowResponse::Deny
        })
        .on_document_title_changed(move |v, t| { let t: String = t.chars().take(120).collect(); change(v.app_handle(), v.label(), &|x| x.title = t.clone()); })
        .on_page_load(move |v, p| {
            let (busy, u) = (p.event() == PageLoadEvent::Started, p.url().to_string());
            if u == "about:blank" {
                if !busy && (!wait || UP.load(Relaxed) == 2) && tries.fetch_add(1, Relaxed) < 3 { let (v, u) = (v.clone(), wanted.clone()); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(200)); go(&v, &u); }); }
                return;
            }
            if !busy { tries.store(3, Relaxed); }
            // A newly loaded page is a whole page again.
            let a = v.app_handle();
            if busy && is_docked(a, v.label()) && a.state::<Web>().filled.swap(false, Relaxed) { zoom(a); }
            if busy && is_popped(a, v.label()) && a.state::<Web>().pop_filled.swap(false, Relaxed) { pop_layout(a); }
            change(v.app_handle(), v.label(), &|x| { x.loading = busy; x.url = u.clone(); });
            if !busy { if is_docked(a, v.label()) { dress(a); } crate::accounts::look(&v, &u); }
        });
    if !bare { b = b.browser_extensions_enabled(true); }
    let made = win.add_child(b, LogicalPosition::new(0.0, BAR), LogicalSize::new(800.0, 600.0));
    let v = match made { Ok(v) => v, Err(e) => { lock(&w.tabs).retain(|t| t.label != label); if side { lock(&w.docked).clear(); } if place == Place::Pop { lock(&w.popped).clear(); } tell(app); return Err(e.to_string()); } };
    let _ = v.with_webview(move |p| unsafe {
        let Ok(core) = p.controller().CoreWebView2() else { return };
        let mut token = 0;
        let _ = core.add_ContainsFullScreenElementChanged(&ContainsFullScreenElementChangedEventHandler::create(Box::new(move |s, _| {
            let mut on = Default::default();
            if let Some(s) = s { s.ContainsFullScreenElement(&mut on)?; }
            let (a, on, l) = (a3.clone(), on.as_bool(), l3.clone());
            std::thread::spawn(move || {
                let w = a.state::<Web>();
                if is_docked(&a, &l) { w.wide.store(on, Relaxed); zoom(&a); tell(&a); return; }
                if is_popped(&a, &l) { pop_layout(&a); return; }
                w.full.store(on, Relaxed);
                if let Some(win) = a.get_window("web") { let _ = win.set_fullscreen(on || w.big.load(Relaxed)); }
                layout(&a);
            });
            Ok(())
        })), &mut token);
    });
    if wait { let v = v.clone(); std::thread::spawn(move || { raise(&v); ready(); go(&v, &later); }); }
    if !bare && !Prefs::load().block_ads { switch(app, false); }
    match place { Place::Side => { let _ = v.hide(); if app.state::<Web>().over.load(Relaxed) { scheme(&v); } zoom(app); dress(app); } Place::Pop => pop_layout(app), Place::Window => { layout(app); let _ = v.set_focus(); } }
    tell(app);
    Ok(())
}

// ---------- the player at the side of the main window ----------
#[derive(Serialize, Clone, Default)]
pub struct Dock { label: String, title: String, url: String, site: String, loading: bool, plain: bool, filled: bool, wide: bool, /** in the overlay */ over: bool, /** the program that really shows it, when that is not us */ guest: String }
impl Dock { pub fn guest(site: &str, url: &str, by: &str, loading: bool) -> Dock { Dock { label: format!("guest-{site}"), title: site.into(), url: url.into(), site: site.into(), loading, over: true, guest: by.into(), ..Default::default() } } }
#[tauri::command(async)]
pub fn dock_state(app: AppHandle) -> Dock {
    if let Some(g) = crate::guest::state() { return g; }
    let w = app.state::<Web>();
    let l = lock(&w.docked).clone();
    let t = lock(&w.tabs).iter().find(|t| t.label == l).cloned();
    t.map(|t| Dock { site: crate::media::site_of(&t.url), label: t.label, title: t.title, url: t.url, loading: t.loading, plain: t.plain, filled: w.filled.load(Relaxed), wide: w.wide.load(Relaxed), over: w.over.load(Relaxed), guest: String::new() }).unwrap_or_default()
}
fn is_docked(app: &AppHandle, label: &str) -> bool { *lock(&app.state::<Web>().docked) == label }
/// Whole pages are drawn smaller there, so that sites made for wide windows still fit. A video that fills the place is not.
fn zoom(app: &AppHandle) {
    let w = app.state::<Web>();
    let l = lock(&w.docked).clone();
    let small = if w.over.load(Relaxed) { (w.room.load(Relaxed) as f64 / 1280.0).clamp(0.6, 1.0) } else { 0.67 };
    if let Some(v) = app.get_webview(&l) { let _ = v.set_zoom(if w.filled.load(Relaxed) || w.wide.load(Relaxed) { 1.0 } else { small }); }
}
/// A page in the overlay wears the theme's colours, the way a user style sheet would; elsewhere it looks as its site made it.
/// Only colours: nothing is hidden or moved, and nothing in the page is read.
fn dress(app: &AppHandle) {
    let w = app.state::<Web>();
    let (l, paint) = (lock(&w.docked).clone(), lock(&w.paint).clone());
    let Some(v) = app.get_webview(&l) else { return };
    let on = w.over.load(Relaxed) && !paint.is_empty();
    let _ = v.eval(format!("(()=>{{const K=Symbol.for('ties-look'),css={};let s=window[K];if(!s){{if(!css)return;s=new CSSStyleSheet;Object.defineProperty(window,K,{{value:s}});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s]}}s.replaceSync(css)}})()", serde_json::Value::from(if on { look_of(&lock(&w.tabs).iter().find(|t| t.label == l).map(|t| crate::media::site_of(&t.url)).unwrap_or_default(), &paint) } else { String::new() })));
}
/// `paint` = the theme's own variables as CSS declarations: --t-bg, --t-field, --t-line, --t-text, --t-soft, --t-accent, --t-on.
fn look_of(site: &str, paint: &str) -> String {
    // Spotify and Kick only exist in dark: on a light theme they get its colours the other way round, its ink as the ground.
    let flip = !DARK.load(Relaxed) && matches!(site, "Spotify" | "Kick");
    let turned: String = if flip { paint.replace("--t-", "--o-") + "--t-bg:var(--o-text);--t-text:var(--o-bg);--t-field:color-mix(in srgb,var(--o-text),var(--o-bg) 10%);--t-line:color-mix(in srgb,var(--o-text),var(--o-bg) 24%);--t-soft:color-mix(in srgb,var(--o-text),var(--o-bg) 72%);--t-accent:color-mix(in srgb,var(--o-accent),var(--o-bg) 38%);--t-on:var(--o-text);" } else { String::new() };
    let paint = if flip { &turned } else { paint };
    let base = format!(":root{{{paint}}}*{{scrollbar-color:var(--t-line) transparent!important}}");
    base + match site { "Spotify" => SPOTIFY, "YouTube" | "YouTube Music" => YOUTUBE, "Twitch" => TWITCH, "Kick" => KICK, _ => "" }
}
const SPOTIFY: &str = include_str!("looks/spotify.css");
const YOUTUBE: &str = include_str!("looks/youtube.css");
const TWITCH: &str = include_str!("looks/twitch.css");
const KICK: &str = include_str!("looks/kick.css");
/// The overlay tells its colours when it opens and when the theme changes.
#[tauri::command(async)]
pub fn dock_paint(app: AppHandle, colors: std::collections::BTreeMap<String, String>) -> Result<(), String> {
    let ok = |s: &str| !s.is_empty() && s.len() < 60 && s.chars().all(|c| c.is_ascii_alphanumeric() || "#(),.% /-".contains(c));
    if !colors.iter().all(|(k, v)| k.len() < 12 && k.chars().all(|c| c.is_ascii_lowercase()) && ok(v)) { return Err(tr("Geçersiz renk").into()); }
    let dark = colors.get("scheme").is_none_or(|s| s != "light");
    *lock(&app.state::<Web>().paint) = colors.iter().filter(|(k, _)| *k != "scheme").map(|(k, v)| format!("--t-{k}:{v};")).collect();
    DARK.store(dark, Relaxed);
    if let Some(v) = app.get_webview(&lock(&app.state::<Web>().docked).clone()) { scheme(&v); }
    dress(&app);
    Ok(())
}
static DARK: AtomicBool = AtomicBool::new(true);
/// Sites with a dark and a light version of their own show the one that goes with our theme.
fn scheme(v: &tauri::Webview) {
    let _ = v.with_webview(|p| unsafe { if let Ok(p) = p.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_13>()).and_then(|c| c.Profile()) { let _ = p.SetPreferredColorScheme(if DARK.load(Relaxed) { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK } else { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT }); } });
}
/// Makes room at the side. What still plays there goes on in the browser window, the rest is closed.
fn clear_dock(app: &AppHandle) {
    let w = app.state::<Web>();
    let l = std::mem::take(&mut *lock(&w.docked));
    w.filled.store(false, Relaxed); w.wide.store(false, Relaxed);
    let Some(v) = app.get_webview(&l) else { return };
    let plays = plain_tab(app, &l) || ask(app, &[l.clone()], &format!("(()=>{{{FIND}return !!m&&!m.paused}})()"), 1500).first().is_none_or(|a| a.1 == true); // no answer in time: rather keep it than close a video
    let kept = plays && to_browser(app, &v, false).is_ok();
    if !kept { let _ = v.close(); lock(&w.tabs).retain(|t| t.label != l); }
}
fn plain_tab(app: &AppHandle, label: &str) -> bool { lock(&app.state::<Web>().tabs).iter().any(|t| t.label == label && t.plain) }
/// Moves a view to another window, always on the main thread. From any other one Tauri holds a lock while it waits for the main thread,
/// which may be waiting for that same lock because the page just lost the keyboard: the whole program then stands still.
fn carry(v: &tauri::Webview, win: &Window) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (v2, win) = (v.clone(), win.clone());
    v.app_handle().run_on_main_thread(move || { let _ = tx.send(v2.reparent(&win).map_err(|e| e.to_string())); }).map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}
/// Moves a page's view into the browser window, which is made for it out of sight when it is not open.
fn to_browser(app: &AppHandle, v: &tauri::Webview, show: bool) -> Result<(), String> {
    let text = |e: tauri::Error| e.to_string();
    let win = match app.get_window("web") { Some(w) => w, None => make(app, false, show).map_err(text)? };
    let _ = v.hide();
    carry(&v, &win)?;
    let _ = v.set_zoom(1.0);
    let _ = v.eval(UNDRESS);
    *lock(&app.state::<Web>().active) = v.label().into();
    layout(app);
    Ok(())
}
/// Opens an address at the side, or in the overlay.
#[tauri::command(async)]
pub fn dock_open(app: AppHandle, url: String, over: Option<bool>, own: Option<bool>) -> Result<(), String> {
    let (w, over) = (app.state::<Web>(), over.unwrap_or(false));
    let u = address(&url).ok_or(tr("Bu adres açılamıyor"))?;
    if own != Some(true) {
        // At the side of the main window our own browser shows it; only Discord is a window of its own there.
        if over { if crate::guest::dock(&app, &u)? { if !lock(&w.docked).is_empty() { clear_dock(&app); } w.over.store(true, Relaxed); tell(&app); return Ok(()); } } else if crate::media::site_of(u.as_str()) == "Discord" && crate::guest::free(&app, &u, false)? { return Ok(()); }
    }
    if over { crate::guest::leave(&app, ""); }
    {
        let _one = lock(&w.opening);
        if !plain(&u) && Prefs::load().block_ads { if let Err(e) = fetch_blocker(&app) { eprintln!("{e}"); } }
        let same = (u.path() == "/" && u.query().is_none()).then(|| lock(&w.tabs).iter().find(|t| Url::parse(&t.url).is_ok_and(|x| x.host_str() == u.host_str())).cloned()).flatten();
        let Some(t) = same else {
            // The same kind of page is already there: go on in it.
            let at = lock(&w.docked).clone();
            if let (Some(v), true) = (app.get_webview(&at), !at.is_empty() && w.over.load(Relaxed) == over && plain_tab(&app, &at) == plain(&u)) {
                let host = lock(&w.tabs).iter().find(|t| t.label == at).and_then(|t| Url::parse(&t.url).ok()).and_then(|x| x.host_str().map(String::from));
                if host.as_deref() == u.host_str() {
                    // Spotify's player lives in its page: it changes its own view, so the song goes on.
                    if plain(&u) { return v.eval(format!("history.pushState({{}},'',{0});dispatchEvent(new PopStateEvent('popstate',{{state:{{}}}}))", serde_json::Value::from(u.path()))).map_err(|e| e.to_string()); }
                    return v.navigate(u).map_err(|e| e.to_string());
                }
            }
            clear_dock(&app);
            w.over.store(over, Relaxed);
            return new_tab(&app, u, Place::Side);
        };
        drop(_one);
        dock_tab(app.clone(), t.label, Some(over))
    }
}
/// Brings a tab of the browser window to the side. It keeps playing on the way.
#[tauri::command(async)]
pub fn dock_tab(app: AppHandle, label: String, over: Option<bool>) -> Result<(), String> {
    let (w, over) = (app.state::<Web>(), over.unwrap_or(false));
    if over { crate::guest::leave(&app, ""); }
    let there = is_docked(&app, &label);
    if there && w.over.load(Relaxed) == over { tell(&app); return Ok(()); }
    if !lock(&w.tabs).iter().any(|t| t.label == label) { return Err(tr("Bu sekme kapanmış").into()); }
    let (v, win) = (app.get_webview(&label).ok_or(tr("Bu sekme kapanmış"))?, app.get_window(if over { "overlay" } else { "main" }).ok_or(tr("Pencere kapalı"))?);
    let popped = is_popped(&app, &label);
    let _ = v.eval(MOVE);
    if w.full.load(Relaxed) && *lock(&w.active) == label { w.full.store(false, Relaxed); if let Some(b) = app.get_window("web") { let _ = b.set_fullscreen(false); } }
    if there { w.filled.store(false, Relaxed); w.wide.store(false, Relaxed); } else { clear_dock(&app); }
    let _ = v.hide();
    carry(&v, &win)?;
    w.over.store(over, Relaxed);
    if popped { lock(&w.popped).clear(); w.pop_filled.store(false, Relaxed); if let Some(p) = app.get_window("pop") { let _ = p.destroy(); } }
    *lock(&w.docked) = label.clone();
    left_window(&app, &label);
    zoom(&app); dress(&app); layout(&app); tell(&app);
    Ok(())
}
/// A tab went somewhere else: the browser window shows the next one, or goes away when it was the last.
fn left_window(app: &AppHandle, label: &str) {
    let w = app.state::<Web>();
    let next = lock(&w.tabs).iter().rev().map(|t| t.label.clone()).find(|l| place_of(app, l) == Place::Window);
    if next.is_none() { if let Some(b) = app.get_window("web") { let _ = b.hide(); } }
    let mut a = lock(&w.active);
    if *a == label { *a = next.unwrap_or_default(); }
}

// ---------- the small window over a game ----------
#[derive(Serialize, Clone, Default)]
pub struct Pop { label: String, title: String, site: String, loading: bool, filled: bool, corner: String, width: u32 }
#[tauri::command(async)]
pub fn pop_state(app: AppHandle) -> Pop {
    let (w, p) = (app.state::<Web>(), Prefs::load());
    let l = lock(&w.popped).clone();
    let t = lock(&w.tabs).iter().find(|t| t.label == l).cloned();
    t.map(|t| Pop { site: crate::media::site_of(&t.url), label: t.label, title: t.title, loading: t.loading, filled: w.pop_filled.load(Relaxed), ..Default::default() }).map(|mut x| { x.corner = p.pop_corner; x.width = p.pop_width; x }).unwrap_or_default()
}
fn is_popped(app: &AppHandle, label: &str) -> bool { !label.is_empty() && *lock(&app.state::<Web>().popped) == label }
fn clear_pop(app: &AppHandle) {
    let w = app.state::<Web>();
    let l = std::mem::take(&mut *lock(&w.popped));
    w.pop_filled.store(false, Relaxed);
    if l.is_empty() { return; }
    if let Some(v) = app.get_webview(&l) { let _ = v.close(); }
    lock(&w.tabs).retain(|t| t.label != l);
}
const POP_BAR: f64 = 34.0;
/// The bar is only there while the mouse is, so a stream normally has the whole window.
fn pop_layout(app: &AppHandle) {
    let (Some(win), w) = (app.get_window("pop"), app.state::<Web>()) else { return };
    let (Ok(size), Ok(scale)) = (win.inner_size(), win.scale_factor()) else { return };
    let (s, filled) = (size.to_logical::<f64>(scale), w.pop_filled.load(Relaxed));
    let bar = if win.is_fullscreen().unwrap_or(false) { 0.0 } else if w.pop_mouse.load(Relaxed) || !filled { POP_BAR } else { 0.0 };
    if let Some(b) = app.get_webview("popbar") { let _ = b.set_size(LogicalSize::new(s.width, s.height)); }
    let l = lock(&w.popped).clone();
    if let Some(v) = app.get_webview(&l) { let _ = v.set_zoom(if filled { 1.0 } else { 0.5 }); let _ = v.set_position(LogicalPosition::new(0.0, bar)); let _ = v.set_size(LogicalSize::new(s.width, (s.height - bar).max(1.0))); let _ = v.show(); }
}
/// In its corner of the screen the game is on.
fn pop_place(app: &AppHandle) {
    let Some(win) = app.get_window("pop") else { return };
    let (p, m) = (Prefs::load(), crate::borderless::monitor_of(unsafe { GetForegroundWindow() }));
    let k = win.scale_factor().unwrap_or(1.0);
    let (w, h, gap) = ((p.pop_width as f64 * k) as i32, (p.pop_width as f64 * k * 9.0 / 16.0) as i32, (16.0 * k) as i32);
    let _ = win.set_size(tauri::PhysicalSize::new(w as u32, h as u32));
    let _ = win.set_position(tauri::PhysicalPosition::new(if p.pop_corner.ends_with('l') { m.left + gap } else { m.right - w - gap }, if p.pop_corner.starts_with('t') { m.top + gap } else { m.bottom - h - gap }));
    pop_layout(app);
}
fn pop_window(app: &AppHandle) -> tauri::Result<Window> {
    if let Some(w) = app.get_window("pop") { return Ok(w); }
    // It never takes the keyboard: the game goes on. Clicks still reach it.
    let win = WindowBuilder::new(app, "pop").visible(false).title(tr("Ties Küçük Pencere")).inner_size(480.0, 270.0).min_inner_size(240.0, 135.0).decorations(false).always_on_top(true).skip_taskbar(true).focusable(false).focused(false).background_color(Color(0, 0, 0, 255));
    let win = if crate::quiet() { win.position(crate::screens::FAR, 0.0) } else { win }.build()?;
    let mut bar = WebviewBuilder::new("popbar", WebviewUrl::App("pop.html".into())).additional_browser_args(&crate::screens::args(app));
    if let Some(d) = crate::sandbox_web() { bar = bar.data_directory(d); }
    win.add_child(bar, LogicalPosition::new(0.0, 0.0), LogicalSize::new(480.0, 270.0))?;
    let app = app.clone();
    std::thread::spawn(move || {
        let (mut n, hwnd) = (0u32, app.get_window("pop").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0));
        while let Some(win) = app.get_window("pop") {
            std::thread::sleep(std::time::Duration::from_millis(150));
            n += 1;
            let w = app.state::<Web>();
            let over = unsafe {
                use windows_sys::Win32::{Foundation::{POINT, RECT}, UI::WindowsAndMessaging::*};
                let (mut p, mut r): (POINT, RECT) = std::mem::zeroed();
                if n % 14 == 0 && !crate::quiet() { SetWindowPos(hwnd as _, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
                GetCursorPos(&mut p) != 0 && GetWindowRect(hwnd as _, &mut r) != 0 && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
            };
            if w.pop_mouse.swap(over, Relaxed) != over { pop_layout(&app); }
            if n % 5 == 0 && !w.pop_filled.load(Relaxed) && win.is_visible().unwrap_or(false) {
                let l = lock(&w.popped).clone();
                if !l.is_empty() && !plain_tab(&app, &l) && fill(&app, &l, true) { w.pop_filled.store(true, Relaxed); pop_layout(&app); tell(&app); }
            }
        }
    });
    Ok(win)
}
/// Opens an address, or moves a tab that is already open, into the small window.
#[tauri::command(async)]
pub fn pop_open(app: AppHandle, url: Option<String>, label: Option<String>) -> Result<(), String> {
    let w = app.state::<Web>();
    let _one = lock(&w.opening);
    let text = |e: tauri::Error| e.to_string();
    if label.as_ref().is_some_and(|l| l.starts_with("guest-")) {
        let m = crate::borderless::monitor_of(unsafe { GetForegroundWindow() });
        return crate::guest::corner(&app, m, app.get_window("overlay").and_then(|w| w.scale_factor().ok()).unwrap_or(1.0));
    }
    if let Some(l) = label {
        if is_popped(&app, &l) { return Ok(()); }
        if !lock(&w.tabs).iter().any(|t| t.label == l) { return Err(tr("Bu sekme kapanmış").into()); }
        let v = app.get_webview(&l).ok_or(tr("Bu sekme kapanmış"))?;
        let win = pop_window(&app).map_err(text)?;
        let _ = v.eval(MOVE);
        if w.full.load(Relaxed) && *lock(&w.active) == l { w.full.store(false, Relaxed); if let Some(b) = app.get_window("web") { let _ = b.set_fullscreen(false); } }
        clear_pop(&app);
        if is_docked(&app, &l) { lock(&w.docked).clear(); w.filled.store(false, Relaxed); w.wide.store(false, Relaxed); }
        let _ = v.hide();
        carry(&v, &win)?;
        let _ = v.eval(UNDRESS);
        *lock(&w.popped) = l.clone();
        left_window(&app, &l); layout(&app);
    } else {
        let u = address(&url.unwrap_or_default()).ok_or(tr("Bir adres ya da yayıncı adı yaz"))?;
        if !plain(&u) && Prefs::load().block_ads { if let Err(e) = fetch_blocker(&app) { eprintln!("{e}"); } }
        pop_window(&app).map_err(text)?;
        if let Err(e) = new_tab(&app, u, Place::Pop) { if let Some(p) = app.get_window("pop") { let _ = p.destroy(); } return Err(e); }
    }
    pop_place(&app);
    if let Some(p) = app.get_window("pop") { p.show().map_err(text)?; }
    tell(&app);
    Ok(())
}
#[tauri::command(async)]
pub fn pop_do(app: AppHandle, action: String, value: Option<String>) -> Result<(), String> {
    let w = app.state::<Web>();
    let l = lock(&w.popped).clone();
    if l.is_empty() { return Err(tr("Küçük pencere kapalı").into()); }
    match (action.as_str(), value) {
        ("corner", Some(v)) => { Prefs::patch(serde_json::json!({ "popCorner": v }))?; pop_place(&app); }
        ("size", Some(v)) => { Prefs::patch(serde_json::json!({ "popWidth": v.parse::<u32>().map_err(|_| tr("Geçersiz ayar"))? }))?; pop_place(&app); }
        ("page", _) => { if let Some(v) = app.get_webview(&l) { let _ = v.eval(OPEN); } w.pop_filled.store(false, Relaxed); pop_layout(&app); }
        ("side", _) => { dock_tab(app.clone(), l, None)?; crate::screens::to_desktop(&app); return Ok(()); }
        ("close", _) => { clear_pop(&app); if let Some(p) = app.get_window("pop") { let _ = p.destroy(); } }
        _ => return Err(tr("Geçersiz istek").into()),
    }
    tell(&app);
    Ok(())
}
pub fn pop_resized(app: &AppHandle) { pop_layout(app); }
pub fn pop_closed(app: &AppHandle) { clear_pop(app); tell(app); }

/// Where the page of the main window wants it, in that page's own units. No size = out of sight, still playing. False = there was no page to place.
#[tauri::command(async)]
pub fn dock_place(app: AppHandle, x: f64, y: f64, w: f64, h: f64, over: Option<bool>) -> bool {
    let web = app.state::<Web>();
    if over == Some(true) && crate::guest::front() { crate::guest::place(&app, x, y, w, h); return true; }
    if web.over.load(Relaxed) != over.unwrap_or(false) { return false; } // the other window has it
    let l = lock(&web.docked).clone();
    let Some(v) = app.get_webview(&l) else { return false };
    if w < 40.0 || h < 40.0 || ![x, y, w, h].iter().all(|n| n.is_finite()) { let _ = v.hide(); return true; }
    let _ = v.set_position(LogicalPosition::new(x, y)); let _ = v.set_size(LogicalSize::new(w, h)); let _ = v.show();
    if web.room.swap(w as u32, Relaxed) != w as u32 { zoom(&app); }
    true
}
/// Runs a script the way a click would, which a page asks for before it lets a video fill its window.
fn as_click(v: &tauri::Webview, js: &str) {
    let p = serde_json::json!({ "expression": js, "userGesture": true }).to_string();
    let _ = v.with_webview(move |w| unsafe {
        if let Ok(core) = w.controller().CoreWebView2() { let _ = core.CallDevToolsProtocolMethod(&windows::core::HSTRING::from("Runtime.evaluate"), &windows::core::HSTRING::from(p), &webview2_com::CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(())))); }
    });
}
/// Shows only the video, with the site's own controls, by laying its player over the page. Real full screen is not used for this,
/// because that would take the whole window with it. `once` = on its own for each video, never again after the user left it.
const FILL: &str = r#"const h=location.hostname,p=location.pathname,watch=/youtube\.com$/.test(h)?/^\/(watch|live|shorts)/.test(p):/twitch\.tv$/.test(h)?/^\/(videos\/|[^/]+\/?$)/.test(p)&&!/^\/(directory|search|settings|subscriptions|following)/.test(p):/kick\.com$/.test(h)?p.length>1&&!/^\/(browse|categories|category|search|following)/.test(p):true,key=p+location.search;
const box=()=>{const v=[...document.querySelectorAll('video')].filter(v=>v.videoWidth).sort((a,b)=>b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight)[0];return v&&(v.closest('#movie_player,.html5-video-player,[data-a-target="video-player"],.video-player,#injected-channel-player,#injected-embedded-channel-player-video')||(v.controls=true,v))};
const mark=()=>{const b=T.on&&box();if(T.on&&!b)return;const old=[...document.querySelectorAll('[data-ties]')];const up=e=>!e||e.dataset.ties==='up'&&up(e.parentElement);if(b&&b.dataset.ties==='box'&&up(b.parentElement))return;old.forEach(e=>delete e.dataset.ties);if(b){b.dataset.ties='box';for(let e=b.parentElement;e;e=e.parentElement)e.dataset.ties='up'}dispatchEvent(new Event('resize'))};
if(!T.sheet){T.sheet=new CSSStyleSheet;T.sheet.replaceSync('html[data-ties]{overflow:hidden!important;background:#000!important}html[data-ties] body :not([data-ties],[data-ties=box] *){visibility:hidden!important}[data-ties=up]{transform:none!important;translate:none!important;contain:none!important;container-type:normal!important;filter:none!important;perspective:none!important;will-change:auto!important;clip-path:none!important;overflow:visible!important}[data-ties=box]{visibility:visible!important;position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;min-width:0!important;max-width:none!important;max-height:none!important;margin:0!important;border-radius:0!important;background:#000!important;z-index:2147483647!important}[data-ties=box] :has(video){transform:none!important;contain:none!important}[data-ties=box] video,video[data-ties=box]{position:fixed!important;inset:0!important;width:100vw!important;height:100vh!important;transform:none!important;object-fit:contain!important}[data-ties=box] .ytp-chrome-bottom{width:calc(100% - 24px)!important;left:12px!important}');document.adoptedStyleSheets=[...document.adoptedStyleSheets,T.sheet];setInterval(()=>{if(T.on)T.mark()},600)}T.mark=mark;"#;
/// `once`: by itself when a video starts, but not again for one the user has left.
fn fill(app: &AppHandle, label: &str, once: bool) -> bool {
    ask(app, &[label.to_string()], &format!("(()=>{{{FIND}{FILL}if({}){{T.on=true;T.fill=key;mark()}}return !!T.on}})()", if once { "m&&m.videoWidth&&watch&&!m.paused&&T.fill!==key" } else { "box()" }), 1500).first().is_some_and(|a| a.1 == true)
}
const UNDRESS: &str = "(()=>{const s=window[Symbol.for('ties-look')];if(s)s.replaceSync('')})()";
/// Said to a page before it moves: the whole page again, and its video may fill the new place by itself.
const MOVE: &str = "(()=>{const T=window[Symbol.for('ties')];if(document.fullscreenElement)document.exitFullscreen();if(T){T.fill=null;if(T.on){T.on=false;T.mark()}}})()";
/// The whole page again.
const OPEN: &str = "(()=>{const T=window[Symbol.for('ties')];if(document.fullscreenElement)document.exitFullscreen();if(T&&T.on){T.on=false;T.mark()}})()";
#[tauri::command(async)]
pub fn dock_do(app: AppHandle, action: String) -> Result<(), String> {
    if crate::guest::front() { return crate::guest::act(&app, &action); }
    let w = app.state::<Web>();
    let l = lock(&w.docked).clone();
    let v = app.get_webview(&l).ok_or(tr("Yan tarafta açık bir sayfa yok"))?;
    let text = |e: tauri::Error| e.to_string();
    match action.as_str() {
        "fill" | "watch" => {
            let on = fill(&app, &l, action == "watch");
            if w.filled.swap(on, Relaxed) == on { return Ok(()); }
            zoom(&app);
        }
        "page" => { v.eval(OPEN).map_err(text)?; w.filled.store(false, Relaxed); zoom(&app); }
        "back" => v.eval("history.back()").map_err(text)?,
        "reload" => v.reload().map_err(text)?,
        // Real full screen: the main window follows by itself, and its page gives the video all of it.
        "full" => if !crate::quiet() { as_click(&v, &format!("(()=>{{{FIND}{FILL}const b=box();if(b)b.requestFullscreen().catch(()=>{{}})}})()")); },
        "window" => {
            let _ = v.eval(OPEN);
            lock(&w.docked).clear(); w.filled.store(false, Relaxed); w.wide.store(false, Relaxed);
            to_browser(&app, &v, true)?;
            window(&app, false).map_err(text)?;
        }
        "close" => { lock(&w.docked).clear(); w.filled.store(false, Relaxed); w.wide.store(false, Relaxed); v.close().map_err(text)?; lock(&w.tabs).retain(|t| t.label != l); }
        _ => return Err(tr("Geçersiz istek").into()),
    }
    tell(&app);
    Ok(())
}

/// On the known music and video sites a page remembers its players and its "next" buttons, so each tab can be steered on its own.
/// Nothing is added to sign-in pages, to Spotify or to any other site.
const HOOK: &str = r#"(()=>{if(top!==self||!/(^|\.)(youtube\.com|twitch\.tv|kick\.com|soundcloud\.com|deezer\.com|tidal\.com|music\.apple\.com|music\.amazon\.[a-z.]+)$/.test(location.hostname))return;
const T={els:new Set,acts:{}};Object.defineProperty(window,Symbol.for('ties'),{value:T});
const play=HTMLMediaElement.prototype.play;HTMLMediaElement.prototype.play=function(){T.els.add(this);return play.apply(this,arguments)};
if(window.MediaSession){const set=MediaSession.prototype.setActionHandler;MediaSession.prototype.setActionHandler=function(a,f){T.acts[a]=f;return set.apply(this,arguments)}}})()"#;
/// Finds the tab's main player as `m`; `T` is what HOOK remembered. `vp` is YouTube's own player around it: it keeps its own volume and
/// puts that back on every play, so there the volume has to go through it.
const FIND: &str = r#"const T=window[Symbol.for('ties')]||{els:[],acts:{}},l=[...new Set([...document.querySelectorAll('video,audio'),...T.els])].filter(m=>m.currentSrc||m.srcObject),m=l.find(m=>!m.paused&&!m.muted)||l.find(m=>!m.paused&&!m.loop)||l.find(m=>m.currentTime>0&&!m.loop),yt=/(^|\.)youtube\.com$/.test(location.hostname)&&document.querySelector('.ytp-next-button'),nx=T.acts.nexttrack||(yt&&yt.offsetParent&&(()=>yt.click())),pv=T.acts.previoustrack,d=navigator.mediaSession&&navigator.mediaSession.metadata,bx=/(^|\.)youtube\.com$/.test(location.hostname)&&(m&&m.closest&&m.closest('.html5-video-player')||document.getElementById('movie_player')),vp=bx&&bx.setVolume&&bx.getVolume&&bx.isMuted&&bx.unMute?bx:null;"#;
fn ask(app: &AppHandle, labels: &[String], js: &str, wait: u64) -> Vec<(String, serde_json::Value)> {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut left = labels.iter().filter(|l| app.get_webview(l).is_some_and(|v| { let (tx, l) = (tx.clone(), l.to_string()); v.eval_with_callback(js, move |s| { let _ = tx.send((l.clone(), s)); }).is_ok() })).count();
    let (end, mut out) = (std::time::Instant::now() + std::time::Duration::from_millis(wait), vec![]);
    // A page that is still loading or stuck must not hold up the others.
    while left > 0 { let Ok((l, s)) = rx.recv_timeout(end.saturating_duration_since(std::time::Instant::now())) else { break }; left -= 1; if let Ok(v) = serde_json::from_str(&s) { out.push((l, v)); } }
    out
}
/// Every tab that has something to play: (label, address, what it says).
pub fn playing(app: &AppHandle) -> Vec<(String, String, serde_json::Value)> {
    let tabs: Vec<(String, String)> = lock(&app.state::<Web>().tabs).iter().filter(|t| !t.plain).map(|t| (t.label.clone(), t.url.clone())).collect();
    if tabs.is_empty() { return vec![]; }
    let js = format!("(()=>{{{FIND}return m?{{title:String(d&&d.title||document.title).slice(0,200),artist:String(d&&d.artist||'').slice(0,120),playing:!m.paused&&(m.currentTime>0||m.readyState>2),position:m.currentTime,length:m.duration<86400?m.duration:0,volume:vp?vp.getVolume()/100:m.volume,muted:vp?vp.isMuted():m.muted,next:!!nx,prev:!!pv,art:!!(d&&d.artwork&&d.artwork.length)}}:null}})()");
    let said: std::collections::HashMap<_, _> = ask(app, &tabs.iter().map(|t| t.0.clone()).collect::<Vec<_>>(), &js, 500).into_iter().collect();
    // Beside a heavy game a page may answer too late. Until it does, what it said last still counts, or it would drop out of the list and a shortcut would steer another one.
    type Said = Vec<(String, String, serde_json::Value, std::time::Instant)>;
    static LAST: Mutex<Said> = Mutex::new(vec![]);
    let mut last = lock(&LAST);
    last.retain(|k| k.3.elapsed().as_secs() < 15 && !said.contains_key(&k.0) && tabs.iter().any(|t| t.0 == k.0 && t.1 == k.1));
    for (l, v) in said { if let Some(t) = tabs.iter().find(|t| t.0 == l && v.is_object()) { last.push((l, t.1.clone(), v, std::time::Instant::now())); } }
    tabs.iter().filter_map(|t| last.iter().find(|k| k.0 == t.0)).map(|k| (k.0.clone(), k.1.clone(), k.2.clone())).collect()
}
pub fn has_plain(app: &AppHandle) -> bool { lock(&app.state::<Web>().tabs).iter().any(|t| t.plain) }
pub fn steer(app: &AppHandle, label: &str, action: &str, value: f64) -> Result<(), String> {
    let v = if value.is_finite() { value } else { 0.0 };
    let act = match action {
        "toggle" => "m.paused?m.play():m.pause()".into(), "play" => "m.play()".into(), "pause" => "m.pause()".into(), "next" => "nx&&nx({action:'nexttrack'})".into(), "prev" => "pv&&pv({action:'previoustrack'})".into(),
        "seek" => format!("m.currentTime={}", v.max(0.0)), "volume" => { let v = v.clamp(0.0, 1.0); format!("if(vp){{vp.unMute();vp.setVolume({})}}else{{m.muted=false;m.volume={v}}}", (v * 100.0).round()) }
        "mute" => { let on = v == 1.0; format!("if(vp){{vp.{}()}}else{{m.muted={on}}}", if on { "mute" } else { "unMute" }) }
        _ => return Err(tr("Geçersiz istek").into()),
    };
    let done = ask(app, &[label.to_string()], &format!("(()=>{{{FIND}if(!m)return false;{act};return true}})()"), 4000);
    match done.first() { Some(d) if d.1 == true => Ok(()), Some(_) => Err(tr("Bu sekmede çalan bir şey yok").into()), None => Err(tr("Sekme şu an cevap vermiyor").into()) }
}
/// The tab's cover picture, fetched by the page itself.
pub fn picture(app: &AppHandle, label: &str) -> Option<String> {
    let js = format!("(()=>{{{FIND}const a=d&&d.artwork&&d.artwork[d.artwork.length-1],u=a&&a.src;if(!u||!T.acts)return '-';if(T.art&&T.art.u===u)return T.art.d;const A=T.art={{u,d:''}};fetch(u).then(r=>r.blob()).then(b=>{{if(b.size>2e6)throw 0;const f=new FileReader();f.onload=()=>A.d=f.result;f.readAsDataURL(b)}}).catch(()=>A.d='-');return ''}})()");
    for _ in 0..8 {
        let s = ask(app, &[label.to_string()], &js, 500).pop()?.1.as_str()?.to_string();
        if !s.is_empty() { return (s.starts_with("data:image/") && s.len() < 4_000_000).then_some(s); }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    None
}

/// Opens an address in the built-in browser, or just brings the browser forward.
#[tauri::command(async)]
pub fn web_open(app: AppHandle, url: Option<String>, big: bool, own: Option<bool>) -> Result<(), String> {
    let w = app.state::<Web>();
    if let (Some(u), true) = (url.as_deref().and_then(address), own != Some(true)) { if crate::guest::free(&app, &u, big)? { return Ok(()); } }
    let _one = lock(&w.opening);
    let url = match url { Some(u) => Some(address(&u).ok_or(tr("Bu adres açılamıyor"))?), None => None };
    window(&app, big).map_err(|e| e.to_string())?;
    if url.as_ref().is_some_and(|u| !plain(u)) && Prefs::load().block_ads { if let Err(e) = fetch_blocker(&app) { eprintln!("{e}"); } }
    // The same site twice means "go back to it": music keeps playing in its tab.
    if let Some(u) = url.as_ref().filter(|u| u.path() == "/" && u.query().is_none()) {
        let same = lock(&w.tabs).iter().find(|t| place_of(&app, &t.label) == Place::Window && Url::parse(&t.url).is_ok_and(|x| x.host_str() == u.host_str())).cloned();
        if let Some(t) = same { *lock(&w.active) = t.label; layout(&app); tell(&app); return Ok(()); } }
    match url { Some(u) => add_tab(&app, u), None => { tell(&app); Ok(()) } }
}
fn active(app: &AppHandle) -> Option<tauri::Webview> { let l = lock(&app.state::<Web>().active).clone(); app.get_webview(&l) }
pub fn back(app: &AppHandle) { if crate::guest::big_back() { return; } if let Some(v) = active(app) { let _ = v.eval("history.back()"); } }
/// Console mode is over: its full-screen browser would cover the desktop window.
pub fn leave_big(app: &AppHandle) {
    crate::guest::big_hide();
    if !app.state::<Web>().big.swap(false, Relaxed) { return; }
    if let Some(w) = app.get_window("web") { if !crate::quiet() { let _ = w.set_fullscreen(false); } let _ = w.hide(); }
}
/// Music goes on playing while it is out of sight.
pub fn hide(app: &AppHandle) {
    crate::guest::big_hide();
    if let Some(w) = app.get_window("web") { let _ = w.hide(); }
    if let Some(c) = crate::screens::console(app) { let _ = c.set_focus(); }
}
#[tauri::command(async)]
pub fn web_do(app: AppHandle, state: State<Web>, action: String, value: Option<String>) -> Result<(), String> {
    let win = app.get_window("web").ok_or(tr("Tarayıcı kapalı"))?;
    let text = |e: tauri::Error| e.to_string();
    match (action.as_str(), value) {
        ("go", Some(v)) => { let u = address(&v).ok_or(tr("Bu adres açılamıyor"))?; match active(&app) { Some(p) if !plain(&u) => p.navigate(u).map_err(text)?, _ => add_tab(&app, u)? } }
        ("new", v) => { drop(win); return web_open(app.clone(), Some(v.unwrap_or("https://duckduckgo.com/?q=".into())), state.big.load(Relaxed), Some(true)); }
        ("back", _) => back(&app),
        ("forward", _) => if let Some(v) = active(&app) { v.eval("history.forward()").map_err(text)?; },
        ("reload", _) => if let Some(v) = active(&app) { v.reload().map_err(text)?; },
        ("select", Some(l)) => { if lock(&state.tabs).iter().any(|t| t.label == l) { *lock(&state.active) = l; layout(&app); } }
        ("close", Some(l)) => {
            let next = { let mut t = lock(&state.tabs); let Some(i) = t.iter().position(|t| t.label == l) else { return Ok(()) }; t.remove(i); let d = [lock(&state.docked).clone(), lock(&state.popped).clone()]; t[i.min(t.len())..].iter().chain(t[..i.min(t.len())].iter().rev()).find(|t| !d.contains(&t.label)).map(|t| t.label.clone()) };
            if let Some(v) = app.get_webview(&l) { v.close().map_err(text)?; }
            let mut a = lock(&state.active); if *a == l { *a = next.unwrap_or_default(); } drop(a);
            layout(&app);
        }
        ("block", Some(v)) => { Prefs::patch(serde_json::json!({ "blockAds": v == "on" }))?; if v == "on" { fetch_blocker(&app)?; if let Some(p) = lock(&state.tabs).iter().find(|t| !t.plain).and_then(|t| app.get_webview(&t.label)) { raise(&p); ready(); } } switch(&app, v == "on"); if let Some(p) = active(&app) { let _ = p.reload(); } }
        ("hide", _) => hide(&app),
        ("pop", _) => { let l = lock(&state.active).clone(); return pop_open(app.clone(), None, Some(l)); }
        ("min", _) => win.minimize().map_err(text)?,
        ("max", _) => if win.is_maximized().map_err(text)? { win.unmaximize().map_err(text)? } else { win.maximize().map_err(text)? },
        ("quit", _) => win.close().map_err(text)?,
        ("drag", _) => win.start_dragging().map_err(text)?,
        _ => return Err(tr("Geçersiz istek").into()),
    }
    tell(&app);
    Ok(())
}
/// Signs out everywhere in the built-in browser. Only possible while it is closed, because the files are in use otherwise.
#[tauri::command(async)]
pub fn web_forget(app: AppHandle) -> Result<(), String> {
    // A page at the side uses the same files.
    if pop_do(app.clone(), "close".into(), None).is_ok() { std::thread::sleep(std::time::Duration::from_millis(1500)); }
    crate::media::forget_songs(); crate::spot::forget();
    Prefs::patch(serde_json::json!({ "browserFrom": "" }))?;
    let side = !lock(&app.state::<Web>().docked).is_empty();
    if side { let _ = dock_do(app.clone(), "close".into()); if app.get_window("web").is_none() { std::thread::sleep(std::time::Duration::from_millis(1500)); } }
    crate::accounts::forget(&app);
    if let Some(w) = app.get_window("web") { let _ = w.destroy(); std::thread::sleep(std::time::Duration::from_millis(1500)); }
    for d in ["browser", "browser-plain"] { let d = base().join(d); if d.is_dir() { fs::remove_dir_all(&d).map_err(|_| tr("Tarayıcı hâlâ kapanıyor, birkaç saniye sonra tekrar dene"))?; } }
    let _ = fs::remove_file(base().join("extensions-added"));
    UP.store(0, Relaxed);
    Ok(())
}

// ---------- blocker ----------
fn folder() -> PathBuf { base().join("extensions").join("ubol") }
/// 0 = not loaded since the start, 1 = loading, 2 = ready.
static UP: AtomicU8 = AtomicU8::new(0);
/// Makes sure the browser profile has the blocker. It stays in the profile, so this only adds it when it is missing or was updated.
fn raise(v: &tauri::Webview) {
    if UP.compare_exchange(0, 1, Relaxed, Relaxed).is_err() { return; }
    let (tag, added) = (fs::read_to_string(base().join("extensions-checked")).unwrap_or_default(), base().join("extensions-added"));
    let same = !tag.is_empty() && fs::read_to_string(&added).is_ok_and(|t| t == tag);
    let done = v.with_webview(move |p| unsafe {
        let Ok(profile) = p.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_13>()).and_then(|c| c.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) else { return UP.store(2, Relaxed) };
        let there = profile.clone();
        let asked = profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
            let mut n = 0;
            if let Some(l) = list { let _ = l.Count(&mut n); }
            if same && n > 0 { UP.store(2, Relaxed); return Ok(()); }
            let r = there.AddBrowserExtension(&windows::core::HSTRING::from(folder().as_path()), &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |r, _| {
                if r.is_ok() { let _ = fs::write(&added, &tag); }
                // It needs a moment to switch its lists on.
                std::thread::spawn(|| { std::thread::sleep(std::time::Duration::from_millis(2000)); UP.store(2, Relaxed); });
                Ok(())
            })));
            if r.is_err() { UP.store(2, Relaxed); }
            Ok(())
        })));
        if asked.is_err() { UP.store(2, Relaxed); }
    });
    if done.is_err() { UP.store(2, Relaxed); }
}
/// Who uses our own browser gets it ready while the panel opens: the first page then need not wait for the blocker.
pub fn warm(app: &AppHandle) {
    if crate::guest::linked().is_some() || UP.load(Relaxed) != 0 || !Prefs::load().block_ads || !folder().join("manifest.json").is_file() || !base().join("browser").is_dir() || !lock(&app.state::<Web>().tabs).is_empty() { return; }
    match crate::accounts::seed(app, false) { Ok(v) => raise(&v), Err(e) => eprintln!("{e}") }
}
fn switch(app: &AppHandle, on: bool) {
    let Some(v) = lock(&app.state::<Web>().tabs).iter().find(|t| !t.plain).and_then(|t| app.get_webview(&t.label)) else { return };
    let _ = v.with_webview(move |p| unsafe {
        let Ok(profile) = p.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_13>()).and_then(|c| c.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile7>()) else { return };
        let _ = profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
            if let Some(l) = list { let mut n = 0; l.Count(&mut n)?; for i in 0..n { l.GetValueAtIndex(i)?.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))))?; } }
            Ok(())
        })));
    });
}
pub fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let exe = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()) + r"\System32\curl.exe";
    let o = Command::new(exe).args(["-sfL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "5", "-A", "TiesTweaker"]).args(args).creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(o.stdout) } else { Err(tr("Reklam engelleyici indirilemedi, internetini kontrol et").into()) }
}
pub fn sha256(data: &[u8]) -> String {
    use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    let mut out = [0u8; 32];
    let ok = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) } == 0;
    if ok { out.iter().map(|b| format!("{b:02x}")).collect() } else { String::new() }
}
/// Installs the blocker the first time and looks for a newer one once a week.
fn fetch_blocker(app: &AppHandle) -> Result<(), String> { blocker(app, false) }
/// Looks for a newer one now and then, long before a page is wanted.
pub fn renew(app: &AppHandle) { if Prefs::load().block_ads && folder().join("manifest.json").is_file() { if let Err(e) = blocker(app, true) { eprintln!("{e}"); } } }
fn blocker(app: &AppHandle, update: bool) -> Result<(), String> {
    let (dir, stamp) = (folder(), base().join("extensions-checked"));
    let have = dir.join("manifest.json").is_file();
    let fresh = fs::metadata(&stamp).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() < 7 * 86_400);
    // A folder in use cannot be replaced, so updates wait until no page is open.
    if have && (fresh || !lock(&app.state::<Web>().tabs).is_empty() || !update) { return Ok(()); }
    let say = |t: &str| { *lock(&app.state::<Web>().blocker) = t.into(); tell(app); };
    let work = || -> Result<(), String> {
        let v: serde_json::Value = serde_json::from_slice(&curl(&["--max-time", if have { "6" } else { "20" }, "https://api.github.com/repos/uBlockOrigin/uBOL-home/releases/latest"])?).map_err(|_| tr("Sürüm bilgisi okunamadı"))?;
        let tag = v["tag_name"].as_str().unwrap_or_default().to_string();
        if have && fs::read_to_string(&stamp).is_ok_and(|s| s == tag) { return fs::write(&stamp, &tag).map_err(|e| e.to_string()); }
        let a = v["assets"].as_array().and_then(|a| a.iter().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with(".chromium.zip")))).ok_or(tr("Reklam engelleyicinin dosyası bulunamadı"))?;
        let (url, hash) = (a["browser_download_url"].as_str().unwrap_or_default(), a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or_default().to_string());
        if !url.starts_with("https://github.com/uBlockOrigin/uBOL-home/releases/download/") || hash.len() != 64 { return Err(tr("Reklam engelleyicinin kaynağı doğrulanamadı").into()); }
        let zip = curl(&["--max-time", "120", url])?;
        if sha256(&zip) != hash { return Err(tr("İndirilen reklam engelleyici doğrulanamadı, kurulmadı").into()); }
        let text = |e: std::io::Error| e.to_string();
        let (file, new) = (base().join("ubol.zip"), base().join("ubol-new"));
        let _ = fs::remove_dir_all(&new);
        fs::create_dir_all(&new).and_then(|_| fs::create_dir_all(dir.parent().unwrap())).and_then(|_| fs::write(&file, &zip)).map_err(text)?;
        let tar = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()) + r"\System32\tar.exe";
        let ok = Command::new(tar).arg("-xf").arg(&file).arg("-C").arg(&new).creation_flags(0x0800_0000).status().map_err(text)?.success();
        let _ = fs::remove_file(&file);
        if !ok || !new.join("manifest.json").is_file() { return Err(tr("Reklam engelleyici açılamadı").into()); }
        if dir.is_dir() { fs::remove_dir_all(&dir).map_err(text)?; }
        fs::rename(&new, &dir).and_then(|_| fs::write(&stamp, &tag)).map_err(text)
    };
    say(if have { "" } else { "Reklam engelleyici kuruluyor (9 MB)…" });
    let r = work();
    say(match &r { Err(e) if !have => e, _ => "" });
    if have { Ok(()) } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn understands_what_was_typed() {
        let a = |t: &str| address(t).map(|u| u.to_string());
        assert_eq!(a("music.youtube.com").unwrap(), "https://music.youtube.com/");
        assert_eq!(a("http://example.com/a b").unwrap(), "http://example.com/a%20b");
        assert_eq!(a("cs2 fps ayarı").unwrap(), "https://duckduckgo.com/?q=cs2+fps+ayar%C4%B1");
        assert!(a("javascript:alert(1)").unwrap().starts_with("https://duckduckgo.com/"));
        assert!(a("http://tauri.localhost/index.html").is_none() && a("  ").is_none());
        assert!(!a("tauri.localhost").unwrap().contains("//tauri.localhost"));
        assert!(plain(&address("open.spotify.com").unwrap()) && !plain(&address("notspotify.com").unwrap()));
    }
    #[test]
    fn hashes() { assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
}
