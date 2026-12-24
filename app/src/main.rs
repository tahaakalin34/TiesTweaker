#![windows_subsystem = "windows"]
//! The window. It runs without admin rights; only `--elevated` (started through the Windows prompt) has them,
//! and that mode accepts nothing but the id of an admin tweak from our own catalog, a frame rate recording, the right to record without asking again, or emptying the file cache.
mod accounts;
mod apps;
mod borderless;
mod browser;
mod capture;
mod care;
mod clips;
mod cloud;
mod driver;
mod elevate;
mod find;
mod guest;
mod host;
mod input;
mod measure;
mod media;
mod pull;
mod rosette;
mod outside;
mod screens;
mod sessions;
mod spot;
mod startup;
mod tools;
mod trials;
mod watch;

use ties_core::lang::{self, tf, tr};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, path::PathBuf, sync::{Mutex, MutexGuard}, time::Instant};
use tauri::{Manager, State};
use ties_core::{games::{self, Game, Store}, net, proof::Run, rules, sys::Real, tweaks::{self, Engine, Entry, Status, View}};

/// Developer builds only: a throwaway registry key and folder to try things on.
fn sandbox() -> Option<(String, PathBuf)> {
    #[cfg(debug_assertions)]
    return Some((std::env::var("TIES_SANDBOX_KEY").ok()?, std::env::var_os("TIES_SANDBOX_DIR")?.into()));
    #[cfg(not(debug_assertions))]
    None
}
/// Where the web engine of our own windows keeps its files while testing, and the port a test can look through.
pub fn sandbox_web() -> Option<PathBuf> { sandbox().map(|s| s.1.join("ui")) }
pub fn test_port(_var: &str) -> String {
    #[cfg(debug_assertions)]
    if let Ok(p) = std::env::var(_var) { return format!(" --remote-debugging-port={p}{}", if quiet() { " --disable-backgrounding-occluded-windows --mute-audio" } else { "" }); }
    String::new()
}
/// Tests run while someone may be playing: their windows open far outside the screen and never take the keyboard.
pub fn quiet() -> bool { cfg!(debug_assertions) && std::env::var_os("TIES_QUIET").is_some() }
pub fn base() -> PathBuf {
    sandbox().map(|s| s.1).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("TiesTweaker"))
}
pub fn engine() -> Engine<Real> { Engine { sys: Real { sandbox: sandbox().map(|s| s.0) }, journal: base().join("journal.json") } }
pub fn store() -> Store { Store { file: base().join("games.json") } }

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub auto_games: bool, pub interval: u64, pub skip_on_battery: bool, pub close_to_tray: bool,
    // while a game runs
    pub close_list: Vec<String>, pub reopen: bool, pub auto_empty: bool, pub empty_at: u32, pub steady_wifi: bool,
    /// Frameless full screen for games: "ask" until the user has answered, then "all" or "off".
    pub borderless: String,
    pub overlay: bool, pub overlay_key: String, pub pad_overlay: bool, pub hud: bool,
    pub console_key: String, pub console_start: bool, pub console_back: bool, pub console_sounds: bool, pub gentle: bool, pub volume: u32,
    /// Id of the installed music program, or "web:" and an address for the built-in browser. Empty = not chosen.
    pub music: String, pub pins: Vec<apps::Pin>, pub block_ads: bool,
    /// Shortcuts for whatever is playing: what they do -> keys. Empty = that one is off.
    pub media_keys: bool, pub keys: std::collections::BTreeMap<String, String>,
    /// Seans Fişi: show, quiet (only kept) or off. FPS on it needs a permission, so it starts off.
    pub receipts: String, pub session_fps: bool,
    /// Düşüş Alarmı and how many percent below usual sets it off.
    pub alarm: bool, pub alarm_at: u32,
    /// What the app has already introduced or offered: tour, browser, receipts, alarm. Never brought up twice.
    pub asked: Vec<String>,
    /// The small window over a game: corner (tl, tr, bl, br) and width.
    pub pop_corner: String, pub pop_width: u32,
    /// Sounds of the desktop window: off, click, all (also a tick when the mouse comes over a button).
    pub clicks: String,
    /// The browser the user let us take sign-ins from, or signed in instead of. Empty = never said yes.
    pub browser_from: String,
    /// Klip: the last seconds of the open game, on a shortcut. Height 0 = as the game draws it.
    pub clips: bool, pub clip_key: String, pub clip_seconds: u32, pub clip_fps: u32, pub clip_height: u32, pub clip_mic: bool,
    /// Warn when the graphics card gets hot; at how many degrees (0 = the card's own limit).
    pub heat: bool, pub heat_at: u32,
    /// Volumes while any game runs: program file (or `@game`) -> percent.
    pub mix: BTreeMap<String, u32>,
    /// The name shown on themes shared with the community.
    pub nick: String,
    /// auto (what Windows speaks) or the code of a language in `lang/`.
    pub lang: String,
    /// The community server, if not the usual one.
    pub cloud: String,
}
impl Default for Prefs { fn default() -> Self { Prefs {
    auto_games: true, interval: 3, skip_on_battery: false, close_to_tray: false, close_list: vec![], reopen: true, auto_empty: false, empty_at: 90, steady_wifi: false, borderless: "ask".into(),
    overlay: true, overlay_key: "ctrl+alt+o".into(), pad_overlay: true, hud: false, console_key: "ctrl+alt+k".into(), console_start: false, console_back: true, console_sounds: false, gentle: true, volume: 60,
    music: String::new(), pins: vec![], block_ads: true, media_keys: true,
    keys: [("toggle", "p"), ("next", "right"), ("prev", "left"), ("up", "pgup"), ("down", "pgdn"), ("source", "n"), ("youtube", "f5"), ("twitch", "f6"), ("kick", "f7"), ("music", "f8")].map(|(n, k)| (n.into(), format!("ctrl+alt+{k}"))).into(),
    receipts: "off".into(), session_fps: false, alarm: false, alarm_at: 10, asked: vec![], pop_corner: "br".into(), pop_width: 480, clicks: "all".into(), browser_from: String::new(),
    clips: false, clip_key: "ctrl+alt+f9".into(), clip_seconds: 30, clip_fps: 60, clip_height: 1080, clip_mic: false, heat: true, heat_at: 0, mix: BTreeMap::new(), nick: String::new(), lang: "auto".into(), cloud: String::new(),
} } }
impl Prefs {
    /// Changes only what is named in `v`; several windows share this file.
    pub fn patch(v: serde_json::Value) -> Result<Prefs, String> {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = lock(&ONE);
        let mut all = serde_json::to_value(Prefs::load()).map_err(|e| e.to_string())?;
        for (k, x) in v.as_object().ok_or(tr("Geçersiz ayar"))? { if let Some(slot) = all.get_mut(k) { *slot = x.clone(); } }
        let mut p: Prefs = serde_json::from_value(all).map_err(|_| tr("Geçersiz ayar"))?;
        (p.interval, p.empty_at, p.volume, p.alarm_at) = (p.interval.clamp(1, 30), p.empty_at.clamp(60, 98), p.volume.min(100), p.alarm_at.clamp(5, 30));
        p.pop_width = p.pop_width.clamp(240, 1280);
        p.clip_seconds = p.clip_seconds.clamp(10, 120); if p.clip_fps != 30 { p.clip_fps = 60; } if ![0, 720, 1080, 1440].contains(&p.clip_height) { p.clip_height = 1080; }
        if p.heat_at != 0 { p.heat_at = p.heat_at.clamp(60, 100); }
        p.mix.retain(|k, _| !k.is_empty() && k.len() < 100); for v in p.mix.values_mut() { *v = (*v).min(100); }
        p.cloud = cloud::address(&p.cloud).unwrap_or_default();
        if !lang::known(&p.lang) { p.lang = "auto".into(); }
        p.nick = p.nick.trim().chars().filter(|c| !c.is_control()).take(24).collect();
        if !["tl", "tr", "bl", "br"].contains(&p.pop_corner.as_str()) || !["off", "click", "all"].contains(&p.clicks.as_str()) || !["show", "quiet", "off"].contains(&p.receipts.as_str()) || !["ask", "all", "off"].contains(&p.borderless.as_str()) || input::parse(&p.overlay_key).is_none() || input::parse(&p.console_key).is_none() || input::parse(&p.clip_key).is_none() || p.overlay_key == p.console_key { return Err(tr("Geçersiz ayar").into()); }
        let known = Prefs::default().keys;
        p.keys.retain(|k, _| known.contains_key(k));
        if p.keys.values().any(|k| !k.is_empty() && input::parse(k).is_none()) { return Err(tr("Kısayolda Ctrl, Alt ya da Shift ile bir tuş olmalı").into()); }
        let all: Vec<_> = p.keys.values().filter(|k| !k.is_empty()).chain([&p.overlay_key, &p.console_key]).chain(p.clips.then_some(&p.clip_key)).filter_map(|k| input::parse(k)).collect();
        if (1..all.len()).any(|i| all[..i].contains(&all[i])) { return Err(tr("Bu kısayol başka bir iş için kullanılıyor").into()); }
        ties_core::write_json(&base().join("prefs.json"), &p)?;
        Ok(p)
    }
    pub fn load() -> Prefs { std::fs::read(base().join("prefs.json")).ok().and_then(|b| Prefs::read(&b)).unwrap_or_default() }
    /// Version 0.4.0 switched receipts and the alarm on by itself. Unless the user went on to allow FPS, they start off and are offered.
    fn read(b: &[u8]) -> Option<Prefs> {
        let v: serde_json::Value = serde_json::from_slice(b).ok()?;
        let old = v.get("asked").is_none();
        let mut p: Prefs = serde_json::from_value(v).ok()?;
        if old { if p.session_fps { p.asked = vec!["receipts".into(), "alarm".into()]; } else { p.receipts = "off".into(); p.alarm = false; } }
        Some(p)
    }
}

