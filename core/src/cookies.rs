//! Sign-ins from another browser, only after the user said yes and picked that browser. Firefox and its relatives keep cookies in an
//! ordinary database, like Edge and Chrome read it when they import from Firefox. Edge, Chrome and others built on Chromium lock theirs to
//! themselves (App-Bound Encryption). That lock is respected: from those nothing is read, the user signs in once instead.
use crate::lang::tr;
use serde::Serialize;
use std::{ffi::{c_char, c_int, c_void, CStr, CString}, fs, path::{Path, PathBuf}};

/// The only sites whose cookies are ever taken. Google is there because YouTube signs in through it.
pub const SITES: &[&str] = &["spotify.com", "youtube.com", "google.com", "twitch.tv", "kick.com", "soundcloud.com", "deezer.com", "tidal.com"];

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Browser { pub name: &'static str, /** its sign-ins can be copied; otherwise the user signs in once */ pub copy: bool }
#[derive(Clone, Debug, PartialEq)]
pub struct Cookie { pub name: String, pub value: String, pub host: String, pub path: String, /** seconds since 1970 */ pub expires: f64, pub secure: bool, pub http_only: bool, /** 0 none, 1 lax, 2 strict */ pub same_site: i64 }

/// Name, folder and whether that is below Roaming (true) or Local.
const FIREFOX: &[(&str, &str)] = &[("Firefox", r"Mozilla\Firefox"), ("Zen", "zen"), ("LibreWolf", "librewolf"), ("Floorp", "Floorp"), ("Waterfox", "Waterfox")];
const CHROMIUM: &[(&str, bool, &str)] = &[("Microsoft Edge", false, r"Microsoft\Edge\User Data"), ("Chrome", false, r"Google\Chrome\User Data"), ("Brave", false, r"BraveSoftware\Brave-Browser\User Data"), ("Opera", true, r"Opera Software\Opera Stable"), ("Opera GX", true, r"Opera Software\Opera GX Stable"), ("Vivaldi", false, r"Vivaldi\User Data")];

/// Browsers somebody has used on this account.
pub fn browsers(roaming: &Path, local: &Path) -> Vec<Browser> {
    let used = |d: PathBuf| ["Local State", "Preferences", "Default"].iter().any(|f| d.join(f).exists());
    FIREFOX.iter().filter(|f| database(&roaming.join(f.1)).is_some()).map(|f| Browser { name: f.0, copy: true })
        .chain(CHROMIUM.iter().filter(|c| used(if c.1 { roaming } else { local }.join(c.2))).map(|c| Browser { name: c.0, copy: false })).collect()
}
/// The cookie file of the profile used last.
fn database(dir: &Path) -> Option<PathBuf> {
    let list = fs::read_to_string(dir.join("profiles.ini")).ok()?;
    let (mut all, mut path, mut inside) = (vec![], None::<String>, true);
    for l in list.lines().map(str::trim).chain(["["]) {
        if l.starts_with('[') { if let Some(p) = path.take() { let p = p.replace('/', "\\"); all.push(if inside { dir.join(p) } else { p.into() }); } inside = true; }
        else if let Some(p) = l.strip_prefix("Path=") { path = Some(p.into()); }
        else if l == "IsRelative=0" { inside = false; }
    }
    let changed = |f: &Path| ["", "-wal"].iter().filter_map(|x| fs::metadata(format!("{}{x}", f.display())).and_then(|m| m.modified()).ok()).max();
    all.into_iter().map(|p| p.join("cookies.sqlite")).filter(|f| f.is_file()).max_by_key(|f| changed(f))
}
/// Cookies of our sites from a browser that allows it. `scratch`: a folder of ours; the copy made there is gone when this returns.
pub fn read(browser: &str, roaming: &Path, scratch: &Path) -> Result<Vec<Cookie>, String> {
    let dir = FIREFOX.iter().find(|f| f.0 == browser).ok_or(tr("Bu tarayıcı oturumlarını başka programlara vermiyor"))?.1;
    let from = database(&roaming.join(dir)).ok_or(tr("Bu tarayıcıda profil bulunamadı"))?;
    struct Gone(PathBuf); impl Drop for Gone { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    let tmp = Gone(scratch.join("import")); // the original is in use while that browser runs
    let _ = fs::remove_dir_all(&tmp.0);
    fs::create_dir_all(&tmp.0).map_err(|e| e.to_string())?;
    let file = tmp.0.join("cookies.sqlite");
    fs::copy(&from, &file).map_err(|_| tr("Tarayıcının dosyası okunamadı, tarayıcıyı kapatıp tekrar dene"))?;
    let wal = PathBuf::from(format!("{}-wal", from.display()));
    if wal.is_file() { fs::copy(&wal, tmp.0.join("cookies.sqlite-wal")).map_err(|e| e.to_string())?; }
    let r = query(&file);
    r
}
pub fn ours(host: &str) -> bool { let h = host.trim_start_matches('.'); SITES.iter().any(|s| h == *s || h.strip_suffix(s).is_some_and(|x| x.ends_with('.'))) }

// Windows has SQLite built in.
#[link(name = "winsqlite3", kind = "raw-dylib")]
extern "C" {
    fn sqlite3_open_v2(file: *const c_char, db: *mut *mut c_void, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close(db: *mut c_void) -> c_int;
    fn sqlite3_prepare_v2(db: *mut c_void, sql: *const c_char, n: c_int, st: *mut *mut c_void, tail: *mut *const c_char) -> c_int;
    fn sqlite3_step(st: *mut c_void) -> c_int;
    fn sqlite3_finalize(st: *mut c_void) -> c_int;
    fn sqlite3_column_text(st: *mut c_void, i: c_int) -> *const c_char;
    fn sqlite3_column_int64(st: *mut c_void, i: c_int) -> i64;
}
struct Db(*mut c_void);
impl Drop for Db { fn drop(&mut self) { unsafe { sqlite3_close(self.0); } } }
fn open(file: &Path) -> Result<Db, String> {
    let (name, mut db) = (CString::new(file.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?, std::ptr::null_mut());
    let r = unsafe { sqlite3_open_v2(name.as_ptr(), &mut db, 2 | 4, std::ptr::null()) }; // read and write: it is our own copy, and its journal has to be taken in
    let db = Db(db);
    if r == 0 { Ok(db) } else { Err(tr("Tarayıcının çerez dosyası açılamadı").into()) }
}
/// Runs one statement and hands every row to `row`.
fn run(db: &Db, sql: &str, mut row: impl FnMut(&dyn Fn(c_int) -> String, &dyn Fn(c_int) -> i64)) -> Result<(), String> {
    let (sql, mut st) = (CString::new(sql).map_err(|e| e.to_string())?, std::ptr::null_mut());
    unsafe {
        if sqlite3_prepare_v2(db.0, sql.as_ptr(), -1, &mut st, std::ptr::null_mut()) != 0 { return Err(tr("Tarayıcının çerez dosyası tanınmadı").into()); }
        let end = loop { match sqlite3_step(st) { 100 => row(&|i| { let p = sqlite3_column_text(st, i); if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() } }, &|i| sqlite3_column_int64(st, i)), r => break r } };
        sqlite3_finalize(st);
        if end == 101 { Ok(()) } else { Err(tr("Tarayıcının çerez dosyası okunamadı").into()) }
    }
}
fn query(file: &Path) -> Result<Vec<Cookie>, String> {
    let (mut out, now) = (vec![], crate::now_ms() as f64 / 1000.0);
    // Containers and private windows have attributes; only the ordinary sign-ins are wanted.
    run(&open(file)?, "SELECT name,value,host,path,expiry,isSecure,isHttpOnly,sameSite FROM moz_cookies WHERE originAttributes=''", |text, num| {
        let c = Cookie { name: text(0), value: text(1), host: text(2), path: text(3), expires: { let e = num(4) as f64; if e > 1e11 { e / 1000.0 } else { e } }, secure: num(5) != 0, http_only: num(6) != 0, same_site: num(7) }; // milliseconds since Firefox 142
        if ours(&c.host) && c.expires > now { out.push(c); }
    })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn takes_only_our_sites() {
        assert!(ours(".spotify.com") && ours("accounts.google.com") && ours("kick.com"));
        assert!(!ours("notkick.com") && !ours("bank.com") && !ours("spotify.com.evil.com") && !ours(""));
    }
    /// A made-up Firefox profile, never a real one.
    #[test]
    fn reads_a_firefox_profile() {
        let d = std::env::temp_dir().join(format!("ties-cookies-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let ff = d.join(r"roaming\Mozilla\Firefox");
        let p = ff.join(r"Profiles\abc.default-release");
        fs::create_dir_all(&p).unwrap();
        assert!(browsers(&d.join("roaming"), &d.join("local")).is_empty());
        fs::write(ff.join("profiles.ini"), "[Install1]\nDefault=Profiles/abc.default-release\n\n[Profile1]\nName=default\nIsRelative=1\nPath=Profiles/eski\n\n[Profile0]\nName=x\nIsRelative=1\nPath=Profiles/abc.default-release\n").unwrap();
        let db = open(&p.join("cookies.sqlite")).unwrap();
        let later = crate::now_ms() / 1000 + 9999;
        for s in ["CREATE TABLE moz_cookies(id INTEGER PRIMARY KEY,originAttributes TEXT NOT NULL DEFAULT '',name TEXT,value TEXT,host TEXT,path TEXT,expiry INTEGER,isSecure INTEGER,isHttpOnly INTEGER,sameSite INTEGER)".to_string(),
            format!("INSERT INTO moz_cookies(originAttributes,name,value,host,path,expiry,isSecure,isHttpOnly,sameSite) VALUES ('','sp_dc','a','.spotify.com','/',{later},1,1,0),('','auth-token','ş','.twitch.tv','/',{later}000,1,0,1),('','old','b','.kick.com','/',5,1,0,0),('','s','c','.bank.com','/',{later},1,0,0),('^userContextId=1','sp_dc','d','.spotify.com','/',{later},1,1,0)")] { run(&db, &s, |_, _| {}).unwrap(); }
        assert_eq!(browsers(&d.join("roaming"), &d.join("local")), [Browser { name: "Firefox", copy: true }]);
        let c = read("Firefox", &d.join("roaming"), &d.join("scratch")).unwrap();
        assert_eq!(c.iter().map(|c| (c.name.as_str(), c.value.as_str(), c.expires as u64)).collect::<Vec<_>>(), [("sp_dc", "a", later), ("auth-token", "ş", later)]);
        assert!(!d.join(r"scratch\import").exists() && read("Chrome", &d.join("roaming"), &d).is_err());
        drop(db);
        let _ = fs::remove_dir_all(&d);
    }
}
