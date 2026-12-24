//! NVIDIA's own per-game profiles, the ones behind its control panel, through the public NVAPI functions (github.com/NVIDIA/nvapi, MIT).
//! Only settings the user has set count here: what NVIDIA ships for a game reads as None, and None brings exactly that back.
use crate::lang::{tf, tr};
use crate::ffi::{self, Ptr};
use std::{ffi::c_void, path::{Path, PathBuf}, ptr::null_mut, sync::{Mutex, OnceLock}};

type Name = [u16; 2048];
#[repr(C)] struct Setting { version: u32, name: Name, id: u32, kind: u32, location: u32, predefined: u32, has_default: u32, default: [u32; 1025], value: [u32; 1025] }
#[repr(C)] struct AppInfo { version: u32, predefined: u32, name: Name, friendly: Name, launcher: Name, in_folder: Name, flags: u32, command: Name }
#[repr(C)] struct Profile { version: u32, name: Name, gpus: u32, predefined: u32, apps: u32, settings: u32 }
const _: () = assert!(size_of::<Setting>() == 0x3020 && size_of::<AppInfo>() == 0x500C && size_of::<Profile>() == 0x1014);
fn blank<T>(v: u32) -> Box<T> { unsafe { let mut b: Box<T> = Box::new(std::mem::zeroed()); (&mut *b as *mut T).cast::<u32>().write(size_of::<T>() as u32 | v << 16); b } }
fn name(s: &str) -> Box<Name> { let mut n = Box::new([0u16; 2048]); for (to, c) in n[..2047].iter_mut().zip(s.encode_utf16()) { *to = c; } n }

/// Calls one NVAPI function by its published number. -3 = this driver does not have it.
macro_rules! call {
    ($api:expr, $id:expr $(, $a:expr => $t:ty)*) => {{
        let p = ($api.ask)($id);
        if p.is_null() { -3 } else { std::mem::transmute::<*const c_void, extern "C" fn($($t),*) -> i32>(p)($($a),*) }
    }};
}
const NOT_FOUND: [i32; 3] = [-160, -163, -166];
struct Api { ask: extern "C" fn(u32) -> *const c_void }
unsafe impl Sync for Api {} unsafe impl Send for Api {}
/// Loaded once, from Windows' own folder only.
fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        const SYSTEM32: u32 = 0x800;
        let lib = ffi::LoadLibraryExW(ffi::wide("nvapi64.dll").as_ptr(), null_mut(), SYSTEM32);
        if lib.is_null() { return None; }
        let f = ffi::GetProcAddress(lib, c"nvapi_QueryInterface".as_ptr().cast());
        if f.is_null() { return None; }
        let a = Api { ask: std::mem::transmute::<*const c_void, extern "C" fn(u32) -> *const c_void>(f) };
        (call!(a, 0x0150_e828) == 0).then_some(a)
    }).as_ref()
}

/// An NVIDIA card with its driver is here.
pub fn present() -> bool { api().is_some() }

