//! Spotify inside the panel. The linked browser runs Spotify's own page unseen, with the account that is signed in there; the panel shows
//! the lists of that page in its own look and presses that page's own buttons, through the interface Windows has for screen readers.
//! No password, cookie or key is involved. Everything is found by addresses and roles, never by words: the page may be in any language.
use ties_core::lang::tr;
use crate::{guest, lock, media, outside::with_ui};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Url};
use windows::{core::{Interface, BSTR}, Win32::{Foundation::HWND, System::Variant::VARIANT, UI::Accessibility::*}};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Item { uri: String, title: String, sub: String }
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Track { /** place in the list, 0 = it has none */ n: u32, uri: String, title: String, by: String, time: String }
#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct View { /** somebody is signed in */ signed: bool, url: String, title: String, library: Vec<Item>, tracks: Vec<Track>, items: Vec<Item> }

/// One thing on the page, in reading order.
#[derive(Clone, Debug, Default)]
struct Node { kind: i32, role: String, name: String, id: String, value: String }
const TEXT: i32 = 50020; const BUTTON: i32 = 50000; const LINK: i32 = 50005;

fn text(n: &Node) -> bool { n.kind == TEXT && n.role != "heading" && !n.name.trim().is_empty() }
/// "spotify:playlist:…" out of an element's own name in the page.
fn uri_in(id: &str, mark: &str) -> Option<String> {
    let u = id.strip_prefix(mark)?;
    let p: Vec<&str> = u.split(':').collect();
    (p.len() >= 3 && p[0] == "spotify").then(|| format!("spotify:{}:{}", p[1], p[2].split('-').next().filter(|x| x.len() == 22).unwrap_or(p[2])))
}
/// The same out of an address: /intl-tr/track/ID
fn uri_of(url: &str, kinds: &[&str]) -> Option<String> {
    let u = Url::parse(url).ok()?;
    let p: Vec<&str> = u.path_segments()?.collect();
    let i = p.iter().position(|s| kinds.contains(s))?;
    p.get(i + 1).filter(|x| !x.is_empty()).map(|x| format!("spotify:{}:{x}", p[i]))
}
fn clock(s: &str) -> bool { let p: Vec<&str> = s.trim().split(':').collect(); (2..=3).contains(&p.len()) && p.iter().enumerate().all(|(i, x)| x.chars().all(|c| c.is_ascii_digit()) && (if i == 0 { (1..=3).contains(&x.len()) } else { x.len() == 2 })) }
/// Where the middle of the page starts and ends.
fn main_part(l: &[Node]) -> (usize, usize) {
    let Some(a) = l.iter().position(|n| n.role == "main") else { return (0, 0) };
    (a, l[a + 1..].iter().position(|n| ["complementary", "navigation", "contentinfo"].contains(&n.role.as_str())).map_or(l.len(), |i| a + 1 + i))
}
/// A row in the library or a card in the middle, with the numbers of its two buttons: open and play.
struct Spot { item: Item, open: usize, play: usize }
fn items_in(l: &[Node], from: usize, to: usize, title: &str, sub: &str) -> Vec<Spot> {
    let (mut out, mut buttons): (Vec<Spot>, Vec<usize>) = (vec![], vec![]);
    for i in from..to {
        if l[i].kind == BUTTON { buttons.push(i); continue; }
        let Some(uri) = uri_in(&l[i].id, title) else { continue };
        let end = (i + 1..to.min(i + 24)).find(|j| l[*j].kind == BUTTON || l[*j].role == "row" || uri_in(&l[*j].id, title).is_some()).unwrap_or(to.min(i + 24));
        let second = if sub.is_empty() { None } else { (i + 1..end).find(|j| l[*j].id.starts_with(sub)) };
        let words = |a: usize, b: usize| (a..b).filter(|j| text(&l[*j])).map(|j| l[j].name.trim().to_string()).collect::<Vec<_>>();
        let t = words(i + 1, second.unwrap_or(end));
        let (name, rest) = match second { Some(s) => (t.first().cloned(), words(s + 1, end)), None => (t.first().cloned(), t.get(1..).unwrap_or_default().to_vec()) };
        // Without a name of its own the group around it carries it.
        let name = name.or_else(|| Some(l[i].name.trim().to_string()).filter(|n| !n.is_empty())).or_else(|| buttons.first().and_then(|b| b.checked_sub(1)).map(|g| l[g].name.trim().to_string()));
        let mut rest = rest; rest.dedup();
        if let (Some(title), Some(&play)) = (name.filter(|n| !n.is_empty()), buttons.last()) {
            let open = buttons[buttons.len().saturating_sub(2)];
            if !out.iter().any(|s| s.item.uri == uri) { out.push(Spot { item: Item { uri, title, sub: rest.join(" ").replace(" ,", ",") }, open, play }); }
        }
        buttons.clear();
    }
    out
}
/// The library beside the middle, row by row. Spotify draws these rows in several ways: only the address somewhere in the row is sure.
fn library(l: &[Node]) -> Vec<Spot> {
    const KINDS: &[&str] = &["playlist", "album", "artist", "show", "collection"];
    let (a, b) = main_part(l);
    let rows: Vec<usize> = (0..l.len()).filter(|i| l[*i].role == "row" && !(a < b && (a..b).contains(i))).collect();
    let mut out: Vec<Spot> = vec![];
    for (k, &r) in rows.iter().enumerate() {
        let end = rows.get(k + 1).copied().unwrap_or(l.len()).min(r + 60);
        let end = (r + 1..end).find(|i| ["main", "complementary", "contentinfo", "navigation"].contains(&l[*i].role.as_str()) || l[*i].kind == 50015).unwrap_or(end);
        let at = |i: &usize| l[*i].id.find("spotify:").and_then(|p| uri_in(&l[*i].id[p..], "")).filter(|u| u.split(':').nth(1).is_some_and(|k| KINDS.contains(&k)));
        let Some(uri) = (r..end).find_map(|i| at(&i)) else { continue };
        let buttons: Vec<usize> = (r + 1..end).filter(|i| l[*i].kind == BUTTON).collect();
        let Some(&open) = buttons.first() else { continue };
        let words = |a: usize, b: usize| (a..b).filter(|j| text(&l[*j])).map(|j| l[j].name.trim().to_string()).collect::<Vec<_>>();
        let second = (r + 1..end).find(|i| l[*i].id.starts_with("listrow-subtitle-"));
        let named = (r + 1..end).find(|i| l[*i].id.starts_with("listrow-title-")).and_then(|t| words(t + 1, second.unwrap_or(end)).into_iter().next());
        let title = named.or_else(|| (r..open).map(|i| l[i].name.trim().to_string()).find(|n| !n.is_empty())).or_else(|| words(open, second.unwrap_or(end)).into_iter().next()).unwrap_or_else(|| l[open].name.trim().to_string());
        let mut rest = second.map(|s| words(s + 1, end)).unwrap_or_default(); rest.dedup();
        let play = *buttons.iter().rfind(|b| second.is_none_or(|s| **b < s)).unwrap_or(&open);
        if !title.is_empty() && !out.iter().any(|s| s.item.uri == uri) { out.push(Spot { item: Item { uri, title, sub: rest.join(" ").replace(" ,", ",") }, open, play }); }
    }
    out
}
fn cards(l: &[Node]) -> Vec<Spot> { let (a, b) = main_part(l); items_in(l, a, b, "card-title-", "") }
/// The songs in the middle: each with the number of its row and of its play button.
struct Song { track: Track, row: usize, play: usize }
fn songs(l: &[Node]) -> Vec<Song> {
    let (a, b) = main_part(l);
    let rows: Vec<usize> = (a..b).filter(|i| l[*i].role == "row").collect();
    let mut out = vec![];
    for (k, &r) in rows.iter().enumerate() {
        let end = rows.get(k + 1).copied().unwrap_or(b);
        let end = (r + 1..end).find(|i| ["region", "heading", "grid", "listbox"].contains(&l[*i].role.as_str())).unwrap_or(end);
        let Some(play) = (r + 1..end).find(|i| l[*i].kind == BUTTON) else { continue };
        let link = |kinds: &[&str]| (r + 1..end).filter(|i| l[*i].kind == LINK).filter_map(|i| uri_of(&l[i].value, kinds).map(|u| (u, l[i].name.trim().to_string()))).collect::<Vec<_>>();
        let (own, mut by) = (link(&["track", "episode"]), link(&["artist", "show"]).into_iter().map(|x| x.1).filter(|n| !n.is_empty()).collect::<Vec<_>>());
        by.dedup();
        let time = (r + 1..end).rev().find(|i| clock(&l[*i].name) && l[*i].kind != BUTTON).map(|i| l[i].name.trim().to_string()).unwrap_or_default();
        let (uri, title) = match own.into_iter().find(|x| !x.1.is_empty()) { Some(x) => x, None => (String::new(), (play + 1..end).find(|i| text(&l[*i]) && !by.contains(&l[*i].name.trim().to_string()) && !clock(&l[*i].name)).map(|i| l[i].name.trim().to_string()).unwrap_or_default()) };
        if title.is_empty() || (time.is_empty() && by.is_empty()) { continue; }
        let n = (r + 1..end).take(8).find_map(|i| if text(&l[i]) { l[i].name.trim().parse().ok() } else { None }).unwrap_or(0);
        out.push(Song { track: Track { n, uri, title, by: by.join(", "), time }, row: r, play });
    }
    out
}
/// The bar at the bottom: what Spotify itself says it plays.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bar { title: String, by: String, uri: String, position: f64, length: f64, pub shuffle: Option<bool>, /** 0 off, 1 the list, 2 this song */ pub repeat: Option<u8>, /** 0 to 1 */ pub volume: Option<f64> }
/// Its buttons in order: shuffle, back, play, next, repeat, and the slider for the place in the song.
fn bar_of(l: &[Node]) -> Option<(Bar, [usize; 5], usize)> {
    let secs = |s: &str| clock(s).then(|| s.trim().split(':').fold(0.0, |a, x| a * 60.0 + x.parse::<f64>().unwrap_or(0.0))).unwrap_or(0.0);
    (0..l.len()).filter(|i| l[*i].role == "complementary").find_map(|a| {
        let end = (a + 1..l.len()).find(|i| ["complementary", "main", "navigation"].contains(&l[*i].role.as_str())).unwrap_or(l.len());
        let s = (a + 1..end).find(|i| l[*i].kind == 50015)?;
        let b: Vec<usize> = (a + 1..s).filter(|i| l[*i].kind == BUTTON || l[*i].kind == 50002).collect();
        let five: [usize; 5] = b.get(b.len().checked_sub(5)?..)?.try_into().ok()?;
        let link = |kinds: &[&str]| (a + 1..s).filter(|i| l[*i].kind == LINK && !l[*i].name.trim().is_empty()).filter_map(|i| uri_of(&l[i].value, kinds).map(|u| (u, l[i].name.trim().to_string()))).collect::<Vec<_>>();
        let mut by: Vec<String> = link(&["artist", "show"]).into_iter().map(|x| x.1).collect(); by.dedup();
        // The cover is a link too; the name of the song is the last one before the people.
        let (uri, title) = link(&["track", "episode", "album"]).pop()?;
        let times: Vec<&str> = (a + 1..end).filter(|i| text(&l[*i]) && clock(&l[*i].name)).map(|i| l[i].name.trim()).collect();
        let (p, n) = l[s].value.split_once('/').map(|(p, n)| (secs(p), secs(n))).filter(|x| x.1 > 0.0).unwrap_or((times.first().map_or(0.0, |t| secs(t)), times.get(1).map_or(0.0, |t| secs(t))));
        Some((Bar { title, by: by.join(", "), uri, position: p, length: n, ..Default::default() }, five, s))
    })
}
/// Spotify puts its legal links beside the page only for visitors; whoever is signed in has the library there.
fn signed_out(l: &[Node]) -> bool { let (a, _) = main_part(l); a > 0 && l[..a].iter().any(|n| n.kind == LINK && n.value.contains("spotify.com/") && n.value.contains("/legal/")) }
fn view_of(l: &[Node]) -> View {
    let (a, b) = main_part(l);
    let lib = library(l);
    View {
        // A song in the bar needs an account too.
        signed: !lib.is_empty() || bar_of(l).is_some(), url: l.first().map(|n| n.value.clone()).unwrap_or_default(),
        title: (a..b).find(|i| l[*i].role == "heading").map(|i| l[i].name.trim().to_string()).unwrap_or_default(),
        library: lib.into_iter().map(|s| s.item).collect(), tracks: songs(l).into_iter().map(|s| s.track).collect(), items: cards(l).into_iter().map(|s| s.item).collect()
    }
}

