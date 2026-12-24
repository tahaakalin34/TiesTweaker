//! Being signed in in the built-in browser. After the user's yes, sign-ins are copied from Firefox and its relatives; browsers that lock
//! theirs (Edge, Chrome…) are left alone and the user signs in once. Cookies go straight from that browser's file into our own browser
//! profile: they are never logged, shown, kept elsewhere or sent anywhere.
use ties_core::lang::tr;
use crate::{base, browser, lock, media, Prefs};
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf, sync::{mpsc, Mutex}, time::Duration};
use tauri::{webview::WebviewBuilder, window::WindowBuilder, AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl};
use ties_core::cookies::{self, Browser, Cookie};
use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*};
use windows::core::{Interface, HSTRING, PCWSTR};

/// Site, its address, where to sign in, and a cookie it only has while somebody is signed in.
const SERVICES: &[(&str, &str, &str, &[&str])] = &[
    ("Spotify", "https://open.spotify.com/", "https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F", &["sp_dc"]),
    ("YouTube", "https://www.youtube.com/", "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fwww.youtube.com%2F", &["LOGIN_INFO", "SAPISID"]),
    ("Kick", "https://kick.com/", "https://kick.com/", &["session_token"]),
    ("Twitch", "https://www.twitch.tv/", "https://www.twitch.tv/login", &["auth-token"]),
];

/// Tests bring their own made-up profiles and never see the user's.
fn homes() -> (PathBuf, PathBuf) {
    if let Some(s) = crate::sandbox() { return (s.1.join("roaming"), s.1.join("local")); }
    let at = |k: &str| std::env::var_os(k).map(PathBuf::from).unwrap_or_default();
    (at("APPDATA"), at("LOCALAPPDATA"))
}

#[derive(Serialize)]
pub struct Service { name: &'static str, web: &'static str, login: &'static str, signed: bool, /** the linked browser that shows it with the account that is signed in there */ via: Option<&'static str> }
#[derive(Serialize)]
pub struct Accounts { from: String, browsers: Vec<Browser>, services: Vec<Service> }

