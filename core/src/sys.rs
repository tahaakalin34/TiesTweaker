//! Reading and writing one setting. `Real` talks to Windows; tests use a fake.
use crate::lang::tr;
use crate::{ffi, live, nvidia, power, startup};
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;
use winreg::{enums::*, RegKey};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Hive { User, Machine }

/// Where a setting lives. The list of settings is fixed in `tweaks::CATALOG`; nothing outside the program can add one.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Place {
    Dword { hive: Hive, path: &'static str, name: &'static str },
    /// One `key=value;` pair inside the DirectX global settings string.
    DxFlag(&'static str),
    /// One `key=value;` pair in Windows' per-program graphics settings.
    AppDx { exe: &'static str, key: &'static str },
    /// One word in Windows' per-program compatibility list.
    AppLayer { exe: &'static str, flag: &'static str },
    MouseAccel,
    StickyKeys,
    PowerPlan,
    /// One value inside a power plan, plugged in or on battery.
    Power { sub: &'static str, setting: &'static str, plugged: bool },
    /// One setting in NVIDIA's profile of a game.
    Nvidia { exe: &'static str, id: u32 },
    /// Whether a program starts with Windows, see `startup`.
    Boot(&'static str),
}

/// `Absent` is a real state: restoring it deletes the value again.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Val { Absent, Num(u32), Text(String), Mouse([i32; 3]), /** belongs to one plan, so undoing works after the plan was changed */ Power { plan: String, value: u32 } }

pub trait Sys {
    fn read(&self, p: Place) -> Result<Val, String>;
    fn write(&self, p: Place, v: &Val) -> Result<(), String>;
    /// Reads from where `like` came from; only power plans have more than one place.
    fn read_like(&self, p: Place, like: &Val) -> Result<Val, String> { let _ = like; self.read(p) }
    fn plan_exists(&self, id: &str) -> bool;
    /// What Windows does when nothing is stored there: Some(true) = it behaves as if the "on" value stood there. None = the list knows.
    fn unset(&self, p: Place) -> Option<bool> { let _ = p; None }
}

/// `sandbox` redirects every registry path under one HKCU key, so tests never touch real settings.
#[derive(Default)]
pub struct Real { pub sandbox: Option<String> }

const DX: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const DX_NAME: &str = "DirectXUserGlobalSettings";
const LAYERS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
pub(crate) fn err(e: std::io::Error) -> String { if e.kind() == ErrorKind::PermissionDenied { tr("Yönetici izni gerekiyor").into() } else { e.to_string() } }

impl Real {
    pub(crate) fn key(&self, hive: Hive, path: &str) -> (RegKey, String) {
        match (&self.sandbox, hive) {
            (Some(s), _) => (RegKey::predef(HKEY_CURRENT_USER), format!(r"{s}\{hive:?}\{path}")),
            (None, Hive::User) => (RegKey::predef(HKEY_CURRENT_USER), path.into()),
            (None, Hive::Machine) => (RegKey::predef(HKEY_LOCAL_MACHINE), path.into()),
        }
    }
    pub(crate) fn get<T: winreg::types::FromRegValue>(&self, hive: Hive, path: &str, name: &str) -> Result<Option<T>, String> {
        let (root, path) = self.key(hive, path);
        match root.open_subkey(path).and_then(|k| k.get_value(name)) {
            Ok(v) => Ok(Some(v)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(err(e)), // includes "exists but has another type": we never overwrite what we cannot restore
        }
    }
    pub(crate) fn set<T: winreg::types::ToRegValue>(&self, hive: Hive, path: &str, name: &str, v: Option<T>) -> Result<(), String> {
        let (root, path) = self.key(hive, path);
        match v {
            Some(v) => root.create_subkey(path).and_then(|(k, _)| k.set_value(name, &v)).map_err(err),
            None => match root.open_subkey_with_flags(path, KEY_SET_VALUE).and_then(|k| k.delete_value(name)) {
                Err(e) if e.kind() != ErrorKind::NotFound => Err(err(e)),
                _ => Ok(()),
            },
        }
    }
}

pub(crate) fn dx_get(all: &str, key: &str) -> Option<String> {
    all.split(';').filter_map(|p| p.split_once('=')).find(|(k, _)| *k == key).map(|(_, v)| v.into())
}
pub(crate) fn dx_set(all: &str, key: &str, value: Option<&str>) -> String {
    let mut parts: Vec<String> = all.split(';').filter(|p| !p.is_empty()).map(String::from).collect();
    let at = parts.iter().position(|p| p.split_once('=').is_some_and(|(k, _)| k == key));
    match (at, value) {
        (Some(i), Some(v)) => parts[i] = format!("{key}={v}"),
        (Some(i), None) => { parts.remove(i); }
        (None, Some(v)) => parts.push(format!("{key}={v}")),
        (None, None) => {}
    }
    parts.iter().map(|p| format!("{p};")).collect()
}

/// Adds or removes one word and leaves the others alone. An empty result means the value should go.
pub(crate) fn layer_set(all: &str, flag: &str, on: bool) -> String {
    let mut w: Vec<&str> = all.split_whitespace().filter(|x| *x != flag).collect();
    if on { if w.is_empty() { w.push("~"); } w.push(flag); }
    if w == ["~"] { String::new() } else { w.join(" ") }
}

fn spi(action: u32, param: u32, data: ffi::Ptr, save: bool) -> Result<(), String> {
    let ok = unsafe { ffi::SystemParametersInfoW(action, param, data, if save { 3 } else { 0 }) };
    if ok != 0 { Ok(()) } else { Err(std::io::Error::last_os_error().to_string()) }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
impl Real {
    /// Our own entry. It can also be switched off on the startup page or in Task Manager.
    pub fn autostart(&self) -> bool { startup::read(self, "run:u:TiesTweaker") == Ok(true) }
    pub fn set_autostart(&self, command: Option<String>) -> Result<(), String> { let on = command.is_some(); self.set(Hive::User, RUN, "TiesTweaker", command)?; if on { startup::write(self, "run:u:TiesTweaker", true) } else { Ok(()) } }
}

/// Tests: values of a plan go to the throwaway key, and NVIDIA profiles to a copy.
fn spare(plan: &str) -> String { format!(r"TiesPower\{plan}") }
impl Real {
    fn power(&self, plan: &str, sub: &str, setting: &str, plugged: bool) -> Result<Val, String> {
        let mine = if self.sandbox.is_some() { self.get::<u32>(Hive::User, &spare(plan), &format!("{setting}{plugged}"))? } else { None };
        Ok(mine.or_else(|| power::read(plan, sub, setting, plugged)).map_or(Val::Absent, |value| Val::Power { plan: plan.into(), value }))
    }
    fn nvidia_file(&self) -> Option<std::path::PathBuf> { self.sandbox.as_ref().map(|s| std::env::temp_dir().join(format!("{}.nvidia", s.replace('\\', "-")))) }
    /// Several of a game's NVIDIA settings in one go; asking the driver takes a moment.
    pub fn nvidia(&self, exe: &str, ids: &[u32]) -> Result<Vec<Option<u32>>, String> { nvidia::read(self.nvidia_file().as_deref(), exe, ids) }
}

impl Sys for Real {
    fn unset(&self, p: Place) -> Option<bool> {
        if self.sandbox.is_some() { return None; }
        match p {
            Place::Dword { name: "HwSchMode", .. } => live::hags(),
            Place::Dword { path, name: "Enabled", .. } if path.ends_with("HypervisorEnforcedCodeIntegrity") => live::memory_integrity().map(|on| !on),
            Place::DxFlag("VRROptimizeEnable") => Some(live::vrr()),
            Place::DxFlag("SwapEffectUpgradeEnable") => Some(live::windowed()),
            // A game without its own choice follows the general one.
            Place::AppDx { key: "SwapEffectUpgradeEnable", .. } => match self.read(Place::DxFlag("SwapEffectUpgradeEnable")) { Ok(Val::Text(v)) => Some(v != "0"), Ok(_) => Some(live::windowed()), Err(_) => None },
            _ => None,
        }
    }
    fn read_like(&self, p: Place, like: &Val) -> Result<Val, String> {
        match (p, like) { (Place::Power { sub, setting, plugged }, Val::Power { plan, .. }) => self.power(plan, sub, setting, plugged), _ => self.read(p) }
    }
    fn read(&self, p: Place) -> Result<Val, String> {
        Ok(match p {
            Place::Dword { hive, path, name } => self.get::<u32>(hive, path, name)?.map_or(Val::Absent, Val::Num),
            Place::DxFlag(key) => self.get::<String>(Hive::User, DX, DX_NAME)?.and_then(|s| dx_get(&s, key)).map_or(Val::Absent, Val::Text),
            Place::AppDx { exe, key } => self.get::<String>(Hive::User, DX, exe)?.and_then(|s| dx_get(&s, key)).map_or(Val::Absent, Val::Text),
            Place::AppLayer { exe, flag } => if self.get::<String>(Hive::User, LAYERS, exe)?.is_some_and(|s| s.split_whitespace().any(|w| w == flag)) { Val::Num(1) } else { Val::Absent },
            Place::MouseAccel => { let mut m = [0i32; 3]; spi(3, 0, m.as_mut_ptr().cast(), false)?; Val::Mouse(m) }
            Place::StickyKeys => { let mut s = [8u32, 0]; spi(0x3A, 8, s.as_mut_ptr().cast(), false)?; Val::Num(s[1]) }
            Place::PowerPlan => Val::Text(ffi::active_plan().ok_or(tr("Güç planı okunamadı"))?.to_string()),
            Place::Power { sub, setting, plugged } => self.power(&power::active().ok_or(tr("Güç planı okunamadı"))?, sub, setting, plugged)?,
            Place::Nvidia { exe, id } => self.nvidia(exe, &[id])?[0].map_or(Val::Absent, Val::Num),
            Place::Boot(id) => Val::Num(startup::read(self, id)? as u32),
        })
    }
    fn write(&self, p: Place, v: &Val) -> Result<(), String> {
        if self.sandbox.is_some() && matches!(p, Place::MouseAccel | Place::StickyKeys | Place::PowerPlan) { return Err("sandbox".into()); }
        match (p, v) {
            (Place::Dword { hive, path, name }, Val::Num(n)) => self.set(hive, path, name, Some(*n)),
            (Place::Dword { hive, path, name }, Val::Absent) => self.set::<u32>(hive, path, name, None),
            (Place::DxFlag(_) | Place::AppDx { .. }, Val::Text(_) | Val::Absent) => {
                let (name, key) = match p { Place::AppDx { exe, key } => (exe, key), Place::DxFlag(key) => (DX_NAME, key), _ => unreachable!() };
                let old = self.get::<String>(Hive::User, DX, name)?.unwrap_or_default();
                let new = dx_set(&old, key, if let Val::Text(t) = v { Some(t) } else { None });
                self.set(Hive::User, DX, name, (!new.is_empty()).then_some(new))
            }
            (Place::AppLayer { exe, flag }, Val::Num(_) | Val::Absent) => {
                let old = self.get::<String>(Hive::User, LAYERS, exe)?.unwrap_or_default();
                let new = layer_set(&old, flag, *v != Val::Absent);
                self.set(Hive::User, LAYERS, exe, (!new.is_empty()).then_some(new))
            }
            (Place::MouseAccel, Val::Mouse(m)) => { let mut m = *m; spi(4, 0, m.as_mut_ptr().cast(), true) }
            (Place::StickyKeys, Val::Num(n)) => { let mut s = [8u32, *n]; spi(0x3B, 8, s.as_mut_ptr().cast(), true) }
            (Place::PowerPlan, Val::Text(id)) => {
                let g = ffi::Guid::parse(id).ok_or(tr("Geçersiz güç planı"))?;
                if unsafe { ffi::PowerSetActiveScheme(std::ptr::null_mut(), &g) } == 0 { Ok(()) } else { Err(tr("Güç planı değiştirilemedi").into()) }
            }
            // A setting this processor does not have: nothing to write.
            (Place::Power { .. }, Val::Absent) => Ok(()),
            (Place::Power { setting, plugged, .. }, Val::Power { plan, value }) if self.sandbox.is_some() => self.set(Hive::User, &spare(plan), &format!("{setting}{plugged}"), Some(*value)),
            (Place::Power { sub, setting, plugged }, Val::Power { plan, value }) => power::write(plan, sub, setting, plugged, *value),
            (Place::Nvidia { exe, id }, Val::Num(_) | Val::Absent) => nvidia::write(self.nvidia_file().as_deref(), exe, id, if let Val::Num(n) = v { Some(*n) } else { None }),
            (Place::Boot(id), Val::Num(n)) => startup::write(self, id, *n != 0),
            _ => Err(tr("Kayıtlı değer bu ayara uymuyor").into()),
        }
    }
    fn plan_exists(&self, id: &str) -> bool { ffi::Guid::parse(id).is_some_and(|g| ffi::plan_name(&g).is_some()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The three settings Windows keeps outside the registry. Writes back the value that is already there, so nothing changes. Run: cargo test real_writes -- --ignored
    #[test]
    #[ignore]
    fn real_writes() {
        let w = Real { sandbox: None };
        for p in [Place::MouseAccel, Place::StickyKeys, Place::PowerPlan] {
            let v = w.read(p).unwrap();
            w.write(p, &v).unwrap();
            assert!(w.read(p).unwrap() == v);
        }
    }
}
