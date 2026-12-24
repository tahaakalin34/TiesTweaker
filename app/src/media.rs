//! Music, whichever program plays it. Windows keeps one list of "now playing" for every player (Spotify, browsers, Apple Music…),
//! so no account, key or login of ours is involved. Windows only knows one entry per browser, so tabs of the built-in browser are
//! asked one by one: YouTube, Twitch, Kick and music can each be paused on their own. Also the volume mixer and the shortcuts.
use ties_core::lang::{tf, tr};
use crate::{browser, lock, screens};
use serde::Serialize;
use std::{collections::HashMap, sync::Mutex, time::Instant};
use tauri::AppHandle;
use ties_core::games::base64;
use windows::{
    core::Interface,
    Media::{MediaPlaybackAutoRepeatMode, Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as State}},
    Storage::Streams::DataReader,
    Win32::{Media::Audio::*, System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED}},
};

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Playing {
    pub id: String, pub app: String, pub title: String, pub artist: String, pub album: String, pub playing: bool,
    /// Seconds. Zero length = the player does not say.
    pub position: f64, pub length: f64,
    pub can_next: bool, pub can_prev: bool, pub can_seek: bool, pub shuffle: Option<bool>, /** 0 off, 1 the list, 2 this song */ pub repeat: Option<u8>, pub has_art: bool, pub current: bool,
    /// The site or service when we can tell, e.g. YouTube playing in Edge.
    pub site: String,
    /// 0 to 1. None = this source has no volume of its own.
    pub volume: Option<f32>, pub muted: bool,
    /// The one the big buttons and the shortcuts act on.
    pub chosen: bool,
    /// Not open right now: the last song we saw there. Playing it opens its place again.
    pub last: bool,
}
const OWN: &str = "Ties Tarayıcı";
/// The source the user picked. With a time: only held because they just used its buttons, so pausing it does not hand the
/// buttons to the next one.
static CHOSEN: Mutex<(String, Option<Instant>)> = Mutex::new((String::new(), None));
static SHOWN: Mutex<String> = Mutex::new(String::new());
/// The source whose shuffle, repeat and volume belong to our unseen Spotify page.
static PAGED: Mutex<String> = Mutex::new(String::new());

pub fn site_of(url: &str) -> String {
    let host = tauri::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").trim_start_matches("m.").to_string())).unwrap_or_default();
    const SITES: &[(&str, &str)] = &[("music.youtube.com", "YouTube Music"), ("youtube.com", "YouTube"), ("twitch.tv", "Twitch"), ("kick.com", "Kick"), ("spotify.com", "Spotify"), ("soundcloud.com", "SoundCloud"), ("deezer.com", "Deezer"), ("tidal.com", "TIDAL"), ("music.apple.com", "Apple Music"), ("netflix.com", "Netflix"), ("discord.com", "Discord")];
    if host.starts_with("music.amazon.") { return "Amazon Music".into(); }
    SITES.iter().find(|(s, _)| host == *s || host.ends_with(&format!(".{s}"))).map(|s| s.1.to_string()).unwrap_or(host)
}
/// Another browser does not say which site is playing, but its window title does while that tab is in front. Remembered per title.
pub fn site_in_title(windows: &[String], title: &str) -> Option<&'static str> {
    const NAMES: &[&str] = &["YouTube Music", "YouTube", "Twitch", "Kick", "Spotify", "SoundCloud", "Deezer", "TIDAL", "Apple Music", "Netflix"];
    let end = |t: &str| t.split([' ', '\u{a0}']).collect::<Vec<_>>().join(" ").split(" - ").flat_map(|x| x.split(" | ")).skip(1).find_map(|p| NAMES.iter().find(|n| p.trim() == **n || p.trim().strip_prefix(**n).is_some_and(|x| x.starts_with(" ve ") || x.starts_with(" and ")) || (**n == "Kick" && p.trim().ends_with(" Kick"))).copied());
    end(title).or_else(|| windows.iter().filter(|w| w.contains(title)).find_map(|w| end(w)))
}
fn window_titles() -> Vec<String> { windows_named().into_iter().map(|w| w.1).collect() }
pub fn windows_with(title: &str) -> Vec<isize> { windows_named().into_iter().filter(|w| w.1.contains(title)).map(|w| w.0).collect() }
fn windows_named() -> Vec<(isize, String)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn each(w: windows_sys::Win32::Foundation::HWND, out: isize) -> i32 {
        let mut b = [0u16; 400];
        if IsWindowVisible(w) != 0 { let n = GetWindowTextW(w, b.as_mut_ptr(), 400); if n > 0 { (*(out as *mut Vec<(isize, String)>)).push((w as isize, String::from_utf16_lossy(&b[..n as usize]))); } }
        1
    }
    let mut v: Vec<(isize, String)> = vec![];
    unsafe { EnumWindows(Some(each), &mut v as *mut _ as isize) };
    v
}

