//! Commands of the RAM and Lag pages.
use ties_core::lang::tr;
use crate::{base, elevate, lock, App};
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use ties_core::{games, net, ram};

fn folders(app: &App) -> Vec<String> { games::folders(&app.games()) }

#[derive(Serialize)]
pub struct RamView { memory: ram::Memory, groups: Vec<ram::Group> }
#[tauri::command(async)]
pub fn ram_view(app: State<App>) -> RamView { RamView { memory: ram::status(), groups: ram::groups(&folders(&app)) } }
#[tauri::command(async)]
pub fn ram_status() -> ram::Memory { ram::status() }
#[tauri::command(async)]
pub fn ram_close(app: State<App>, names: Vec<String>, force: bool) -> Vec<ram::Closed> { ram::close(&names, &folders(&app), force) }
#[tauri::command(async)]
pub fn ram_empty(app: State<App>) -> ram::Emptied { ram::empty(&folders(&app)) }
/// Behind the Windows admin prompt.
#[tauri::command(async)]
pub fn ram_cache() -> Result<ram::Memory, String> { elevate::run(&["--elevated", "cache"], 30)?; Ok(ram::status()) }

/// Progress of a measurement for the button that started it.
fn told(app: &AppHandle, step: &'static str) -> impl Fn(f64) + Sync { let app = app.clone(); move |at| { let _ = app.emit_to("main", "net", (step, at)); } }
#[derive(Serialize)]
pub struct IdleView { #[serde(flatten)] idle: net::Idle, tips: Vec<net::Tip> }
#[tauri::command(async)]
pub fn net_idle(handle: AppHandle, app: State<App>) -> IdleView {
    let idle = net::idle(&told(&handle, "ping"));
    let tips = net::verdict(idle.adapter.as_ref().is_some_and(|a| a.wifi), idle.home.as_ref(), &idle.outside, None);
    *lock(&app.idle) = Some(idle.clone());
    IdleView { idle, tips }
}
/// How fast the line is, without judging the ping meanwhile.
#[tauri::command(async)]
pub fn net_speed(handle: AppHandle, app: State<App>) -> Result<(net::Load, net::Load), String> {
    let _one = app.measuring.try_lock().map_err(|_| tr("Zaten bir ölçüm sürüyor"))?;
    Ok((net::load(false, true, &base(), &told(&handle, "down"))?, net::load(true, true, &base(), &told(&handle, "up"))?))
}
#[derive(Serialize)]
pub struct LoadView { down: net::Load, up: net::Load, tips: Vec<net::Tip> }
#[tauri::command(async)]
pub fn net_load(handle: AppHandle, app: State<App>) -> Result<LoadView, String> {
    let _one = app.measuring.try_lock().map_err(|_| tr("Zaten bir ölçüm sürüyor"))?;
    let idle = lock(&app.idle).clone().unwrap_or_else(|| net::idle(&|_| {}));
    let (down, up) = (net::load(false, false, &base(), &told(&handle, "down"))?, net::load(true, false, &base(), &told(&handle, "up"))?);
    let worse = if up.ping.median > down.ping.median { &up.ping } else { &down.ping };
    let tips = net::verdict(idle.adapter.as_ref().is_some_and(|a| a.wifi), idle.home.as_ref(), &idle.outside, Some(worse));
    Ok(LoadView { tips, down, up })
}
#[tauri::command(async)]
pub fn net_regions() -> Vec<net::Region> { net::regions() }
#[tauri::command(async)]
pub fn net_busy() -> net::Busy { net::busy() }

#[tauri::command(async)]
pub fn wifi_steady(app: State<App>, on: Option<bool>) -> Result<bool, String> {
    let mut w = lock(&app.wifi);
    match on { Some(true) if w.is_none() => *w = Some(net::SteadyWifi::start()?), Some(false) => *w = None, _ => {} }
    Ok(w.is_some())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pulse { load: u32, available_mb: f64, ping: Option<f64>, battery: Option<u8>, game: Option<String> }
/// The little numbers in console mode, the overlay and the corner display.
#[tauri::command(async)]
pub fn pulse(app: State<App>) -> Pulse {
    let m = ram::status();
    let game = lock(&app.live).values().next().map(|g| g.1.clone());
    Pulse { load: m.load, available_mb: m.available_mb, ping: net::ping(std::net::Ipv4Addr::new(1, 1, 1, 1), 900), battery: ties_core::scan::battery(), game }
}
