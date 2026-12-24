//! The browser the user already has open. "Tarayıcında aç" goes there: first to a tab that is already on that site, else a new one
//! in the browser used last, else the default browser. Tabs are read by their names in the browser's own tab strip, never from the page.
//! Only when the user asks an old song to go on, the play button of that one page is looked up and pressed.
use ties_core::lang::{tf, tr};
use crate::{lock, media, screens};
use std::{collections::VecDeque, os::windows::process::CommandExt, path::Path, sync::{atomic::{AtomicIsize, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Url};
use windows::{core::Interface, Win32::{Foundation::HWND, System::{Com::*, Variant::VARIANT}, UI::Accessibility::*}};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const BROWSERS: &[&str] = &["msedge.exe", "chrome.exe", "firefox.exe", "brave.exe", "opera.exe", "vivaldi.exe", "zen.exe", "arc.exe", "chromium.exe", "librewolf.exe"];
pub struct Open { pub window: isize, pub exe: String }
/// Browser windows, the one used last first.
pub fn open() -> Vec<Open> { of(BROWSERS) }
/// Windows of these programs, whatever they show.
pub fn of_program(names: &[&str]) -> Vec<isize> { of(names).into_iter().map(|o| o.window).collect() }
fn of(names: &[&str]) -> Vec<Open> {
    unsafe extern "system" fn each(w: windows_sys::Win32::Foundation::HWND, out: isize) -> i32 {
        let (mut class, mut pid) = ([0u16; 64], 0);
        if IsWindowVisible(w) == 0 || GetWindowTextLengthW(w) == 0 || !GetWindow(w, GW_OWNER).is_null() { return 1; }
        let n = GetClassNameW(w, class.as_mut_ptr(), 64);
        let c = String::from_utf16_lossy(&class[..n.max(0) as usize]);
        if c.starts_with("Chrome_WidgetWin") || c == "MozillaWindowClass" { GetWindowThreadProcessId(w, &mut pid); (*(out as *mut Vec<(isize, u32)>)).push((w as isize, pid)); }
        1
    }
    let mut v: Vec<(isize, u32)> = vec![];
    unsafe { EnumWindows(Some(each), &mut v as *mut _ as isize) };
    let paths = ties_core::procs::Paths::new();
    v.into_iter().filter_map(|(window, pid)| paths.of(pid).filter(|p| Path::new(p).file_name().is_some_and(|n| names.contains(&n.to_string_lossy().to_lowercase().as_str()))).map(|exe| Open { window, exe })).collect()
}

/// The name a window has for the taskbar. A browser's window without tabs has its address in there.
pub fn app_id(w: isize) -> Option<String> {
    use windows::{core::GUID, Win32::{Foundation::PROPERTYKEY, UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow}}};
    unsafe { let s: IPropertyStore = SHGetPropertyStoreForWindow(HWND(w as _)).ok()?; s.GetValue(&PROPERTYKEY { fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3), pid: 5 }).ok().map(|v| v.to_string()) }
}

pub fn with_ui<T: Send>(f: impl FnOnce(&IUIAutomation, &IUIAutomationTreeWalker) -> Option<T> + Send) -> Option<T> {
    std::thread::scope(|s| s.spawn(|| unsafe {
        let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let r = (|| { let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?; let walk = ui.ControlViewWalker().ok()?; f(&ui, &walk) })();
        if ok { CoUninitialize(); }
        r
    }).join()).ok()?
}
/// Goes through a window's own controls; `each` says true when it has seen enough. Pages are handed over but not entered.
unsafe fn controls(walk: &IUIAutomationTreeWalker, top: &IUIAutomationElement, mut each: impl FnMut(&IUIAutomationElement, UIA_CONTROLTYPE_ID) -> bool) {
    let (mut queue, mut left) = (VecDeque::from([top.clone()]), 3000);
    while let Some(e) = queue.pop_front() {
        let mut next = walk.GetFirstChildElement(&e).ok();
        while let Some(c) = next {
            left -= 1;
            let kind = c.CurrentControlType().unwrap_or_default();
            if left == 0 || each(&c, kind) { return; }
            next = walk.GetNextSiblingElement(&c).ok();
            if ![UIA_DocumentControlTypeId, UIA_TabItemControlTypeId, UIA_ButtonControlTypeId, UIA_EditControlTypeId].contains(&kind) { queue.push_back(c); }
        }
    }
}
unsafe fn name(e: &IUIAutomationElement) -> String { e.CurrentName().map(|n| n.to_string()).unwrap_or_default() }