fn sessions() -> Result<(Vec<Session>, Option<String>), String> {
    let m = Manager::RequestAsync().and_then(|a| a.join()).map_err(|e| e.message())?;
    let current = m.GetCurrentSession().and_then(|s| s.SourceAppUserModelId()).ok().map(|s| s.to_string());
    Ok((m.GetSessions().map_err(|e| e.message())?.into_iter().collect(), current))
}
fn find(id: &str) -> Result<Session, String> {
    // Spotify's page in the built-in browser shares its id with the other pages; its tab is the one that is not in the list of tabs.
    if let Some(title) = id.strip_prefix("own:") { return sessions()?.0.into_iter().find(|s| s.SourceAppUserModelId().is_ok_and(|x| player_name(&x.to_string()) == OWN) && title_of(s).as_deref() == Some(title)).ok_or_else(|| tr("Bu oynatıcı kapanmış").into()); }
    sessions()?.0.into_iter().find(|s| s.SourceAppUserModelId().is_ok_and(|x| x == id)).ok_or_else(|| tr("Bu oynatıcı kapanmış").into())
}

fn title_of(s: &Session) -> Option<String> { s.TryGetMediaPropertiesAsync().and_then(|a| a.join()).and_then(|i| i.Title()).ok().map(|t| t.to_string()).filter(|t| !t.is_empty()) }

/// A readable name for the id a player signs in with: `Spotify.exe`, `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify`, `MSEdge`…
pub fn player_name(id: &str) -> String {
    let l = id.to_lowercase();
    const KNOWN: &[(&str, &str)] = &[("spotify", "Spotify"), ("applemusic", "Apple Music"), ("tidal", "TIDAL"), ("deezer", "Deezer"), ("ytmdesktop", "YouTube Music"), ("youtube-music", "YouTube Music"), ("youtube music", "YouTube Music"),
        ("amazonmusic", "Amazon Music"), ("tiestweaker", "Ties Tarayıcı"), ("msedgewebview2", "Ties Tarayıcı"), ("msedge", "Microsoft Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"), ("308046b0af4a39cb", "Firefox"), ("brave", "Brave"), ("opera", "Opera"),
        ("zunemusic", "Medya Yürütücü"), ("vlc", "VLC"), ("foobar2000", "foobar2000"), ("aimp", "AIMP"), ("musicbee", "MusicBee"), ("winamp", "Winamp"), ("discord", "Discord")];
    if let Some((_, n)) = KNOWN.iter().find(|(k, _)| l.contains(k)) { return if *n == "Medya Yürütücü" { tr(n) } else { n }.to_string(); }
    let short = id.rsplit(['\\', '!']).next().unwrap_or(id);
    // com.riotgames.RiotGames.RiotClient
    let short = if short.starts_with("com.") { short.rsplit('.').next().unwrap_or(short) } else { short };
    short.strip_suffix(".exe").unwrap_or(short).to_string()
}

