//! Önce test et: a risky setting is measured without it, switched on, and measured again in the same game. Only then we say
//! whether it is worth its price. Settings that need a restart wait for it here, on disk; the choice of cores is tried live.
use ties_core::lang::tr;
use crate::{base, engine, games_open, lock, measure, sessions, set_on, App};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::{Duration, Instant}};
use tauri::State;
use ties_core::{cores, games, proof, trial::{self, Mark, Verdict}, tweaks::{self, Shelf}};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub enum Stage { #[default] Before, Apply, Restart, After, Done }

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Trial {
    /// A tweak of the red shelf, or `cores@` and a game.
    pub id: String, pub title: String, pub game: String, pub name: String, pub at: u64, pub stage: Stage,
    /// When the PC had last started as the setting was switched on.
    pub boot: u64, pub before: Vec<Mark>, pub after: Vec<Mark>, pub result: Option<Verdict>,
    /// What the user made of the result.
    pub kept: Option<bool>,
}
#[derive(Serialize)]
pub struct View { #[serde(flatten)] trial: Trial, running: bool, restart: bool, /** the setting is on right now */ on: bool }

const CORES: &str = "cores@";
fn file() -> PathBuf { base().join("trials.json") }
fn load() -> Result<Vec<Trial>, String> {
    match std::fs::read(file()) {
        Ok(b) => serde_json::from_slice(&b).map_err(|_| tr("Test kayıtları bozuk").into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}
fn save(all: &[Trial]) -> Result<(), String> { ties_core::write_json(&file(), &all) }
/// Changes one trial. Read again under the lock, because a measurement takes minutes and others go on meanwhile.
fn edit<T>(app: &App, id: &str, f: impl FnOnce(&mut Trial) -> T) -> Result<T, String> {
    let _one = lock(&app.tests);
    let mut all = load()?;
    let r = f(all.iter_mut().find(|t| t.id == id).ok_or(tr("Böyle bir test yok"))?);
    save(&all)?;
    Ok(r)
}
fn boot() -> u64 {
    #[cfg(debug_assertions)]
    if let Some(b) = std::env::var("TIES_BOOT").ok().and_then(|v| v.parse().ok()) { return b; }
    trial::boot_time()
}
fn restarts(id: &str) -> bool { tweaks::find(id).is_some_and(|t| t.restart) }
fn is_on(id: &str) -> Result<bool, String> {
    match id.strip_prefix(CORES) {
        Some(g) => Ok(crate::game(g)?.cores),
        None => engine().state(tweaks::find(id).filter(|t| t.shelf == Shelf::Red).ok_or(tr("Böyle bir ayar yok"))?),
    }
}

#[tauri::command(async)]
pub fn trials(app: State<App>) -> Result<Vec<View>, String> {
    let all = {
        let _one = lock(&app.tests);
        let mut all = load()?;
        let was = all.iter().map(|t| t.stage).collect::<Vec<_>>();
        for t in &mut all {
            // The clock may be corrected a little while the PC runs, a restart moves it further.
            if t.stage == Stage::Restart && boot() > t.boot + 20_000 { t.stage = Stage::After; }
            // Switched off somewhere else meanwhile: the second half would measure nothing.
            if matches!(t.stage, Stage::Restart | Stage::After) && is_on(&t.id) == Ok(false) { t.stage = Stage::Apply; }
        }
        if was != all.iter().map(|t| t.stage).collect::<Vec<_>>() { save(&all)?; }
        all
    };
    let open = games_open(&app);
    Ok(all.into_iter().rev().map(|t| View { running: open.contains_key(&t.game), restart: restarts(&t.id), on: is_on(&t.id) == Ok(true), trial: t }).collect())
}

#[tauri::command(async)]
pub fn trial_begin(app: State<App>, id: String, game: String) -> Result<(), String> {
    let g = crate::game_known(&app, &game)?;
    let title = match id.strip_prefix(CORES) {
        Some(x) if x != game => return Err(tr("Bu ayar bu oyuna ait değil").into()),
        Some(_) if games::guarded(&g) => return Err(tr("Hile korumalı oyunların çekirdeklerine dokunmuyoruz").into()),
        Some(_) if cores::choice().is_none() => return Err(tr("Bu işlemcide çekirdeklerin hepsi aynı").into()),
        Some(_) => tr("Oyunu hızlı çekirdeklerde tut").to_string(),
        None => tweaks::title(&id),
    };
    if is_on(&id)? { return Err(tr("Ayar zaten açık. Test için önce kapat, gerekiyorsa bilgisayarı yeniden başlat.").into()); }
    let _one = lock(&app.tests);
    let mut all = load()?;
    all.retain(|t| t.id != id);
    all.push(Trial { id, title, game, name: g.name, at: ties_core::now_ms(), ..Default::default() });
    save(&all)
}

/// Seconds of one measurement, cut into three so that it can be compared with itself.
fn length() -> u32 { if crate::quiet() { 5 } else { 90 } }

#[tauri::command(async)]
pub fn trial_measure(app: State<App>, id: String, delay: u32) -> Result<(), String> {
    let _one = app.measuring.try_lock().map_err(|_| tr("Zaten bir ölçüm sürüyor"))?;
    let t = load()?.into_iter().find(|t| t.id == id).ok_or(tr("Böyle bir test yok"))?;
    let pid = *games_open(&app).get(&t.game).ok_or(tr("Oyun açık değil. Önce oyunu başlat."))?;
    if id.starts_with(CORES) {
        let g = crate::game_known(&app, &t.game)?;
        if games::guarded(&g) { return Err(tr("Hile korumalı oyunların çekirdeklerine dokunmuyoruz").into()); }
        let r = live(pid, delay, |on| cores::apply(pid, on));
        let _ = cores::apply(pid, g.cores); // whatever happened, back to what the user chose
        let (before, after) = r?;
        let result = trial::judge(&before, &after).ok_or(tr("Ölçüm karşılaştırılamadı"))?;
        return edit(&app, &id, |t| { (t.before, t.after, t.result, t.stage, t.kept, t.at) = (before, after, Some(result), Stage::Done, None, ties_core::now_ms()); });
    }
    let second = match t.stage { Stage::Before | Stage::Apply => false, Stage::After => true, _ => return Err(tr("Bu testin ölçüm sırası değil").into()) };
    if is_on(&id)? != second { return Err(if second { tr("Ayar arada kapatılmış. Önce yeniden aç.") } else { tr("Ayar arada açılmış. Önce kapat.") }.into()); }
    let marks = proof::parts(&measure::raw(pid, delay, length(), false, ties_core::now_ms())?, 3)?;
    let result = if second { Some(trial::judge(&t.before, &marks).ok_or(tr("Ölçüm karşılaştırılamadı"))?) } else { None };
    edit(&app, &id, |t| if second { (t.after, t.result, t.stage, t.at) = (marks, result, Stage::Done, ties_core::now_ms()); } else { (t.before, t.stage) = (marks, Stage::Apply); })
}

/// Off, on, on, off while the game runs: slow changes of the scene hit both sides alike.
pub fn live(pid: u32, delay: u32, set: impl Fn(bool) -> Result<(), String>) -> Result<(Vec<Mark>, Vec<Mark>), String> {
    let (part, settle) = if crate::quiet() { (1.0, 0.2) } else { (26.0, 4.0) };
    let (delay, token) = (delay.min(30), ties_core::now_ms());
    let total = delay + ((part + settle) * 4.0) as u32 + 4;
    let rec = std::thread::spawn(move || measure::raw(pid, 0, total, true, token));
    while !measure::begun(token) && !rec.is_finished() { std::thread::sleep(Duration::from_millis(50)); }
    let (mut spans, mut trouble) = (vec![], None);
    if !rec.is_finished() {
        let wait = |s: f64| { let t = Instant::now(); while t.elapsed().as_secs_f64() < s { std::thread::sleep(Duration::from_millis(20)); } };
        wait(delay as f64);
        for on in [false, true, true, false] {
            if let Err(e) = set(on) { trouble = Some(e); break; }
            wait(settle);
            let from = cores::ticks();
            wait(part);
            spans.push((on, from, cores::ticks()));
        }
        let _ = set(false);
    }
    let csv = rec.join().map_err(|_| tr("Ölçüm yarıda kaldı"))?;
    if let Some(e) = trouble { return Err(e); }
    let csv = csv?;
    let side = |want: bool| spans.iter().filter(|s| s.0 == want).map(|s| proof::between(&csv, s.1, s.2).map(|r| Mark::from(&r))).collect::<Result<Vec<_>, _>>();
    Ok((side(false)?, side(true)?))
}

/// Switches the setting on between the two measurements.
#[tauri::command(async)]
pub fn trial_apply(app: State<App>, id: String) -> Result<(), String> {
    if load()?.iter().find(|t| t.id == id).map(|t| t.stage) != Some(Stage::Apply) { return Err(tr("Bu testin sırası değil").into()); }
    set_on(&app, &id, true)?;
    edit(&app, &id, |t| { (t.boot, t.stage) = (boot(), if restarts(&id) { Stage::Restart } else { Stage::After }); })
}

/// The answer to a finished test: leave it on, or not.
#[tauri::command(async)]
pub fn trial_decide(app: State<App>, id: String, keep: bool) -> Result<(), String> {
    if load()?.iter().find(|t| t.id == id).map(|t| t.stage) != Some(Stage::Done) { return Err(tr("Test daha bitmedi").into()); }
    if is_on(&id)? != keep { switch(&app, &id, keep)?; }
    edit(&app, &id, |t| t.kept = Some(keep))
}
/// Tests brought to an end, for the badges.
pub fn finished() -> u64 { load().map_or(0, |t| t.iter().filter(|t| t.stage == Stage::Done).count() as u64) }
pub fn switch(app: &App, id: &str, on: bool) -> Result<(), String> { match id.strip_prefix(CORES) { Some(g) => sessions::set_cores(app, g, on), None => set_on(app, id, on) } }

/// Gives a test up. What it had switched on goes off again.
#[tauri::command(async)]
pub fn trial_drop(app: State<App>, id: String) -> Result<(), String> {
    let t = load()?.into_iter().find(|t| t.id == id).ok_or(tr("Böyle bir test yok"))?;
    let ours = matches!(t.stage, Stage::Restart | Stage::After) || (t.stage == Stage::Done && t.kept.is_none() && !id.starts_with(CORES));
    if ours && is_on(&id) == Ok(true) { switch(&app, &id, false)?; }
    let _one = lock(&app.tests);
    let mut all = load()?;
    all.retain(|t| t.id != id);
    save(&all)
}
