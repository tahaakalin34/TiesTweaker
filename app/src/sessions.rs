//! Seans Fişi: one record from the moment a game opens until it closes, then the receipt in the corner.
use ties_core::lang::tr;
use crate::{base, engine, lock, measure, all_runs, screens, App, Prefs};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::Read, path::PathBuf, process::Child, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager, State};
use ties_core::{access, cores, frames::Tally, games::{self, Game}, sessions::{self, Alarm, Book, Fps, Sampler, Session}, tweaks};

fn book_file() -> PathBuf { base().join("sessions.json") }
/// Games open right now, so that a crash or a shutdown loses half a minute at most.
fn open_file() -> PathBuf { base().join("sessions-open.json") }
/// Left behind when we were the one who put the user in the Windows group, so switching off only undoes our own change.
fn mark() -> PathBuf { base().join("fps-access") }
/// A game closed sooner than this was only looked at.
fn shortest() -> f64 { if crate::quiet() { 4.0 } else { 180.0 } }

struct Recorder { pid: u32, child: Child }
pub struct Open { s: Session, pid: u32, sampler: Sampler, tally: Arc<Mutex<Tally>>, rec: Option<Recorder>, tries: u8, tick: Instant, sampled: Option<Instant>, /** FPS kept from before we were restarted */ old: Option<Fps> }
#[derive(Serialize, Deserialize)]
struct Saved { pid: u32, session: Session }

/// Titles of our settings that are on, general ones and those of this game. In Turkish: they get stored and compared.
// lang:off
pub fn tweaks_on(g: &Game) -> Vec<String> { ties_core::lang::plain(|| titles_on(g)) }
fn titles_on(g: &Game) -> Vec<String> {
    let e = engine();
    let mut on: Vec<String> = e.list().iter().filter(|v| v.on == Some(true)).map(|v| tweaks::title(v.id)).collect();
    on.extend(e.dial_view("cool").iter().chain(tweaks::nvidia_dials(&e.sys, &g.exe).iter().flatten()).filter_map(tweaks::dial_text));
    if g.cores { on.push("Hızlı çekirdekler".into()); }
    on.extend(tweaks::GAME_CATALOG.iter().filter(|t| e.state_of(&format!("{}@{}", t.id, g.exe)) == Ok(true)).map(|t| t.title.to_string()));
    on
}
// lang:on

/// Keeps a game on the fast cores from now on, also if it is already open.
pub fn set_cores(app: &App, id: &str, on: bool) -> Result<(), String> {
    let mut g = crate::game_known(app, id)?;
    if on && games::guarded(&g) { return Err(tr("Hile korumalı oyunların çekirdeklerine dokunmuyoruz").into()); }
    if on && cores::choice().is_none() { return Err(tr("Bu işlemcide çekirdeklerin hepsi aynı").into()); }
    let open = crate::games_open(app).get(id).copied();
    g.cores = on;
    crate::store().put(g)?;
    match open { Some(pid) => cores::apply(pid, on), None => Ok(()) }
}

impl Open {
    fn new(s: Session, pid: u32) -> Open { let old = s.fps.clone(); Open { s, pid, sampler: Sampler::default(), tally: Default::default(), rec: None, tries: 0, tick: Instant::now(), sampled: None, old } }
    /// Keeps PresentMon on the game. A few failures in a row and we leave it for this session.
    fn record(&mut self) {
        if let Some(r) = &mut self.rec {
            if r.pid == self.pid && matches!(r.child.try_wait(), Ok(None)) { return; }
            self.stop();
        }
        if self.tries >= 5 { return; }
        self.tries += 1;
        let Ok(mut child) = measure::follow(self.pid, self.s.id) else { return };
        if let Some(mut out) = child.stdout.take() {
            let tally = self.tally.clone();
            std::thread::spawn(move || {
                let (mut buf, mut line) = (vec![0u8; 1 << 16], Vec::<u8>::new());
                while let Ok(n) = out.read(&mut buf) {
                    if n == 0 { break; }
                    let mut t = lock(&tally);
                    // Wide text would come with a zero after every letter: without them it reads the same.
                    for b in buf[..n].iter().filter(|b| **b != 0) { if *b == b'\n' { t.line(&String::from_utf8_lossy(&line)); line.clear(); } else if line.len() < 4096 { line.push(*b); } }
                }
            });
        }
        self.rec = Some(Recorder { pid: self.pid, child });
    }
    /// Ends the recording the orderly way first: killing it would leave Windows collecting events for nobody.
    fn stop(&mut self) {
        let Some(mut r) = self.rec.take() else { return };
        if matches!(r.child.try_wait(), Ok(None)) { measure::unfollow(self.s.id); }
        for _ in 0..30 { if !matches!(r.child.try_wait(), Ok(None)) { break; } std::thread::sleep(Duration::from_millis(100)); }
        let _ = r.child.kill(); let _ = r.child.wait();
        std::thread::sleep(Duration::from_millis(50)); // the last lines are still on their way
    }
    fn write(&mut self) {
        self.sampler.write(&mut self.s);
        let new = lock(&self.tally).sum().map(Fps::from);
        self.s.fps = match (new, self.old.clone()) { (Some(n), Some(o)) => Some(if n.seconds >= o.seconds { n } else { o }), (n, o) => n.or(o) };
    }
}