fn from_windows() -> Result<Vec<Playing>, String> {
    let (all, current) = sessions()?;
    let secs = |t: windows::Foundation::TimeSpan| t.Duration as f64 / 1e7;
    let out: Vec<Playing> = all.iter().filter_map(|s| {
        let id = s.SourceAppUserModelId().ok()?.to_string();
        let info = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()).ok()?;
        let title = info.Title().unwrap_or_default().to_string();
        if title.is_empty() { return None; }
        let mut p = Playing { app: player_name(&id), current: current.as_ref() == Some(&id), title, artist: info.Artist().unwrap_or_default().to_string(), album: info.AlbumTitle().unwrap_or_default().to_string(), has_art: info.Thumbnail().is_ok(), id, ..Default::default() };
        if let Ok(b) = s.GetPlaybackInfo() {
            p.playing = b.PlaybackStatus().is_ok_and(|x| x == State::Playing);
            p.shuffle = b.IsShuffleActive().and_then(|x| x.Value()).ok();
            if let Ok(c) = b.Controls() { (p.can_next, p.can_prev, p.can_seek) = (c.IsNextEnabled().unwrap_or(false), c.IsPreviousEnabled().unwrap_or(false), c.IsPlaybackPositionEnabled().unwrap_or(false)); if !c.IsShuffleEnabled().unwrap_or(false) { p.shuffle = None; }
                if c.IsRepeatEnabled().unwrap_or(false) { p.repeat = b.AutoRepeatMode().and_then(|x| x.Value()).ok().map(|m| match m { MediaPlaybackAutoRepeatMode::List => 1, MediaPlaybackAutoRepeatMode::Track => 2, _ => 0 }); } }
        }
        if let Ok(t) = s.GetTimelineProperties() {
            p.length = t.EndTime().map(secs).unwrap_or(0.0);
            let since = t.LastUpdatedTime().map(|d| ties_core::now_ms() as f64 / 1000.0 - (d.UniversalTime as f64 / 1e7 - 11_644_473_600.0)).unwrap_or(0.0);
            p.position = t.Position().map(secs).unwrap_or(0.0) + if p.playing && (0.0..86_400.0).contains(&since) { since } else { 0.0 };
            if p.length > 0.0 { p.position = p.position.min(p.length); }
        }
        Some(p)
    }).collect();
    Ok(out)
}

/// Does this service play in another program right now?
pub fn plays(site: &str) -> bool { from_windows().unwrap_or_default().iter().any(|p| p.playing && (p.app == site || lock(&KNOWN).as_ref().and_then(|k| k.get(&p.title).copied()).or_else(|| crate::guest::site_of_title(&p.title)) == Some(site))) }