// ---------- the page ----------
struct Page { ui: IUIAutomation, window: isize, nodes: Vec<Node>, parts: Vec<IUIAutomationElement> }
impl Page {
    /// Reads the page as it is now. Takes a moment, so it is asked for only when something may have changed.
    unsafe fn read(&mut self) -> Option<()> {
        unsafe {
            let ui = &self.ui;
            let c = ui.CreateCacheRequest().ok()?;
            for p in [UIA_NamePropertyId, UIA_ControlTypePropertyId, UIA_AutomationIdPropertyId, UIA_AriaRolePropertyId, UIA_ValueValuePropertyId] { c.AddProperty(p).ok()?; }
            c.SetTreeFilter(&ui.RawViewCondition().ok()?).ok()?; // the words inside links and rows too
            let top = ui.ElementFromHandle(HWND(self.window as _)).ok()?;
            let page = top.FindFirstBuildCache(TreeScope_Descendants, &ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from("RootWebArea"))).ok()?, &c).ok()?;
            let all = page.FindAllBuildCache(TreeScope_Subtree, &ui.CreateTrueCondition().ok()?, &c).ok()?;
            self.nodes.clear(); self.parts.clear();
            for i in 0..all.Length().ok()? {
                let Ok(e) = all.GetElement(i) else { continue };
                let s = |r: windows::core::Result<BSTR>| r.map(|s| s.to_string()).unwrap_or_default();
                let kind = e.CachedControlType().map(|k| k.0).unwrap_or(0);
                let value = if [LINK, 50015].contains(&kind) || i == 0 { e.GetCachedPropertyValue(UIA_ValueValuePropertyId).map(|v| v.to_string()).unwrap_or_default() } else { String::new() };
                self.nodes.push(Node { kind, role: s(e.CachedAriaRole()), name: s(e.CachedName()), id: s(e.CachedAutomationId()), value });
                self.parts.push(e);
            }
            if let Some((mut b, five, _)) = bar_of(&self.nodes) {
                // The page has no word for "shuffle is on", but paints that button in the accent colour; repeat is a box with three states.
                b.shuffle = self.parts[five[0]].CurrentClassName().ok().map(|c| c.to_string()).and_then(|c| if c.contains("accent") { Some(true) } else if c.contains("subdued") { Some(false) } else { None });
                b.repeat = (self.nodes[five[4]].kind == 50002).then(|| self.parts[five[4]].GetCurrentPattern(UIA_TogglePatternId).and_then(|p| p.cast::<IUIAutomationTogglePattern>()).and_then(|p| p.CurrentToggleState()).ok()).flatten().map(|t| t.0.clamp(0, 2) as u8);
                b.volume = self.loudness().and_then(|v| Some(v.CurrentValue().ok()? / v.CurrentMaximum().ok()?)).filter(|v| (0.0..=1.0).contains(v));
                *lock(&BAR) = Some((b, Instant::now()));
            }
            Some(())
        }
    }
    /// Spotify's own volume: the slider after the one for the place in the song. Asked for alone, because a hand on a slider does not wait.
    unsafe fn loudness(&self) -> Option<IUIAutomationRangeValuePattern> {
        unsafe {
            let c = self.ui.CreateCacheRequest().ok()?;
            c.AddProperty(UIA_ValueValuePropertyId).ok()?;
            let top = self.ui.ElementFromHandle(HWND(self.window as _)).ok()?;
            let all = top.FindAllBuildCache(TreeScope_Descendants, &self.ui.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(50015i32)).ok()?, &c).ok()?;
            let list: Vec<_> = (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()).collect();
            let i = list.iter().position(|e| e.GetCachedPropertyValue(UIA_ValueValuePropertyId).is_ok_and(|v| v.to_string().contains('/')))?;
            list.get(i + 1)?.GetCurrentPattern(UIA_RangeValuePatternId).and_then(|v| v.cast()).ok().filter(|v: &IUIAutomationRangeValuePattern| v.CurrentMaximum().is_ok_and(|m| m > 0.0 && m <= 100.0))
        }
    }
    unsafe fn press(&self, i: usize) -> Option<()> {
        unsafe {
            let e = self.parts.get(i)?;
            if self.nodes[i].kind == 50002 { if let Ok(p) = e.GetCurrentPattern(UIA_TogglePatternId).and_then(|p| p.cast::<IUIAutomationTogglePattern>()) { if p.Toggle().is_ok() { return Some(()); } } }
            if let Ok(p) = e.GetCurrentPattern(UIA_InvokePatternId).and_then(|p| p.cast::<IUIAutomationInvokePattern>()) { if p.Invoke().is_ok() { return Some(()); } }
            e.GetCurrentPattern(UIA_LegacyIAccessiblePatternId).and_then(|p| p.cast::<IUIAutomationLegacyIAccessiblePattern>()).and_then(|p| p.DoDefaultAction()).ok()
        }
    }
    unsafe fn show(&self, i: usize) { unsafe { if let Some(e) = self.parts.get(i) { let _ = e.GetCurrentPattern(UIA_ScrollItemPatternId).and_then(|p| p.cast::<IUIAutomationScrollItemPattern>()).and_then(|p| p.ScrollIntoView()); } } }
    /// Reads until `done` says so, or time is up; true = done.
    unsafe fn until(&mut self, secs: u64, mut done: impl FnMut(&[Node]) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            if unsafe { self.read() }.is_some() && done(&self.nodes) { return true; }
            if Instant::now() > end || !guest::alive(self.window) { return false; }
            std::thread::sleep(Duration::from_millis(90));
        }
    }
    /// Long lists only hold the rows around the visible ones: walks through them until `find` has a number to press.
    unsafe fn seek(&mut self, rows: impl Fn(&[Node]) -> Vec<usize>, find: impl Fn(&[Node]) -> Option<usize>) -> Option<usize> {
        for down in [false, true] {
            let mut last = String::new();
            for _ in 0..14 {
                if let Some(i) = find(&self.nodes) { return Some(i); }
                let r = rows(&self.nodes);
                let i = *(if down { r.last() } else { r.first() })?;
                let key = format!("{:?}", self.nodes.get(i..(i + 12).min(self.nodes.len())).map(|n| n.iter().map(|n| n.id.clone() + &n.name).collect::<String>()));
                if key == last { break; }
                last = key;
                unsafe { self.show(i); std::thread::sleep(Duration::from_millis(320)); self.read()?; }
            }
        }
        find(&self.nodes)
    }
}
/// One request at a time: they all use the same page.
static BUSY: Mutex<()> = Mutex::new(());
static BAR: Mutex<Option<(Bar, Instant)>> = Mutex::new(None);
/// The panel shows it right now.
static OPEN: AtomicBool = AtomicBool::new(false);
static AWAKE: AtomicBool = AtomicBool::new(false);
static ASLEEP: Mutex<Option<Instant>> = Mutex::new(None);
static USED: Mutex<Option<Instant>> = Mutex::new(None);
fn home() -> Url {
    #[cfg(debug_assertions)] if let Some(u) = std::env::var("TIES_SPOTIFY").ok().and_then(|u| Url::parse(&u).ok()) { return u; }
    Url::parse("https://open.spotify.com/").unwrap()
}
/// The unseen page: the one that runs, or a new one.
fn window(app: &AppHandle) -> Result<isize, String> {
    let by = guest::linked().ok_or(tr("Önce Spotify'ın açık olduğu tarayıcıyı seç"))?;
    let w = match guest::unseen_window("Spotify") {
        Some((w, b)) if b == by => w,
        old => {
            if let Some((o, _)) = old { guest::close(o); }
            let w = guest::fetch(by, &home())?;
            guest::unseen("Spotify", &home(), by, w);
            guest::look_after(app);
            w
        }
    };
    AWAKE.store(true, Relaxed); *lock(&ASLEEP) = None;
    up(w);
    Ok(w)
}
/// Large and on top, but not to be seen or touched: only then the browser keeps drawing the page.
fn up(w: isize) {
    guest::veil(w);
    unsafe {
        let hid = IsWindowVisible(w as _) == 0;
        if IsIconic(w as _) != 0 || IsZoomed(w as _) != 0 { ShowWindow(w as _, SW_SHOWNOACTIVATE); }
        let k = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(w as _).max(96) as f64 / 96.0;
        let (x, y) = guest::aside();
        SetWindowPos(w as _, HWND_TOPMOST, x, y, (1500.0 * k) as i32, (1300.0 * k) as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSENDCHANGING);
        if hid { std::thread::sleep(Duration::from_millis(150)); } // it stood still while it was hidden
    }
}
fn on_page<T: Send + 'static>(app: &AppHandle, f: impl FnOnce(&mut Page) -> Result<T, String> + Send) -> Result<T, String> {
    let _one = lock(&BUSY);
    let w = window(app)?;
    let r = with_ui(move |ui, _| { let mut p = Page { ui: ui.clone(), window: w, nodes: vec![], parts: vec![] }; Some(f(&mut p)) }).unwrap_or_else(|| Err(tr("Spotify cevap vermedi").into()));
    *lock(&USED) = Some(Instant::now());
    r
}
const SILENT: &str = "Spotify cevap vermedi";

