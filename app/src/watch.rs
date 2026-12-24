//! Follows the installed games. When one opens or closes: its profile, the close list, steady Wi-Fi, frameless full screen,
//! memory and the corner display. Games are only recognised by their program path; they are never opened or changed inside.
use ties_core::lang::tr;
use crate::{borderless::{self, Outcome}, engine, host, lock, screens, App, Prefs};
use serde::Serialize;
use std::{collections::HashMap, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use ties_core::{cores, games::{self, Game}, net, ram, scan};

#[derive(Serialize, Clone)]
struct Session { name: String, active: bool, errors: Vec<String> }
#[derive(Serialize, Clone)]
struct Live { id: String, name: String, on: bool, notes: Vec<String> }

#[derive(Default)]
struct Watch {
    /// Games whose window still has to be made frameless: (rounds left, times the game undid it).
    frames: HashMap<String, (u8, u8)>,
    reopen: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    wifi: bool,
    /// Processes already told which cores to prefer.
    cores: HashMap<String, u32>,
    /// We hold Windows' fine clock.
    clock: bool,
    emptied: Option<Instant>,
    /// Playing time per open game, without the hours the PC slept.
    played: HashMap<String, f64>,
    ticked: Option<Instant>,
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let (mut w, mut heard, mut day) = (Watch::default(), Instant::now(), None::<Instant>);
        loop {
            let prefs = Prefs::load();
            std::thread::sleep(Duration::from_secs(prefs.interval.clamp(1, 30)));
            tick(&app, &prefs, &mut w);
            if day.is_none_or(|d| d.elapsed().as_secs() > 1800) { day = Some(Instant::now()); crate::rosette::today(&app); }
            // Also while our windows are closed, so the last song is known later.
            if heard.elapsed().as_secs() > 20 { heard = Instant::now(); let _ = crate::media::media_now(app.clone()); }
        }
    });
}

fn tick(app: &AppHandle, prefs: &Prefs, w: &mut Watch) {
    let state = app.state::<App>();
    let all = state.games();
    let running = games::running(all.iter().filter(|g| !g.hidden && (!crate::quiet() || g.manual)));
    profile(app, prefs, &state, &all, &running);

    let find = |id: &str| all.iter().find(|g| g.id == id);
    let before = lock(&state.live).clone();
    let now: HashMap<String, (u32, String)> = running.iter().map(|(id, pid)| (id.clone(), (*pid, find(id).map(|g| g.name.clone()).unwrap_or_default()))).collect();
    *lock(&state.live) = now.clone();
    let tell = |id: &str, name: &str, on, notes| { let _ = app.emit("live", Live { id: id.into(), name: name.into(), on, notes }); };

    for (id, (_, name)) in now.iter().filter(|(id, _)| !before.contains_key(*id)) {
        let mut notes = vec![];
        if before.is_empty() { opened(prefs, &state, w, &all, &mut notes); }
        if let Some(g) = find(id).filter(|g| g.borderless.unwrap_or(prefs.borderless == "all")) {
            if games::guarded(g) { notes.push(tr("Hile koruması var, penceresine dokunulmadı. Çerçevesiz modu oyunun kendi ayarından seç.").into()); } else { w.frames.insert(id.clone(), (20, 0)); }
        }
        tell(id, name, true, notes);
    }
    w.cores.retain(|id, pid| now.get(id).is_some_and(|n| n.0 == *pid));
    for g in all.iter().filter(|g| g.cores && !games::guarded(g)) {
        let Some((pid, name)) = now.get(&g.id).filter(|_| !w.cores.contains_key(&g.id)) else { continue };
        w.cores.insert(g.id.clone(), *pid);
        if let Err(e) = cores::apply(*pid, true) { tell(&g.id, name, true, vec![e]); }
    }
    w.frames.retain(|id, (left, undone)| {
        let Some((pid, name)) = now.get(id) else { return false };
        match borderless::apply(*pid) {
            Outcome::Wait => return true, // no window yet: rounds only count once there is one
            Outcome::Done => *undone += 1,
            Outcome::Refused => { tell(id, name, true, vec![tr("Oyun çerçevesiz moda geçmeyi kabul etmedi").into()]); return false }
            Outcome::Already => {}
        }
        *left -= 1;
        *left > 0 && *undone < 4 // a game that keeps putting its frame back wins
    });
    let passed = w.ticked.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f64().min(40.0));
    for id in now.keys() { *w.played.entry(id.clone()).or_default() += passed; }
    for (id, (_, name)) in before.iter().filter(|(id, _)| !now.contains_key(*id)) { tell(id, name, false, vec![]); if let Some(s) = w.played.remove(id) { crate::rosette::played(app, id, s as u64); } }
    if !before.is_empty() && now.is_empty() { closed(app, prefs, &state, w); }
    if !now.is_empty() && prefs.auto_empty && w.emptied.is_none_or(|t| t.elapsed().as_secs() > 300) && ram::status().load >= prefs.empty_at {
        w.emptied = Some(Instant::now());
        ram::empty(&games::folders(&all));
    }
    if before.is_empty() != now.is_empty() { screens::hud(app); }
    let first = now.keys().next().and_then(|id| find(id));
    crate::care::sound(prefs, first);
    crate::care::heat(app, prefs, first.map(|g| g.name.as_str()));
    crate::clips::tick(prefs, &all, &now);
    crate::sessions::tick(app, prefs, &all, &now);
}