#[tauri::command(async)]
pub fn media_now(app: AppHandle) -> Result<Vec<Playing>, String> {
    let mut out: Vec<Playing> = browser::playing(&app).into_iter().map(|(label, url, v)| {
        let (text, num, yes) = (|k: &str| v[k].as_str().unwrap_or_default().to_string(), |k: &str| v[k].as_f64().unwrap_or(0.0), |k: &str| v[k] == true);
        Playing { id: format!("tab:{label}"), app: OWN.into(), site: site_of(&url), title: text("title"), artist: text("artist"), playing: yes("playing"), position: num("position"), length: num("length"), can_seek: num("length") > 0.0, can_next: yes("next"), can_prev: yes("prev"),
            has_art: yes("art"), volume: Some(num("volume") as f32), muted: yes("muted"), ..Default::default() }
    }).collect();
    let (tabs, plain) = (out.len(), browser::has_plain(&app));
    let mixer = mixer().unwrap_or_default();
    let mut titles = None;
    for mut p in from_windows()? {
        // Tests with a stand-in page: the real Spotify of whoever sits here is not part of them.
        #[cfg(debug_assertions)] if std::env::var_os("TIES_SPOTIFY").is_some() && p.id.contains("spotify") { continue; }
        if p.app == OWN {
            if out[..tabs].iter().any(|t| t.title == p.title) { continue; }
            if plain { (p.id, p.site) = (format!("own:{}", p.title), "Spotify".into()); } else if tabs > 0 { continue; }
        } else {
            if ["Microsoft Edge", "Chrome", "Firefox", "Brave", "Opera"].contains(&p.app.as_str()) {
                let mut k = lock(&KNOWN);
                let k = k.get_or_insert_with(HashMap::new);
                if k.len() > 200 { k.clear(); }
                if let Some(s) = k.get(&p.title).copied().or_else(|| crate::guest::site_of_title(&p.title)).or_else(|| site_in_title(titles.get_or_insert_with(window_titles), &p.title)) { k.insert(p.title.clone(), s); p.site = s.into(); } else { look_up(&p.title); }
            } else { p.site = p.app.clone(); }
            if let Some(c) = mixer.iter().find(|c| c.label == p.app) { (p.volume, p.muted) = (Some(c.volume), c.muted); }
        }
        out.push(p);
    }
    if !out.iter().any(|p| p.site == "Spotify") { if let Some(mut p) = crate::spot::now(&app) { if p.volume.is_some() { } else if let Some(c) = mixer.iter().find(|c| c.label == p.app) { (p.volume, p.muted) = (Some(c.volume), c.muted); } out.push(p); } }
    // Played by our unseen page: Windows knows the song, the page knows the rest.
    let mut paged = String::new();
    if let Some(p) = out.iter_mut().find(|p| p.site == "Spotify" && !p.last) {
        if let Some(b) = crate::spot::more_about(&app, &p.title) {
            (p.shuffle, p.repeat, paged) = (b.shuffle, b.repeat, p.id.clone());
            if let Some(v) = b.volume { (p.volume, p.muted) = (Some(v as f32), v == 0.0); }
        }
    }
    *lock(&PAGED) = paged;
    out.sort_by_key(|p| (!p.playing, !p.current));
    note(&app, &out);
    ghosts(&mut out);
    let (mut c, held) = lock(&CHOSEN).clone();
    if held.is_some_and(|t| t.elapsed().as_secs() > 60) && out.iter().any(|p| p.playing && p.id != c) && !out.iter().any(|p| p.id == c && p.playing) { c.clear(); }
    if let Some(i) = out.iter().position(|p| p.id == c || (c.starts_with("own:") && p.id.starts_with("own:")) || c.strip_prefix("last:").is_some_and(|s| s == p.site)).or((!out.is_empty()).then_some(0)) { out[i].chosen = true; *lock(&SHOWN) = out[i].id.clone(); }
    Ok(out)
}
/// Site of a song in another browser, by its title.
static KNOWN: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);
/// Asks the browsers' tab strips once per title, without holding anyone up.
fn look_up(title: &str) {
    static ASKED: Mutex<Vec<String>> = Mutex::new(vec![]);
    { let mut a = lock(&ASKED); if a.iter().any(|t| t == title) { return; } if a.len() > 100 { a.clear(); } a.push(title.into()); }
    let title = title.to_string();
    std::thread::spawn(move || if let Some(s) = crate::outside::site_of_song(&title) { lock(&KNOWN).get_or_insert_with(HashMap::new).insert(title, s); });
}

