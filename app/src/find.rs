//! "Oyun ekle": every program on this PC in one list, and the picture and proper name of the ones on screen.
use crate::{apps, lock};
use serde::Serialize;
use std::{collections::HashSet, sync::Mutex, time::{Duration, Instant}};
use ties_core::programs::{self, Program};

/// What was last offered. Only these can be added by name.
static KNOWN: Mutex<(Vec<Program>, Option<Instant>)> = Mutex::new((vec![], None));
fn merge(into: &mut Vec<Program>, more: Vec<Program>) {
    let mut have: HashSet<String> = into.iter().map(|p| p.exe.to_lowercase()).collect();
    into.extend(more.into_iter().filter(|p| have.insert(p.exe.to_lowercase())));
}
/// First what Windows knows (fast), then with `deep` everything in the usual folders.
#[tauri::command(async)]
pub fn find_programs(deep: bool) -> Vec<Program> {
    let old = lock(&KNOWN).clone();
    if old.1.is_some_and(|t| t.elapsed() < Duration::from_secs(300)) { return old.0; }
    let mut all = vec![];
    if deep { all = old.0; }
    if all.is_empty() { merge(&mut all, apps::targets().unwrap_or_default()); merge(&mut all, programs::installed()); }
    if deep {
        let drives: Vec<String> = ties_core::scan::drives().into_iter().map(|d| d.name).collect();
        merge(&mut all, programs::walk(programs::places(&drives), Duration::from_secs(6)));
    }
    *lock(&KNOWN) = (all.clone(), deep.then(Instant::now));
    all
}
/// The Start menu's name for it, else the one in the file, else the file's own.
pub fn name_of(exe: &str) -> String {
    let stem = std::path::Path::new(exe).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let known = lock(&KNOWN).0.iter().find(|p| p.exe.eq_ignore_ascii_case(exe)).map(|p| p.name.clone()).filter(|n| *n != stem);
    known.or_else(|| ties_core::games::product_name(exe)).unwrap_or(stem)
}
pub fn offered(exe: &str) -> bool { lock(&KNOWN).0.iter().any(|p| p.exe == exe) }

#[derive(Serialize)]
pub struct Face { icon: Option<String>, name: Option<String> }
#[tauri::command(async)]
pub fn program_face(exe: String) -> Option<Face> { offered(&exe).then(|| Face { icon: apps::picture(&exe), name: ties_core::games::product_name(&exe) }) }

#[cfg(test)]
mod tests {
    #[test]
    fn finds_programs() {
        let all = super::find_programs(false);
        assert!(all.len() > 5 && all.iter().all(|p| p.exe.to_lowercase().ends_with(".exe")), "{}", all.len());
        assert!(super::program_face(all[0].exe.clone()).is_some() && super::program_face(r"C:\Windows\System32\cmd.exe".into()).is_none());
    }
}
