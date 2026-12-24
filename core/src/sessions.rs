//! Seans Fişi and Düşüş Alarmı. One record per time a game was open, and a comparison of the newest with the ones before it.
//! The alarm can tell what changed in between; it cannot prove which change is to blame, and never says so.
use crate::lang::{tf, tr};
use crate::{frames::{median, Sum}, games::Game, procs, proof::Run, ram, scan};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap}, path::{Path, PathBuf}};

/// What the PC looked like. Everything that can move the frame rate and that we can read without admin rights.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Context {
    pub gpu: Option<String>, pub driver: Option<String>, pub windows: Option<String>,
    /// Version of the game itself: Steam's build number, otherwise size and date of its file.
    pub build: Option<String>,
    pub screen: Option<String>, pub power: Option<String>, pub battery: Option<bool>, pub ram_mts: Option<u16>, pub cpu_max: Option<u32>,
    pub hags: Option<bool>, pub integrity: Option<bool>,
    pub tweaks: Vec<String>,
    /// Settings Windows switched on by itself were read as such. Older notes called them off.
    pub live: bool,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Hog { pub name: String, /** most memory at one time */ pub mb: f64, /** share of the whole processor, averaged over the session */ pub cpu: f64 }
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Fps { pub avg: f64, pub low1: f64, pub stutters: f64, pub usual: f64, pub usual_low: f64, pub seconds: f64, pub graph: Vec<f32> }
impl From<Sum> for Fps { fn from(s: Sum) -> Fps { Fps { avg: s.avg, low1: s.low1, stutters: s.stutters, usual: s.usual, usual_low: s.usual_low, seconds: s.seconds, graph: s.graph } } }

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub id: u64, pub game: String, pub name: String, pub at: u64, pub seconds: f64,
    pub fps: Option<Fps>,
    /// Programs next to the game, by memory.
    pub hogs: Vec<Hog>,
    pub ram_peak: u32, pub temp_max: Option<f64>, pub temp_avg: Option<f64>,
    /// We were closed before the game was, so the end is missing.
    pub cut: bool,
    pub ctx: Context,
}

pub fn context(g: &Game, tweaks: Vec<String>) -> Context {
    let s = scan::take();
    let card = s.gpus.iter().find(|g| !g.integrated).or(s.gpus.first());
    let screen = s.displays.iter().find(|d| d.primary).or(s.displays.first());
    Context {
        gpu: card.map(|c| c.name.clone()), driver: card.and_then(|c| { let v = c.driver_version.as_deref()?; Some(if c.name.contains("NVIDIA") { crate::drivers::nvidia_version(v) } else { None }.unwrap_or_else(|| v.into())) }), windows: scan::windows_full(), build: build(g),
        screen: screen.map(|d| format!("{}x{}, {} Hz", d.width, d.height, d.hz)), power: s.power.plan_name, battery: s.power.on_battery, cpu_max: s.power.cpu_max_percent,
        ram_mts: s.ram_modules.iter().filter_map(|m| m.running_mts).min(), hags: s.windows.hags, integrity: s.windows.memory_integrity, tweaks, live: true,
    }
}
fn build(g: &Game) -> Option<String> {
    let steam = || {
        let app = g.id.strip_prefix("steam:").filter(|a| a.chars().all(|c| c.is_ascii_digit()))?;
        let apps = Path::new(&g.dir).parent()?.parent()?;
        let text = std::fs::read_to_string(apps.join(format!("appmanifest_{app}.acf"))).ok()?;
        text.lines().find_map(|l| { let mut p = l.split('"').skip(1).step_by(2); (p.next()? == "buildid").then(|| p.next().map(str::to_string))? })
    };
    steam().or_else(|| {
        let m = std::fs::metadata(&g.exe).ok()?;
        Some(format!("{}-{}", m.len(), m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs()))
    })
}