// ---------- the last song of each music service ----------
/// Kept on this PC only, so it can be shown and started again when nothing is open.
#[derive(Serialize, serde::Deserialize, Clone, Default)]
#[serde(default)]
struct Last { title: String, artist: String, app: String, at: u64, art: Option<String> }
type Lasts = std::collections::BTreeMap<String, Last>;
fn with_last<T>(f: impl FnOnce(&mut Lasts) -> T) -> T {
    static LAST: Mutex<Option<Lasts>> = Mutex::new(None);
    f(lock(&LAST).get_or_insert_with(|| std::fs::read(crate::base().join("last-songs.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()))
}
/// The last songs are history too.
pub fn forget_songs() { with_last(|l| { l.clear(); let _ = std::fs::remove_file(crate::base().join("last-songs.json")); }); }
pub fn last_title(site: &str) -> String { with_last(|l| l.get(site).map(|l| l.title.clone()).unwrap_or_default()) }
fn home(site: &str) -> Option<&'static str> { Some(match site { "Spotify" => "https://open.spotify.com/", "YouTube Music" => "https://music.youtube.com/", "Apple Music" => "https://music.apple.com/", "TIDAL" => "https://listen.tidal.com/", "Deezer" => "https://www.deezer.com/", "SoundCloud" => "https://soundcloud.com/", "Amazon Music" => "https://music.amazon.com/", _ => return None }) }
fn note(app: &AppHandle, list: &[Playing]) {
    for p in list.iter().filter(|p| p.playing && !p.title.is_empty() && home(&p.site).is_some() && !outside(&p.id)) {
        let fresh = with_last(|l| { let e = l.entry(p.site.clone()).or_default(); let n = e.title != p.title || e.artist != p.artist; if n { *e = Last { title: p.title.clone(), artist: p.artist.clone(), app: p.app.clone(), at: ties_core::now_ms(), art: None }; } n });
        if !fresh { continue; }
        let (app, id, site, title) = (app.clone(), p.id.clone(), p.site.clone(), p.title.clone());
        // Players send the cover a moment after the title.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(1800));
            let pic = media_art(app, id).filter(|a| a.len() < 700_000);
            let all = with_last(|l| { if let Some(e) = l.get_mut(&site).filter(|e| e.title == title) { e.art = pic; } l.clone() });
            let _ = ties_core::write_json(&crate::base().join("last-songs.json"), &all);
        });
    }
}
/// Adds what is not open any more: Spotify, and whichever other service played last.
fn ghosts(out: &mut Vec<Playing>) {
    let mut all: Vec<(String, Last)> = with_last(|l| l.iter().filter(|(s, l)| !l.title.is_empty() && !out.iter().any(|p| &p.site == *s)).map(|(s, l)| (s.clone(), Last { art: l.art.as_ref().map(|_| String::new()), ..l.clone() })).collect());
    all.sort_by_key(|(_, l)| std::cmp::Reverse(l.at));
    let newest = all.first().map(|a| a.0.clone()).unwrap_or_default();
    all.retain(|(s, _)| s == "Spotify" || *s == newest);
    all.sort_by_key(|(s, _)| s != "Spotify");
    out.extend(all.into_iter().map(|(site, l)| Playing { id: format!("last:{site}"), app: l.app, title: l.title, artist: l.artist, has_art: l.art.is_some(), site, last: true, ..Default::default() }));
}
fn go_on(app: &AppHandle, site: &str) -> Result<(), String> {
    let (l, url) = (with_last(|l| l.get(site).cloned()).ok_or(tr("Bu şarkı artık kayıtlı değil"))?, home(site).ok_or(tr("Bu servis açılamıyor"))?);
    *lock(&CHOSEN) = (format!("last:{site}"), None);
    if l.app == OWN { return browser::dock_open(app.clone(), url.into(), Some(screens::over(app)), None); }
    if l.app == site { if let Some(a) = crate::apps::list_apps()?.into_iter().find(|a| player_name(&a.name) == site) { crate::apps::launch_app(a.id)?; return Err(tf("{0} açılıyor. Açılınca çal düğmesine bir kez daha bas.", &[&site])); } }
    if site == "Spotify" && crate::guest::linked().is_some() { return crate::spot::key(app, "play", 0.0); }
    crate::outside::resume(app, site, url, &l.title)
}

#[tauri::command(async)]
pub fn media_choose(id: String) { *lock(&CHOSEN) = (id, None); }

#[tauri::command(async)]
pub fn media_art(app: AppHandle, id: String) -> Option<String> {
    if let Some(l) = id.strip_prefix("tab:") { return browser::picture(&app, l); }
    if id == "bar:Spotify" { return crate::spot::now_cover(); }
    if let Some(s) = id.strip_prefix("last:") { return with_last(|l| l.get(s).and_then(|l| l.art.clone())); }
    art(&id)
}
fn art(id: &str) -> Option<String> {
    let s = find(id).ok()?.TryGetMediaPropertiesAsync().ok()?.join().ok()?.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let size = s.Size().ok().filter(|n| (1..8_000_000).contains(n))? as u32;
    let kind = s.ContentType().map(|k| k.to_string()).ok().filter(|k| k.starts_with("image/") && k.len() < 30).unwrap_or_else(|| "image/jpeg".into());
    let r = DataReader::CreateDataReader(&s).ok()?;
    r.LoadAsync(size).ok()?.join().ok()?;
    let mut b = vec![0u8; r.UnconsumedBufferLength().ok()? as usize];
    r.ReadBytes(&mut b).ok()?;
    Some(format!("data:{kind};base64,{}", base64(&b)))
}

#[tauri::command(async)]
pub fn media_do(app: AppHandle, id: String, action: String, value: Option<f64>) -> Result<(), String> {
    if *lock(&SHOWN) == id { let mut c = lock(&CHOSEN); if c.0 != id || c.1.is_some() { *c = (id.clone(), Some(Instant::now())); } }
    if let Some(site) = id.strip_prefix("last:") { return if ["play", "toggle"].contains(&action.as_str()) { go_on(&app, site) } else { Err(tr("Önce şarkıyı başlat").into()) }; }
    let bar = id == "bar:Spotify";
    if (bar || *lock(&PAGED) == id) && (["shuffle", "repeat"].contains(&action.as_str()) || ["volume", "mute"].contains(&action.as_str()) && crate::spot::has_volume()) { return crate::spot::key(&app, &action, value.unwrap_or(0.0)); }
    if outside(&id) { return Err(tr("Testler başka programların müziğine dokunmaz").into()); }
    if let Some(l) = id.strip_prefix("tab:") { return browser::steer(&app, l, &action, value.unwrap_or(0.0)); }
    if bar && !["volume", "mute"].contains(&action.as_str()) { return crate::spot::key(&app, &action, value.unwrap_or(0.0)); }
    if ["volume", "mute"].contains(&action.as_str()) {
        let name = if bar { crate::guest::linked().map(str::to_string).unwrap_or_default() } else { player_name(&id) };
        let c = mixer()?.into_iter().find(|c| c.label == name).ok_or(tr("Bu kaynağın ayrı ses ayarı yok"))?;
        let v = value.unwrap_or(0.0);
        return if action == "mute" { set_volume(c.name, c.volume, v == 1.0) } else { set_volume(c.name, v as f32, false) };
    }
    let s = find(&id)?;
    let r = match action.as_str() {
        "toggle" => s.TryTogglePlayPauseAsync(), "play" => s.TryPlayAsync(), "pause" => s.TryPauseAsync(), "next" => s.TrySkipNextAsync(), "prev" => s.TrySkipPreviousAsync(),
        "seek" => s.TryChangePlaybackPositionAsync((value.unwrap_or(0.0).clamp(0.0, 86_400.0) * 1e7) as i64), "shuffle" => s.TryChangeShuffleActiveAsync(value == Some(1.0)),
        "repeat" => s.TryChangeAutoRepeatModeAsync(match value.unwrap_or(0.0) as i32 { 1 => MediaPlaybackAutoRepeatMode::List, 2 => MediaPlaybackAutoRepeatMode::Track, _ => MediaPlaybackAutoRepeatMode::None }),
        _ => return Err(tr("Geçersiz istek").into()),
    };
    match r.and_then(|a| a.join()) { Ok(true) => Ok(()), Ok(false) => Err(tr("Oynatıcı bunu kabul etmedi").into()), Err(e) => Err(e.message()) }
}

// ---------- shortcuts ----------
/// Tests run while someone may be listening: they only ever steer our own pages.
pub fn outside(id: &str) -> bool { crate::quiet() && !id.starts_with("tab:") && !id.starts_with("own:") && !id.starts_with("bar:") && player_name(id) != OWN }
/// What each family shortcut paused, so the next press brings back exactly that.
static PAUSED: Mutex<Option<HashMap<String, Vec<String>>>> = Mutex::new(None);
/// Which family a source belongs to, for the shortcuts that pause just that one.
fn family(p: &Playing) -> &'static str { match p.site.as_str() { "YouTube" => "youtube", "Twitch" => "twitch", "Kick" => "kick", "" | "Netflix" | "Discord" => "", s if s.contains('.') => "", _ => "music" } }
pub fn shortcut(app: &AppHandle, what: &str) {
    let mut list = media_now(app.clone()).unwrap_or_default();
    list.retain(|p| !outside(&p.id) && !p.last);
    let name = |p: &Playing| if p.site.is_empty() { p.app.clone() } else { p.site.clone() };
    let say = |t: String| screens::flash(app, &t);
    let run = |p: &Playing, action: &str, v: Option<f64>| media_do(app.clone(), p.id.clone(), action.into(), v);
    let toggle = |p: &Playing| match run(p, "toggle", None) { Ok(()) => say(format!("{} {}: {}", if p.playing { tr("Durdu") } else { tr("Çalıyor") }, name(p), p.title)), Err(e) => say(format!("{}: {e}", name(p))) };
    let Some(now) = list.iter().find(|p| p.chosen).or(list.first()) else { return say(tr("Çalan bir şey yok").into()) };
    match what {
        "toggle" => toggle(now),
        "next" | "prev" => {
            let (can, word) = if what == "next" { (now.can_next, tr("sonraki")) } else { (now.can_prev, tr("önceki")) };
            if !can { return say(tf("{0} bunu desteklemiyor", &[&(name(now))])); }
            match run(now, what, None) { Ok(()) => say(format!("{}: {word}", name(now))), Err(e) => say(e) }
        }
        "up" | "down" => match now.volume {
            Some(v) => { let v = ((v as f64 * 20.0).round() / 20.0 + if what == "up" { 0.05 } else { -0.05 }).clamp(0.0, 1.0); let _ = run(now, "volume", Some(v)); say(tf("{0} ses %{1}", &[&(name(now)), &format_args!("{:.0}", v * 100.0)])); }
            None => say(tf("{0} için ayrı ses ayarı yok", &[&(name(now))])),
        },
        "source" => {
            // Not the order on screen (that changes with every pause) but a fixed one, so every press moves on.
            let mut ids: Vec<&Playing> = list.iter().collect();
            ids.sort_by(|a, b| a.id.cmp(&b.id));
            let i = ids.iter().position(|p| p.id == now.id).unwrap_or(0);
            let p = ids[(i + 1) % ids.len()];
            *lock(&CHOSEN) = (p.id.clone(), None);
            say(tf("Seçili: {0}, {1}", &[&(name(p)), &p.title]));
        }
        f => {
            let label = match f { "youtube" => "YouTube", "twitch" => "Twitch", "kick" => "Kick", _ => tr("Müzik") };
            let mine: Vec<&Playing> = list.iter().filter(|p| family(p) == f).collect();
            let on: Vec<&Playing> = mine.iter().copied().filter(|p| p.playing).collect();
            let mut all = lock(&PAUSED);
            let kept = all.get_or_insert_with(HashMap::new).entry(f.into()).or_default();
            // Something plays: pause all of it. Nothing plays: bring back what this shortcut paused, or else the first one.
            let (group, action) = if on.is_empty() {
                let back: Vec<&Playing> = mine.iter().copied().filter(|p| kept.contains(&p.id)).collect();
                (if back.is_empty() { mine.into_iter().take(1).collect() } else { back }, "play")
            } else { *kept = on.iter().map(|p| p.id.clone()).collect(); (on, "pause") };
            let Some(first) = group.first() else { return say(tf("{0} çalmıyor", &[&label])) };
            let failed = group.iter().filter_map(|p| run(p, action, None).err()).next();
            let what = if group.len() > 1 { tf("{0} yer", &[&(group.len())]) } else { first.title.clone() };
            say(match failed { Some(e) => format!("{label}: {e}"), None => format!("{} {label}: {what}", if action == "pause" { tr("Durdu") } else { tr("Çalıyor") }) });
        }
    }
}

// ---------- volume per program ----------
#[derive(Serialize)]
pub struct Channel { pub name: String, pub label: String, pub volume: f32, pub muted: bool, pub active: bool }

fn channels() -> windows::core::Result<Vec<(String, bool, ISimpleAudioVolume)>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let dev = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let list = dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
        let (paths, mut out) = (ties_core::procs::Paths::new(), vec![]);
        for i in 0..list.GetCount()? {
            let Ok(c) = list.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
            let (Ok(pid), state) = (c.GetProcessId(), c.GetState().unwrap_or(AudioSessionStateExpired)) else { continue };
            if pid == 0 || state == AudioSessionStateExpired { continue; }
            let Some(path) = paths.of(pid) else { continue };
            out.push((path.rsplit('\\').next().unwrap_or_default().to_string(), state == AudioSessionStateActive, c.cast()?));
        }
        Ok(out)
    }
}
#[tauri::command(async)]
pub fn mixer() -> Result<Vec<Channel>, String> {
    let mut out: Vec<Channel> = vec![];
    for (name, active, v) in channels().map_err(|e| e.message())? {
        if let Some(c) = out.iter_mut().find(|c| c.name.eq_ignore_ascii_case(&name)) { c.active |= active; continue; }
        let (volume, muted) = unsafe { (v.GetMasterVolume().unwrap_or(1.0), v.GetMute().is_ok_and(|m| m.as_bool())) };
        out.push(Channel { label: player_name(&name), name, volume, muted, active });
    }
    out.sort_by_key(|c| (!c.active, c.label.to_lowercase()));
    Ok(out)
}
#[tauri::command(async)]
pub fn set_volume(name: String, volume: f32, muted: bool) -> Result<(), String> {
    if crate::quiet() && !name.to_lowercase().starts_with("ties") { return Err(tr("Testler başka programların sesine dokunmaz").into()); }
    for (_, _, v) in channels().map_err(|e| e.message())?.into_iter().filter(|c| c.0.eq_ignore_ascii_case(&name)) {
        unsafe { v.SetMasterVolume(volume.clamp(0.0, 1.0), std::ptr::null()).and_then(|_| v.SetMute(muted, std::ptr::null())).map_err(|e| e.message())?; }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_players() {
        for (id, name) in [("Spotify.exe", "Spotify"), ("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"), ("MSEdge", "Microsoft Edge"), ("Some.Odd_app!Player", "Player"), (r"C:\x\Tool.exe", "Tool"), ("com.riotgames.RiotGames.RiotClient", "RiotClient")] { assert_eq!(super::player_name(id), name); }
    }
    #[test]
    fn tells_sites_apart() {
        assert_eq!((super::site_of("https://music.youtube.com/watch?v=1"), super::site_of("https://www.youtube.com/"), super::site_of("https://kick.com/x"), super::site_of("https://notkick.com/x")), ("YouTube Music".into(), "YouTube".into(), "Kick".into(), "notkick.com".into()));
        let w = ["Şarkı - YouTube Music - Kişisel - Microsoft Edge".to_string(), "(50) Film - YouTube ve diğer 84 sayfa - Kişisel - Microsoft Edge".into(), "Bir video - YouTube - Google Chrome".into()];
        assert_eq!(super::site_in_title(&w, "Film"), Some("YouTube"));
        assert_eq!((super::site_in_title(&w, "Şarkı"), super::site_in_title(&w, "Bir video"), super::site_in_title(&w, "Başka")), (Some("YouTube Music"), Some("YouTube"), None));
        assert_eq!(super::site_in_title(&[], "yayıncı - Twitch"), Some("Twitch"));
    }
    #[test]
    fn windows_answers() { super::from_windows().unwrap(); assert!(super::find("yok").is_err()); let _ = super::mixer(); }
}
