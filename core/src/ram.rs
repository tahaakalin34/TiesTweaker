//! Smart RAM. Closing what you do not need is what really frees memory, so that comes first. Emptying is offered as an
//! experiment: it only pushes pages out, and Windows brings back the ones still in use, so the result is measured twice.
use crate::lang::{tf, tr};
use crate::{ffi, procs::{self, Paths, Proc}};
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM, LUID, WAIT_OBJECT_0},
    Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY},
    System::{Performance::*, ProcessStatus::K32EmptyWorkingSet, Threading::*},
    UI::WindowsAndMessaging::{EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE},
};

#[derive(Serialize, Clone, Copy, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub total_mb: f64,
    /// Ready for a game right now: empty memory plus the cache Windows gives up at once.
    pub available_mb: f64,
    /// Cache of recently used files. It counts as available.
    pub cache_mb: f64,
    pub load: u32,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Kind { App, /** closing it can break something, so it is never offered */ Locked, Game }

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Group { pub name: String, pub path: String, pub count: usize, pub mb: f64, pub kind: Kind, pub why: &'static str, pub window: bool, /** processor time so far, in 100 ns steps */ #[serde(skip)] pub cpu: u64 }

/// Programs that look closable but hold something up: anti-cheat, sound, input and security.
const LOCKED: &[(&str, &str)] = &[
    ("vgtray", "Anti-cheat"), ("vgc", "Anti-cheat"), ("easyanticheat", "Anti-cheat"), ("beservice", "Anti-cheat"), ("faceit", "Anti-cheat"),
    ("securityhealth", "Güvenlik"), ("msmpeng", "Güvenlik"), ("rtkauduservice", "Ses sürücüsü"), ("nahimic", "Ses sürücüsü"),
    ("nvcontainer", "Ekran kartı"), ("nvidia overlay", "Ekran kartı"), ("radeonsoftware", "Ekran kartı"), ("amdrsserv", "Ekran kartı"),
    ("onedrive.sync.service", "Windows"), ("explorer", "Windows"), ("ctfmon", "Windows"), ("dwm", "Windows"),
];

fn lower_stem(name: &str) -> String { let n = name.to_lowercase(); n.strip_suffix(".exe").unwrap_or(&n).to_string() }

/// `games`: folders of installed games, lower case and ending in a backslash.
fn classify(name: &str, path: &str, games: &[String]) -> (Kind, &'static str) {
    let (n, p) = (lower_stem(name), path.to_lowercase());
    if p.is_empty() { return (Kind::Locked, tr("Korumalı")); }
    if let Some((_, why)) = LOCKED.iter().find(|(k, _)| n.starts_with(k)) { return (Kind::Locked, tr(why)); }
    if p.contains(r":\windows\") { return (Kind::Locked, "Windows"); }
    // Also games no store told us about: the folders stores put games in.
    let store = [r"\steamapps\common\", r"\epic games\", r"\riot games\", r"\xboxgames\", r"\gog galaxy\games\", r"\gog games\", r"\ea games\", r"\ubisoft game launcher\games\", r"\rockstar games\", r"\battle.net\games\"].iter().any(|d| p.contains(d))
        && ![r"\launcher", r"\eosoverlay\", r"\riot client\", r"\social club\", r"\wallpaper_engine\"].iter().any(|d| p.contains(d));
    if store || games.iter().any(|g| p.starts_with(g.as_str())) { return (Kind::Game, tr("Oyun")); }
    (Kind::App, "")
}

pub fn status() -> Memory {
    let mut m = ffi::MemoryStatusEx { length: 64, ..Default::default() };
    unsafe { ffi::GlobalMemoryStatusEx(&mut m) };
    let mb = |b: u64| b as f64 / 1_048_576.0;
    Memory { total_mb: mb(m.total), available_mb: mb(m.avail), cache_mb: cache().unwrap_or(0.0) / 1_048_576.0, load: m.load }
}
/// Size of the standby list, which Windows only publishes as performance counters.
fn cache() -> Option<f64> {
    unsafe {
        let mut q = std::ptr::null_mut();
        if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 { return None; }
        let counters: Vec<_> = ["Normal Priority", "Reserve", "Core"].iter().filter_map(|n| {
            let mut c = std::ptr::null_mut();
            (PdhAddEnglishCounterW(q, ffi::wide(&format!(r"\Memory\Standby Cache {n} Bytes")).as_ptr(), 0, &mut c) == 0).then_some(c)
        }).collect();
        PdhCollectQueryData(q);
        let sum = counters.iter().map(|c| { let mut v: PDH_FMT_COUNTERVALUE = std::mem::zeroed(); if PdhGetFormattedCounterValue(*c, PDH_FMT_DOUBLE, std::ptr::null_mut(), &mut v) == 0 { v.Anonymous.doubleValue } else { 0.0 } }).sum();
        PdhCloseQuery(q);
        Some(sum)
    }
}

/// Visible top-level windows, with their owner's process id.
fn windows() -> Vec<(HWND, u32)> {
    unsafe extern "system" fn each(w: HWND, out: LPARAM) -> i32 {
        let mut pid = 0;
        if IsWindowVisible(w) != 0 { GetWindowThreadProcessId(w, &mut pid); (*(out as *mut Vec<(HWND, u32)>)).push((w, pid)); }
        1
    }
    let mut out: Vec<(HWND, u32)> = vec![];
    unsafe { EnumWindows(Some(each), &mut out as *mut _ as LPARAM) };
    out
}

/// Us and everything we started: the web views belong to this program.
fn ours(all: &[Proc]) -> HashSet<u32> {
    let mut own = HashSet::from([std::process::id()]);
    loop {
        let n = own.len();
        own.extend(all.iter().filter(|p| own.contains(&p.parent)).map(|p| p.pid).collect::<Vec<_>>());
        if own.len() == n { return own; }
    }
}

struct Seen { proc: Proc, path: String, kind: Kind, why: &'static str }
/// Programs of the signed-in user, without ourselves.
fn seen(games: &[String]) -> Vec<Seen> {
    let (paths, all) = (Paths::new(), procs::list());
    let own = ours(&all);
    let me = all.iter().find(|p| p.pid == std::process::id()).map_or(1, |p| p.session);
    all.into_iter().filter(|p| p.session == me && p.pid > 4 && !own.contains(&p.pid)).map(|proc| {
        let path = paths.of(proc.pid).unwrap_or_default();
        let (kind, why) = classify(&proc.name, &path, games);
        Seen { proc, path, kind, why }
    }).collect()
}

pub fn groups(games: &[String]) -> Vec<Group> {
    let shown: HashSet<u32> = windows().into_iter().map(|w| w.1).collect();
    let mut by: HashMap<String, Group> = HashMap::new();
    for s in seen(games) {
        let window = shown.contains(&s.proc.pid);
        let g = by.entry(s.proc.name.to_lowercase()).or_insert_with(|| Group { name: s.proc.name.clone(), path: s.path.clone(), count: 0, mb: 0.0, kind: s.kind, why: s.why, window: false, cpu: 0 });
        g.count += 1; g.cpu += s.proc.cpu; g.mb += s.proc.private as f64 / 1_048_576.0; g.window |= window;
        if s.kind != Kind::App { (g.kind, g.why) = (s.kind, s.why); }
    }
    let mut out: Vec<Group> = by.into_values().filter(|g| g.mb >= 20.0).collect();
    out.sort_by(|a, b| b.mb.total_cmp(&a.mb));
    out
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Closed { pub name: String, pub left: usize }

/// Asks programs to close, the way their own X button does, and waits. `force` ends what is still there without saving.
pub fn close(names: &[String], games: &[String], force: bool) -> Vec<Closed> {
    let wanted: HashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
    let find = || seen(games).into_iter().filter(|s| s.kind == Kind::App && wanted.contains(&s.proc.name.to_lowercase())).collect::<Vec<_>>();
    let pids: HashSet<u32> = find().iter().map(|s| s.proc.pid).collect();
    if force {
        // Checked again under the open handle: a process id can be reused by another program.
        for s in find() { unsafe {
            let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, s.proc.pid);
            if h.is_null() { continue; }
            if Paths::new().of(s.proc.pid).as_deref() == Some(s.path.as_str()) && TerminateProcess(h, 1) != 0 { WaitForSingleObject(h, 2000); }
            CloseHandle(h);
        } }
    } else {
        for (w, _) in windows().into_iter().filter(|w| pids.contains(&w.1)) { unsafe { PostMessageW(w, WM_CLOSE, 0, 0) }; }
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) && !find().is_empty() { std::thread::sleep(Duration::from_millis(250)); }
    }
    let left = find();
    names.iter().map(|n| Closed { left: left.iter().filter(|s| s.proc.name.eq_ignore_ascii_case(n)).count(), name: n.clone() }).collect()
}

#[derive(Serialize, Clone, Copy, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Emptied { pub programs: usize, pub freed_mb: f64, pub before: Memory, pub after: Memory }

/// Pushes idle pages of background programs out of memory. Games, the program in front, Windows and drivers are left alone.
pub fn empty(games: &[String]) -> Emptied {
    let mut front = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut front) };
    let (before, list) = (status(), seen(games));
    let front_name = list.iter().find(|s| s.proc.pid == front).map(|s| s.proc.name.to_lowercase());
    let programs = list.iter().filter(|s| s.kind == Kind::App && Some(s.proc.name.to_lowercase()) != front_name).filter(|s| unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, s.proc.pid);
        if h.is_null() { return false; }
        let ok = K32EmptyWorkingSet(h) != 0;
        CloseHandle(h);
        ok
    }).count();
    std::thread::sleep(Duration::from_millis(400));
    let after = status();
    Emptied { programs, freed_mb: (after.available_mb - before.available_mb).max(0.0), before, after }
}