/// The library, and whatever stands in the middle now. Starts the page when it does not run yet.
#[tauri::command(async)]
pub fn spot_open(app: AppHandle) -> Result<View, String> {
    OPEN.store(true, Relaxed);
    on_page(&app, |p| unsafe {
        // Signed out there is never a library: a page that says so for a moment, or is complete and has none for a while, is that.
        let mut out: Option<Instant> = None;
        let mut full: Option<Instant> = None;
        p.until(25, |l| { if !library(l).is_empty() { return true; } if signed_out(l) { if out.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1500) { return true; } } else { out = None; } if main_part(l).1 > 40 { let f = *full.get_or_insert_with(Instant::now); return f.elapsed() > Duration::from_secs(6); } false });
        if p.nodes.len() < 20 { return Err(tr(SILENT).into()); }
        let v = view_of(&p.nodes);
        keep(&v);
        Ok(v)
    })
}
/// The library as it was last time, so the panel is full at once while the page still loads. Only on this computer, next to the settings.
fn shelf() -> std::path::PathBuf { crate::base().join("spotify-library.json") }
fn keep(v: &View) {
    if v.library.is_empty() { if !v.signed { forget(); } return; }
    if let Ok(t) = serde_json::to_string(&(guest::linked(), &v.library)) { if std::fs::read_to_string(shelf()).ok().as_ref() != Some(&t) { let _ = std::fs::write(shelf(), t); } }
}
pub fn forget() { let _ = std::fs::remove_file(shelf()); }
#[tauri::command(async)]
pub fn spot_saved() -> Vec<Item> {
    let (by, l): (Option<String>, Vec<Item>) = std::fs::read(shelf()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if by.is_some() && by.as_deref() == guest::linked() { l } else { vec![] }
}
/// The panel opened: whoever uses Spotify there gets the page ready before asking for it. Others notice nothing.
#[tauri::command(async)]
pub fn spot_warm(app: AppHandle) {
    crate::browser::warm(&app);
    if guest::unseen_window("Spotify").is_some() || spot_saved().is_empty() || BUSY.try_lock().is_err() { return; }
    let _ = on_page(&app, |p| unsafe { p.until(20, |l| !library(l).is_empty()); keep(&view_of(&p.nodes)); Ok(()) });
}
/// Opens a list, album or artist in the unseen page and says what is in it.
#[tauri::command(async)]
pub fn spot_go(app: AppHandle, uri: String) -> Result<View, String> {
    on_page(&app, move |p| unsafe {
        let id = uri.rsplit(':').next().unwrap_or_default().to_string();
        p.read();
        let there = |l: &[Node]| l.first().is_some_and(|n| n.value.contains(&id)) && !(songs(l).is_empty() && cards(l).is_empty());
        if !there(&p.nodes) {
            let i = cards(&p.nodes).into_iter().find(|s| s.item.uri == uri).map(|s| s.open);
            let i = match i { Some(i) => Some(i), None => { let u = uri.clone(); p.seek(|l| library(l).iter().map(|s| s.open).collect(), move |l| library(l).into_iter().find(|s| s.item.uri == u).map(|s| s.open)) } };
            p.press(i.ok_or(tr("Bu liste bulunamadı"))?).ok_or(tr(SILENT))?;
            p.until(9, there);
        }
        Ok(view_of(&p.nodes))
    })
}
#[tauri::command(async)]
pub fn spot_search(app: AppHandle, text: String) -> Result<View, String> {
    let q: String = text.trim().chars().take(120).collect();
    if q.is_empty() { return Err(tr("Aranacak bir şey yaz").into()); }
    on_page(&app, move |p| unsafe {
        p.until(12, |l| l.iter().any(|n| n.role == "combobox"));
        let i = p.nodes.iter().position(|n| n.role == "search").and_then(|s| (s..p.nodes.len()).find(|i| p.nodes[*i].role == "combobox" || p.nodes[*i].kind == 50004)).ok_or(tr(SILENT))?;
        let was = songs(&p.nodes).into_iter().map(|s| s.track).collect::<Vec<_>>();
        let same = p.nodes[0].value.contains("/search/");
        p.parts[i].GetCurrentPattern(UIA_ValuePatternId).and_then(|v| v.cast::<IUIAutomationValuePattern>()).and_then(|v| v.SetValue(&BSTR::from(q.as_str()))).map_err(|_| tr(SILENT))?;
        // The address follows the words, the songs follow the address.
        let (from, want) = (Instant::now(), q.to_lowercase());
        p.until(9, move |l| {
            let at = l.first().and_then(|n| Url::parse(&n.value).ok()).and_then(|u| u.path_segments().and_then(|s| { let v: Vec<&str> = s.collect(); let i = v.iter().position(|x| *x == "search")?; v.get(i + 1).map(|x| decode(x).to_lowercase()) }));
            let now = songs(l).into_iter().map(|s| s.track).collect::<Vec<_>>();
            at.as_deref() == Some(want.as_str()) && !(now.is_empty() && cards(l).is_empty()) && (!same || now != was || from.elapsed() > Duration::from_secs(3))
        });
        Ok(view_of(&p.nodes))
    })
}
/// %C5%9F → ş
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() { if b[i] == b'%' { if let Some(n) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) { out.push(n); i += 3; continue; } } out.push(b[i]); i += 1; }
    String::from_utf8_lossy(&out).into_owned()
}
/// Plays a whole list (`uri` alone), or one song of the list that is open: by its address, or by name in search results.
#[tauri::command(async)]
pub fn spot_play(app: AppHandle, uri: String, title: Option<String>, by: Option<String>, n: Option<u32>) -> Result<(), String> {
    on_page(&app, move |p| unsafe {
        p.read().ok_or(tr(SILENT))?;
        let i = if let Some(title) = title {
            let (by, n) = (by.unwrap_or_default(), n.unwrap_or(0));
            let hit = move |l: &[Node]| songs(l).into_iter().find(|s| s.track.title == title && s.track.by == by && s.track.uri == uri && (n == 0 || s.track.n == n)).map(|s| s.play);
            p.seek(|l| songs(l).iter().map(|s| s.row).collect(), hit)
        } else {
            let id = uri.rsplit(':').next().unwrap_or_default().to_string();
            // Its own page is open: the large button there. Otherwise the small one on its card or row.
            let (a, b) = main_part(&p.nodes);
            let big = p.nodes[0].value.contains(&id).then(|| play_all(&p.nodes, a, b)).flatten();
            let card = cards(&p.nodes).into_iter().find(|s| s.item.uri == uri).map(|s| s.play);
            match big.or(card) { Some(i) => Some(i), None => p.seek(|l| library(l).iter().map(|s| s.open).collect(), move |l| library(l).into_iter().find(|s| s.item.uri == uri).map(|s| s.play)) }
        };
        p.press(i.ok_or(tr("Bu şarkı bulunamadı"))?).ok_or(tr(SILENT).into())
    })
}
/// The large play button above a list: the first button after the heading that is not about the cover, the name or the people.
fn play_all(l: &[Node], a: usize, b: usize) -> Option<usize> {
    let h = (a..b).find(|i| l[*i].role == "heading")?;
    let b = (h..b).find(|i| l[*i].role == "row").unwrap_or(b);
    let people = (h..b).rev().find(|i| l[*i].kind == LINK && uri_of(&l[*i].value, &["user", "artist"]).is_some()).unwrap_or(h);
    (people + 1..b).find(|i| l[*i].kind == BUTTON)
}
/// Further down in the library or in the open list.
#[tauri::command(async)]
pub fn spot_more(app: AppHandle, library: bool) -> Result<View, String> {
    on_page(&app, move |p| unsafe {
        p.read().ok_or(tr(SILENT))?;
        let last = |l: &[Node]| if library { self::library(l).last().map(|s| (s.open, s.item.uri.clone())) } else { songs(l).last().map(|s| (s.row, format!("{}{}", s.track.n, s.track.title))) };
        if let Some((i, key)) = last(&p.nodes) { p.show(i); std::thread::sleep(Duration::from_millis(250)); p.until(3, |l| last(l).is_some_and(|x| x.1 != key)); }
        Ok(view_of(&p.nodes))
    })
}
/// The panel closed: the music plays on, the page is no longer drawn. Unused for a long time, it goes.
#[tauri::command(async)]
pub fn spot_rest() {
    OPEN.store(false, Relaxed);
    if !AWAKE.swap(false, Relaxed) { return; }
    let _one = lock(&BUSY);
    if AWAKE.load(Relaxed) { return; }
    *lock(&ASLEEP) = Some(Instant::now());
    if let Some((w, _)) = guest::unseen_window("Spotify") { unsafe { ShowWindow(w as _, SW_HIDE); } }
}
/// Asked now and then. Nothing was wanted for some seconds: the page need not be drawn. Nobody has looked for a long time and nothing plays: it goes.
pub fn tidy() {
    if AWAKE.load(Relaxed) && !OPEN.load(Relaxed) && lock(&USED).is_some_and(|t| t.elapsed() > Duration::from_secs(8)) && BUSY.try_lock().is_ok() { spot_rest(); }
    let mut a = lock(&ASLEEP);
    if a.is_none_or(|t| t.elapsed() < Duration::from_secs(3 * 3600)) { return; }
    if media::plays("Spotify") { *a = Some(Instant::now()); return; }
    *a = None;
    if let Some((w, _)) = guest::unseen_window("Spotify") { guest::close(w); }
}