/// Is a tab called `tab` on `site`? Spotify's tab is named after the song while it plays: "Şarkı • Sanatçı".
fn on_site(tab: &str, site: &str, last: &str) -> bool {
    if site == "Spotify" { return tab.contains("Spotify") || (!last.is_empty() && tab.contains('•') && tab.contains(last)); }
    media::site_in_title(&[], &format!("x - {tab}")) == Some(site)
}
/// Makes the site's tab the front one of its window, without bringing the window forward.
fn to_tab(site: &str, last: &str) -> Option<isize> {
    let all = open();
    let windows: Vec<isize> = all.iter().map(|o| o.window).collect();
    with_ui(move |ui, walk| unsafe {
        windows.iter().find_map(|w| {
            let top = ui.ElementFromHandle(HWND(*w as _)).ok()?;
            let mut hit = None;
            controls(walk, &top, |e, kind| { if kind == UIA_TabItemControlTypeId && on_site(&name(e), site, last) { hit = Some(e.clone()); } hit.is_some() });
            let e = hit?;
            let pick = e.GetCurrentPattern(UIA_SelectionItemPatternId).and_then(|p| p.cast::<IUIAutomationSelectionItemPattern>()).and_then(|p| p.Select());
            if pick.is_err() { e.GetCurrentPattern(UIA_LegacyIAccessiblePatternId).and_then(|p| p.cast::<IUIAutomationLegacyIAccessiblePattern>()).and_then(|p| p.DoDefaultAction()).ok()?; }
            Some(*w)
        })
    })
}
/// Windows only tells a song's name, not the site, when its tab is in the background. The tab's name knows more.
pub fn site_of_song(title: &str) -> Option<&'static str> {
    let windows: Vec<isize> = open().iter().map(|o| o.window).collect();
    let title = title.to_string();
    with_ui(move |ui, walk| unsafe {
        windows.iter().find_map(|w| {
            let mut hit = None;
            controls(walk, &ui.ElementFromHandle(HWND(*w as _)).ok()?, |e, kind| {
                if kind == UIA_TabItemControlTypeId { let n = name(e); if n.contains(&title) { hit = media::site_in_title(&[], &n).or_else(|| n.contains('•').then_some("Spotify")); } }
                hit.is_some()
            });
            hit
        })
    })
}
/// Presses play in the page in front of that window: players keep that button at the bottom.
fn press_play(window: isize) -> bool {
    let end = Instant::now() + Duration::from_secs(9);
    with_ui(move |ui, walk| unsafe {
        while Instant::now() < end {
            let mut page = None;
            if let Ok(top) = ui.ElementFromHandle(HWND(window as _)) { controls(walk, &top, |e, kind| { if kind == UIA_DocumentControlTypeId { page = Some(e.clone()); } page.is_some() }); }
            let found = page.and_then(|p| ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).and_then(|c| p.FindAll(TreeScope_Descendants, &c)).ok());
            let mut best: Option<(i32, IUIAutomationElement)> = None;
            if let Some(l) = found { for i in 0..l.Length().unwrap_or(0) {
                let Ok(e) = l.GetElement(i) else { continue };
                if ![tr("Çal"), "Oynat", "Play", "Abspielen", "Lecture", "Reproducir"].contains(&name(&e).trim()) || !e.CurrentIsEnabled().is_ok_and(|b| b.as_bool()) { continue; }
                let at = e.CurrentBoundingRectangle().map(|r| r.bottom).unwrap_or(0);
                if best.as_ref().is_none_or(|b| at >= b.0) { best = Some((at, e)); }
            } }
            if let Some((_, e)) = best { return e.GetCurrentPattern(UIA_InvokePatternId).and_then(|p| p.cast::<IUIAutomationInvokePattern>()).and_then(|p| p.Invoke()).ok(); }
            std::thread::sleep(Duration::from_millis(400));
        }
        None
    }).is_some()
}

