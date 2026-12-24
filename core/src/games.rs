//! Finds installed games and keeps one profile per game. Looking for games only reads.
use crate::lang::tr;
use crate::procs;
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, VecDeque}, path::{Path, PathBuf}};
use winreg::{enums::*, RegKey};

/// What we remember about a game. Kept on disk only once the user changes something about it.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Game {
    pub id: String, pub name: String, pub store: String,
    /// Empty for games added by hand; then only `exe` itself counts as the game.
    pub dir: String,
    pub exe: String,
    /// Settings to hold while the game runs: tweak id -> on/off. Missing = leave alone.
    pub session: BTreeMap<String, bool>,
    pub hidden: bool, pub manual: bool,
    /// Frameless full screen: Some = decided for this game, None = follow the general choice.
    pub borderless: Option<bool>,
    /// Prefer the fast cores, or the ones with the big cache, see `cores`.
    pub cores: bool,
    /// Volumes while this game runs: program file (or `@game`) -> percent.
    pub sounds: BTreeMap<String, u32>,
}

pub struct Store { pub file: PathBuf }
impl Store {
    pub fn load(&self) -> Result<Vec<Game>, String> {
        match std::fs::read(&self.file) {
            Ok(b) => serde_json::from_slice(&b).map_err(|_| tr("Oyun profilleri dosyası bozuk").into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn put(&self, g: Game) -> Result<(), String> {
        let mut all = self.load()?;
        match all.iter_mut().find(|x| x.id == g.id) { Some(x) => *x = g, None => all.push(g) }
        crate::write_json(&self.file, &all)
    }
    pub fn remove(&self, id: &str) -> Result<(), String> {
        let mut all = self.load()?;
        all.retain(|x| x.id != id);
        crate::write_json(&self.file, &all)
    }
    /// Installed games with our saved profiles laid over them.
    pub fn all(&self) -> Result<Vec<Game>, String> { self.lay(installed()) }
    /// The same, for a list of installed games that was read earlier.
    pub fn lay(&self, installed: Vec<Game>) -> Result<Vec<Game>, String> {
        let mut saved = self.load()?;
        let mut out: Vec<Game> = installed.into_iter().map(|f| match saved.iter().position(|s| s.id == f.id) {
            Some(i) => { let s = saved.remove(i); Game { exe: if Path::new(&s.exe).is_file() { s.exe } else { f.exe }, name: f.name, dir: f.dir, store: f.store, ..s } }
            None => f,
        }).collect();
        out.extend(saved.into_iter().filter(|s| s.manual)); // a removed store game keeps its profile on disk, but is not listed
        out.sort_by_key(|g| g.name.to_lowercase());
        Ok(out)
    }
}

/// Folders of games, ready for comparing with program paths.
pub fn folders(games: &[Game]) -> Vec<String> { games.iter().map(|g| if g.dir.is_empty() { g.exe.to_lowercase() } else { g.dir.to_lowercase() + "\\" }).collect() }

/// Games that ship with an anti-cheat. We never touch their windows, not even from the outside.
pub fn guarded(g: &Game) -> bool {
    if g.store == "Riot" || ["steam:730", "steam:440", "steam:570"].contains(&g.id.as_str()) { return true; } // Vanguard and VAC leave no folder behind
    fn look(d: &Path, depth: u8) -> bool {
        std::fs::read_dir(d).into_iter().flatten().flatten().take(400).any(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            ["easyanticheat", "battleye", "beclient", "start_protected_game", "ricochet", "gameguard", "xigncode", "faceit", "vanguard", "eaanticheat", "punkbuster", "nprotect"].iter().any(|w| n.contains(w))
                || (depth > 0 && e.file_type().is_ok_and(|t| t.is_dir()) && look(&e.path(), depth - 1))
        })
    }
    let dir = if g.dir.is_empty() { Path::new(&g.exe).parent().map(Path::to_path_buf).unwrap_or_default() } else { PathBuf::from(&g.dir) };
    look(&dir, 3)
}

/// How to start a game: through its store when there is one, so that updates, saves and friends keep working.
#[derive(Debug, PartialEq)]
pub struct Start { pub target: String, pub args: String, pub dir: String }
pub fn start(g: &Game) -> Result<Start, String> {
    let (store, key) = g.id.split_once(':').unwrap_or(("", ""));
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
    let link = |t: String| Ok(Start { target: t, args: String::new(), dir: String::new() });
    let folder = |p: &str| Path::new(p).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    match store {
        "steam" if !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit()) => return link(format!("steam://rungameid/{key}")),
        "epic" if !key.is_empty() && key.chars().all(plain) => return link(format!("com.epicgames.launcher://apps/{key}?action=launch&silent=true")),
        "riot" => if let (Some(client), Some((product, line))) = (riot_client(), key.rsplit_once('.')) {
            if product.chars().all(plain) && line.chars().all(plain) { return Ok(Start { dir: folder(&client), target: client, args: format!("--launch-product={product} --launch-patchline={line}") }); }
        },
        "xbox" => { let h = Path::new(&g.dir).join("gamelaunchhelper.exe"); if h.is_file() { return Ok(Start { target: h.to_string_lossy().into(), args: String::new(), dir: g.dir.clone() }); } }
        _ => {}
    }
    if !Path::new(&g.exe).is_file() { return Err(tr("Oyunun dosyası bulunamadı").into()); }
    Ok(Start { target: g.exe.clone(), args: String::new(), dir: if g.dir.is_empty() || store != "gog" { folder(&g.exe) } else { g.dir.clone() } })
}
fn riot_client() -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(std::env::var("ProgramData").ok()? + r"\Riot Games\RiotClientInstalls.json").ok()?).ok()?;
    ["rc_live", "rc_default"].iter().filter_map(|k| v[*k].as_str()).map(|p| p.replace('/', "\\")).find(|p| Path::new(p).is_file())
}

