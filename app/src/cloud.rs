//! Topluluk: shares, lists and likes themes. Nothing is sent before the user opens the page.
//! There is no account: this PC makes one random key for itself the first time something is shared or liked.
use ties_core::lang::tr;
use crate::{base, lock, rosette, Prefs};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{io::Write, os::windows::process::CommandExt, process::{Command, Stdio}, sync::Mutex};
use tauri::AppHandle;

/// Where the community lives; Settings > Veri can name one's own server.
const HOME: &str = "https://ties-tweaker.tiestools.workers.dev";
static KEY: Mutex<Option<String>> = Mutex::new(None);

/// Only a plain https address, or this PC itself in the tests.
pub fn address(raw: &str) -> Option<String> {
    let a = raw.trim().trim_end_matches('/');
    let host = a.strip_prefix("https://").or_else(|| if crate::quiet() { a.strip_prefix("http://127.0.0.1:") } else { None })?;
    (!host.is_empty() && host.len() < 200 && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))).then(|| a.to_string())
}
fn server() -> Result<String, String> {
    // Tests never reach the real community unless they name it.
    if crate::quiet() { return address(&std::env::var("TIES_CLOUD").unwrap_or_default()).ok_or(tr("Topluluk sunucusu henüz açılmadı").into()); }
    address(&Prefs::load().cloud).or_else(|| address(HOME)).ok_or(tr("Topluluk sunucusu henüz açılmadı").into())
}
#[derive(Deserialize)]
struct Saved { key: String }
/// The key of this PC; made only when `make`.
fn key(make: bool) -> Result<Option<String>, String> {
    let mut k = lock(&KEY);
    if k.is_some() { return Ok(k.clone()); }
    let file = base().join("community.json");
    match std::fs::read(&file) {
        Ok(b) => *k = Some(serde_json::from_slice::<Saved>(&b).ok().map(|s| s.key).filter(|k| k.len() == 64 && k.bytes().all(|c| c.is_ascii_hexdigit())).ok_or(tr("Topluluk anahtarın okunamadı (community.json)"))?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && make => {
            use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
            let mut b = [0u8; 32];
            if unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), 32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } != 0 { return Err(tr("Anahtar üretilemedi").into()); }
            let new: String = b.iter().map(|b| format!("{b:02x}")).collect();
            ties_core::write_json(&file, &json!({ "key": new }))?;
            *k = Some(new);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(k.clone())
}
/// One value for curl's config, which is read from stdin so the key never shows up in the list of running programs.
fn quoted(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t") }
fn ask(method: &str, path: &str, body: Option<Value>, make: bool) -> Result<Value, String> {
    let url = server()? + "/v1" + path;
    let mut c = format!("url = \"{}\"\nrequest = \"{method}\"\n", quoted(&url));
    if let Some(k) = key(make)? { c += &format!("header = \"Authorization: Bearer {k}\"\n"); }
    if let Some(b) = body { c += &format!("header = \"Content-Type: application/json\"\ndata-raw = \"{}\"\n", quoted(&b.to_string())); }
    let exe = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()) + r"\System32\curl.exe";
    let mut p = Command::new(exe).args(["-q", "-s", "--proto", if url.starts_with("https") { "=https" } else { "=http" }, "--connect-timeout", "6", "--max-time", "15", "--max-filesize", "1000000", "-A", "TiesTweaker", "-w", "\n%{http_code}", "-K", "-"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    p.stdin.take().unwrap().write_all(c.as_bytes()).map_err(|e| e.to_string())?;
    let o = p.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() { return Err(tr("Topluluk sunucusuna ulaşılamadı, internetini kontrol et").into()); }
    let text = String::from_utf8_lossy(&o.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", ""));
    let v: Value = serde_json::from_str(body).map_err(|_| tr("Topluluk sunucusunun cevabı anlaşılmadı"))?;
    if code.starts_with('2') { Ok(v) } else { Err(v["error"].as_str().map(|s| ties_core::lang::stored(&s.chars().take(160).collect::<String>())).unwrap_or_else(|| tr("Topluluk sunucusu isteği geri çevirdi").into())) }
}
fn plain(q: &str) -> String { q.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

#[tauri::command(async)]
pub fn cloud_ready() -> bool { server().is_ok() }
#[tauri::command(async)]
pub fn cloud_list(sort: String, q: String, page: u32) -> Result<Value, String> {
    let sort = ["top", "new", "mine"].into_iter().find(|s| *s == sort).unwrap_or("top");
    if sort == "mine" && key(false)?.is_none() { return Ok(json!({ "more": false, "themes": [] })); }
    ask("GET", &format!("/themes?sort={sort}&page={page}&q={}", plain(&q.chars().take(24).collect::<String>())), None, false)
}
#[tauri::command(async)]
pub fn cloud_share(app: AppHandle, theme: Value, nick: String) -> Result<Value, String> {
    let v = ask("POST", "/themes", Some(json!({ "theme": theme, "nick": nick })), true)?;
    rosette::count(&app, "share", 1);
    Ok(v)
}
#[tauri::command(async)]
pub fn cloud_like(id: u64, on: bool) -> Result<Value, String> { ask(if on { "PUT" } else { "DELETE" }, &format!("/themes/{id}/like"), None, true) }
#[tauri::command(async)]
pub fn cloud_drop(id: u64) -> Result<Value, String> { ask("DELETE", &format!("/themes/{id}"), None, true) }
#[tauri::command(async)]
pub fn cloud_report(id: u64) -> Result<Value, String> { ask("POST", &format!("/themes/{id}/report"), None, true) }
/// How many likes my themes have; the badges follow it.
#[tauri::command(async)]
pub fn cloud_me(app: AppHandle) -> Result<Value, String> {
    let v = ask("GET", "/me", None, false)?;
    if let Some(n) = v["likes"].as_u64() { rosette::at_least(&app, "likes", n); }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_plain_https_addresses() {
        assert_eq!(address(" https://ties.example.workers.dev/ ").as_deref(), Some("https://ties.example.workers.dev"));
        for bad in ["", "http://a.b", "https://", "https://a.b/x", "https://a@b", "https://a.b\"\nurl", "file:///c:/", "http://127.0.0.1:1"] { assert!(address(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn curl_config_stays_in_its_quotes() { assert_eq!(quoted("a\"b\\c\nd"), "a\\\"b\\\\c\\nd"); assert_eq!(plain("ş a&b"), "%C5%9F%20a%26b"); }
}