/// For the player: the song in the bar, when Windows does not name it itself (a browser reports only one of its players).
pub fn now(app: &AppHandle) -> Option<media::Playing> {
    let (w, by) = guest::unseen_window("Spotify")?;
    // Spotify's title is "song • people" while it plays and something else when it does not.
    let mut b = [0u16; 400];
    let n = unsafe { GetWindowTextW(w as _, b.as_mut_ptr(), 400) };
    let head = String::from_utf16_lossy(&b[..n.max(0) as usize]);
    let head = head.split_once(" • ").map(|(t, p)| (t.trim().to_string(), p.trim().to_string()));
    let known = lock(&BAR).clone();
    let playing = head.is_some();
    let other = head.as_ref().is_some_and(|h| known.as_ref().is_none_or(|b| h.0 != b.0.title));
    refresh(app, other);
    let (mut bar, at) = known.or_else(|| other.then(|| (Bar::default(), Instant::now())))?;
    if other { let h = head.unwrap(); bar = Bar { title: h.0, by: h.1, uri: String::new(), position: 0.0, length: 0.0, ..bar }; }
    if playing && bar.length > 0.0 { bar.position = (bar.position + at.elapsed().as_secs_f64()).min(bar.length); }
    Some(media::Playing { id: "bar:Spotify".into(), app: by.into(), site: "Spotify".into(), title: bar.title, artist: bar.by, playing, position: bar.position, length: bar.length, can_next: true, can_prev: true, can_seek: bar.length > 0.0, has_art: true, shuffle: bar.shuffle, repeat: bar.repeat, volume: bar.volume.map(|v| v as f32), muted: bar.volume == Some(0.0), ..Default::default() })
}
/// While the panel shows it, the bar is read again every few seconds.
fn refresh(app: &AppHandle, soon: bool) {
    let old = lock(&BAR).as_ref().is_none_or(|(_, at)| soon && at.elapsed().as_millis() > 700 || at.elapsed().as_secs() >= 4);
    if !OPEN.load(Relaxed) || !old || BUSY.try_lock().is_err() { return; }
    let app = app.clone();
    std::thread::spawn(move || { let _ = on_page(&app, |p| { unsafe { p.read(); } Ok(()) }); });
}
/// What Windows does not tell about a song that our unseen page plays: shuffle, repeat and Spotify's own volume.
pub fn more_about(app: &AppHandle, title: &str) -> Option<Bar> {
    guest::unseen_window("Spotify")?;
    let b = lock(&BAR).as_ref().map(|b| b.0.clone());
    refresh(app, b.as_ref().is_none_or(|b| b.title != title));
    b.filter(|b| b.title == title)
}
pub fn has_volume() -> bool { lock(&BAR).as_ref().is_some_and(|b| b.0.volume.is_some()) }
pub fn now_cover() -> Option<String> { let u = lock(&BAR).as_ref().map(|b| b.0.uri.clone())?; spot_cover(u) }
/// Presses a button of that bar.
pub fn key(app: &AppHandle, action: &str, value: f64) -> Result<(), String> {
    let action = action.to_string();
    on_page(app, move |p| unsafe {
        if action == "volume" {
            if let Some(v) = p.loudness() {
                let to = value.clamp(0.0, 1.0);
                v.CurrentMaximum().and_then(|m| v.SetValue(to * m)).map_err(|_| tr("Oynatıcı bunu kabul etmedi"))?;
                if let Some((b, _)) = lock(&BAR).as_mut() { b.volume = Some(to); }
                return Ok(());
            }
        }
        // Just opened, the bar fills after the rest.
        p.until(20, |l| bar_of(l).is_some());
        let (bar, b, s) = bar_of(&p.nodes).ok_or(tr("Spotify'da çalacak bir şarkı seç"))?;
        if action == "shuffle" || action == "repeat" {
            // One button walks through its states (shuffle may have a third, "smart" one): press until it shows the wanted one.
            let state = || lock(&BAR).as_ref().and_then(|b| if action == "shuffle" { b.0.shuffle.map(|s| s as u8) } else { b.0.repeat });
            let mut at = if action == "shuffle" { b[0] } else { b[4] };
            for _ in 0..3 {
                let before = state();
                if before == Some(value as u8) { return Ok(()); }
                p.press(at).ok_or(tr("Oynatıcı bunu kabul etmedi"))?;
                std::thread::sleep(Duration::from_millis(250));
                p.read();
                if before.is_none() { return Ok(()); }
                at = bar_of(&p.nodes).map(|(_, b, _)| if action == "shuffle" { b[0] } else { b[4] }).ok_or(tr(SILENT))?;
            }
            return if state() == Some(value as u8) { Ok(()) } else { Err(tr("Oynatıcı bunu kabul etmedi").into()) };
        }
        let plays = |w: isize| { let mut b = [0u16; 400]; let n = GetWindowTextW(w as _, b.as_mut_ptr(), 400); String::from_utf16_lossy(&b[..n.max(0) as usize]).contains(" • ") };
        match action.as_str() {
            "play" if plays(p.window) => return Ok(()), "pause" if !plays(p.window) => return Ok(()),
            "play" | "pause" | "toggle" => p.press(b[2]), "next" => p.press(b[3]), "prev" => p.press(b[1]),
            // The button before the volume.
            "mute" => (s + 1..p.nodes.len()).find(|i| p.nodes[*i].kind == 50015).and_then(|v| (s + 1..v).rev().find(|i| p.nodes[*i].kind == BUTTON)).and_then(|i| p.press(i)),
            "seek" if bar.length > 0.0 => p.parts[s].GetCurrentPattern(UIA_RangeValuePatternId).and_then(|v| v.cast::<IUIAutomationRangeValuePattern>()).and_then(|v| v.SetValue((value / bar.length).clamp(0.0, 1.0) * v.CurrentMaximum()?)).ok(),
            _ => return Err(tr("Geçersiz istek").into())
        }.ok_or(tr("Oynatıcı bunu kabul etmedi"))?;
        *lock(&USED) = Some(Instant::now());
        std::thread::sleep(Duration::from_millis(250));
        p.read();
        Ok(())
    })
}

