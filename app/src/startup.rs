//! Açılış Programları and the settings with a value (Serin mod, NVIDIA).
use ties_core::lang::tr;
use crate::{apps, engine, lock, set_on, store, App};
use serde::Serialize;
use std::{collections::HashMap, sync::Mutex};
use tauri::State;
use ties_core::{power, scan, startup::{self, Item}, tweaks::{self, DialView}};

/// Store apps by family: their name and what Windows starts them with.
fn store_apps() -> HashMap<String, (String, String)> { apps::list_apps().unwrap_or_default().into_iter().filter_map(|p| Some((p.id.split_once('!')?.0.to_string(), (p.name, p.id)))).collect() }

#[tauri::command(async)]
pub fn startup_list() -> Vec<Item> {
    let (mut all, names) = (startup::list(&engine().sys), store_apps());
    for i in all.iter_mut().filter(|i| i.id.starts_with("app:")) { if let Some((n, _)) = names.get(&i.icon) { i.name = n.clone(); } }
    all
}
/// Only for what is on our own list, so a page cannot make us look at any file.
#[tauri::command(async)]
pub fn startup_icon(id: String) -> Option<String> {
    static SEEN: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
    if let Some(i) = lock(&SEEN).as_ref().and_then(|s| s.get(&id)) { return i.clone(); }
    let i = startup::list(&engine().sys).into_iter().find(|i| i.id == id)?;
    let icon = if id.starts_with("app:") { apps::app_icon(store_apps().get(&i.icon)?.1.clone()) } else { apps::picture(&i.icon) };
    lock(&SEEN).get_or_insert_default().insert(id, icon.clone());
    icon
}
#[tauri::command(async)]
pub fn startup_set(app: State<App>, id: String, on: bool) -> Result<bool, String> {
    set_on(&app, &tweaks::boot_id(&id), on)?;
    startup::read(&engine().sys, &id)
}

#[derive(Serialize)]
pub struct Dials { laptop: bool, cool: Option<DialView> }
#[tauri::command(async)]
pub fn dials() -> Dials { let laptop = scan::laptop(); Dials { laptop, cool: if laptop { engine().dial_view("cool") } else { None } } }
#[tauri::command(async)]
pub fn set_dial(app: State<App>, id: String, value: Option<u32>) -> Result<Option<u32>, String> {
    let _one = app.one_at_a_time();
    if let Some((_, exe)) = id.split_once('@') { if !app.games().iter().chain(&store().all()?).any(|g| g.exe == exe) { return Err(tr("Oyun bulunamadı").into()); } }
    engine().turn(&id, value)?;
    engine().dial_value(&id)
}
/// Speed of the processor right now, in MHz.
#[tauri::command(async)]
pub fn cpu_speed() -> Option<f64> { power::speed() }
