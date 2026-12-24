//! Finds real programs (never shortcuts) for "Oyun ekle": what Windows lists as installed, then a bounded walk through the usual places.
use crate::games;
use serde::Serialize;
use std::{collections::VecDeque, path::{Path, PathBuf}, time::{Duration, Instant}};
use winreg::{enums::*, RegKey};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Program { pub name: String, pub exe: String }

/// Something a person could want to start: an exe on this PC, not an installer, a crash reporter or a part of Windows.
pub fn fits(exe: &str) -> bool {
    let l = exe.to_lowercase();
    l.ends_with(".exe") && l.as_bytes().get(1..3) == Some(b":\\") && !l.contains("\\windows\\") && !games::helper(&games::stem(exe))
}
/// Where Windows looks for a program by its file name.
pub fn app_path(file: &str) -> Option<String> {
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{file}");
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].iter().find_map(|h| RegKey::predef(*h).open_subkey(&key).ok()?.get_value::<String, _>("").ok()).map(|p| p.trim_matches('"').to_string()).filter(|p| !p.is_empty())
}
/// Installed programs whose own exe Windows knows.
pub fn installed() -> Vec<Program> {
    const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut out: Vec<Program> = vec![];
    for (hive, view) in [(HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY), (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY), (HKEY_CURRENT_USER, KEY_WOW64_64KEY)] {
        let Ok(all) = RegKey::predef(hive).open_subkey_with_flags(KEY, KEY_READ | view) else { continue };
        for k in all.enum_keys().flatten().filter_map(|k| all.open_subkey(k).ok()) {
            let text = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
            let (name, icon, dir) = (text("DisplayName"), text("DisplayIcon"), text("InstallLocation"));
            if name.is_empty() || k.get_value::<u32, _>("SystemComponent").is_ok_and(|v| v == 1) { continue; }
            let icon = icon.trim_matches('"').rsplit_once(',').filter(|(_, n)| n.trim().trim_start_matches('-').chars().all(|c| c.is_ascii_digit())).map_or(icon.trim_matches('"').to_string(), |(p, _)| p.trim_matches('"').to_string());
            let dir = dir.trim_matches('"').trim_end_matches('\\');
            let exe = if fits(&icon) && Path::new(&icon).is_file() { Some(icon) } else if dir.len() > 4 && !dir.to_lowercase().contains("\\windows") { games::candidates(&name, dir).into_iter().next() } else { None };
            if let Some(exe) = exe.filter(|e| fits(e)) { out.push(Program { name, exe }); }
        }
    }
    out
}
/// Where people keep programs and games: the program folders, the desktop and downloads, and every other folder of each drive.
pub fn places(drives: &[String]) -> Vec<PathBuf> {
    let env = |n: &str| std::env::var(n).ok().map(PathBuf::from);
    let mut out: Vec<PathBuf> = [env("ProgramFiles"), env("ProgramFiles(x86)"), env("LOCALAPPDATA").map(|p| p.join("Programs"))].into_iter().flatten().collect();
    if let Some(h) = env("USERPROFILE") { out.extend(["Games", "Desktop", "Downloads", "Documents"].map(|d| h.join(d))); }
    const NOT: &[&str] = &["windows", "users", "programdata", "program files", "program files (x86)", "perflogs", "recovery", "system volume information", "msocache", "windows.old", "windowsapps"];
    for d in drives {
        for e in std::fs::read_dir(format!("{d}\\")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if e.file_type().is_ok_and(|t| t.is_dir()) && !n.starts_with(['$', '.']) && !NOT.contains(&n.as_str()) { out.push(e.path()); }
        }
    }
    out
}
/// Every program below `roots`, nearest folders first, until `budget` is used up.
pub fn walk(roots: Vec<PathBuf>, budget: Duration) -> Vec<Program> {
    let (end, mut queue, mut out) = (Instant::now() + budget, roots.into_iter().map(|r| (r, 0)).collect::<VecDeque<_>>(), vec![]);
    while let Some((d, depth)) = queue.pop_front() {
        if Instant::now() > end || out.len() >= 4000 { break; }
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let (Ok(kind), name) = (e.file_type(), e.file_name().to_string_lossy().into_owned()) else { continue };
            let l = name.to_lowercase();
            if kind.is_dir() {
                if depth < 5 && !l.starts_with(['$', '.']) && !["node_modules", "_commonredist", "__installer", "directx", "windowsapps", "common files", "movies", "paks", "site-packages", "locales"].contains(&l.as_str()) { queue.push_back((e.path(), depth + 1)); }
            } else if l.ends_with(".exe") {
                let exe = e.path().to_string_lossy().into_owned();
                if fits(&exe) { out.push(Program { name: name[..name.len() - 4].to_string(), exe }); }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_real_programs() {
        assert!(fits(r"D:\Oyun\Game.exe") && fits(r"C:\Program Files\X\x.EXE"));
        for no in [r"C:\Windows\notepad.exe", r"D:\Oyun\UnityCrashHandler64.exe", r"D:\Oyun\unins000.exe", r"\\sunucu\a\b.exe", r"C:\Users\a\Desktop\Oyun.lnk", "game.exe"] { assert!(!fits(no), "{no}"); }
    }
    #[test]
    fn walks_folders() {
        let d = std::env::temp_dir().join(format!("ties-walk-{}", std::process::id()));
        std::fs::create_dir_all(d.join(r"a\b")).unwrap();
        for f in ["Top.exe", r"a\b\Deep Game.exe", r"a\Setup.exe", r"a\Short.lnk"] { std::fs::write(d.join(f), "x").unwrap(); }
        let v = walk(vec![d.clone()], Duration::from_secs(5));
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(v.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Top", "Deep Game"]);
    }
    #[test]
    fn installed_programs_exist() { assert!(installed().iter().all(|p| fits(&p.exe))); }
}
