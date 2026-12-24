//! Klipler: decides when the recorder runs, keeps the list of saved clips and hands them to our own pages.
//! Clips stay on this PC. Nothing here sends anything anywhere.
use ties_core::lang::{tf, tr};
use crate::{base, borderless, capture::{self, Recorder, Want}, host, lock, rosette, screens, Prefs};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::Mutex, time::{Duration, Instant}};
use tauri::{http, AppHandle, Emitter};
use ties_core::games::Game;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Clip { pub id: u64, pub game: String, pub name: String, pub title: String, pub file: String, pub at: u64, pub seconds: f64, pub w: u32, pub h: u32, pub bytes: u64, #[serde(skip_deserializing)] pub gone: bool }
#[derive(Default)]
struct Camera { rec: Option<Recorder>, game: String, name: String, window: isize, failed: Option<(Instant, String)>, saving: bool, /** the cost of recording is being measured: the watcher keeps its hands off */ held: bool }
/// Tests run where Windows films nothing, so there a ready film stands in for the recorder.
fn pretend() -> Option<PathBuf> { if crate::quiet() { std::env::var_os("TIES_TEST_FILM").map(PathBuf::from) } else { None } }
static CAMERA: Mutex<Option<Camera>> = Mutex::new(None);
/// A turn for whoever changes the list.
static LIST: Mutex<()> = Mutex::new(());

fn list_file() -> PathBuf { base().join("clips.json") }
fn picture_file(id: u64) -> PathBuf { base().join("clips").join(format!("{id}.png")) }
fn load() -> Result<Vec<Clip>, String> {
    match std::fs::read(list_file()) { Ok(b) => serde_json::from_slice(&b).map_err(|_| tr("Klip listesi bozuk, üstüne yazılmadı").into()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]), Err(e) => Err(e.to_string()) }
}
fn find(id: u64) -> Result<Clip, String> { load()?.into_iter().find(|c| c.id == id).ok_or(tr("Klip bulunamadı").into()) }
/// The Videos folder of this user, wherever it was moved to.
fn folder() -> PathBuf {
    if crate::quiet() { return base().join("videos"); }
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT}};
    unsafe { SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None).ok().and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as _)); s }) }.map(PathBuf::from).unwrap_or_else(base).join("Ties Klipler")
}
/// A name Windows accepts for a file.
fn plain(name: &str) -> String {
    let s: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).take(60).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() { tr("Oyun").into() } else { s }
}
fn free_name(dir: &Path, name: &str) -> PathBuf { (1..).map(|i| dir.join(if i == 1 { format!("{name}.mp4") } else { format!("{name} ({i}).mp4") })).find(|p| !p.exists()).unwrap() }
fn stamp() -> String { let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; format!("{:04}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond) }
pub fn want(p: &Prefs) -> Want { Want { seconds: p.clip_seconds, fps: p.clip_fps, height: p.clip_height, mic: p.clip_mic } }

/// Called by the watcher: films the first open game while the user wants clips.
pub fn tick(prefs: &Prefs, all: &[Game], now: &HashMap<String, (u32, String)>) {
    let mut slot = lock(&CAMERA);
    let c = slot.get_or_insert_with(Camera::default);
    if c.saving || c.held { return; }
    // Stays with the game it already films.
    let pick = now.get_key_value(&c.game).or_else(|| now.iter().find(|(id, _)| all.iter().any(|g| &g.id == *id))).filter(|_| prefs.clips);
    let Some((id, (pid, name))) = pick else { *c = Camera::default(); return };
    let window = borderless::main_window(*pid).map_or(0, |w| w as isize);
    if let Some(r) = &c.rec {
        if r.pid == *pid && r.want == want(prefs) && !r.over() && (window == 0 || window == c.window) { c.failed = None; return; }
        if let Some(e) = r.error() { c.failed = Some((Instant::now(), e)); }
        c.rec = None;
    }
    if window == 0 || c.failed.as_ref().is_some_and(|f| f.0.elapsed() < Duration::from_secs(20)) { return; }
    (c.game, c.name, c.window) = (id.clone(), name.clone(), window);
    c.rec = Some(Recorder::start(*pid, window, want(prefs)));
}
pub fn leave() { *lock(&CAMERA) = None; }

/// The shortcut. Answers in the corner, also inside the game.
pub fn save(app: &AppHandle) {
    let said = match shoot(app) { Ok(c) => tf("Klip kaydedildi: son {0} saniye", &[&(c.seconds.round())]), Err(e) => e };
    screens::flash(app, &said);
}
fn shoot(app: &AppHandle) -> Result<Clip, String> {
    let (take, game, name) = {
        let mut slot = lock(&CAMERA);
        let c = slot.get_or_insert_with(Camera::default);
        if c.saving { return Err(tr("Önceki klip yazılıyor").into()); }
        if let (Some(f), false) = (pretend(), c.game.is_empty()) {
            let (game, name) = (c.game.clone(), c.name.clone());
            drop(slot);
            return keep(app, game, name, |to| std::fs::copy(f, to).map(|_| capture::Saved { seconds: 5.4, w: 1920, h: 1080, picture: None }).map_err(|e| e.to_string()));
        }
        let Some(r) = &c.rec else { return Err(match &c.failed { Some((_, e)) => tf("Kayıt başlamadı: {0}", &[&e]), None if !Prefs::load().clips => tr("Klip kaydı kapalı, Ayarlar'dan açabilirsin").into(), None => tr("Kaydedilecek açık bir oyun yok").into() }) };
        let t = r.take()?;
        c.saving = true;
        (t, c.game.clone(), c.name.clone())
    };
    let done = keep(app, game, name, |to| take.write(to));
    if let Some(c) = lock(&CAMERA).as_mut() { c.saving = false; }
    done
}
fn keep(app: &AppHandle, game: String, name: String, write: impl FnOnce(&Path) -> Result<capture::Saved, String>) -> Result<Clip, String> {
    let dir = folder().join(plain(&name));
    std::fs::create_dir_all(&dir).map_err(|e| tf("Klip klasörü açılamadı: {0}", &[&e]))?;
    let file = free_name(&dir, &format!("{} {}", plain(&name), stamp()));
    let s = write(&file)?;
    let clip = add(Clip { game, title: name.clone(), name, file: file.to_string_lossy().into(), seconds: s.seconds, w: s.w, h: s.h, ..Default::default() }, s.picture.map(|p| p.rgb_png()))?;
    rosette::count(app, "clip", 1);
    let _ = app.emit("clip", &clip);
    Ok(clip)
}
fn add(mut c: Clip, picture: Option<Vec<u8>>) -> Result<Clip, String> {
    let _one = lock(&LIST);
    let mut all = load()?;
    c.id = all.iter().map(|c| c.id).max().unwrap_or(0).max(ties_core::now_ms() / 1000) + 1;
    c.at = ties_core::now_ms();
    c.bytes = std::fs::metadata(&c.file).map_or(0, |m| m.len());
    if let Some(p) = picture { let f = picture_file(c.id); let _ = std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, p)); }
    all.push(c.clone());
    ties_core::write_json(&list_file(), &all)?;
    Ok(c)
}