#[derive(Default)]
pub struct Table { open: HashMap<String, Open>, saved: Option<Instant>, started: bool }
impl Table {
    fn keep(&mut self) {
        self.saved = Some(Instant::now());
        if self.open.is_empty() { let _ = std::fs::remove_file(open_file()); return; }
        let list: Vec<Saved> = self.open.values_mut().map(|o| { o.write(); Saved { pid: o.pid, session: o.s.clone() } }).collect();
        let _ = ties_core::write_json(&open_file(), &list);
    }
}
/// We are closing. What is open goes to disk and the recordings end.
pub fn leave(app: &App) { let mut t = lock(&app.table); for o in t.open.values_mut() { o.stop(); } if !t.open.is_empty() { t.keep(); } }

#[derive(Serialize, Clone)]
struct Receipt { id: u64, name: String, alarm: bool }

/// Called by the watcher with the games that run now.
pub fn tick(app: &AppHandle, prefs: &Prefs, all: &[Game], now: &HashMap<String, (u32, String)>) {
    let state = app.state::<App>();
    let mut t = lock(&state.table);
    if !t.started {
        t.started = true;
        // Left over from last time: still the same run of the game, or one that ended while we were away.
        for s in std::fs::read(open_file()).ok().and_then(|b| serde_json::from_slice::<Vec<Saved>>(&b).ok()).unwrap_or_default() {
            if prefs.receipts != "off" && now.get(&s.session.game).is_some_and(|n| n.0 == s.pid) { t.open.insert(s.session.game.clone(), Open::new(s.session, s.pid)); }
            else if s.session.seconds >= shortest() { let _ = add(&state, Session { cut: true, ..s.session }); }
        }
        t.keep();
    }
    if prefs.receipts != "off" {
        for (id, (pid, name)) in now.iter().filter(|(id, _)| !t.open.contains_key(*id)).map(|(a, b)| (a.clone(), b.clone())).collect::<Vec<_>>() {
            let Some(g) = all.iter().find(|g| g.id == id) else { continue };
            let at = ties_core::now_ms();
            // Until it is in the book, its number is only there to tell two recordings apart.
            t.open.insert(id.clone(), Open::new(Session { id: at, game: id, name, at, ctx: sessions::context(g, tweaks_on(g)), ..Default::default() }, pid));
            t.saved = None; // on disk right away
        }
    }
    let (fps, folders) = ((prefs.session_fps && access::ready()) || measure::stand_in(), games::folders(all));
    for (id, o) in t.open.iter_mut() {
        // A long gap means the PC slept; that was not play time.
        o.s.seconds += o.tick.elapsed().as_secs_f64().min(40.0); o.tick = Instant::now();
        let Some((pid, _)) = now.get(id) else { continue };
        if o.pid != *pid { o.pid = *pid; o.tries = 0; }
        if fps && prefs.receipts != "off" { o.record(); } else { o.stop(); }
        if o.sampled.is_none_or(|s| s.elapsed().as_secs() >= if crate::quiet() { 1 } else { 20 }) { o.sampler.sample(&folders, o.sampled.map_or(0.0, |s| s.elapsed().as_secs_f64())); o.sampled = Some(Instant::now()); }
    }
    let gone: Vec<String> = t.open.keys().filter(|id| !now.contains_key(*id) || prefs.receipts == "off").cloned().collect();
    let mut last = None;
    for id in &gone {
        let Some(mut o) = t.open.remove(id) else { continue };
        o.stop(); o.write();
        if prefs.receipts == "off" || o.s.seconds < shortest() { continue; }
        let name = o.s.name.clone();
        crate::rosette::session(app, &o.s);
        if let Ok(n) = add(&state, o.s) { last = Some((n, name)); }
    }
    if !gone.is_empty() || t.saved.is_none_or(|s| s.elapsed().as_secs() >= 30) { t.keep(); }
    drop(t);
    if let Some((id, name)) = last {
        let alarm = prefs.alarm && alarms(prefs).iter().any(|a| !a.measured && a.id == id);
        let _ = app.emit("receipt", Receipt { id, name, alarm });
        // Never over another game that is still running.
        if now.is_empty() && (prefs.receipts == "show" || alarm) { screens::receipt(app, id); }
    }
}
fn add(state: &App, s: Session) -> Result<u64, String> { let _one = lock(&state.book); let mut b = Book::load(&book_file())?; let id = b.add(s); b.save(&book_file())?; Ok(id) }
/// Every session in the book, for the badges.
pub fn all() -> Vec<Session> { Book::load(&book_file()).map(|b| b.sessions).unwrap_or_default() }
fn alarms(prefs: &Prefs) -> Vec<Alarm> { match (Book::load(&book_file()), all_runs()) { (Ok(b), Ok(r)) => b.alarms(&r, prefs.alarm_at as f64), _ => vec![] } }

