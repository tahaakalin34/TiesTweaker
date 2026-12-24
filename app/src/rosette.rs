//! Hands out badges: counts, saves, and tells the windows when one was won.
use crate::{base, lock, all_runs, sessions, trials};
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Emitter};
use ties_core::{badges::{Book, Shown, Won}, now_ms};

static BOOK: Mutex<Option<Book>> = Mutex::new(None);
fn file() -> PathBuf { base().join("badges.json") }
/// The first time, what was done before badges existed counts too, without a shower of messages.
fn first() -> Book {
    let mut b = Book::default();
    for s in sessions::all() { b.add("hours", s.seconds as u64); b.game(&s.game); cool(&mut b, &s); }
    b.add("proof", all_runs().map_or(0, |r| r.len() as u64));
    b.at_least("trial", trials::finished());
    b.settle(now_ms());
    let _ = b.save(&file());
    b
}
fn cool(b: &mut Book, s: &ties_core::sessions::Session) {
    if s.seconds >= 1800.0 && s.temp_max.is_some_and(|t| t <= 80.0) { b.add("cool", 1); }
}
fn change(app: &AppHandle, what: impl FnOnce(&mut Book)) -> Vec<Won> {
    let mut slot = lock(&BOOK);
    let b = slot.get_or_insert_with(|| Book::load(&file()).unwrap_or_else(first));
    what(b);
    let won = b.settle(now_ms());
    let _ = b.save(&file());
    drop(slot);
    for w in &won { let _ = app.emit("badge", w); }
    won
}
pub fn count(app: &AppHandle, id: &str, n: u64) { change(app, |b| b.add(id, n)); }
pub fn at_least(app: &AppHandle, id: &str, n: u64) { change(app, |b| b.at_least(id, n)); }
pub fn session(app: &AppHandle, s: &ties_core::sessions::Session) { change(app, |b| cool(b, s)); }
/// A game was closed after this long; also counted while receipts are off.
pub fn played(app: &AppHandle, game: &str, seconds: u64) { if seconds >= if crate::quiet() { 4 } else { 180 } { change(app, |b| { b.add("hours", seconds); b.game(game); }); } }
/// Once per start and then now and then: the app was used today.
pub fn today(app: &AppHandle) { change(app, |b| { b.day(now_ms()); b.at_least("trial", trials::finished()); }); }
#[tauri::command(async)]
pub fn badges(app: AppHandle) -> Vec<Shown> { today(&app); lock(&BOOK).as_ref().map(|b| b.show()).unwrap_or_default() }
/// The workshop tells when a theme was made; each theme is told once by the page.
#[tauri::command(async)]
pub fn theme_made(app: AppHandle) { count(&app, "theme", 1); }
