//! Açılış Programları: everything that starts with Windows, switched the way Task Manager does it. The entry itself is never deleted, so it can always come back.
use crate::lang::tr;
use crate::{ffi, games, procs, sys::{Hive, Real}};
use serde::Serialize;
use std::{collections::HashMap, path::Path};
use winreg::{enums::*, RegKey, RegValue};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const APPS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel";

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// Kind, whose list, name: `run:u:Steam`, `dir:m:Tool.lnk`, `app:u:Family|Task`.
    pub id: String, pub name: String, pub maker: Option<String>,
    /// What to draw the icon from: a file, or a Store app's family name.
    pub icon: String, pub command: String,
    pub on: bool, pub admin: bool,
    /// What it holds in memory right now.
    pub mb: f64,
    /// What you lose, for the ones we know. `care` = ask before switching off.
    pub note: &'static str, pub care: bool,
}

/// Admin rights are needed for lists that belong to the whole PC.
pub fn admin(id: &str) -> bool { matches!(id.split(':').nth(1), Some("m" | "w")) }

fn split(id: &str) -> Option<(&str, &str, &str)> { let mut p = id.splitn(3, ':'); Some((p.next()?, p.next()?, p.next().filter(|n| !n.is_empty())?)) }
fn hive(who: &str) -> Hive { if who == "u" { Hive::User } else { Hive::Machine } }
fn list_name(kind: &str, who: &str) -> &'static str { match (kind, who) { ("dir", _) => "StartupFolder", (_, "w") => "Run32", _ => "Run" } }
fn folder(who: &str) -> String { std::env::var(if who == "u" { "APPDATA" } else { "ProgramData" }).unwrap_or_default() + r"\Microsoft\Windows\Start Menu\Programs\Startup" }

/// `Family_1.2.3.0_x64__hash` belongs to family `Family_hash`.
fn family(full: &str) -> Option<String> { let p: Vec<&str> = full.split('_').collect(); (p.len() >= 5).then(|| format!("{}_{}", p[0], p[p.len() - 1])) }
/// Store apps say in their manifest what they may start; Windows also remembers tasks of versions long gone.
fn app_tasks() -> Vec<(String, String)> {
    let Ok(all) = RegKey::predef(HKEY_CURRENT_USER).open_subkey(format!(r"{APPS}\Repository\Packages")) else { return vec![] };
    let mut out = vec![];
    for full in all.enum_keys().flatten() {
        let (Some(fam), Some(root)) = (family(&full), all.open_subkey(&full).ok().and_then(|k| k.get_value::<String, _>("PackageRootFolder").ok())) else { continue };
        let Ok(xml) = std::fs::read_to_string(Path::new(&root).join("AppxManifest.xml")) else { continue };
        for t in xml.split("StartupTask").skip(1).filter_map(|t| t.split_once("TaskId=\"")?.1.split('"').next()) { if !out.iter().any(|(f, x)| *f == fam && x == t) { out.push((fam.clone(), t.to_string())); } }
    }
    out
}