/// Which of `games` is running, and its main process (the one using the most memory).
pub fn running<'a>(games: impl Iterator<Item = &'a Game>) -> HashMap<String, u32> {
    let paths = procs::Paths::new();
    let mut list: Vec<_> = procs::list().into_iter().filter(|p| p.private > 0).collect();
    list.sort_by_key(|p| std::cmp::Reverse(p.private));
    let seen: Vec<(u32, String)> = list.iter().filter_map(|p| Some((p.pid, paths.of(p.pid)?.to_lowercase()))).collect();
    games.filter_map(|g| {
        let (dir, exe) = (g.dir.to_lowercase() + "\\", g.exe.to_lowercase());
        seen.iter().find(|(_, p)| *p == exe || (dir.len() > 4 && p.starts_with(&dir) && !helper(&stem(p)))).map(|(pid, _)| (g.id.clone(), *pid))
    }).collect()
}

// ---------- finding installed games ----------

pub fn stem(p: &str) -> String { Path::new(p).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default() }
/// Programs that ship next to a game but are not the game.
pub fn helper(stem: &str) -> bool {
    ["crash", "redist", "setup", "unins", "launcher", "helper", "report", "service", "easyanticheat", "eac_", "battleye", "beservice", "dxweb", "cefprocess", "webhelper", "touchup", "cleanup", "install", "update", "prereq", "placeholder", "dotnet", "vconsole"]
        .iter().any(|w| stem.contains(w))
}

fn letters(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

fn score(name: &str, path: &str, size: u64) -> i64 {
    let s = stem(path);
    let (a, b) = (letters(name), letters(&s));
    let initials: String = name.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).collect::<String>().to_lowercase();
    let mut n = (size >> 20).min(40) as i64;
    if s.ends_with("-win64-shipping") { n += 120; }
    if !b.is_empty() && (a.contains(&b) || b.contains(&a)) { n += 60; } else if b.len() > 1 && b.starts_with(&initials) && initials.len() > 1 { n += 40; }
    if path.to_lowercase().contains("win64") || path.to_lowercase().contains("\\x64") { n += 10; }
    for w in ["tool", "editor", "server", "benchmark", "config", "test", "console"] { if s.contains(w) { n -= 60; } }
    n
}

