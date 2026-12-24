//! Two things looked after while a game runs: how hot the graphics card gets, and how loud every program is.
use ties_core::lang::{tf, tr};
use crate::{base, lock, media::{self, Channel}, screens, Prefs};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Mutex, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter};
use ties_core::{games::Game, scan};

// ---------- heat ----------
#[derive(Serialize, Clone)]
struct Heat { name: String, degrees: u32, limit: u32, laptop: bool }
#[derive(Default)]
struct Fever { looked: Option<Instant>, hot: u8, told: Option<Instant> }
static FEVER: Mutex<Option<Fever>> = Mutex::new(None);

fn degrees() -> Option<f64> {
    #[cfg(debug_assertions)]
    if crate::quiet() { return std::fs::read_to_string(base().join("test-heat")).ok()?.trim().parse().ok(); }
    scan::gpu_temperature()
}
/// The user's own limit, or just under where this card starts to slow itself down.
pub fn limit(p: &Prefs) -> u32 { if p.heat_at > 0 { p.heat_at } else { scan::gpu_temperature_limit().map_or(86, |l| (l as u32).saturating_sub(2).clamp(75, 95)) } }
/// Three hot looks in a row, so that one short peak says nothing; then quiet for a quarter of an hour.
fn fever(f: &mut Fever, now: Option<f64>, limit: u32) -> bool {
    f.hot = if now.is_some_and(|d| d >= limit as f64) { f.hot.saturating_add(1) } else { 0 };
    let yes = f.hot >= 3 && f.told.is_none_or(|t| t.elapsed() > Duration::from_secs(900));
    if yes { f.told = Some(Instant::now()); }
    yes
}
pub fn heat(app: &AppHandle, prefs: &Prefs, playing: Option<&str>) {
    let mut slot = lock(&FEVER);
    let Some(name) = playing.filter(|_| prefs.heat) else { *slot = None; return };
    let f = slot.get_or_insert_with(Fever::default);
    if f.looked.is_some_and(|l| l.elapsed() < if crate::quiet() { Duration::ZERO } else { Duration::from_secs(10) }) { return; }
    f.looked = Some(Instant::now());
    let (now, limit) = (degrees(), limit(prefs));
    if !fever(f, now, limit) { return; }
    let (d, laptop) = (now.unwrap_or(0.0).round() as u32, scan::laptop());
    screens::flash(app, &tf("Ekran kartı {0}°. {1}", &[&d, &(if laptop { tr("Serin mod ya da FPS sınırı yardım eder.") } else { tr("Fanlara bak ya da FPS sınırı koy.") })]));
    let _ = app.emit("heat", Heat { name: name.into(), degrees: d, limit, laptop });
}
#[derive(Serialize)]
pub struct Warmth { degrees: Option<u32>, limit: u32, own: bool }
#[tauri::command(async)]
pub fn heat_now() -> Warmth { let p = Prefs::load(); Warmth { degrees: degrees().map(|d| d.round() as u32), limit: limit(&p), own: p.heat_at > 0 } }

// ---------- sound ----------
/// Volumes to hold while a game runs: program file -> percent. This name stands for the game itself.
pub const THE_GAME: &str = "@game";
/// What a program had before we changed it, and what we set.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
struct Held { old: f32, set: f32 }
#[derive(Serialize, Deserialize, Default)]
struct Mix { held: BTreeMap<String, Held> }
static MIX: Mutex<Option<Mix>> = Mutex::new(None);
fn file() -> std::path::PathBuf { base().join("mix.json") }