#[derive(Serialize)]
pub struct ClipView { clips: Vec<Clip>, folder: String, /** game being filmed right now, and how many seconds are ready */ filming: Option<(String, f64)>, problem: Option<String> }
#[tauri::command(async)]
pub fn clips_view() -> Result<ClipView, String> {
    let mut clips = load()?;
    for c in &mut clips { c.gone = !Path::new(&c.file).is_file(); }
    clips.reverse();
    let slot = lock(&CAMERA);
    let c = slot.as_ref();
    Ok(ClipView { clips, folder: folder().to_string_lossy().into(), filming: c.and_then(|c| c.rec.as_ref().map(|r| (c.name.clone(), r.held().min(r.want.seconds as f64)))), problem: c.and_then(|c| c.rec.as_ref().and_then(|r| r.error()).or(c.failed.as_ref().map(|f| f.1.clone()))) })
}
/// Off, on, on, off in the open game: what the recorder really costs on this PC. One permission question, for the frame counter.
#[tauri::command(async)]
pub fn clip_cost(app: tauri::State<crate::App>, delay: u32) -> Result<serde_json::Value, String> {
    let _one = app.measuring.try_lock().map_err(|_| tr("Zaten bir ölçüm sürüyor"))?;
    let open = crate::games_open(&app);
    let g = app.games().into_iter().find(|g| open.contains_key(&g.id)).ok_or(tr("Oyun açık değil. Önce oyunu başlat."))?;
    let pid = open[&g.id];
    let window = borderless::main_window(pid).ok_or(tr("Oyunun penceresi bulunamadı"))? as isize;
    { let mut c = lock(&CAMERA); let c = c.get_or_insert_with(Camera::default); if c.saving { return Err(tr("Önceki klip yazılıyor").into()); } *c = Camera { held: true, ..Default::default() }; }
    let how = want(&Prefs::load());
    let r = crate::trials::live(pid, delay, |on| {
        let mut c = lock(&CAMERA);
        let Some(c) = c.as_mut() else { return Err(tr("Ölçüm yarıda kaldı").into()) };
        if pretend().is_some() { return Ok(()); }
        if let Some(e) = c.rec.as_ref().and_then(|r| r.error()) { return Err(tf("Kayıt başlamadı: {0}", &[&e])); }
        if on && c.rec.is_none() { c.rec = Some(Recorder::start(pid, window, how.clone())); } else if !on { c.rec = None; }
        Ok(())
    });
    *lock(&CAMERA) = None; // the watcher starts it again if the user wants clips
    let (before, after) = r?;
    let v = ties_core::trial::judge(&before, &after).ok_or(tr("Ölçüm karşılaştırılamadı"))?;
    Ok(serde_json::json!({ "game": g.name, "result": v }))
}
#[tauri::command(async)]
pub fn clip_save(app: AppHandle) -> Result<Clip, String> { shoot(&app) }
#[tauri::command(async)]
pub fn clip_rename(id: u64, title: String) -> Result<(), String> {
    let _one = lock(&LIST);
    let mut all = load()?;
    let c = all.iter_mut().find(|c| c.id == id).ok_or(tr("Klip bulunamadı"))?;
    c.title = title.trim().chars().take(80).collect();
    if c.title.is_empty() { c.title = c.name.clone(); }
    ties_core::write_json(&list_file(), &all)
}
/// To the recycle bin, so a slip of the finger is no disaster.
#[tauri::command(async)]
pub fn clip_delete(id: u64) -> Result<(), String> {
    let c = find(id)?;
    if Path::new(&c.file).is_file() { host::recycle(&c.file)?; }
    let _one = lock(&LIST);
    let mut all = load()?;
    all.retain(|x| x.id != id);
    ties_core::write_json(&list_file(), &all)?;
    let _ = std::fs::remove_file(picture_file(id));
    Ok(())
}
/// Cuts a piece out into a new clip; the old one stays. The picture is not compressed again, so it starts at the nearest full picture.
#[tauri::command(async)]
pub fn clip_cut(id: u64, from: f64, to: f64) -> Result<Clip, String> {
    let c = find(id)?;
    if !(from >= 0.0 && to > from + 0.9 && to <= c.seconds + 1.0) { return Err(tr("En az 1 saniyelik bir parça seç").into()); }
    let src = PathBuf::from(&c.file);
    let file = free_name(src.parent().ok_or(tr("Klip bulunamadı"))?, &tf("{0} kesit", &[&(src.file_stem().unwrap_or_default().to_string_lossy())]));
    let seconds = capture::cut(&src, &file, from, to)?;
    add(Clip { title: format!("{} (kesit)", c.title), file: file.to_string_lossy().into(), seconds, ..c }, std::fs::read(picture_file(id)).ok())
}
#[tauri::command(async)]
pub fn clip_show(id: u64) -> Result<(), String> { host::reveal(&find(id)?.file) }
#[tauri::command(async)]
pub fn clip_folder() -> Result<(), String> { let f = folder(); std::fs::create_dir_all(&f).map_err(|e| e.to_string())?; host::open(&f) }
/// Ctrl+V in Discord, WhatsApp or a folder then drops the file there.
#[tauri::command(async)]
pub fn clip_copy(id: u64) -> Result<(), String> { let c = find(id)?; if crate::quiet() { return Ok(()); } host::copy_file(&c.file) }