/// Follows memory, processor and temperature while a game is open.
#[derive(Default)]
pub struct Sampler { last: HashMap<String, u64>, used: HashMap<String, (f64, u64)>, seconds: f64, load: u32, temps: Vec<f64> }
impl Sampler {
    /// `passed`: seconds since the last call.
    pub fn sample(&mut self, games: &[String], passed: f64) {
        let first = self.last.is_empty();
        let mut now = HashMap::new();
        for g in ram::groups(games).into_iter().filter(|g| g.kind != ram::Kind::Game) {
            let key = g.name.to_lowercase();
            let add = if first { 0 } else { self.last.get(&key).map_or(0, |l| g.cpu.saturating_sub(*l)) };
            now.insert(key, g.cpu);
            if g.kind == ram::Kind::App { let u = self.used.entry(g.name).or_default(); u.0 = u.0.max(g.mb); u.1 += add; }
        }
        self.last = now;
        if !first { self.seconds += passed; }
        self.load = self.load.max(ram::status().load);
        if let Some(t) = scan::gpu_temperature() { self.temps.push(t); }
    }
    pub fn write(&self, s: &mut Session) {
        let all = self.seconds * 1e7 * std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let mut fresh: Vec<Hog> = self.used.iter().map(|(n, (mb, t))| Hog { name: n.clone(), mb: *mb, cpu: if all > 0.0 { (100.0 * *t as f64 / all).min(100.0) } else { 0.0 } }).collect();
        // Heavy by memory or by processor: both are worth a line.
        fresh.sort_by(|a, b| b.mb.total_cmp(&a.mb));
        let mut keep: Vec<Hog> = fresh.iter().take(6).cloned().collect();
        fresh.sort_by(|a, b| b.cpu.total_cmp(&a.cpu));
        for h in fresh.iter().take(3).filter(|h| h.cpu >= 1.0) { if !keep.iter().any(|k| k.name == h.name) { keep.push(h.clone()); } }
        s.hogs = keep; s.ram_peak = self.load;
        s.temp_max = self.temps.iter().copied().reduce(f64::max);
        s.temp_avg = (!self.temps.is_empty()).then(|| self.temps.iter().sum::<f64>() / self.temps.len() as f64);
    }
}

// ---------- alarm ----------
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Change { pub what: String, pub from: String, pub to: String }
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Alarm {
    pub game: String,
    /// Id of the session or measurement that is slow, and which of the two it is.
    pub id: u64, pub measured: bool, pub at: u64,
    pub usual: f64, pub now: f64, pub percent: f64,
    pub low_usual: f64, pub low_now: f64, pub low_percent: f64,
    /// Compared with this many, the last good one at `good_at`.
    pub count: usize, pub good_at: u64,
    /// How many times in a row it has been slow.
    pub times: usize,
    pub changes: Vec<Change>,
}
struct Point<'a> { id: u64, at: u64, fps: f64, low: f64, ctx: Option<&'a Context>, hogs: &'a [Hog], temp: Option<f64> }

const BEFORE: usize = 3;
/// Stored titles are Turkish, so everything is compared in Turkish and put into the language of now at the end.
// lang:off
fn changes(old: &Context, new: &Context) -> Vec<Change> {
    let mut out = vec![];
    let mut add = |what: &str, a: &Option<String>, b: &Option<String>| if let (Some(a), Some(b)) = (a, b) { if a != b { out.push(Change { what: what.into(), from: a.clone(), to: b.clone() }); } };
    let sw = |b: Option<bool>| b.map(|b| if b { "açık" } else { "kapalı" }.to_string());
    add("Ekran kartı", &old.gpu, &new.gpu);
    if old.gpu == new.gpu { add("Ekran kartı sürücüsü", &old.driver, &new.driver); }
    add("Windows sürümü", &old.windows, &new.windows);
    add("Ekran", &old.screen, &new.screen);
    add("Güç planı", &old.power, &new.power);
    add("Güç kaynağı", &old.battery.map(|b| if b { "pil" } else { "priz" }.to_string()), &new.battery.map(|b| if b { "pil" } else { "priz" }.to_string()));
    add("İşlemci güç sınırı", &old.cpu_max.map(|c| format!("%{c}")), &new.cpu_max.map(|c| format!("%{c}")));
    add("RAM hızı", &old.ram_mts.map(|m| format!("{m} MT/s")), &new.ram_mts.map(|m| format!("{m} MT/s")));
    add("HAGS", &sw(old.hags), &sw(new.hags));
    add("Bellek bütünlüğü", &sw(old.integrity), &sw(new.integrity));
    if old.build.is_some() && new.build.is_some() && old.build != new.build { out.push(Change { what: "Oyun güncellendi".into(), from: String::new(), to: String::new() }); }
    // HAGS and memory integrity are tweaks of ours too: named once is enough.
    let said = |t: &str| out.iter().any(|c: &Change| t.contains(c.what.as_str()));
    // Notes from before we asked Windows for its own defaults say nothing about these.
    let unsure = |t: &str| old.live != new.live && (["windowed", "hags", "vrr", "memory_integrity"].iter().any(|id| crate::tweaks::CATALOG.iter().any(|c| c.id == *id && c.title == t)) || crate::tweaks::GAME_CATALOG.iter().any(|c| c.id == "windowed" && c.title == t));
    let said = |t: &str| said(t) || unsure(t);
    let more: Vec<Change> = new.tweaks.iter().filter(|t| !old.tweaks.contains(t) && !said(t)).map(|t| (t, "kapalı", "açık")).chain(old.tweaks.iter().filter(|t| !new.tweaks.contains(t) && !said(t)).map(|t| (t, "açık", "kapalı")))
        .map(|(t, a, b)| Change { what: t.clone(), from: a.into(), to: b.into() }).collect();
    out.extend(more);
    out.into_iter().map(|c| Change { what: crate::lang::stored(&c.what), from: crate::lang::stored(&c.from), to: crate::lang::stored(&c.to) }).collect()
}
// lang:on