/// Who was signed in when last seen; only names and yes or no.
static KNOWN: Mutex<Option<BTreeMap<String, bool>>> = Mutex::new(None);
fn known<T>(f: impl FnOnce(&mut BTreeMap<String, bool>) -> T) -> T { f(lock(&KNOWN).get_or_insert_with(|| std::fs::read(base().join("accounts.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default())) }
fn learn(name: &str, on: bool) {
    let all = known(|k| (k.insert(name.into(), on) != Some(on)).then(|| k.clone()));
    if let Some(a) = all { let _ = ties_core::write_json(&base().join("accounts.json"), &a); }
}
/// Everything is signed out again.
pub fn forget(app: &AppHandle) {
    known(|k| k.clear());
    let _ = std::fs::remove_file(base().join("accounts.json"));
    if let Some(w) = app.get_window("seed") { let _ = w.destroy(); std::thread::sleep(Duration::from_millis(800)); }
}

/// Which browser shows this site: the linked one, unless the user signed in here, in ours.
pub fn via(site: &str) -> Option<&'static str> { if name(site).is_none() || known(|k| k.get(site) == Some(&true)) { return None; } crate::guest::linked() }
pub fn name(site: &str) -> Option<&'static str> { SERVICES.iter().find(|s| s.0 == site).map(|s| s.0) }

/// The names of the cookies a page of ours would send to `url`.
fn names(v: &tauri::Webview, url: &'static str, then: impl FnOnce(Vec<String>) + Send + 'static) {
    let _ = v.with_webview(move |p| unsafe {
        let Ok(m) = p.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_2>()).and_then(|c| c.CookieManager()) else { return };
        let _ = m.GetCookies(&HSTRING::from(url), &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
            let (mut n, mut out) = (0, vec![]);
            if let Some(l) = list { l.Count(&mut n)?; for i in 0..n { let mut s = windows::core::PWSTR::null(); l.GetValueAtIndex(i)?.Name(&mut s)?; out.push(webview2_com::take_pwstr(s)); } }
            then(out);
            Ok(())
        })));
    });
}
/// Called when a page has loaded: is somebody signed in there?
pub fn look(v: &tauri::Webview, url: &str) {
    let site = media::site_of(url);
    if let Some(s) = SERVICES.iter().find(|s| s.0 == site) { let (name, marks) = (s.0, s.3); names(v, s.1, move |n| learn(name, n.iter().any(|x| marks.contains(&x.as_str())))); }
}
#[tauri::command(async)]
pub fn accounts(app: AppHandle) -> Accounts {
    // Some sites sign in without loading a new page.
    for (v, url) in browser::pages(&app) { look(&v, &url); }
    std::thread::sleep(Duration::from_millis(60));
    let (r, l) = homes();
    let known = known(|k| k.clone());
    Accounts { from: Prefs::load().browser_from, browsers: cookies::browsers(&r, &l), services: SERVICES.iter().map(|s| Service { name: s.0, web: s.1, login: s.2, signed: known.get(s.0) == Some(&true), via: via(s.0) }).collect() }
}

/// The user said yes and picked a browser. Copies what may be copied; says how many sites that signed in.
#[tauri::command(async)]
pub fn accounts_from(app: AppHandle, browser: String) -> Result<Accounts, String> {
    if browser != Prefs::load().browser_from { crate::guest::forget_unseen(); crate::spot::forget(); }
    if browser.is_empty() { Prefs::patch(serde_json::json!({ "browserFrom": "" }))?; return Ok(accounts(app)); }
    let (r, l) = homes();
    let b = cookies::browsers(&r, &l).into_iter().find(|b| b.name == browser).ok_or(tr("Bu tarayıcı bulunamadı"))?;
    Prefs::patch(serde_json::json!({ "browserFrom": b.name }))?;
    if b.copy {
        let (plain, rest): (Vec<Cookie>, Vec<Cookie>) = cookies::read(b.name, &r, &base())?.into_iter().partition(|c| c.host.trim_start_matches('.').ends_with("spotify.com"));
        for (bare, list) in [(true, plain), (false, rest)] { if !list.is_empty() { put(&app, bare, list)?; } }
    }
    Ok(accounts(app))
}
/// Puts cookies into one of our two browser profiles.
fn put(app: &AppHandle, bare: bool, list: Vec<Cookie>) -> Result<(), String> {
    let v = match browser::any_page(app, bare) { Some(v) => v, None => seed(app, bare).map_err(|e| e.to_string())? };
    let (tx, rx) = mpsc::channel();
    v.with_webview(move |p| unsafe {
        let done = (|| -> windows::core::Result<()> {
            let m = p.controller().CoreWebView2()?.cast::<ICoreWebView2_2>()?.CookieManager()?;
            for c in &list {
                // One odd cookie must not stop the rest.
                let _ = (|| -> windows::core::Result<()> {
                    let (n, v, h, d) = (HSTRING::from(&c.name), HSTRING::from(&c.value), HSTRING::from(&c.host), HSTRING::from(&c.path));
                    let k = m.CreateCookie(PCWSTR(n.as_ptr()), PCWSTR(v.as_ptr()), PCWSTR(h.as_ptr()), PCWSTR(d.as_ptr()))?;
                    k.SetExpires(c.expires)?; k.SetIsSecure(c.secure)?; k.SetIsHttpOnly(c.http_only)?;
                    k.SetSameSite(match c.same_site { 0 if c.secure => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE, 2 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT, _ => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX })?;
                    m.AddOrUpdateCookie(&k)
                })();
            }
            Ok(())
        })();
        let _ = tx.send(done.map_err(|e| e.message()));
    }).map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(15)).map_err(|_| tr("Tarayıcı cevap vermedi"))??;
    let (tx, rx) = mpsc::channel();
    let mine: Vec<_> = SERVICES.iter().filter(|s| (s.0 == "Spotify") == bare).collect();
    for s in &mine { let (tx, name, marks) = (tx.clone(), s.0, s.3); names(&v, s.1, move |n| { let _ = tx.send((name, n.iter().any(|x| marks.contains(&x.as_str())))); }); }
    for _ in &mine { if let Ok((n, on)) = rx.recv_timeout(Duration::from_secs(5)) { learn(n, on); } }
    Ok(())
}
/// An empty page out of sight, only to reach the profile. It stays a while: the cookies are written to disk in the background.
pub fn seed(app: &AppHandle, bare: bool) -> tauri::Result<tauri::Webview> {
    let win = match app.get_window("seed") { Some(w) => w, None => WindowBuilder::new(app, "seed").visible(false).focused(false).skip_taskbar(true).decorations(false).inner_size(200.0, 100.0).position(crate::screens::FAR, 0.0).build()? };
    let label = if bare { "seed-plain" } else { "seed-page" };
    if let Some(v) = app.get_webview(label) { return Ok(v); }
    let mut b = WebviewBuilder::new(label, WebviewUrl::External("about:blank".parse().unwrap())).data_directory(browser::profile(bare)).additional_browser_args(&browser::page_args(bare));
    if !bare { b = b.browser_extensions_enabled(true); }
    let v = win.add_child(b, LogicalPosition::new(0.0, 0.0), LogicalSize::new(200.0, 100.0))?;
    let app = app.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(45)); if let Some(v) = app.get_webview(label) { let _ = v.close(); } });
    Ok(v)
}