/// `clip.localhost/7` is the film and `/7.png` its picture. Only our own windows get an answer, never a web page.
pub fn serve(label: &str, r: &http::Request<Vec<u8>>) -> http::Response<Vec<u8>> {
    let none = |code: u16| http::Response::builder().status(code).body(vec![]).unwrap();
    if !["main", "console", "overlay"].contains(&label) { return none(403); }
    let path = r.uri().path().trim_start_matches('/').split('?').next().unwrap_or_default().to_string();
    if let Some(id) = path.strip_suffix(".png").and_then(|i| i.parse::<u64>().ok()) {
        return match std::fs::read(picture_file(id)) { Ok(b) => http::Response::builder().header("Content-Type", "image/png").header("Cache-Control", "max-age=86400").body(b).unwrap(), Err(_) => none(204) };
    }
    let Some(c) = path.parse::<u64>().ok().and_then(|id| find(id).ok()) else { return none(404) };
    let Ok(mut f) = std::fs::File::open(&c.file) else { return none(404) };
    let size = f.metadata().map_or(0, |m| m.len());
    let (from, to) = range(r.headers().get("range").and_then(|h| h.to_str().ok()), size);
    if from >= size { return http::Response::builder().status(416).header("Content-Range", format!("bytes */{size}")).body(vec![]).unwrap(); }
    let mut b = vec![0u8; (to - from + 1) as usize];
    if f.seek(SeekFrom::Start(from)).and_then(|_| f.read_exact(&mut b)).is_err() { return none(500); }
    http::Response::builder().status(206).header("Content-Type", "video/mp4").header("Accept-Ranges", "bytes").header("Content-Range", format!("bytes {from}-{to}/{size}")).body(b).unwrap()
}
/// First and last byte to answer with; never more than 4 MB at once.
fn range(h: Option<&str>, size: u64) -> (u64, u64) {
    let (a, b) = h.and_then(|h| h.strip_prefix("bytes=")).and_then(|h| h.split(',').next()).and_then(|h| h.split_once('-')).unwrap_or(("0", ""));
    let last = size.saturating_sub(1);
    let (from, to) = match (a.trim().parse::<u64>().ok(), b.trim().parse::<u64>().ok()) { (Some(a), b) => (a, b.unwrap_or(last)), (None, Some(n)) => (size.saturating_sub(n), last), _ => (0, last) };
    (from, to.min(last).min(from.saturating_add(4 << 20) - 1).max(from.min(last)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_ranges() {
        assert_eq!((plain("Tom Clancy's: R6 / Siege?"), plain("..."), plain("  A.  ")), ("Tom Clancy's R6  Siege".into(), "Oyun".into(), "A".into()));
        assert_eq!((range(None, 100), range(Some("bytes=10-19"), 100), range(Some("bytes=90-"), 100), range(Some("bytes=-5"), 100), range(Some("bytes=0-999"), 100)), ((0, 99), (10, 19), (90, 99), (95, 99), (0, 99)));
        assert_eq!(range(Some("bytes=0-"), 50 << 20), (0, (4 << 20) - 1));
        assert!(range(Some("bytes=200-"), 100).0 >= 100);
    }
}