/// The game's own numbers win over the ones for all games.
fn wanted(general: &BTreeMap<String, u32>, g: &Game) -> BTreeMap<String, f32> {
    let own = g.exe.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
    general.iter().chain(&g.sounds).map(|(k, v)| (if k == THE_GAME { own.clone() } else { k.to_lowercase() }, (*v).min(100) as f32 / 100.0)).filter(|(k, _)| !k.is_empty()).collect()
}
impl Mix {
    /// Each program once: whoever turns a knob during the game keeps what they chose.
    fn hold(&mut self, want: &BTreeMap<String, f32>, now: &[Channel], mut set: impl FnMut(&Channel, f32) -> bool) -> bool {
        let mut changed = false;
        for c in now {
            let k = c.name.to_lowercase();
            let Some(v) = want.get(&k).copied().filter(|_| !self.held.contains_key(&k)) else { continue };
            if set(c, v) { self.held.insert(k, Held { old: c.volume, set: v }); changed = true; }
        }
        changed
    }
    /// Programs that are closed now keep their place until they are seen again: Windows would remember our number for them.
    fn release(&mut self, now: &[Channel], mut set: impl FnMut(&Channel, f32) -> bool) -> bool {
        let n = self.held.len();
        for c in now {
            let k = c.name.to_lowercase();
            let Some(h) = self.held.get(&k).copied() else { continue };
            if (c.volume - h.set).abs() > 0.011 || set(c, h.old) { self.held.remove(&k); }
        }
        n != self.held.len()
    }
}
pub fn sound(prefs: &Prefs, game: Option<&Game>) {
    static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);
    let mut slot = lock(&MIX);
    let m = slot.get_or_insert_with(|| std::fs::read(file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    let want = game.map(|g| wanted(&prefs.mix, g)).unwrap_or_default();
    if want.is_empty() && (m.held.is_empty() || lock(&LOOKED).is_some_and(|l| game.is_none() && l.elapsed().as_secs() < 5)) { return; }
    *lock(&LOOKED) = Some(Instant::now());
    let Ok(now) = media::mixer() else { return };
    let set = |c: &Channel, v: f32| media::set_volume(c.name.clone(), v, c.muted).is_ok();
    let changed = if game.is_some() && !want.is_empty() { m.hold(&want, &now, set) } else { m.release(&now, set) };
    if changed { if m.held.is_empty() { let _ = std::fs::remove_file(file()); } else { let _ = ties_core::write_json(&file(), &*m); } }
}
/// We are closing: whatever can be put back is put back; the rest waits in the file.
pub fn leave() { if let (Some(m), Ok(now)) = (lock(&MIX).as_mut().filter(|m| !m.held.is_empty()), media::mixer()) { m.release(&now, |c, v| media::set_volume(c.name.clone(), v, c.muted).is_ok()); let _ = if m.held.is_empty() { std::fs::remove_file(file()).map_err(|e| e.to_string()) } else { ties_core::write_json(&file(), &*m) }; } }

#[cfg(test)]
mod tests {
    use super::*;
    fn c(name: &str, volume: f32) -> Channel { Channel { name: name.into(), label: name.into(), volume, muted: false, active: true } }
    #[test]
    fn volumes_come_and_go() {
        let g = Game { exe: r"C:\g\Game.exe".into(), sounds: [("Discord.exe".to_string(), 80), (THE_GAME.into(), 50)].into(), ..Default::default() };
        let w = wanted(&[("spotify.exe".to_string(), 20), ("Discord.exe".into(), 10)].into(), &g);
        assert_eq!(w, [("discord.exe".to_string(), 0.8), ("game.exe".into(), 0.5), ("spotify.exe".into(), 0.2)].into());
        let (mut m, mut said) = (Mix::default(), vec![]);
        assert!(m.hold(&w, &[c("Spotify.exe", 1.0), c("Discord.exe", 0.6), c("other.exe", 1.0)], |c, v| { said.push((c.name.clone(), v)); true }));
        assert_eq!(said, [("Spotify.exe".to_string(), 0.2), ("Discord.exe".into(), 0.8)]);
        // Turned up by hand during the game: not touched again, neither now nor afterwards.
        assert!(!m.hold(&w, &[c("Spotify.exe", 0.9), c("Discord.exe", 0.8)], |_, _| panic!()));
        let mut back = vec![];
        assert!(m.release(&[c("Spotify.exe", 0.9)], |_, _| panic!()));
        assert_eq!(m.held.len(), 1); // Discord is closed: waits
        m.release(&[c("Discord.exe", 0.8)], |c, v| { back.push((c.name.clone(), v)); true });
        assert_eq!((back, m.held.len()), (vec![("Discord.exe".to_string(), 0.6)], 0));
    }
    #[test]
    fn heat_speaks_once() {
        let mut f = Fever::default();
        assert_eq!([90.0, 91.0, 70.0, 90.0, 90.0, 90.0, 95.0].map(|d| fever(&mut f, Some(d), 86)), [false, false, false, false, false, true, false]);
        assert!(!fever(&mut Fever::default(), None, 86));
    }
}