/// `limit`: percent below usual that counts as a drop. When sessions differ a lot from each other anyway, it takes more than that.
fn check(game: &str, measured: bool, mut all: Vec<Point>, limit: f64) -> Option<Alarm> {
    all.sort_by_key(|p| p.at);
    let last = all.pop()?;
    let before = &all[all.len().saturating_sub(8)..];
    if before.len() < BEFORE { return None; }
    let of = |f: fn(&Point) -> f64| {
        let v: Vec<f64> = before.iter().map(f).collect();
        let m = median(&v);
        (m, 100.0 * 2.0 * 1.4826 * median(&v.iter().map(|x| (x - m).abs()).collect::<Vec<_>>()) / m.max(1e-9))
    };
    let ((usual, noise), (low_usual, low_noise)) = (of(|p| p.fps), of(|p| p.low));
    if usual <= 0.0 || low_usual <= 0.0 { return None; }
    // The slowest 1% jumps around more by nature.
    let (need, low_need) = (limit.max(noise), (1.5 * limit).max(low_noise));
    let slow = |p: &Point| 100.0 * (1.0 - p.fps / usual) >= need || 100.0 * (1.0 - p.low / low_usual) >= low_need;
    if !slow(&last) { return None; }
    let times = 1 + before.iter().rev().take_while(|p| slow(p)).count();
    let good = before.iter().rev().find(|p| !slow(p))?;
    let mut what = match (good.ctx, last.ctx) { (Some(a), Some(b)) => changes(a, b), _ => vec![] };
    let temps: Vec<f64> = before.iter().filter_map(|p| p.temp).collect();
    if let (Some(t), true) = (last.temp, !temps.is_empty()) {
        let m = median(&temps);
        if t >= 80.0 && t - m >= 6.0 { what.push(Change { what: tr("Ekran kartı daha sıcak").into(), from: format!("{m:.0} °C"), to: format!("{t:.0} °C") }); }
    }
    let heavy = |h: &&Hog| h.cpu >= 2.0 || h.mb >= 700.0;
    if before.iter().any(|p| !p.hogs.is_empty()) {
        for h in last.hogs.iter().filter(heavy).filter(|h| !before.iter().any(|p| p.hogs.iter().any(|x| x.name.eq_ignore_ascii_case(&h.name)))).take(3) {
            what.push(Change { what: tf("Arkada {0} açıktı", &[&(h.name.strip_suffix(".exe").unwrap_or(&h.name))]), from: String::new(), to: if h.cpu >= 1.0 { tf("işlemcinin %{0} kadarı", &[&format_args!("{:.0}", h.cpu)]) } else { format!("{:.0} MB", h.mb) } });
        }
    }
    let pct = |now: f64, was: f64| 100.0 * (now / was - 1.0);
    Some(Alarm { game: game.into(), id: last.id, measured, at: last.at, usual, now: last.fps, percent: pct(last.fps, usual), low_usual, low_now: last.low, low_percent: pct(last.low, low_usual), count: before.len(), good_at: good.at, times, changes: what })
}