/// The window our last request went to.
static USED: AtomicIsize = AtomicIsize::new(0);
fn start(exe: &str, url: &str) -> Result<(), String> {
    let mut c = std::process::Command::new(exe);
    // Tests never reach the user's own browser: they bring one with a profile of its own.
    if crate::quiet() { c.arg(format!("--user-data-dir={}", std::env::var("TIES_EDGE_PROFILE").map_err(|_| tr("Testler tarayıcı açmaz"))?)); }
    c.arg(url).creation_flags(0x0800_0000).spawn().map(|_| ()).map_err(|e| e.to_string())
}
/// Opens `url`, or goes to the tab that is already there. True = it was already there.
fn go(url: &Url, site: &str, last: &str) -> Result<bool, String> {
    if let Some(w) = to_tab(site, last) { USED.store(w, Relaxed); return Ok(true); }
    match open().iter().find(|o| !crate::guest::is_guest(o.window)) {
        Some(o) => { start(&o.exe, url.as_str())?; USED.store(o.window, Relaxed); }
        None if crate::quiet() => return Err(tr("Testler tarayıcı açmaz").into()),
        None => { crate::host::start(url.as_str(), "", "")?; USED.store(0, Relaxed); }
    }
    Ok(false)
}
/// A new page pulls its browser to the front. Over a game or in console mode our own screen takes that place back.
fn stay(app: &AppHandle) {
    let Some(w) = screens::on_top(app) else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        let end = Instant::now() + Duration::from_secs(4);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(150));
            if !w.is_visible().unwrap_or(false) { return; }
            let front = unsafe { GetForegroundWindow() } as isize;
            if open().iter().any(|o| o.window == front) { if !crate::quiet() { let _ = w.set_focus(); } let _ = tauri::Emitter::emit(&app, "refocus", ()); return; }
        }
    });
}
#[derive(serde::Serialize)]
pub struct Went { there: bool, stayed: bool }
#[tauri::command(async)]
pub fn outside_open(app: AppHandle, url: String) -> Result<Went, String> {
    let u = Url::parse(&url).ok().filter(|u| u.scheme() == "https").ok_or(tr("Bu adres açılamıyor"))?;
    let site = media::site_of(u.as_str());
    let stayed = screens::on_top(&app).is_some();
    let there = go(&u, &site, &media::last_title(&site))?;
    if stayed { if !there { stay(&app); } } else { bring()?; }
    Ok(Went { there, stayed })
}
fn bring() -> Result<(), String> {
    let used = USED.load(Relaxed);
    let all = open();
    let w = all.iter().find(|o| o.window == used).or(all.first()).ok_or(tr("Açık tarayıcı yok"))?.window as windows_sys::Win32::Foundation::HWND;
    if !crate::quiet() { unsafe { if IsIconic(w) != 0 { ShowWindow(w, SW_RESTORE); } SetForegroundWindow(w); } }
    Ok(())
}
/// Brings the browser of the last request to the front.
#[tauri::command(async)]
pub fn outside_front() -> Result<(), String> { bring() }

/// The song that played last goes on: its tab comes forward inside its browser and play is pressed there.
pub fn resume(app: &AppHandle, site: &str, url: &str, last: &str) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = lock(&ONE);
    let there = go(&Url::parse(url).map_err(|e| e.to_string())?, site, last)?;
    if !there { stay(app); std::thread::sleep(Duration::from_millis(2500)); }
    let w = match USED.load(Relaxed) { 0 => open().first().map(|o| o.window), w => Some(w) };
    if w.is_some_and(press_play) { Ok(()) } else { Err(tf("{0} açık ama çal düğmesine ulaşılamadı. Tarayıcıya geçip oradan başlat.", &[&site])) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_a_tab() {
        assert!(on_site("Spotify – Web Player", "Spotify", "") && on_site("Şarkı • Sanatçı", "Spotify", "Şarkı") && !on_site("Şarkı • Sanatçı", "Spotify", "") && !on_site("Başka • Biri", "Spotify", "Şarkı"));
        assert!(on_site("Bir video - YouTube", "YouTube", "") && on_site("YouTube", "YouTube", "") && !on_site("Şarkı - YouTube Music", "YouTube", "") && on_site("Şarkı - YouTube Music - Ses çalınıyor", "YouTube Music", ""));
        assert!(!on_site("Kedi videoları", "YouTube", ""));
    }
}