#[derive(Default)]
pub struct App {
    /// One change at a time.
    busy: Mutex<()>,
    measuring: Mutex<()>,
    /// A turn for whoever changes the trials on disk.
    tests: Mutex<()>,
    /// The game whose profile is in place right now: (id, name).
    pub active: Mutex<Option<(String, String)>>,
    /// Games open right now: id -> (process, name).
    pub live: Mutex<HashMap<String, (u32, String)>>,
    /// Installed games as last read from disk.
    known: Mutex<Option<(Instant, Vec<Game>)>>,
    /// Last quiet-line measurement, to compare the one under load with.
    pub idle: Mutex<Option<net::Idle>>,
    pub wifi: Mutex<Option<net::SteadyWifi>>,
    /// Sessions being recorded, and a turn for whoever changes the finished ones.
    pub table: Mutex<sessions::Table>, pub book: Mutex<()>,
    /// The main window is waiting for its fonts before it is shown.
    unseen: Mutex<bool>,
}
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
impl App {
    /// Games on this PC. Looking for them takes a moment, so the list is read again once a minute at most.
    pub fn games(&self) -> Vec<Game> {
        let mut k = lock(&self.known);
        if k.as_ref().is_none_or(|k| k.0.elapsed().as_secs() > 60) { *k = Some((Instant::now(), games::installed())); }
        let list = k.as_ref().map(|k| k.1.clone()).unwrap_or_default();
        drop(k);
        store().lay(list.clone()).unwrap_or(list)
    }
    pub fn one_at_a_time(&self) -> MutexGuard<'_, ()> { lock(&self.busy) }
    /// Takes the running profile out; the watcher puts it back within seconds if the game is still open.
    pub fn stop_session(&self) {
        let _one = self.one_at_a_time();
        if lock(&self.active).take().is_some() { let _ = engine().end_session(); }
    }
}