// ---------- the book ----------
#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Book {
    pub sessions: Vec<Session>,
    /// "This is the new normal": older ones no longer count for this game.
    pub since: BTreeMap<String, u64>,
}
/// Shorter recordings say too little about a game.
const MIN_FPS_SECONDS: f64 = 180.0;
const KEEP: usize = 600;
impl Book {
    pub fn load(file: &Path) -> Result<Book, String> {
        match std::fs::read(file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|_| tr("Seans geçmişi bozuk").into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Book::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self, file: &PathBuf) -> Result<(), String> { crate::write_json(file, self) }
    pub fn add(&mut self, mut s: Session) -> u64 {
        s.id = self.sessions.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        let id = s.id;
        self.sessions.push(s);
        let extra = self.sessions.len().saturating_sub(KEEP);
        self.sessions.drain(..extra);
        id
    }
    /// At most one alarm per game: the newest of what sessions and hand-made measurements say.
    pub fn alarms(&self, runs: &[Run], limit: f64) -> Vec<Alarm> {
        let mut games: Vec<&str> = self.sessions.iter().map(|s| s.game.as_str()).chain(runs.iter().map(|r| r.game.as_str())).collect();
        games.sort(); games.dedup();
        let mut out: Vec<Alarm> = games.into_iter().filter_map(|g| {
            let from = self.since.get(g).copied().unwrap_or(0);
            let a = self.sessions.iter().filter(|s| s.game == g && s.at >= from).filter_map(|s| { let f = s.fps.as_ref().filter(|f| f.seconds >= MIN_FPS_SECONDS)?; Some(Point { id: s.id, at: s.at, fps: f.usual, low: f.usual_low, ctx: Some(&s.ctx), hogs: &s.hogs, temp: s.temp_max }) }).collect();
            let b = runs.iter().filter(|r| r.game == g && r.at >= from).map(|r| Point { id: r.id, at: r.at, fps: r.avg_fps, low: r.low1, ctx: r.ctx.as_ref(), hogs: &[], temp: None }).collect();
            [check(g, false, a, limit), check(g, true, b, limit)].into_iter().flatten().max_by_key(|a| a.at)
        }).collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.at));
        out
    }
}

/// Our own user's running total for one process, used by tests.
pub fn cpu_of(pid: u32) -> Option<u64> { procs::list().into_iter().find(|p| p.pid == pid).map(|p| p.cpu) }

#[cfg(test)]
mod tests {
    use super::*;
    fn ctx(driver: &str) -> Context { Context { gpu: Some("RTX".into()), driver: Some(driver.into()), windows: Some("26300.1".into()), build: Some("7".into()), tweaks: vec!["Oyun Modu".into()], ..Default::default() } }
    fn seat(at: u64, fps: f64, driver: &str) -> Session { Session { game: "g".into(), at, seconds: 1800.0, fps: Some(Fps { avg: fps, usual: fps, low1: fps * 0.6, usual_low: fps * 0.6, seconds: 1700.0, ..Default::default() }), ctx: ctx(driver), ..Default::default() } }
    fn book(list: &[(f64, &str)]) -> Book { let mut b = Book::default(); for (i, (f, d)) in list.iter().enumerate() { b.add(seat(1000 + i as u64, *f, d)); } b }