/// Every plausible game program in a folder, best guess first.
pub fn candidates(name: &str, dir: &str) -> Vec<String> {
    let (mut queue, mut left, mut found) = (VecDeque::from([(PathBuf::from(dir), 0)]), 6000, vec![]);
    while let Some((d, depth)) = queue.pop_front() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            left -= 1;
            if left == 0 { queue.clear(); break; }
            let (Ok(kind), path) = (e.file_type(), e.path()) else { continue };
            let file = e.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() {
                if depth < 5 && !["_commonredist", "content", "paks", "movies", "__installer", "directx", "node_modules", "mono"].contains(&file.as_str()) && !file.ends_with("_data") { queue.push_back((path, depth + 1)); }
            } else if file.ends_with(".exe") && !helper(file.trim_end_matches(".exe")) {
                let p = path.to_string_lossy().into_owned();
                found.push((score(name, &p, e.metadata().map_or(0, |m| m.len())), p));
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, p)| p).take(12).collect()
}

/// `"key" "value"` lines of Valve's text format. Nesting does not matter for the few keys we read.
fn vdf(text: &str) -> impl Iterator<Item = (&str, String)> {
    text.lines().filter_map(|l| { let p: Vec<&str> = l.trim().split('"').collect(); (p.len() == 5).then(|| (p[1], p[3].replace("\\\\", "\\"))) })
}

fn game(store: &str, key: &str, name: &str, dir: &str) -> Option<Game> {
    let dir = dir.replace('/', "\\").trim_end_matches('\\').to_string();
    let exe = candidates(name, &dir).into_iter().next()?;
    Some(Game { id: format!("{}:{key}", store.to_lowercase()), name: name.into(), store: store.into(), dir, exe, ..Default::default() })
}