#[derive(Serialize)]
pub struct Sessions { list: Vec<Session>, alarms: Vec<Alarm>, names: HashMap<String, String>, access: Access }
/// `state`: off, wait (counts after the next sign-in), ready.
#[derive(Serialize)]
pub struct Access { state: &'static str, wanted: bool }
#[tauri::command(async)]
pub fn session_access() -> Access { Access { state: if access::ready() { "ready" } else if access::me().is_some_and(|m| access::listed(&m)) { "wait" } else { "off" }, wanted: Prefs::load().session_fps } }
#[tauri::command(async)]
pub fn sessions_list(app: State<App>) -> Result<Sessions, String> {
    let p = Prefs::load();
    let mut list = { let _one = lock(&app.book); Book::load(&book_file())?.sessions };
    list.reverse();
    Ok(Sessions { alarms: if p.alarm { alarms(&p) } else { vec![] }, names: app.games().into_iter().map(|g| (g.id, g.name)).collect(), list, access: session_access() })
}
#[tauri::command(async)]
pub fn session_delete(app: State<App>, id: u64) -> Result<(), String> { let _one = lock(&app.book); let mut b = Book::load(&book_file())?; b.sessions.retain(|s| s.id != id); b.save(&book_file()) }
/// "This is the new normal": the slow one becomes the first of a new row.
#[tauri::command(async)]
pub fn alarm_accept(app: State<App>, game: String, at: u64) -> Result<(), String> { let _one = lock(&app.book); let mut b = Book::load(&book_file())?; b.since.insert(game, at); b.save(&book_file()) }

/// Asks Windows once for the right to read frame times, or gives it back.
#[tauri::command(async)]
pub fn session_fps(app: AppHandle, on: bool) -> Result<Access, String> {
    let me = access::me().ok_or(tr("Windows hesabın okunamadı"))?;
    if on && !access::ready() && !access::listed(&me) {
        crate::elevate::run(&["--elevated", "frames", "on", &me], 60)?;
        if !access::listed(&me) { return Err(tr("Windows izni eklemedi, hiçbir şey değişmedi").into()); }
        let _ = std::fs::write(mark(), "");
    }
    if !on && mark().exists() {
        if access::listed(&me) { crate::elevate::run(&["--elevated", "frames", "off", &me], 60)?; }
        let _ = std::fs::remove_file(mark());
    }
    let p = Prefs::patch(serde_json::json!({ "sessionFps": on }))?;
    let _ = app.emit("prefs", &p);
    Ok(session_access())
}

/// Saves the picture the page drew. The name is ours, the folder is always the same.
#[tauri::command(async)]
pub fn receipt_save(app: AppHandle, id: u64, png: Vec<u8>, show: bool) -> Result<String, String> {
    if png.len() > 20_000_000 || !png.starts_with(b"\x89PNG\r\n\x1a\n") { return Err(tr("Bu bir PNG değil").into()); }
    let dir = if crate::sandbox().is_some() { base().join("pictures") } else { app.path().picture_dir().map_err(|e| e.to_string())?.join("Ties Tweaker") };
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join(format!("seans-fisi-{id}.png"));
    std::fs::write(&file, png).map_err(|e| e.to_string())?;
    if show && !crate::quiet() { let _ = crate::host::open(&dir); }
    Ok(file.to_string_lossy().into())
}