/// Names can hold anything, so between our two processes they travel as plain digits.
pub fn to_hex(id: &str) -> String { id.bytes().map(|b| format!("{b:02x}")).collect() }
pub fn from_hex(s: &str) -> Option<String> { if s.len() % 2 != 0 || !s.is_ascii() { return None; } String::from_utf8((0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<_>>()?).ok() }

/// Whether it starts with Windows. Err when there is no such entry.
pub fn read(sys: &Real, id: &str) -> Result<bool, String> {
    let (kind, who, name) = split(id).ok_or(tr("Geçersiz kayıt"))?;
    let gone = || tr("Bu program artık açılış listesinde değil").to_string();
    if kind == "app" {
        let (fam, task) = name.split_once('|').ok_or_else(gone)?;
        return match sys.get::<u32>(Hive::User, &format!(r"{APPS}\SystemAppData\{fam}\{task}"), "State")? { Some(3 | 4) => Err(tr("Bunu kuruluşunun kuralı yönetiyor").into()), Some(2) => Ok(true), _ => Ok(false) };
    }
    let there = if kind == "dir" { Path::new(&folder(who)).join(name).is_file() && !name.contains(['\\', '/']) } else { sys.has(hive(who), if who == "w" { RUN32 } else { RUN }, name) };
    if !there { return Err(gone()); }
    // An odd first byte means switched off. No value = never touched = on.
    Ok(sys.raw(hive(who), &format!(r"{APPROVED}\{}", list_name(kind, who)), name).is_none_or(|b| b.first().is_none_or(|x| x & 1 == 0)))
}
pub fn write(sys: &Real, id: &str, on: bool) -> Result<(), String> {
    read(sys, id)?;
    let (kind, who, name) = split(id).ok_or(tr("Geçersiz kayıt"))?;
    if kind == "app" {
        let (fam, task) = name.split_once('|').unwrap_or_default();
        let at = format!(r"{APPS}\SystemAppData\{fam}\{task}");
        if on { sys.set(Hive::User, &at, "UserEnabledStartupOnce", Some(1u32))?; }
        return sys.set(Hive::User, &at, "State", Some(if on { 2u32 } else { 1 }));
    }
    let at = format!(r"{APPROVED}\{}", list_name(kind, who));
    let first = sys.raw(hive(who), &at, name).and_then(|b| b.first().copied()).unwrap_or(2);
    let mut b = vec![0u8; 12];
    b[0] = if on { first & !1 } else { first | 1 };
    if !on { b[4..].copy_from_slice(&((crate::now_ms() + 11_644_473_600_000) * 10_000).to_le_bytes()); } // when, the way Windows counts
    sys.set_raw(hive(who), &at, name, b)
}

/// The program inside a start command.
fn exe_of(command: &str) -> String {
    let mut c = command.trim().to_string();
    while let Some((a, rest)) = c.split_once('%') { let Some((var, b)) = rest.split_once('%') else { break }; let Ok(v) = std::env::var(var) else { break }; c = format!("{a}{v}{b}"); }
    if let Some(q) = c.strip_prefix('"') { return q.split('"').next().unwrap_or_default().into(); }
    let l = c.to_lowercase();
    // Unquoted paths may contain spaces, so the first ".exe" that is a real file wins.
    l.match_indices(".exe").map(|(i, _)| &c[..i + 4]).find(|p| Path::new(p).is_file()).unwrap_or_else(|| c.split_whitespace().next().unwrap_or_default()).into()
}
/// What the user would miss.
fn known(name: &str, exe: &str) -> (&'static str, bool) {
    let l = format!("{} {}", name, exe.rsplit('\\').next().unwrap_or_default()).to_lowercase();
    let has = |w: &[&str]| w.iter().any(|w| l.contains(w));
    if has(&["vanguard", "vgtray"]) { (tr("Kapatırsan Valorant'ı açmak için bilgisayarı yeniden başlatman gerekir."), true) }
    else if has(&["securityhealth"]) { (tr("Windows Güvenliği simgesi. Koruma çalışmaya devam eder ama uyarılarını görmeyebilirsin."), true) }
    else if has(&["faceit"]) { (tr("FACEIT anti-cheat. Kapalıyken FACEIT maçlarına giremezsin."), true) }
    else if has(&["lghub", "synapse", "steelseries", "icue", "armoury", "hyperx"]) { (tr("Fare, klavye ve ışık profillerin sen programı açana kadar gelmeyebilir."), false) }
    else if has(&["rtkaud", "nahimic", "dolby", "waves"]) { (tr("Ses kartının yardımcı programı. Ses çalışır, efektleri kapanabilir."), false) }
    else if has(&["onedrive", "dropbox", "googledrive"]) { (tr("Dosyaların sen programı açana kadar eşitlenmez."), false) }
    else if has(&["warp", "vpn"]) { (tr("VPN kendiliğinden bağlanmaz."), false) }
    else if has(&["afterburner", "rtss"]) { (tr("Ekran kartı ayarların ve FPS sayacın kendiliğinden yüklenmez."), false) }
    else if has(&["steam", "epicgames", "riotclient", "battle.net", "eadesktop", "ubisoft"]) { (tr("Oyunu başlatınca zaten kendisi açılır."), false) }
    else if has(&["discord", "whatsapp", "telegram", "teams", "slack"]) { (tr("Sen açana kadar bildirim ve arama gelmez."), false) }
    else if has(&["edgeautolaunch", "chromeautolaunch", "msedge", "chrome"]) { (tr("Tarayıcı arka planda beklemez, ilk açılışı bir an uzun sürer."), false) }
    else if has(&["medal", "overwolf", "outplayed"]) { (tr("Sen açana kadar klip kaydetmez."), false) }
    else { ("", false) }
}

pub fn list(sys: &Real) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    let mut add = |id: String, name: String, command: String, exe: String| {
        let Ok(on) = read(sys, &id) else { return };
        let (note, care) = known(&name, &exe);
        let real = exe.to_lowercase().ends_with(".exe") && Path::new(&exe).is_file();
        let nice = if real { games::file_text(&exe, &["FileDescription", "ProductName"]) } else { None };
        out.push(Item { on, admin: admin(&id), note, care, maker: if real { games::file_text(&exe, &["CompanyName"]) } else { None }, name: nice.filter(|_| id.starts_with("run")).unwrap_or(name), icon: exe, command, id, mb: 0.0 });
    };
    for (who, path) in [("u", RUN), ("m", RUN), ("w", RUN32)] {
        for (n, v) in sys.values(hive(who), path) { let exe = exe_of(&v); add(format!("run:{who}:{n}"), n, v, exe); }
    }
    for who in ["u", "m"] {
        for f in std::fs::read_dir(folder(who)).into_iter().flatten().flatten() {
            let file = f.file_name().to_string_lossy().into_owned();
            if !file.eq_ignore_ascii_case("desktop.ini") { let p = f.path().to_string_lossy().into_owned(); add(format!("dir:{who}:{file}"), file.rsplit_once('.').map_or(file.as_str(), |x| x.0).into(), p.clone(), p); }
        }
    }
    for (fam, task) in app_tasks() { add(format!("app:u:{fam}|{task}"), fam.split('_').next().unwrap_or_default().rsplit('.').next().unwrap_or_default().into(), String::new(), fam); }

    let (paths, mut used) = (procs::Paths::new(), HashMap::<String, f64>::new());
    let wanted: Vec<String> = out.iter().map(|i| i.icon.rsplit('\\').next().unwrap_or_default().to_lowercase()).collect();
    for p in procs::list().iter().filter(|p| wanted.contains(&p.name.to_lowercase())) { if let Some(at) = paths.of(p.pid) { *used.entry(at.to_lowercase()).or_default() += p.private as f64 / 1_048_576.0; } }
    for i in &mut out { i.mb = used.get(&i.icon.to_lowercase()).copied().unwrap_or(0.0); }
    out.sort_by(|a, b| b.on.cmp(&a.on).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

impl Real {
    fn has(&self, hive: Hive, path: &str, name: &str) -> bool { let (root, path) = self.key(hive, path); root.open_subkey(path).is_ok_and(|k| k.get_raw_value(name).is_ok()) }
    fn raw(&self, hive: Hive, path: &str, name: &str) -> Option<Vec<u8>> { let (root, path) = self.key(hive, path); root.open_subkey(path).ok()?.get_raw_value(name).ok().map(|v| v.bytes.to_vec()) }
    fn set_raw(&self, hive: Hive, path: &str, name: &str, b: Vec<u8>) -> Result<(), String> {
        let (root, path) = self.key(hive, path);
        root.create_subkey(path).and_then(|(k, _)| k.set_raw_value(name, &RegValue { vtype: REG_BINARY, bytes: b.into() })).map_err(crate::sys::err)
    }
    fn values(&self, hive: Hive, path: &str) -> Vec<(String, String)> {
        let (root, path) = self.key(hive, path);
        let Ok(k) = root.open_subkey(path) else { return vec![] };
        let names: Vec<String> = k.enum_values().flatten().map(|v| v.0).filter(|n| !n.is_empty()).collect();
        names.into_iter().filter_map(|n| { let v = k.get_raw_value(&n).ok().filter(|v| matches!(v.vtype, REG_SZ | REG_EXPAND_SZ))?; let w: Vec<u16> = v.bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect(); Some((n, ffi::text(&w))) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_program_in_a_command() {
        assert_eq!(exe_of(r#""C:\Program Files\A B\a.exe" --min "x""#), r"C:\Program Files\A B\a.exe");
        assert!(exe_of(r"%windir%\explorer.exe /x").to_lowercase().ends_with(r"\explorer.exe") && !exe_of(r"%windir%\explorer.exe /x").contains('%'));
        assert_eq!(exe_of("rundll32 a,b"), "rundll32");
        assert_eq!(exe_of(""), "");
        assert_eq!((from_hex(&to_hex("run:m:Ağ \"x\"")).as_deref(), from_hex("zz"), from_hex("abc")), (Some("run:m:Ağ \"x\""), None, None));
        assert_eq!(family("Claude_1.2_x64__pzs8").as_deref(), Some("Claude_pzs8"));
    }
    /// Same bytes Task Manager writes, in a throwaway key.
    #[test]
    fn switches_like_task_manager() {
        let root = format!(r"Software\TiesTweakerBoot{}", std::process::id());
        let s = Real { sandbox: Some(root.clone()) };
        s.set(Hive::User, RUN, "Deneme", Some(r#""C:\Windows\explorer.exe" /x"#.to_string())).unwrap();
        s.set(Hive::Machine, RUN32, "Eski", Some("yok.exe".to_string())).unwrap();
        for id in ["run:u:Deneme", "run:w:Eski"] {
            assert_eq!(read(&s, id), Ok(true));
            write(&s, id, false).unwrap();
            let (k, w, n) = split(id).unwrap();
            let b = s.raw(hive(w), &format!(r"{APPROVED}\{}", list_name(k, w)), n).unwrap();
            assert!(b.len() == 12 && b[..4] == [3, 0, 0, 0] && b[11] == 1, "{b:?}");
            assert_eq!(read(&s, id), Ok(false));
            write(&s, id, true).unwrap();
            assert_eq!(read(&s, id), Ok(true));
        }
        let l = list(&s);
        let (a, b) = (l.iter().find(|i| i.id == "run:u:Deneme").unwrap(), l.iter().find(|i| i.id == "run:w:Eski").unwrap());
        assert!(a.icon.ends_with("explorer.exe") && a.maker.as_deref().unwrap().contains("Microsoft") && a.mb > 0.0 && !a.admin && b.admin && b.name == "Eski");
        for bad in ["run:u:Yok", "dir:u:..\\x", "run:u:", "x", ""] { assert!(read(&s, bad).is_err() && write(&s, bad, false).is_err(), "{bad}"); }
        RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(root).unwrap();
    }
}