fn steam_root() -> Option<String> { RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Valve\Steam").ok()?.get_value("SteamPath").ok() }
/// Cover (or wide banner) from Steam's picture cache. Newer entries sit one folder deeper.
pub fn steam_art(app: &str, wide: bool) -> Option<Vec<u8>> {
    if app.is_empty() || !app.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let dir = Path::new(&steam_root()?).join(r"appcache\librarycache").join(app);
    let names: &[&str] = if wide { &["library_hero.jpg"] } else { &["library_600x900.jpg", "library_capsule.jpg"] };
    let folders = std::iter::once(dir.clone()).chain(std::fs::read_dir(&dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    folders.flat_map(|d| names.iter().map(move |n| d.join(n))).find_map(|p| std::fs::metadata(&p).ok().filter(|m| m.len() < 4_000_000).and_then(|_| std::fs::read(&p).ok()))
}
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    data.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        [0, 1, 2, 3].map(|i| if i > c.len() { '=' } else { T[(n >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}

fn steam() -> Option<Vec<Game>> {
    let root = steam_root()?;
    let text = std::fs::read_to_string(Path::new(&root).join(r"steamapps\libraryfolders.vdf")).ok()?;
    let mut out = vec![];
    for lib in vdf(&text).filter(|(k, _)| *k == "path").map(|(_, v)| PathBuf::from(v).join("steamapps")) {
        for f in std::fs::read_dir(&lib).into_iter().flatten().flatten().filter(|f| f.file_name().to_string_lossy().starts_with("appmanifest_")) {
            let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
            let get = |key: &str| vdf(&t).find(|(k, _)| *k == key).map(|(_, v)| v).unwrap_or_default();
            let (id, name, folder) = (get("appid"), get("name"), get("installdir"));
            // Redistributables, Wallpaper Engine, Steam's own runtimes: not games.
            if folder.is_empty() || ["228980", "431960"].contains(&id.as_str()) || name.starts_with("Proton") || name.starts_with("Steam Linux") { continue; }
            out.extend(game("Steam", &id, &name, &lib.join("common").join(folder).to_string_lossy()));
        }
    }
    Some(out)
}

fn epic() -> Vec<Game> {
    let dir = std::env::var("ProgramData").unwrap_or_default() + r"\Epic\EpicGamesLauncher\Data\Manifests";
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| {
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f.path()).ok()?).ok()?;
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        if !v["AppCategories"].as_array().is_none_or(|c| c.iter().any(|x| x == "games")) { return None; }
        let mut g = game("Epic", &s("AppName"), &s("DisplayName"), &s("InstallLocation"))?;
        let own = Path::new(&g.dir).join(s("LaunchExecutable").replace('/', "\\"));
        if own.is_file() && !g.exe.to_lowercase().ends_with("-win64-shipping.exe") { g.exe = own.to_string_lossy().into_owned(); }
        Some(g)
    }).collect()
}

/// The rebuilt Epic launcher keeps its own list: one line per change, the newest line about a game counts. It stores no names.
fn epic_new() -> Vec<Game> {
    let root = RegKey::predef(HKEY_CURRENT_USER).open_subkey(r"Software\Epic Games\EpicGamesLauncher").and_then(|k| k.get_value::<String, _>("AppDataPath")).ok()
        .or_else(|| RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey_with_flags(r"SOFTWARE\Epic Games\EpicGamesLauncher", KEY_READ | KEY_WOW64_32KEY).and_then(|k| k.get_value("AppDataPath")).ok())
        .filter(|p| p.contains("eglv2")).or_else(|| Some(std::env::var("LOCALAPPDATA").ok()? + r"\com.epicgames.eglv2"));
    let text = root.and_then(|r| std::fs::read_to_string(Path::new(&r).join("installations.jsonl")).ok()).unwrap_or_default();
    epic_lines(&text).into_iter().filter_map(|(key, dir)| {
        let known = match key.as_str() { "Sugar" => Some("Rocket League"), "Fortnite" => Some("Fortnite"), _ => None };
        let folder = Path::new(&dir).file_name()?.to_string_lossy().into_owned();
        let mut g = game("Epic", &key, known.unwrap_or(&folder), &dir)?;
        if known.is_none() { g.name = product_name(&g.exe).unwrap_or_else(|| spaced(&folder)); }
        Some(g)
    }).collect()
}
/// (game key, folder) of everything fully installed.
fn epic_lines(text: &str) -> Vec<(String, String)> {
    let mut last: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for v in text.lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()) { if let Some(id) = v["installationId"].as_str() { last.insert(id.into(), v); } }
    last.into_values().filter(|v| v["complete"] == true).filter_map(|v| Some((v["artifactId"].as_str()?.to_string(), v["dir"].as_str()?.to_string()))).filter(|(_, d)| !d.to_lowercase().ends_with("editor")).collect()
}
/// FootballManager24 -> Football Manager 24
fn spaced(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    c.iter().enumerate().flat_map(|(i, x)| { let p = i.checked_sub(1).map(|j| c[j]); let gap = p.is_some_and(|p| (p.is_lowercase() && x.is_uppercase()) || (p.is_alphabetic() && x.is_ascii_digit())); gap.then_some(' ').into_iter().chain([*x]) }).collect()
}
/// The name a program gives itself in its file properties.
pub fn product_name(exe: &str) -> Option<String> {
    file_texts(exe, &["ProductName", "FileDescription"]).into_iter().find(|s| !["unity", "unreal", "bootstrap", "electron", "launcher"].iter().any(|w| s.to_lowercase().contains(w)))
}
pub fn file_text(exe: &str, keys: &[&str]) -> Option<String> { file_texts(exe, keys).into_iter().next() }
fn file_texts(exe: &str, keys: &[&str]) -> Vec<String> { version(exe, keys).unwrap_or_default() }
fn version(exe: &str, keys: &[&str]) -> Option<Vec<String>> {
    use windows_sys::Win32::Storage::FileSystem::*;
    let w = crate::ffi::wide(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(w.as_ptr(), std::ptr::null_mut());
        if size == 0 || size > 1 << 20 { return None; }
        let mut buf = vec![0u8; size as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, size, buf.as_mut_ptr().cast()) == 0 { return None; }
        let ask = |path: &str| { let (mut p, mut n) = (std::ptr::null_mut(), 0); (VerQueryValueW(buf.as_ptr().cast(), crate::ffi::wide(path).as_ptr(), &mut p, &mut n) != 0 && n > 0).then_some((p, n as usize)) };
        let (lang, _) = ask(r"\VarFileInfo\Translation")?;
        let [a, b] = lang.cast::<[u16; 2]>().read_unaligned();
        Some(keys.iter().filter_map(|k| ask(&format!(r"\StringFileInfo\{a:04x}{b:04x}\{k}"))).map(|(p, n)| String::from_utf16_lossy(std::slice::from_raw_parts(p.cast::<u16>(), n)).trim_matches(['\0', ' ']).to_string()).filter(|s| s.len() > 1).collect())
    }
}

fn riot() -> Vec<Game> {
    let dir = std::env::var("ProgramData").unwrap_or_default() + r"\Riot Games\Metadata";
    std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|d| {
        let key = d.file_name().to_string_lossy().into_owned();
        let name = match key.as_str() { "valorant.live" => "VALORANT", "league_of_legends.live" => "League of Legends", "league_of_legends.pbe" => "League of Legends PBE", "bacon.live" => "Legends of Runeterra", _ => return None };
        let t = std::fs::read_to_string(d.path().join(format!("{key}.product_settings.yaml"))).ok()?;
        let path = t.lines().find_map(|l| l.trim().strip_prefix("product_install_full_path:"))?.trim().trim_matches('"').to_string();
        game("Riot", &key, name, &path)
    }).collect()
}

fn gog() -> Vec<Game> {
    let Ok(k) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\WOW6432Node\GOG.com\Games") else { return vec![] };
    k.enum_keys().flatten().filter_map(|id| {
        let g = k.open_subkey(&id).ok()?;
        let get = |n: &str| g.get_value::<String, _>(n).unwrap_or_default();
        if !get("dependsOn").is_empty() { return None; } // DLC
        let mut out = game("GOG", &id, &get("gameName"), &get("path"))?;
        if Path::new(&get("exe")).is_file() { out.exe = get("exe"); }
        Some(out)
    }).collect()
}

fn xbox() -> Vec<Game> {
    let mask = unsafe { crate::ffi::GetLogicalDrives() };
    (2..26u8).filter(|i| mask >> i & 1 == 1)
        .flat_map(|i| std::fs::read_dir(format!("{}:\\XboxGames", (b'A' + i) as char)).into_iter().flatten().flatten())
        .filter_map(|d| { let n = d.file_name().to_string_lossy().into_owned(); if n == "GameSave" { return None; } game("Xbox", &n, &n, &d.path().join("Content").to_string_lossy()) }).collect()
}

pub fn installed() -> Vec<Game> {
    let mut all = std::thread::scope(|s| {
        let jobs = [s.spawn(|| steam().unwrap_or_default()), s.spawn(epic), s.spawn(epic_new), s.spawn(riot), s.spawn(gog), s.spawn(xbox)];
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    let mut seen = std::collections::HashSet::new();
    all.retain(|g| seen.insert(g.id.clone()));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pictures() {
        assert_eq!([&b""[..], b"f", b"fo", b"foo", b"foob"].map(base64), ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]);
        assert!(steam_art(r"..\..", false).is_none() && steam_art("", true).is_none());
    }
    #[test]
    fn starts_through_the_store() {
        let g = |id: &str, exe: &str| Game { id: id.into(), exe: exe.into(), ..Default::default() };
        assert_eq!(start(&g("steam:730", "")).unwrap().target, "steam://rungameid/730");
        assert!(start(&g("epic:Fortnite", "")).unwrap().target.starts_with("com.epicgames.launcher://apps/Fortnite?"));
        assert!(start(&g("steam:73x", "")).is_err() && start(&g("epic:a b\"", "")).is_err() && start(&g("file:x", r"C:\yok.exe")).is_err());
        let me = std::env::current_exe().unwrap().to_string_lossy().into_owned();
        let s = start(&g("file:me", &me)).unwrap();
        assert!(s.target == me && me.starts_with(&s.dir) && !s.dir.is_empty());
    }
    #[test]
    fn reads_the_new_epic_list() {
        let t = r#"{"version":1,"entries":3}
{"installationId":"A","complete":true,"dir":"C:\\Games\\old","artifactId":"Sugar"}
{"installationId":"B","complete":false,"dir":"C:\\Games\\half","artifactId":"Half"}
{"installationId":"A","complete":true,"dir":"D:\\rocketleague","artifactId":"Sugar"}
broken"#;
        assert_eq!(epic_lines(t), [("Sugar".to_string(), r"D:\rocketleague".to_string())]);
        assert_eq!((spaced("FootballManager24"), spaced("MudRunner"), spaced("GTAV")), ("Football Manager 24".into(), "Mud Runner".into(), "GTAV".into()));
        assert!(product_name(&(std::env::var("SystemRoot").unwrap() + r"\explorer.exe")).unwrap().contains("Windows"));
    }
    #[test]
    fn leaves_protected_games_alone() {
        let dir = std::env::temp_dir().join(format!("ties-guard-{}-{}", std::process::id(), crate::now_ms()));
        std::fs::create_dir_all(dir.join("Game\\EasyAntiCheat")).unwrap();
        let g = |d: &Path| Game { id: "epic:x".into(), dir: d.to_string_lossy().into(), ..Default::default() };
        assert!(guarded(&g(&dir)) && !guarded(&g(&dir.join("Game\\EasyAntiCheat"))) && guarded(&Game { store: "Riot".into(), ..Default::default() }));
    }
    #[test]
    fn reads_valve_format() {
        let t = "\"0\"\n{\n\t\"path\"\t\t\"D:\\\\Steam Games\"\n\t\"label\"\t\t\"\"\n}";
        assert_eq!(vdf(t).collect::<Vec<_>>(), [("path", r"D:\Steam Games".to_string()), ("label", String::new())]);
    }
    #[test]
    fn picks_the_game_not_its_helpers() {
        let mb = 1 << 20;
        assert!(helper("unitycrashhandler64") && helper("easyanticheat_setup") && !helper("cs2") && !helper("valorant-win64-shipping"));
        assert!(score("Counter-Strike 2", r"C:\g\game\bin\win64\cs2.exe", 4 * mb) > score("Counter-Strike 2", r"C:\g\game\bin\win64\resourcecompiler.exe", 4 * mb));
        assert!(score("VALORANT", r"C:\v\ShooterGame\Binaries\Win64\VALORANT-Win64-Shipping.exe", 80 * mb) > score("VALORANT", r"C:\v\VALORANT.exe", mb));
    }
    #[test]
    fn profiles_survive_saving() {
        let dir = std::env::temp_dir().join(format!("ties-games-{}-{}", std::process::id(), crate::now_ms()));
        std::fs::create_dir(&dir).unwrap();
        let s = Store { file: dir.join("games.json") };
        let g = Game { id: "file:x".into(), name: "X".into(), exe: r"C:\x.exe".into(), manual: true, session: [("power_plan".to_string(), true)].into(), ..Default::default() };
        s.put(g.clone()).unwrap();
        s.put(Game { name: "Y".into(), ..g.clone() }).unwrap();
        assert_eq!(s.load().unwrap(), [Game { name: "Y".into(), ..g }]);
        s.remove("file:x").unwrap();
        assert!(s.load().unwrap().is_empty());
    }
    /// `cargo test -p ties-core real_games -- --ignored --nocapture` shows what is found on this PC.
    #[test]
    #[ignore]
    fn real_games() {
        let t = std::time::Instant::now();
        let all = installed();
        for g in &all { println!("{:<7}{:<34}{}{}  {:?}", g.store, g.name, if guarded(g) { "[anti-cheat] " } else { "" }, g.exe, start(g).map(|s| s.target)); }
        println!("{} games in {:?}", all.len(), t.elapsed());
        let t = std::time::Instant::now();
        println!("running {:?} in {:?}", running(all.iter()), t.elapsed());
    }
    #[test]
    fn knows_when_a_game_runs() {
        let me = std::env::current_exe().unwrap();
        let by_exe = Game { id: "a".into(), exe: me.to_string_lossy().into(), ..Default::default() };
        let by_dir = Game { id: "b".into(), dir: me.parent().unwrap().to_string_lossy().into(), ..Default::default() };
        let other = Game { id: "c".into(), exe: r"C:\nope.exe".into(), dir: r"C:\nope".into(), ..Default::default() };
        let r = running([&by_exe, &by_dir, &other].into_iter());
        assert!(r.contains_key("a") && r.contains_key("b") && !r.contains_key("c"));
    }
}