/// The first game opened.
fn opened(prefs: &Prefs, state: &App, w: &mut Watch, all: &[Game], notes: &mut Vec<String>) {
    if !prefs.close_list.is_empty() {
        let (names, folders, keep, slot) = (prefs.close_list.clone(), games::folders(all), prefs.reopen, w.reopen.clone());
        std::thread::spawn(move || {
            let paths = ram::paths_of(&names);
            let done = ram::close(&names, &folders, false);
            if keep { *lock(&slot) = paths.into_iter().filter(|p| done.iter().any(|d| d.left == 0 && p.to_lowercase().ends_with(&format!("\\{}", d.name.to_lowercase())))).collect(); }
        });
        notes.push(tr("Listendeki programlar kapatılıyor").into());
    }
    if engine().state_of("timer") == Ok(true) { cores::fine_clock(true); w.clock = true; }
    if prefs.steady_wifi && lock(&state.wifi).is_none() {
        if let Ok(s) = net::SteadyWifi::start() { *lock(&state.wifi) = Some(s); w.wifi = true; notes.push(tr("Sabit Wi-Fi açıldı").into()); }
    }
}
/// The last game closed.
fn closed(app: &AppHandle, prefs: &Prefs, state: &App, w: &mut Watch) {
    if std::mem::take(&mut w.clock) { cores::fine_clock(false); }
    if std::mem::take(&mut w.wifi) { *lock(&state.wifi) = None; }
    for p in std::mem::take(&mut *lock(&w.reopen)) { let _ = host::start(&p, "", ""); }
    if prefs.console_back { if let Some(c) = screens::console(app) { let _ = c.set_focus(); } }
}

fn profile(app: &AppHandle, prefs: &Prefs, state: &App, all: &[Game], running: &HashMap<String, u32>) {
    let current = lock(&state.active).clone();
    let tell = |s: Session| { let _ = app.emit("session", s); };
    if let Some((id, name)) = current {
        if running.contains_key(&id) { return; }
        state.stop_session();
        tell(Session { name, active: false, errors: vec![] });
    } else if prefs.auto_games && !(prefs.skip_on_battery && scan::on_battery()) {
        let Some(g) = all.iter().find(|g| !g.session.is_empty() && running.contains_key(&g.id)).cloned() else { return };
        let errors = {
            let _one = state.one_at_a_time();
            *lock(&state.active) = Some((g.id.clone(), g.name.clone()));
            engine().begin_session(&g.name, g.session)
        };
        tell(Session { name: g.name, active: true, errors });
    }
}