/// The picture of a list, album, artist or song, from the public address Spotify has for that. Private lists have none.
#[tauri::command(async)]
pub fn spot_cover(uri: String) -> Option<String> {
    static HAVE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
    let p: Vec<&str> = uri.split(':').collect();
    let ["spotify", kind @ ("playlist" | "album" | "artist" | "track" | "show" | "episode"), id] = p[..] else { return None };
    if id.is_empty() || id.len() > 40 || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return None; }
    if let Some(h) = lock(&HAVE).get_or_insert_default().get(&uri) { return h.clone(); }
    if home().host_str() != Some("open.spotify.com") { return None; }
    let got = (|| {
        let j: serde_json::Value = serde_json::from_slice(&crate::browser::curl(&["-m", "8", &format!("https://open.spotify.com/oembed?url=https%3A%2F%2Fopen.spotify.com%2F{kind}%2F{id}")]).ok()?).ok()?;
        let at = Url::parse(j["thumbnail_url"].as_str()?).ok().filter(|u| u.scheme() == "https" && u.host_str().is_some_and(|h| h.ends_with(".scdn.co") || h.ends_with(".spotifycdn.com")))?;
        let b = crate::browser::curl(&["-m", "8", "--max-filesize", "600000", at.as_str()]).ok()?;
        let kind = if b.starts_with(&[0xff, 0xd8]) { "jpeg" } else if b.starts_with(b"\x89PNG") { "png" } else if b.get(8..12) == Some(b"WEBP") { "webp" } else { return None };
        Some(format!("data:image/{kind};base64,{}", ties_core::games::base64(&b)))
    })();
    let mut h = lock(&HAVE);
    let h = h.get_or_insert_default();
    if h.len() > 400 { h.clear(); }
    h.insert(uri, got.clone());
    got
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(kind: i32, role: &str, name: &str, id: &str, value: &str) -> Node { Node { kind, role: role.into(), name: name.into(), id: id.into(), value: value.into() } }
    const A: &str = "2hysf5vKe9xbskcoD3sFNj"; const B: &str = "37i9dQZF1DZ06evO1t4fWE";
    fn t(s: &str) -> Node { n(TEXT, "description", s, "", "") }
    fn b(s: &str) -> Node { n(BUTTON, "button", s, "", "") }
    /// The rows as a signed-in page has them today: no title of their own, the address on an empty group between the buttons.
    #[test]
    fn library_rows_without_titles() {
        let mut l = vec![n(50030, "document", "x", "RootWebArea", "https://open.spotify.com/"), n(50026, "navigation", "", "", ""), n(50028, "grid", "Kitaplığın", "", ""), n(50029, "row", "", "", "")];
        for (id, name, pin, sub) in [(format!("playlist:{A}"), "Gece", true, vec!["Çalma listesi", " • ", "ben"]), ("collection:your-episodes".into(), "Bölümler", false, vec!["Kaydedilenler"]), ("user:x:folder:1".into(), "Klasör", false, vec!["3 liste"])] {
            l.extend([n(50029, "row", name, "", ""), n(50029, "gridcell", name, "", ""), n(50026, "group", name, "", ""), b(&format!("{name} {}", sub.join(""))), n(50026, "group", "", &format!("onClickHintspotify:{id}"), ""), n(50026, "group", "", "", ""), b(&format!("Çal: {name}")), n(50026, "group", "", &format!("listrow-subtitle-spotify:{id}"), "")]);
            if pin { l.push(n(50006, "img", "Sabitlendi", "", "")); }
            l.extend(sub.into_iter().map(t));
        }
        l.extend([n(50015, "slider", "", "", "400"), b("x"), n(50026, "main", "", "", ""), n(50029, "row", "Başka", "", ""), n(50026, "group", "", &format!("onClickHintspotify:album:{B}"), ""), b("y")]);
        let v = library(&l);
        assert_eq!(v.iter().map(|s| (s.item.uri.as_str(), s.item.title.as_str(), s.item.sub.as_str())).collect::<Vec<_>>(), [(format!("spotify:playlist:{A}").as_str(), "Gece", "Çalma listesi • ben"), ("spotify:collection:your-episodes", "Bölümler", "Kaydedilenler")]);
        assert_eq!((l[v[0].open].name.as_str(), l[v[0].play].name.as_str()), ("Gece Çalma listesi • ben", "Çal: Gece"));
        assert!(view_of(&l).signed);
    }
    fn page() -> Vec<Node> {
        let mut l = vec![n(50030, "document", "x", "RootWebArea", &format!("https://open.spotify.com/playlist/{A}")), n(50026, "navigation", "", "", ""), n(50028, "grid", "Kitaplığın", "", "")];
        for (id, name, sub) in [(format!("playlist:{A}"), "Gece", "Çalma listesi • ben"), ("collection:tracks".into(), "Beğenilen Şarkılar", "194 şarkı")] {
            l.extend([n(50029, "row", "", "", ""), n(50026, "group", name, "", ""), b("aç"), b("Çal"), n(50026, "group", "", &format!("listrow-title-spotify:{id}"), ""), t(name), n(50026, "group", "", &format!("listrow-subtitle-spotify:{id}"), ""), t(sub)]);
        }
        l.extend([n(50026, "main", "", "", ""), b("kapak"), n(TEXT, "heading", "Gece", "", ""), n(LINK, "link", "ben", "", "https://open.spotify.com/user/u1"), t("2 şarkı"), b("Gece adlı listeyi çal"), b("Karıştır"), n(50029, "row", "", "", ""), b("Başlık"),
            n(50029, "row", "", "", ""), t("1"), b("x çal"), n(LINK, "link", "Bir", "", "https://open.spotify.com/intl-tr/track/T1"), n(LINK, "link", "Ayşe", "", "https://open.spotify.com/intl-tr/artist/a"), n(LINK, "link", "Can", "", "https://open.spotify.com/intl-tr/artist/c"), n(LINK, "link", "Albüm", "", "https://open.spotify.com/intl-tr/album/b"), b("ekle"), t("3:21"), b("…"),
            n(50029, "row", "", "", ""), b("y çal"), t("İki"), n(LINK, "link", "Can", "", "https://open.spotify.com/intl-tr/artist/c"), b("ekle"), t("12:05"),
            n(50026, "region", "Öneriler", "", ""), n(50026, "group", "Mix", "", ""), b("Mix aç"), b("Çal: Mix"), n(LINK, "link", "Mix", "", &format!("https://open.spotify.com/playlist/{B}")), n(50026, "group", "", &format!("card-title-spotify:playlist:{B}-0"), ""), t("Mix"), t("Spotify"),
            n(50026, "complementary", "", "", ""), n(50029, "row", "", "", ""), b("sıradaki"), t("Başka"), t("1:00")]);
        l
    }
    #[test]
    fn reads_the_page() {
        let v = view_of(&page());
        assert!(v.signed); assert_eq!(v.title, "Gece");
        assert_eq!(v.library, vec![Item { uri: format!("spotify:playlist:{A}"), title: "Gece".into(), sub: "Çalma listesi • ben".into() }, Item { uri: "spotify:collection:tracks".into(), title: "Beğenilen Şarkılar".into(), sub: "194 şarkı".into() }]);
        assert_eq!(v.tracks, vec![Track { n: 1, uri: "spotify:track:T1".into(), title: "Bir".into(), by: "Ayşe, Can".into(), time: "3:21".into() }, Track { n: 0, uri: "".into(), title: "İki".into(), by: "Can".into(), time: "12:05".into() }]);
        assert_eq!(v.items, vec![Item { uri: format!("spotify:playlist:{B}"), title: "Mix".into(), sub: "Spotify".into() }]);
    }
    #[test]
    fn reads_the_bar() {
        let mut l = vec![n(50030, "document", "x", "RootWebArea", "https://open.spotify.com/"), n(50026, "complementary", "bar", "", ""), n(LINK, "link", "Kapak", "", "https://open.spotify.com/intl-tr/album/b"), b("Büyüt"), n(LINK, "link", "Bir", "", "https://open.spotify.com/intl-tr/album/b"), n(LINK, "link", "Ayşe", "", "https://open.spotify.com/intl-tr/artist/a"), b("ekle"),
            b("karışık"), b("önceki"), b("çal"), b("sonraki"), n(50002, "checkbox", "yinele", "", ""), t("1:05"), n(50015, "slider", "yer", "", "1:05/3:20"), t("3:20"), b("sessiz"), n(50015, "slider", "ses", "", "50"), n(50026, "main", "", "", "")];
        let (bar, five, s) = bar_of(&l).unwrap();
        assert_eq!(bar, Bar { title: "Bir".into(), by: "Ayşe".into(), uri: "spotify:album:b".into(), position: 65.0, length: 200.0, ..Default::default() });
        assert_eq!(five.map(|i| l[i].name.as_str()), ["karışık", "önceki", "çal", "sonraki", "yinele"]); assert_eq!(l[s].name, "yer");
        l.retain(|x| x.kind != LINK); assert!(bar_of(&l).is_none());
    }
    #[test]
    fn finds_the_right_buttons() {
        let l = page();
        assert_eq!(library(&l).iter().map(|s| (l[s.open].name.as_str(), l[s.play].name.as_str())).collect::<Vec<_>>(), [("aç", "Çal"), ("aç", "Çal")]);
        assert_eq!(cards(&l).iter().map(|s| (l[s.open].name.as_str(), l[s.play].name.as_str())).collect::<Vec<_>>(), [("Mix aç", "Çal: Mix")]);
        assert_eq!(songs(&l).iter().map(|s| l[s.play].name.as_str()).collect::<Vec<_>>(), ["x çal", "y çal"]);
        let (a, z) = main_part(&l);
        assert_eq!(l[play_all(&l, a, z).unwrap()].name, "Gece adlı listeyi çal");
        assert_eq!(decode("%C5%9Fark%C4%B1%20ab"), "şarkı ab"); assert!(clock("3:21") && clock("1:02:03") && !clock("3:2") && !clock("a:21"));
    }
}