    #[test]
    fn steady_games_stay_quiet() {
        assert!(book(&[(200.0, "1"), (204.0, "1"), (197.0, "1"), (190.0, "2"), (201.0, "2")]).alarms(&[], 10.0).is_empty());
        assert!(book(&[(200.0, "1"), (200.0, "1"), (100.0, "1")]).alarms(&[], 10.0).is_empty(), "two earlier sessions are too few");
        // Faster is not an alarm, and neither is an hour of a game that always varies this much.
        assert!(book(&[(200.0, "1"), (200.0, "1"), (200.0, "1"), (300.0, "2")]).alarms(&[], 10.0).is_empty());
        assert!(book(&[(200.0, "1"), (120.0, "1"), (180.0, "1"), (240.0, "1"), (150.0, "1")]).alarms(&[], 10.0).is_empty());
    }
    #[test]
    fn a_drop_names_what_changed() {
        let a = book(&[(200.0, "1"), (202.0, "1"), (198.0, "1"), (170.0, "2")]).alarms(&[], 10.0);
        assert_eq!(a.len(), 1);
        assert!((a[0].percent + 15.0).abs() < 0.01 && a[0].times == 1 && a[0].count == 3 && a[0].good_at == 1002 && !a[0].measured);
        assert_eq!(a[0].changes, [Change { what: "Ekran kartı sürücüsü".into(), from: "1".into(), to: "2".into() }]);
    }
    #[test]
    fn it_counts_repeats_then_gets_used_to_it() {
        let mut l = vec![(200.0, "1"); 5];
        l.extend([(160.0, "2"); 2]);
        let a = book(&l).alarms(&[], 10.0);
        assert!(a[0].times == 2 && a[0].good_at == 1004 && a[0].changes.len() == 1, "{a:?}");
        l.extend([(160.0, "2"); 5]);
        assert!(book(&l).alarms(&[], 10.0).is_empty());
    }
    #[test]
    fn the_user_can_call_it_normal() {
        let mut b = book(&[(200.0, "1"), (200.0, "1"), (200.0, "1"), (150.0, "2")]);
        assert_eq!(b.alarms(&[], 10.0).len(), 1);
        b.since.insert("g".into(), 1003);
        assert!(b.alarms(&[], 10.0).is_empty());
    }
    #[test]
    fn stutter_alone_is_enough_and_short_recordings_do_not_count() {
        let mut b = book(&[(200.0, "1"), (200.0, "1"), (200.0, "1")]);
        let mut s = seat(2000, 199.0, "1");
        s.fps.as_mut().unwrap().usual_low = 60.0;
        s.hogs = vec![Hog { name: "obs64.exe".into(), mb: 900.0, cpu: 6.0 }];
        for x in &mut b.sessions { x.hogs = vec![Hog { name: "Discord.exe".into(), mb: 400.0, cpu: 0.5 }]; }
        b.add(s.clone());
        let a = b.alarms(&[], 10.0);
        assert!(a.len() == 1 && (a[0].low_percent + 50.0).abs() < 0.01 && a[0].changes[0].what == "Arkada obs64 açıktı", "{a:?}");
        b.sessions.last_mut().unwrap().fps.as_mut().unwrap().seconds = 60.0;
        assert!(b.alarms(&[], 10.0).is_empty());
    }
    #[test]
    fn hand_made_measurements_work_on_their_own() {
        let run = |id: u64, fps: f64| Run { id, game: "g".into(), at: id, avg_fps: fps, low1: fps / 2.0, ..Default::default() };
        let a = Book::default().alarms(&[run(1, 100.0), run(2, 101.0), run(3, 99.0), run(4, 80.0)], 10.0);
        assert!(a.len() == 1 && a[0].measured && a[0].id == 4 && a[0].changes.is_empty());
    }
    #[test]
    fn follows_this_pc() {
        let mut s = Sampler::default();
        s.sample(&[], 0.0);
        let t = std::time::Instant::now();
        let mut x = 0u64;
        while t.elapsed().as_millis() < 300 { x = x.wrapping_mul(31).wrapping_add(7); }
        s.sample(&[], t.elapsed().as_secs_f64());
        let mut out = Session::default();
        s.write(&mut out);
        assert!(x != 1 && out.ram_peak > 0 && out.hogs.iter().all(|h| (0.0..=100.0).contains(&h.cpu)));
        assert!(cpu_of(std::process::id()).unwrap() > 1_000_000); // 0.1 s of work in 100 ns steps
        assert!(out.temp_max.is_none_or(|t| (1.0..150.0).contains(&t)), "{:?}", out.temp_max);
        let c = context(&Game { exe: std::env::current_exe().unwrap().to_string_lossy().into(), ..Default::default() }, vec![]);
        assert!(c.windows.as_ref().is_some_and(|w| w.contains('.')) && c.build.is_some());
        println!("{out:?}\n{c:?}");
    }
    #[test]
    fn keeps_the_book_short() { let mut b = Book::default(); for i in 0..KEEP as u64 + 5 { b.add(seat(i, 100.0, "1")); } assert!(b.sessions.len() == KEEP && b.sessions[0].id == 6); }
}