// ---------- check-up, tweaks, journal ----------
#[derive(Serialize)]
struct LogLine { #[serde(flatten)] entry: Entry, title: String, /** what a setting with a value was turned to */ detail: Option<String>, undoable: bool }

#[tauri::command(async)]
fn scan() -> rules::Report { rules::report() }

#[tauri::command(async)]
fn list_tweaks() -> Vec<View> { engine().list() }

#[tauri::command(async)]
fn set_tweak(app: State<App>, id: String, on: bool) -> Result<(), String> {
    if tweaks::find(&id).is_none() { return Err(tr("Böyle bir ayar yok").into()); }
    set_on(&app, &id, on)
}
/// Switches one of our settings, through the Windows prompt when it needs admin rights.
pub fn set_on(app: &App, id: &str, on: bool) -> Result<(), String> {
    let (_one, e, word) = (app.one_at_a_time(), engine(), if on { "on" } else { "off" });
    if !tweaks::needs_admin(id) { return e.set(id, on); }
    match id.strip_prefix("boot@") { Some(item) => elevate::run(&["--elevated", "boot", &ties_core::startup::to_hex(item), word], 60)?, None => elevate::run(&["--elevated", "set", id, word], 60)? }
    if e.state_of(id)? == on { Ok(()) } else { Err(tr("Ayar uygulanamadı").into()) }
}

#[tauri::command(async)]
fn undo(app: State<App>, entry: u64) -> Result<(), String> {
    let _one = app.one_at_a_time();
    let e = engine();
    let admin = e.entries()?.iter().find(|x| x.id == entry).is_some_and(|x| tweaks::needs_admin(&x.tweak));
    if admin { elevate::run(&["--elevated", "undo", &entry.to_string()], 60) } else { e.undo(entry) }
}

#[tauri::command(async)]
fn log() -> Result<Vec<LogLine>, String> {
    let all = engine().entries()?;
    let newest = |e: &Entry| !all.iter().any(|x| x.id > e.id && x.tweak == e.tweak && x.status == Status::Applied);
    Ok(all.iter().rev().map(|e| LogLine { title: tweaks::title(&e.tweak), detail: e.detail(), undoable: e.status == Status::Applied && newest(e), entry: e.clone() }).collect())
}

// ---------- games ----------
#[derive(Serialize)]
struct GameView { #[serde(flatten)] game: Game, running: bool, active: bool }
#[derive(Serialize)]
struct GameSwitch { id: String, title: &'static str, what: &'static str, cost: &'static str, on: Option<bool> }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GameDetail { switches: Vec<GameSwitch>, session: Vec<View>, exes: Vec<String>, /** has an anti-cheat: its window is never touched */ guarded: bool,
    laptop: bool, /** highest speeds to offer, in MHz */ cool: Vec<(u32, &'static str)>,
    nvidia: Vec<tweaks::DialView>, nvidia_problem: Option<String>, /** screen speed and whether G-SYNC is on */ hz: u32, vrr: bool,
    /// How many of the processor's threads the game would keep to. None = nothing to choose here.
    cores: Option<(usize, usize)> }

/// A game with the user's changes, also when nothing was ever changed about it.
pub fn game_known(app: &App, id: &str) -> Result<Game, String> { game(id).or_else(|e| app.games().into_iter().find(|g| g.id == id).ok_or(e)) }
/// Games open right now: id -> process.
pub fn games_open(app: &App) -> HashMap<String, u32> { games::running(app.games().iter()) }
pub fn game(id: &str) -> Result<Game, String> { store().all()?.into_iter().find(|g| g.id == id).ok_or_else(|| tr("Oyun bulunamadı").into()) }

#[tauri::command(async)]
fn list_games(app: State<App>) -> Result<Vec<GameView>, String> {
    *lock(&app.known) = None;
    let all = { store().load()?; app.games() }; // a broken profile file is an error here, not an empty list
    let (on, active) = (games::running(all.iter()), lock(&app.active).as_ref().map(|a| a.0.clone()));
    Ok(all.into_iter().map(|g| GameView { running: on.contains_key(&g.id), active: active.as_ref() == Some(&g.id), game: g }).collect())
}

/// Taskbar and tray follow the theme. The page draws the picture, 64 by 64.
#[tauri::command]
fn set_icon(app: tauri::AppHandle, rgba: Vec<u8>) -> Result<(), String> {
    if rgba.len() != 64 * 64 * 4 { return Err(tr("Simge 64x64 olmalı").into()); }
    let icon = tauri::image::Image::new_owned(rgba, 64, 64);
    if let Some(w) = app.get_window("main") { w.set_icon(icon.clone()).map_err(|e| e.to_string())?; }
    // There is no tray for a moment when Explorer restarts. The next theme change tries again.
    if let Some(t) = app.tray_by_id("main") { if let Err(e) = t.set_icon(Some(icon)) { eprintln!("tray: {e}"); } }
    Ok(())
}

/// A picture Steam already keeps on this PC, as a data address. None = this game has no picture here.
#[tauri::command(async)]
fn game_art(id: String, wide: bool) -> Option<String> { games::steam_art(id.strip_prefix("steam:")?, wide).map(|b| format!("data:image/jpeg;base64,{}", games::base64(&b))) }

#[tauri::command(async)]
fn game_detail(id: String) -> Result<GameDetail, String> {
    let (g, e) = (game(&id)?, engine());
    let mut exes = if g.dir.is_empty() { vec![] } else { games::candidates(&g.name, &g.dir) };
    if !exes.contains(&g.exe) { exes.insert(0, g.exe.clone()); }
    let (screen, real) = (ties_core::scan::displays().into_iter().find(|d| d.primary), std::path::Path::new(&g.exe).is_absolute());
    let (nvidia, nvidia_problem) = if ties_core::nvidia::present() && real { match tweaks::nvidia_dials(&e.sys, &g.exe) { Ok(v) => (v, None), Err(x) => (vec![], Some(x)) } } else { (vec![], None) };
    Ok(GameDetail {
        laptop: ties_core::scan::laptop(), cool: tweaks::dial("cool").map_or(vec![], |d| d.named()), nvidia, nvidia_problem,
        hz: screen.as_ref().map_or(0, |d| d.hz), vrr: screen.is_some_and(|d| d.vrr == Some(true)), cores: ties_core::cores::choice(),
        switches: tweaks::GAME_CATALOG.iter().map(|t| { let id = format!("{}@{}", t.id, g.exe); GameSwitch { on: e.state_of(&id).ok(), id, title: tr(t.title), what: tr(t.what), cost: tr(t.cost) } }).collect(),
        session: e.list().into_iter().filter(|v| tweaks::session_ok(v.id)).collect(), exes, guarded: games::guarded(&g),
    })
}

#[tauri::command(async)]
fn set_game_tweak(app: State<App>, game_id: String, id: String, on: bool) -> Result<(), String> {
    let _one = app.one_at_a_time();
    if id.split_once('@').map(|x| x.1) != Some(game(&game_id)?.exe.as_str()) { return Err(tr("Bu ayar bu oyuna ait değil").into()); }
    engine().set(&id, on)
}

#[tauri::command(async)]
fn set_game(app: State<App>, id: String, session: Option<BTreeMap<String, bool>>, exe: Option<String>, hidden: Option<bool>, borderless: Option<String>) -> Result<(), String> {
    let mut g = game(&id)?;
    if let Some(s) = session {
        if let Some(bad) = s.keys().find(|k| !tweaks::session_ok(k)) { return Err(tf("Bu ayar profile konamaz: {0}", &[&bad])); }
        if s.keys().filter(|k| k.starts_with("cool=")).count() > 1 { return Err(tr("Tek bir hız sınırı seçilebilir").into()); }
        g.session = s;
    }
    if let Some(x) = exe { if !games::candidates(&g.name, &g.dir).contains(&x) { return Err(tr("Bu dosya oyunun klasöründe yok").into()); } g.exe = x; }
    if let Some(h) = hidden { g.hidden = h; }
    if let Some(b) = borderless { g.borderless = match b.as_str() { "on" => Some(true), "off" => Some(false), _ => None }; }
    store().put(g)?;
    if lock(&app.active).as_ref().is_some_and(|a| a.0 == id) { app.stop_session(); }
    Ok(())
}

#[tauri::command(async)]
fn set_cores(app: State<App>, id: String, on: bool) -> Result<(), String> { sessions::set_cores(&app, &id, on) }

/// Starts a game through its store, or brings it forward when it is already open.
#[tauri::command(async)]
fn start_game(app: State<App>, id: String) -> Result<(), String> {
    let g = app.games().into_iter().find(|g| g.id == id).ok_or(tr("Oyun bulunamadı"))?;
    if let Some(w) = games::running([&g].into_iter()).get(&id).and_then(|p| borderless::main_window(*p)) { host::front(w as _); return Ok(()); }
    let s = games::start(&g)?;
    host::start(&s.target, &s.args, &s.dir)
}

#[tauri::command(async)]
fn add_game(exe: Option<String>) -> Result<Option<String>, String> {
    // By name only what our own search offered, anything else through Windows' own file window.
    let Some(exe) = (match exe { Some(e) if find::offered(&e) => Some(e), Some(_) => return Err(tr("Bu program artık yerinde değil").into()), None => host::pick_exe() }) else { return Ok(None) };
    if tweaks::GAME_CATALOG.iter().any(|t| engine().state_of(&format!("{}@{exe}", t.id)).is_err()) { return Err(tr("Bu dosya kullanılamıyor").into()); }
    if let Some(g) = store().all()?.into_iter().find(|g| g.exe.eq_ignore_ascii_case(&exe)) { return Ok(Some(g.id)); }
    let name = find::name_of(&exe);
    let id = format!("file:{}", exe.to_lowercase());
    store().put(Game { id: id.clone(), name, store: "Elle".into(), exe, manual: true, ..Default::default() })?;
    Ok(Some(id))
}

#[tauri::command(async)]
fn remove_game(app: State<App>, id: String) -> Result<(), String> {
    if lock(&app.active).as_ref().is_some_and(|a| a.0 == id) { app.stop_session(); }
    store().remove(&id)
}

// ---------- measuring ----------
fn runs_file() -> PathBuf { base().join("runs.json") }
/// For the page. The file keeps the names of settings in Turkish, see `lang::stored`.
#[tauri::command(async)]
fn runs() -> Result<Vec<Run>, String> { Ok(all_runs()?.into_iter().map(|mut r| { for t in &mut r.tweaks { *t = lang::stored(t); } r }).collect()) }
fn all_runs() -> Result<Vec<Run>, String> {
    match std::fs::read(runs_file()) {
        Ok(b) => serde_json::from_slice(&b).map_err(|_| tr("Ölçüm geçmişi bozuk").into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}
#[tauri::command(async)]
fn measure_game(h: tauri::AppHandle, app: State<App>, id: String, delay: u32, seconds: u32, note: String) -> Result<Run, String> {
    let _one = app.measuring.try_lock().map_err(|_| tr("Zaten bir ölçüm sürüyor"))?;
    let mut all = all_runs()?; // a broken history must stop us before the recording, not after
    let g = game(&id)?;
    let pid = *games::running([&g].into_iter()).get(&id).ok_or(tr("Oyun açık değil. Önce oyunu başlat."))?;
    let on = sessions::tweaks_on(&g);
    let ctx = ties_core::sessions::context(&g, on.clone());
    let mut run = measure::record(pid, delay, seconds)?;
    (run.id, run.at, run.game, run.note, run.tweaks) = (all.iter().map(|r| r.id).max().unwrap_or(0) + 1, ties_core::now_ms(), id, note.chars().take(60).collect(), on);
    run.ctx = Some(ctx);
    all.push(run.clone());
    ties_core::write_json(&runs_file(), &all)?;
    rosette::count(&h, "proof", 1);
    Ok(run)
}
/// Volumes to hold while this game runs, see `care`.
#[tauri::command(async)]
fn set_sounds(id: String, sounds: BTreeMap<String, u32>) -> Result<(), String> {
    let mut g = game(&id)?;
    g.sounds = sounds.into_iter().filter(|(k, _)| !k.is_empty() && k.len() < 100).take(40).map(|(k, v)| (k, v.min(100))).collect();
    store().put(g)
}
#[tauri::command(async)]
fn delete_run(id: u64) -> Result<(), String> {
    let mut all = all_runs()?;
    all.retain(|r| r.id != id);
    ties_core::write_json(&runs_file(), &all)
}

// ---------- settings ----------
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings { #[serde(flatten)] prefs: Prefs, autostart: bool, version: &'static str, folder: String }
#[tauri::command(async)]
fn get_prefs() -> Settings {
    Settings { prefs: Prefs::load(), autostart: engine().sys.autostart(), version: env!("CARGO_PKG_VERSION"), folder: base().to_string_lossy().into() }
}
#[tauri::command(async)]
fn set_prefs(app: tauri::AppHandle, prefs: serde_json::Value) -> Result<Prefs, String> {
    let p = Prefs::patch(prefs)?;
    let was = lang::code();
    lang::set(&p.lang);
    if lang::code() != was { host::tray_words(&app); screens::speak(&app); }
    if !p.auto_games { app.state::<App>().stop_session(); }
    screens::hud(&app);
    let _ = tauri::Emitter::emit(&app, "prefs", &p);
    Ok(p)
}
#[tauri::command(async)]
fn default_prefs() -> Prefs { Prefs::default() }
#[tauri::command(async)]
fn set_autostart(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    engine().sys.set_autostart(on.then(|| format!("\"{}\" --hidden", exe.display())))
}
/// The project's own pages, opened in the user's browser.
#[tauri::command(async)]
fn project_page(what: String) -> Result<(), String> {
    host::open_page(match what.as_str() { "code" => "https://github.com/tahaakalin34/TiesTweaker", "releases" => "https://github.com/tahaakalin34/TiesTweaker/releases/latest", "issues" => "https://github.com/tahaakalin34/TiesTweaker/issues", _ => return Err(tr("Bilinmeyen sayfa").into()) })
}
#[tauri::command(async)]
fn open_folder() -> Result<(), String> { std::fs::create_dir_all(base()).map_err(|e| e.to_string())?; host::open(&base()) }

pub fn elevated(args: &[String]) -> Result<(), String> {
    let e = engine();
    let admin = |id: &str| tweaks::find(id).is_some_and(|t| t.admin);
    let boot = |id: &str| ties_core::startup::admin(id) && ties_core::startup::read(&e.sys, id).is_ok();
    match args {
        [cmd, id, on] if cmd == "set" && admin(id) && (on == "on" || on == "off") => e.set(id, on == "on"),
        [cmd, hex, on] if cmd == "boot" && (on == "on" || on == "off") => { let id = ties_core::startup::from_hex(hex).filter(|id| boot(id)).ok_or(tr("Geçersiz kayıt"))?; e.set(&tweaks::boot_id(&id), on == "on") }
        [cmd, id] if cmd == "undo" => {
            let id = id.parse().map_err(|_| tr("Geçersiz kayıt"))?;
            if e.entries()?.iter().any(|x| x.id == id && tweaks::needs_admin(&x.tweak)) { e.undo(id) } else { Err(tr("Geçersiz kayıt").into()) }
        }
        [cmd] if cmd == "cache" => ties_core::ram::drop_cache(),
        [cmd, how, user] if cmd == "frames" && (how == "on" || how == "off") => ties_core::access::change(user, how == "on"),
        [cmd, rest @ ..] if cmd == "measure" => measure::elevated(rest),
        _ => Err(tr("Geçersiz istek").into()),
    }
}

/// The page is ready to be looked at. Also called after a few seconds in case the page never says so.
#[tauri::command]
fn main_ready(app: tauri::AppHandle) { if std::mem::take(&mut *lock(&app.state::<App>().unseen)) { screens::show_main(&app); } }

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    lang::set(&Prefs::load().lang);
    if args.first().is_some_and(|a| a == "--elevated") { std::process::exit(if elevated(&args[1..]).is_ok() { 0 } else { 1 }); }
    if !host::first_instance(sandbox().map(|s| s.0).as_deref()) { return; }
    let _ = engine().recover();
    let _ = engine().end_session(); // left over if we were killed while a game was running
    let hidden = args.iter().any(|a| a == "--hidden");
    let handler: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = Box::new(tauri::generate_handler![main_ready, scan, list_tweaks, set_tweak, trials::trials, trials::trial_begin, trials::trial_measure, trials::trial_apply, trials::trial_decide, trials::trial_drop, set_cores,
        startup::startup_list, startup::startup_icon, startup::startup_set, startup::dials, startup::set_dial, startup::cpu_speed, undo, log, list_games, game_detail, game_art, set_game_tweak, set_game, add_game, remove_game, start_game,
        runs, measure_game, delete_run, sessions::sessions_list, sessions::session_delete, sessions::session_access, sessions::session_fps, sessions::alarm_accept, sessions::receipt_save, screens::receipt_ready, screens::receipt_close, screens::receipt_open, get_prefs, set_prefs, set_autostart, open_folder, project_page, set_icon,
        driver::hardware, driver::driver_check, driver::driver_download, driver::driver_cancel, driver::driver_install, driver::driver_delete, driver::driver_page,
        tools::ram_view, tools::ram_status, tools::ram_close, tools::ram_empty, tools::ram_cache, tools::net_idle, tools::net_load, tools::net_speed, tools::net_regions, tools::net_busy, tools::wifi_steady, tools::pulse,
        media::media_now, media::media_choose, media::media_art, media::media_do, pull::media_pull, outside::outside_open, outside::outside_front, find::find_programs, find::program_face, media::mixer, media::set_volume, apps::list_apps, apps::app_icon, apps::launch_app,
        browser::web_open, spot::spot_open, spot::spot_saved, spot::spot_warm, spot::spot_go, spot::spot_search, spot::spot_play, spot::spot_more, spot::spot_rest, spot::spot_cover, browser::dock_open, browser::dock_tab, browser::dock_place, browser::dock_paint, accounts::accounts, accounts::accounts_from, browser::dock_do, browser::dock_state, browser::web_do, browser::web_state, browser::web_forget, browser::pop_open, browser::pop_do, browser::pop_state, input::hotkeys, input::hotkey_try, input::hotkeys_rest, default_prefs,
        screens::console_open, screens::console_ready, screens::console_close, screens::overlay_ready, screens::overlay_open, screens::overlay_close, screens::hud_ready,
        cloud::cloud_ready, cloud::cloud_list, cloud::cloud_share, cloud::cloud_like, cloud::cloud_drop, cloud::cloud_report, cloud::cloud_me,
        clips::clips_view, clips::clip_save, clips::clip_cost, clips::clip_rename, clips::clip_delete, clips::clip_cut, clips::clip_show, clips::clip_folder, clips::clip_copy, care::heat_now, set_sounds, rosette::badges, rosette::theme_made]);
    tauri::Builder::default()
        .manage(App::default())
        .manage(driver::Drivers::default())
        .manage(browser::Web::default())
        .register_asynchronous_uri_scheme_protocol("clip", |c, r, answer| { let label = c.webview_label().to_string(); std::thread::spawn(move || answer.respond(clips::serve(&label, &r))); })
        .register_uri_scheme_protocol("lang", |_, _| tauri::http::Response::builder().header("Content-Type", "application/json").header("Access-Control-Allow-Origin", "*").header("Cache-Control", "no-store").body(lang::page().into_bytes()).unwrap())
        // Web pages in the built-in browser live in the same program. Tauri already refuses their calls; this makes sure of it.
        .invoke_handler(move |i| if ["main", "console", "overlay", "hud", "receipt", "webbar", "popbar"].contains(&i.message.webview_ref().label()) { handler(i) } else { i.resolver.reject(tr("İzin yok")); true })
        .setup(move |app| {
            host::tray(app)?;
            std::thread::spawn(guest::sweep);
            if !quiet() { let a = app.handle().clone(); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(20)); browser::renew(&a); }); }
            host::listen(app.handle().clone());
            watch::start(app.handle().clone());
            input::start(app.handle().clone());
            let main = screens::main(app.handle())?;
            if !quiet() { main.maximize()?; } // hidden still: takes effect when it is shown
            if !hidden { if Prefs::load().console_start { let a = app.handle().clone(); std::thread::spawn(move || screens::console_open(a)); } else { *lock(&app.state::<App>().unseen) = true; let a = app.handle().clone(); std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_secs(4)); main_ready(a); }); } }
            Ok(())
        })
        .on_window_event(|w, e| match (w.label(), e) {
            ("main", tauri::WindowEvent::CloseRequested { api, .. }) => { api.prevent_close(); if Prefs::load().close_to_tray { let _ = w.hide(); } else { w.app_handle().exit(0); } }
            ("console", tauri::WindowEvent::CloseRequested { .. }) => { screens::show_main(w.app_handle()); browser::leave_big(w.app_handle()); }
            ("overlay", tauri::WindowEvent::CloseRequested { api, .. }) => { api.prevent_close(); let _ = w.hide(); }
            ("web", tauri::WindowEvent::Resized(_) | tauri::WindowEvent::ScaleFactorChanged { .. }) => browser::resized(w.app_handle()),
            ("web", tauri::WindowEvent::Destroyed) => browser::closed(w.app_handle()),
            ("pop", tauri::WindowEvent::Resized(_)) => { let a = w.app_handle().clone(); std::thread::spawn(move || browser::pop_resized(&a)); }
            ("pop", tauri::WindowEvent::Destroyed) => { let a = w.app_handle().clone(); std::thread::spawn(move || browser::pop_closed(&a)); }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect(tr("pencere açılamadı"))
        .run(|app, e| if let tauri::RunEvent::Exit = e { guest::quit(); clips::leave(); care::leave(); sessions::leave(&app.state::<App>()); app.state::<App>().stop_session(); });
}