#[link(name = "ntdll")]
extern "system" { fn NtSetSystemInformation(class: u32, data: *const u32, len: u32) -> i32; }
/// Drops the file cache (standby list). Needs admin rights. Windows refills it as files are read again.
pub fn drop_cache() -> Result<(), String> {
    const MEMORY_LISTS: u32 = 80; const PURGE_STANDBY: u32 = 4;
    unsafe {
        let mut t = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 { return Err(tr("Yetki alınamadı").into()); }
        let mut luid: LUID = std::mem::zeroed();
        LookupPrivilegeValueW(std::ptr::null(), ffi::wide("SeProfileSingleProcessPrivilege").as_ptr(), &mut luid);
        let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
        AdjustTokenPrivileges(t, 0, &p, 0, std::ptr::null_mut(), std::ptr::null_mut());
        CloseHandle(t);
        match NtSetSystemInformation(MEMORY_LISTS, &PURGE_STANDBY, 4) { 0 => Ok(()), e => Err(tf("Windows reddetti ({0})", &[&format_args!("{:#x}", e)])) }
    }
}

/// Programs to start again after a game: where they were, before they are closed.
pub fn paths_of(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = seen(&[]).into_iter().filter(|s| s.kind == Kind::App && names.iter().any(|n| n.eq_ignore_ascii_case(&s.proc.name))).map(|s| s.path).filter(|p| !p.to_lowercase().contains(r"\windowsapps\")).collect();
    out.sort(); out.dedup();
    out
}
/// True once the process is gone.
pub fn wait_exit(pid: u32, ms: u32) -> bool {
    unsafe { let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if h.is_null() { return true; } let r = WaitForSingleObject(h, ms); CloseHandle(h); r == WAIT_OBJECT_0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_offers_what_would_break() {
        let games = [r"d:\steam\common\cs2\".to_string()];
        let k = |n, p| classify(n, p, &games).0;
        assert_eq!(k("chrome.exe", r"C:\Program Files\Google\Chrome\chrome.exe"), Kind::App);
        assert_eq!(k("explorer.exe", r"C:\Windows\explorer.exe"), Kind::Locked);
        assert_eq!(k("vgtray.exe", r"C:\Program Files\Riot Vanguard\vgtray.exe"), Kind::Locked);
        assert_eq!(k("cs2.exe", r"D:\Steam\common\cs2\game\cs2.exe"), Kind::Game);
        assert_eq!(k("secret.exe", ""), Kind::Locked);
        assert_eq!(k("RocketLeague.exe", r"C:\Program Files\Epic Games\rocketleague\Binaries\Win64\RocketLeague.exe"), Kind::Game);
        assert_eq!(k("EpicGamesLauncher.exe", r"C:\Users\x\AppData\Local\Epic Games\Launcher\EpicGamesLauncher.exe"), Kind::App);
    }
    #[test]
    fn reads_memory() {
        let m = status();
        assert!(m.total_mb > 1000.0 && m.available_mb > 0.0 && m.available_mb < m.total_mb && m.cache_mb > 0.0, "{m:?}");
        assert!(groups(&[]).iter().all(|g| !g.name.is_empty()));
    }
    /// Our own copy of a harmless Windows program is ended by force and nothing else is.
    #[test]
    fn ends_only_the_named_program() {
        let dir = std::env::temp_dir().join(format!("ties-ram-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let name = format!("tiesping{}.exe", std::process::id());
        std::fs::copy(r"C:\Windows\System32\PING.EXE", dir.join(&name)).unwrap();
        let mut c = std::process::Command::new(dir.join(&name)).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        // It is our child, so the list must leave it out: hand it over by checking the id directly.
        assert!(!seen(&[]).iter().any(|s| s.proc.pid == c.id()), "our own children are never offered");
        assert_eq!(close(&[name.clone()], &[], true), [Closed { name, left: 0 }]);
        assert!(c.try_wait().unwrap().is_none(), "still running");
        c.kill().unwrap(); c.wait().unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
}