struct Session { api: &'static Api, h: Ptr, file: Option<PathBuf> }
impl Drop for Session { fn drop(&mut self) { unsafe { call!(self.api, 0xdad9_cff8, self.h => Ptr); } } }
fn check(what: &str, code: i32) -> Result<(), String> {
    match code { 0 => Ok(()), -137 | -175 => Err(tr("NVIDIA sürücüsü yönetici izni istiyor").into()), c => Err(tf("NVIDIA sürücüsü kabul etmedi ({0} {1})", &[&what, &c])) }
}
impl Session {
    /// `file`: tests work on a copy instead of the driver's own store.
    fn open(file: Option<&Path>) -> Result<Session, String> {
        let api = api().ok_or(tr("NVIDIA sürücüsü bulunamadı"))?;
        let mut h: Ptr = null_mut();
        unsafe {
            check("oturum", call!(api, 0x0694_d52e, &mut h => *mut Ptr))?;
            let s = Session { api, h, file: file.map(Path::to_path_buf) };
            match s.file.as_ref().filter(|f| f.is_file()) {
                Some(f) => check("okuma", call!(api, 0xd3ed_e889, h => Ptr, name(&f.to_string_lossy()).as_ptr() => *const u16))?,
                None => check("okuma", call!(api, 0x375d_bd6b, h => Ptr))?,
            }
            Ok(s)
        }
    }
    fn save(&self) -> Result<(), String> {
        unsafe { check("kaydetme", match &self.file { Some(f) => call!(self.api, 0x2be2_5df8, self.h => Ptr, name(&f.to_string_lossy()).as_ptr() => *const u16), None => call!(self.api, 0xfcbc_7e14, self.h => Ptr) }) }
    }
    fn find(&self, exe: &str) -> Result<Option<Ptr>, String> {
        let (mut p, mut app): (Ptr, _) = (null_mut(), blank::<AppInfo>(4));
        match unsafe { call!(self.api, 0xeee5_66b2, self.h => Ptr, name(&path(exe)).as_ptr() => *const u16, &mut p => *mut Ptr, &mut *app => *mut AppInfo) } {
            c if NOT_FOUND.contains(&c) => Ok(None),
            c => check("arama", c).map(|_| Some(p)),
        }
    }
    fn get(&self, p: Ptr, id: u32) -> Result<Option<u32>, String> {
        let mut s = blank::<Setting>(1);
        match unsafe { call!(self.api, 0x73bf_8338, self.h => Ptr, p => Ptr, id => u32, &mut *s => *mut Setting) } {
            c if NOT_FOUND.contains(&c) => Ok(None),
            c => check(tr("ayar okuma"), c).map(|_| (s.location == 0 && s.predefined == 0).then_some(s.value[0])),
        }
    }
    fn create(&self, exe: &str) -> Result<Ptr, String> {
        let (title, mut p): (String, Ptr) = (format!("{}{OURS}", exe.rsplit('\\').next().unwrap_or(exe)), null_mut());
        unsafe {
            let mut info = blank::<Profile>(1);
            info.name = *name(&title);
            match call!(self.api, 0xcc17_6068, self.h => Ptr, &mut *info => *mut Profile, &mut p => *mut Ptr) {
                -164 => check("profil", call!(self.api, 0x7e4a_9a0b, self.h => Ptr, name(&title).as_ptr() => *const u16, &mut p => *mut Ptr))?,
                c => check("profil", c)?,
            }
            let mut app = blank::<AppInfo>(4);
            (app.name, app.friendly) = (*name(&path(exe)), *name(exe.rsplit('\\').next().unwrap_or(exe)));
            check(tr("oyun ekleme"), call!(self.api, 0x4347_a9de, self.h => Ptr, p => Ptr, &mut *app => *mut AppInfo))?;
        }
        Ok(p)
    }
}
const OURS: &str = " (Ties Tweaker)";
/// The form NVIDIA asks for: c:/folder/game.exe
fn path(exe: &str) -> String { exe.to_lowercase().replace('\\', "/") }
static ONE: Mutex<()> = Mutex::new(());

/// What the user has set for this program; None = the driver decides.
pub fn read(file: Option<&Path>, exe: &str, ids: &[u32]) -> Result<Vec<Option<u32>>, String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let s = Session::open(file)?;
    let Some(p) = s.find(exe)? else { return Ok(vec![None; ids.len()]) };
    ids.iter().map(|id| s.get(p, *id)).collect()
}
pub fn write(file: Option<&Path>, exe: &str, id: u32, value: Option<u32>) -> Result<(), String> {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let s = Session::open(file)?;
    let p = match (s.find(exe)?, value) { (Some(p), _) => p, (None, Some(_)) => s.create(exe)?, (None, None) => return Ok(()) };
    unsafe {
        if let Some(v) = value {
            let mut x = blank::<Setting>(1);
            (x.id, x.value[0]) = (id, v);
            check(tr("ayar yazma"), call!(s.api, 0x577d_d202, s.h => Ptr, p => Ptr, &mut *x => *mut Setting))?;
        } else {
            let c = call!(s.api, 0xe4a2_6362, s.h => Ptr, p => Ptr, id => u32);
            if !NOT_FOUND.contains(&c) { check(tr("ayar silme"), c)?; }
            // A profile we made and that holds nothing any more goes too.
            let mut info = blank::<Profile>(1);
            if call!(s.api, 0x61cd_6fd6, s.h => Ptr, p => Ptr, &mut *info => *mut Profile) == 0 && info.predefined == 0 && info.settings == 0 && ffi::text(&info.name).ends_with(OURS) { check(tr("profil silme"), call!(s.api, 0x1709_3206, s.h => Ptr, p => Ptr))?; }
        }
    }
    s.save()
}
/// Variable refresh rate (G-SYNC) on a screen this card drives: (the screen can, it is on).
pub fn variable_refresh(display: &str) -> Option<(bool, bool)> {
    let (a, n) = (api()?, std::ffi::CString::new(display).ok()?);
    let (mut id, mut info) = (0u32, [0u32; 8]);
    const SIZE: u32 = 24; // version, five flags in one word, four spare words
    info[0] = SIZE | 1 << 16;
    unsafe { (call!(a, 0xae45_7190, n.as_ptr() => *const std::ffi::c_char, &mut id => *mut u32) == 0 && call!(a, 0xdf8f_da57, id => u32, &mut info => *mut [u32; 8]) == 0).then_some((info[1] & 2 != 0, info[1] & 0b10101 != 0)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Everything happens in a copy of the driver's profiles; the real ones are only read.
    #[test]
    fn a_game_gets_a_profile_and_loses_it_again() {
        if !present() { return; }
        let (f, exe) = (std::env::temp_dir().join(format!("ties-nv-{}.bin", std::process::id())), r"C:\Ties Test\Yok Öyle Bir Oyun.exe");
        let (fps, power) = (0x1083_5002, 0x1057_EB71);
        let f = Some(f.as_path());
        assert_eq!(read(f, exe, &[fps, power]).unwrap(), [None, None]);
        write(f, exe, fps, Some(157)).unwrap();
        write(f, exe, power, Some(1)).unwrap();
        assert_eq!(read(f, exe, &[fps, power]).unwrap(), [Some(157), Some(1)]);
        assert_eq!(read(None, exe, &[fps, power]).unwrap(), [None, None]); // the driver's own store is untouched
        write(f, exe, fps, None).unwrap();
        assert_eq!(read(f, exe, &[fps, power]).unwrap(), [None, Some(1)]);
        write(f, exe, power, None).unwrap();
        assert!(Session::open(f).unwrap().find(exe).unwrap().is_none());
        // A game NVIDIA already knows keeps its profile, and gets NVIDIA's own value back.
        let known = r"C:\Games\cs2\cs2.exe";
        let s = Session::open(f).unwrap(); let had = s.find(known).unwrap().is_some(); drop(s);
        write(f, known, power, Some(1)).unwrap();
        assert_eq!(read(f, known, &[power]).unwrap(), [Some(1)]);
        write(f, known, power, None).unwrap();
        assert_eq!((read(f, known, &[power]).unwrap(), Session::open(f).unwrap().find(known).unwrap().is_some()), (vec![None], had));
        std::fs::remove_file(f.unwrap()).unwrap();
    }
}
