//! Read-only facts about the PC. `None` always means "could not read", never "off".
use crate::ffi::{self, text, wide};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::mem::size_of;
use winreg::{enums::*, RegKey};

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub cpu: Option<String>, pub threads: usize, pub os: String, pub laptop: bool,
    /// Windows build and monthly update, e.g. (26200, 9711).
    pub update: Option<(u32, u32)>,
    pub gpus: Vec<Gpu>, pub ram_modules: Vec<RamModule>, pub memory: Memory, pub displays: Vec<Display>,
    pub power: Power, pub windows: Windows, pub drives: Vec<Drive>,
    pub startup: Vec<StartupItem>, pub recorders: Vec<String>, pub top_memory: Vec<ProcessGroup>,
}
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Gpu { pub name: String, pub driver_version: Option<String>, pub driver_date: Option<String>, pub vram_gb: Option<f64>, pub integrated: bool, /** the processor sees all of the card's memory at once (Resizable BAR) */ pub bar: Option<bool> }
#[derive(Serialize, Clone, Default, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RamModule { pub size_gb: f64, pub rated_mts: Option<u16>, pub running_mts: Option<u16>, pub kind: Option<&'static str>, pub slot: Option<String> }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Memory { pub total_gb: f64, pub free_gb: f64, pub load_percent: u32 }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Display { pub name: String, pub width: u32, pub height: u32, pub hz: u32, pub max_hz: u32, pub primary: bool,
    /// The card this screen hangs on.
    pub card: String,
    /// G-SYNC on a screen that can. None = it cannot, or the driver does not say.
    pub vrr: Option<bool> }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Power { pub plan_name: Option<String>, pub plan_id: Option<String>, pub cpu_max_percent: Option<u32>, pub on_battery: Option<bool> }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Windows { pub game_mode: bool, pub hags: Option<bool>, pub windowed_optimizations: Option<bool>, pub vrr: Option<bool>, pub background_recording: bool, pub memory_integrity: Option<bool>, pub gpu_preference_count: usize }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Drive { pub name: String, pub total_gb: f64, pub free_gb: f64, pub system: bool }
#[derive(Serialize, Clone, Default)]
pub struct StartupItem { pub name: String, pub enabled: bool }
#[derive(Serialize, Clone, Default)]
pub struct ProcessGroup { pub name: String, pub count: u32, pub mb: f64 }

const GB: f64 = 1073741824.0;
fn round1(v: f64) -> f64 { (v * 10.0).round() / 10.0 }
fn hklm(path: &str) -> Option<RegKey> { RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(path).ok() }
fn hkcu(path: &str) -> Option<RegKey> { RegKey::predef(HKEY_CURRENT_USER).open_subkey(path).ok() }
fn dword(k: Option<RegKey>, name: &str) -> Option<u32> { k?.get_value(name).ok() }

pub fn take() -> Snapshot {
    let groups = processes();
    let recorders: BTreeSet<_> = groups.iter().filter_map(|g| recorder(&g.name)).map(String::from).collect();
    Snapshot {
        cpu: cpu_name(),
        threads: std::thread::available_parallelism().map_or(0, |n| n.get()),
        os: os(), laptop: laptop(), update: update(), gpus: gpus(), ram_modules: ram_modules(), memory: memory(), displays: displays(), power: power(), windows: windows(),
        drives: drives(), startup: startup(), recorders: recorders.into_iter().collect(),
        top_memory: groups.into_iter().take(10).collect(),
    }
}

pub fn cpu_name() -> Option<String> { hklm(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")?.get_value::<String, _>("ProcessorNameString").ok().map(|s| s.replace("(R)", "").replace("(TM)", "").split_whitespace().collect::<Vec<_>>().join(" ")) }
pub fn windows_build() -> u32 { hklm(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").and_then(|k| k.get_value::<String, _>("CurrentBuildNumber").ok()?.parse().ok()).unwrap_or(0) }
fn update() -> Option<(u32, u32)> { Some((windows_build(), dword(hklm(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"), "UBR")?)) }
/// Build and update number, e.g. 26100.4349. Every monthly update changes the second one.
pub fn windows_full() -> Option<String> { let k = hklm(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion"); let u = dword(k, "UBR")?; Some(format!("{}.{u}", windows_build())) }
/// Hottest graphics card in °C, from the same place Task Manager gets it. None when the driver does not say.
/// Asks every graphics card one question; the highest sane answer counts.
fn hottest<T: Default>(kind: u32, read: impl Fn(&T) -> u32) -> Option<f64> {
    let mut list = [ffi::KmtAdapter::default(); 16];
    let mut e = ffi::KmtEnum { count: 16, list: list.as_mut_ptr() };
    if unsafe { ffi::D3DKMTEnumAdapters2(&mut e) } != 0 { return None; }
    let mut out: Option<f64> = None;
    for a in &list[..(e.count as usize).min(16)] {
        let mut d = T::default();
        let q = ffi::KmtQuery { adapter: a.handle, kind: kind as _, data: (&mut d as *mut T).cast(), size: size_of::<T>() as u32 };
        unsafe {
            if ffi::D3DKMTQueryAdapterInfo(&q) == 0 && (10..1500).contains(&read(&d)) { let t = read(&d) as f64 / 10.0; out = Some(out.map_or(t, |o| o.max(t))); }
            ffi::D3DKMTCloseAdapter(&a.handle);
        }
    }
    out
}
pub fn gpu_temperature() -> Option<f64> { hottest(62, |d: &ffi::KmtPerf| d.temperature) }
/// Where the card itself starts to worry, if its driver says so.
pub fn gpu_temperature_limit() -> Option<f64> { hottest(63, |d: &ffi::KmtCaps| if d.warning > 0 { d.warning } else { d.hottest }).filter(|t| (70.0..=110.0).contains(t)) }
/// Has a battery.
pub fn laptop() -> bool { let mut st = ffi::PowerStatus::default(); unsafe { ffi::GetSystemPowerStatus(&mut st) != 0 && st.flag != 255 && st.flag & 128 == 0 } }
pub fn free_bytes(at: &std::path::Path) -> Option<u64> {
    let dir = at.ancestors().find(|p| p.is_dir())?;
    let (mut user, mut total, mut free) = (0, 0, 0);
    (unsafe { ffi::GetDiskFreeSpaceExW(wide(&dir.to_string_lossy()).as_ptr(), &mut user, &mut total, &mut free) } != 0).then_some(user)
}

fn os() -> String {
    let k = hklm(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let get = |n: &str| k.as_ref().and_then(|k| k.get_value::<String, _>(n).ok()).unwrap_or_default();
    let build = get("CurrentBuildNumber");
    let ver = if build.parse::<u32>().unwrap_or(0) >= 22000 { 11 } else { 10 };
    format!("Windows {ver} {} ({build})", get("DisplayVersion"))
}

/// Decides from the marketing name whether a card is the weak one built into the CPU.
pub fn integrated(name: &str) -> bool {
    let n = name.to_lowercase();
    n.contains("uhd") || n.contains("iris") || n.contains("hd graphics") || n == "intel(r) graphics" || n == "amd radeon(tm) graphics"
}

pub fn gpus() -> Vec<Gpu> {
    let mut out: Vec<Gpu> = vec![];
    let Some(root) = hklm(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}") else { return out };
    let maps = card_maps();
    for sub in root.enum_keys().flatten().filter(|n| n.len() == 4) {
        let Ok(k) = root.open_subkey(&sub) else { continue };
        let s = |n: &str| k.get_value::<String, _>(n).ok();
        // Real PCI cards only: skips virtual and remote display adapters.
        let (Some(name), Some(hw)) = (s("DriverDesc"), s("MatchingDeviceId")) else { continue };
        if !hw.to_lowercase().starts_with("pci") || out.iter().any(|g| g.name == name) { continue; }
        out.push(Gpu {
            bar: maps.get(&sub).map(|b| *b > 256 << 20), integrated: integrated(&name), name, driver_version: s("DriverVersion"),
            driver_date: s("DriverDate").and_then(|d| iso_date(&d)),
            vram_gb: k.get_value::<u64, _>("HardwareInformation.qwMemorySize").ok().filter(|b| *b > 0).map(|b| round1(b as f64 / GB)),
        });
    }
    out
}
/// The biggest piece of memory each graphics card shows to the processor, by the number of its driver key. 256 MB is the old limit.
fn card_maps() -> HashMap<String, u64> {
    let (filter, mut len, mut out) = (wide("{4d36e968-e325-11ce-bfc1-08002be10318}"), 0u32, HashMap::new());
    const PRESENT_IN_CLASS: u32 = 0x300;
    const IN_USE: u32 = 2;
    unsafe {
        if ffi::CM_Get_Device_ID_List_SizeW(&mut len, filter.as_ptr(), PRESENT_IN_CLASS) != 0 { return out; }
        let mut ids = vec![0u16; len as usize + 1];
        if ffi::CM_Get_Device_ID_ListW(filter.as_ptr(), ids.as_mut_ptr(), len, PRESENT_IN_CLASS) != 0 { return out; }
        for id in ids.split(|c| *c == 0).filter(|i| !i.is_empty()).map(String::from_utf16_lossy) {
            let Some(key) = hklm(&format!(r"SYSTEM\CurrentControlSet\Enum\{id}")).and_then(|k| k.get_value::<String, _>("Driver").ok()).and_then(|d| Some(d.rsplit_once('\\')?.1.to_string())) else { continue };
            let (mut dev, mut conf) = (0u32, 0usize);
            if ffi::CM_Locate_DevNodeW(&mut dev, wide(&id).as_ptr(), 0) != 0 || ffi::CM_Get_First_Log_Conf(&mut conf, dev, IN_USE) != 0 { continue; }
            let (mut at, mut most) = (conf, 0u64);
            loop {
                let (mut next, mut kind) = (0usize, 0u32);
                let more = ffi::CM_Get_Next_Res_Des(&mut next, at, 0, &mut kind, 0) == 0;
                if at != conf { ffi::CM_Free_Res_Des_Handle(at); }
                if !more { break; }
                let mut m = [0u64; 32]; // more than a record needs: two short numbers, first address, last address, more
                // 1 = memory, 7 = large memory
                if matches!(kind, 1 | 7) && ffi::CM_Get_Res_Des_Data(next, m.as_mut_ptr().cast(), 256, 0) == 0 && m[2] > m[1] { most = most.max(m[2] - m[1] + 1); }
                at = next;
            }
            ffi::CM_Free_Log_Conf_Handle(conf);
            if most > 0 { out.insert(key, most); }
        }
    }
    out
}
/// "8-24-2026" to "2026-08-24"
fn iso_date(us: &str) -> Option<String> {
    let p: Vec<u32> = us.split('-').map(str::parse).collect::<Result<_, _>>().ok()?;
    (p.len() == 3 && (1..=12).contains(&p[0]) && (1..=31).contains(&p[1])).then(|| format!("{:04}-{:02}-{:02}", p[2], p[0], p[1]))
}

fn ram_modules() -> Vec<RamModule> {
    const RSMB: u32 = 0x52534D42;
    unsafe {
        let size = ffi::GetSystemFirmwareTable(RSMB, 0, std::ptr::null_mut(), 0);
        let mut buf = vec![0u8; size as usize];
        if size == 0 || ffi::GetSystemFirmwareTable(RSMB, 0, buf.as_mut_ptr(), size) != size { return vec![]; }
        parse_smbios(&buf)
    }
}
/// Reads memory device records (type 17) from a raw SMBIOS blob with its 8-byte header. Damaged input gives fewer records, never a panic.
pub fn parse_smbios(b: &[u8]) -> Vec<RamModule> {
    let mut out = vec![];
    let mut t = b.get(8..).unwrap_or(&[]);
    while t.len() >= 4 {
        let (kind, len) = (t[0], t[1] as usize);
        if len < 4 || len > t.len() || kind == 127 { break; }
        let (rec, tail) = t.split_at(len);
        let Some(end) = tail.windows(2).position(|w| w == [0, 0]) else { break };
        let strings: Vec<_> = tail[..end].split(|c| *c == 0).map(|s| String::from_utf8_lossy(s).trim().to_string()).collect();
        t = &tail[end + 2..];
        let u16_at = |o: usize| rec.get(o..o + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]));
        let raw = u16_at(0x0C);
        if kind != 17 || raw == 0 || raw == 0xFFFF { continue; }
        let mb = match raw {
            0x7FFF => rec.get(0x1C..0x20).map_or(0.0, |x| (u32::from_le_bytes([x[0], x[1], x[2], x[3]]) & 0x7FFF_FFFF) as f64),
            r if r & 0x8000 != 0 => (r & 0x7FFF) as f64 / 1024.0,
            r => r as f64,
        };
        let speed = |v: u16| (v != 0 && v != 0xFFFF).then_some(v);
        out.push(RamModule {
            size_gb: round1(mb / 1024.0), rated_mts: speed(u16_at(0x15)), running_mts: speed(u16_at(0x20)),
            kind: match rec.get(0x12) { Some(0x18) => Some("DDR3"), Some(0x1A) => Some("DDR4"), Some(0x1E) => Some("LPDDR4"), Some(0x22) => Some("DDR5"), Some(0x23) => Some("LPDDR5"), _ => None },
            slot: rec.get(0x10).filter(|i| **i > 0).and_then(|i| strings.get(*i as usize - 1)).cloned(),
        });
    }
    out
}

fn memory() -> Memory {
    let mut m = ffi::MemoryStatusEx { length: size_of::<ffi::MemoryStatusEx>() as u32, ..Default::default() };
    unsafe { ffi::GlobalMemoryStatusEx(&mut m) };
    Memory { total_gb: round1(m.total as f64 / GB), free_gb: round1(m.avail as f64 / GB), load_percent: m.load }
}

pub fn displays() -> Vec<Display> {
    let mut out = vec![];
    unsafe {
        let device = || ffi::DisplayDevice { size: size_of::<ffi::DisplayDevice>() as u32, ..std::mem::zeroed() };
        for i in 0.. {
            let mut d = device();
            if ffi::EnumDisplayDevicesW(std::ptr::null(), i, &mut d, 0) == 0 { break; }
            if d.flags & 1 == 0 { continue; } // not part of the desktop
            let mut m = ffi::DevMode { size: size_of::<ffi::DevMode>() as u16, ..std::mem::zeroed() };
            if ffi::EnumDisplaySettingsW(d.name.as_ptr(), u32::MAX, &mut m) == 0 { continue; }
            let (width, height, hz) = (m.width, m.height, m.hz);
            let mut max_hz = hz;
            for mode in 0.. {
                if ffi::EnumDisplaySettingsW(d.name.as_ptr(), mode, &mut m) == 0 { break; }
                if m.width == width && m.height == height { max_hz = max_hz.max(m.hz); }
            }
            let mut mon = device();
            let named = ffi::EnumDisplayDevicesW(d.name.as_ptr(), 0, &mut mon, 0) != 0;
            let vrr = crate::nvidia::variable_refresh(&text(&d.name)).and_then(|(can, on)| can.then_some(on));
            out.push(Display { card: text(&d.text), vrr, name: if named { text(&mon.text) } else { "Ekran".into() }, width, height, hz, max_hz, primary: d.flags & 4 != 0 });
        }
    }
    out
}

/// Charge in percent, None on a desktop PC.
pub fn battery() -> Option<u8> { let mut st = ffi::PowerStatus::default(); (unsafe { ffi::GetSystemPowerStatus(&mut st) } != 0 && st.percent <= 100).then_some(st.percent) }
pub fn on_battery() -> bool { power().on_battery == Some(true) }
fn power() -> Power {
    let plan = ffi::active_plan();
    let cpu = plan.and_then(|g| unsafe {
        let (sub, max) = (ffi::Guid::parse("54533251-82be-4824-96c1-47b60b740d00")?, ffi::Guid::parse("bc5038f7-23e0-4960-96da-33abaf5935ec")?);
        let mut v = 0;
        (ffi::PowerReadACValueIndex(std::ptr::null_mut(), &g, &sub, &max, &mut v) == 0 && v <= 100).then_some(v)
    });
    let mut st = ffi::PowerStatus::default();
    let ok = unsafe { ffi::GetSystemPowerStatus(&mut st) } != 0;
    Power { plan_name: plan.and_then(|g| ffi::plan_name(&g)), plan_id: plan.map(|g| g.to_string()), cpu_max_percent: cpu, on_battery: (ok && st.ac != 255).then_some(st.ac == 0) }
}

fn windows() -> Windows {
    let dx = hkcu(r"Software\Microsoft\DirectX\UserGpuPreferences");
    let global: Option<String> = dx.as_ref().and_then(|k| k.get_value("DirectXUserGlobalSettings").ok());
    let on_off = |v: Option<u32>, on, off| v.and_then(|v| if v == on { Some(true) } else if v == off { Some(false) } else { None });
    Windows {
        game_mode: dword(hkcu(r"Software\Microsoft\GameBar"), "AutoGameModeEnabled") != Some(0), // missing = Windows default = on
        hags: on_off(dword(hklm(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers"), "HwSchMode"), 2, 1).or_else(crate::live::hags),
        vrr: global.as_ref().and_then(|g| g.split(';').find_map(|p| p.strip_prefix("VRROptimizeEnable=").map(|v| v == "1"))).or(Some(crate::live::vrr())),
        windowed_optimizations: global.and_then(|g| g.split(';').find_map(|p| p.strip_prefix("SwapEffectUpgradeEnable=").map(|v| v == "1"))).or_else(|| Some(crate::live::windowed())),
        background_recording: dword(hkcu(r"Software\Microsoft\Windows\CurrentVersion\GameDVR"), "HistoricalCaptureEnabled") == Some(1),
        memory_integrity: on_off(dword(hklm(r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity"), "Enabled"), 1, 0).or_else(crate::live::memory_integrity),
        gpu_preference_count: dx.map_or(0, |k| k.enum_values().flatten().filter(|(n, v)| n != "DirectXUserGlobalSettings" && v.to_string().contains("GpuPreference=2")).count()),
    }
}

pub fn drives() -> Vec<Drive> {
    let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let mask = unsafe { ffi::GetLogicalDrives() };
    (0..26u8).filter(|i| mask >> i & 1 == 1).filter_map(|i| unsafe {
        let name = format!("{}:", (b'A' + i) as char);
        let root = wide(&format!("{name}\\"));
        let (mut user, mut total, mut free) = (0, 0, 0);
        if ffi::GetDriveTypeW(root.as_ptr()) != 3 || ffi::GetDiskFreeSpaceExW(root.as_ptr(), &mut user, &mut total, &mut free) == 0 { return None; }
        Some(Drive { system: name.eq_ignore_ascii_case(&sys), name, total_gb: (total as f64 / GB).round(), free_gb: (user as f64 / GB).round() })
    }).collect()
}

fn startup() -> Vec<StartupItem> { crate::startup::list(&crate::sys::Real::default()).into_iter().map(|i| StartupItem { name: i.name, enabled: i.on }).collect() }

fn recorder(process: &str) -> Option<&'static str> {
    Some(match process.to_lowercase().as_str() {
        "medal" => "Medal", "obs64" | "obs32" => "OBS Studio", "streamlabs obs" | "streamlabs desktop" => "Streamlabs",
        "nvidia overlay" => "NVIDIA Overlay", "gamebar" => "Xbox Game Bar", "discord" => "Discord",
        "gameoverlayui" | "gameoverlayui64" => "Steam Overlay", "overwolf" => "Overwolf", "rtss" => "RivaTuner",
        "xsplit.core" => "XSplit", "outplayed" => "Outplayed", "amdrsserv" => "AMD ReLive",
        _ => return None,
    })
}

/// All processes grouped by name, biggest first. Uses the private working set, the same number Task Manager shows.
fn processes() -> Vec<ProcessGroup> {
    let mut map: HashMap<String, (u32, u64)> = HashMap::new();
    for p in crate::procs::list() {
        let n = if p.name.to_lowercase().ends_with(".exe") { p.name[..p.name.len() - 4].to_string() } else { p.name };
        let e = map.entry(n).or_default();
        *e = (e.0 + 1, e.1 + p.private);
    }
    let mut v: Vec<_> = map.into_iter().map(|(name, (count, b))| ProcessGroup { name, count, mb: (b as f64 / 1048576.0).round() }).collect();
    v.sort_by(|a, b| b.mb.total_cmp(&a.mb));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device(size: u16) -> Vec<u8> {
        let mut d = vec![0u8; 0x22];
        d[0] = 17; d[1] = 0x22; d[0x10] = 1; d[0x12] = 0x22;
        d[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
        d[0x15..0x17].copy_from_slice(&5600u16.to_le_bytes());
        d[0x20..0x22].copy_from_slice(&4800u16.to_le_bytes());
        d.extend(b"DIMM0\0\0");
        d
    }
    #[test]
    fn smbios_reads_modules_and_survives_damage() {
        let blob = [vec![0; 8], device(16384), device(0), vec![127, 4, 0, 0, 0, 0]].concat();
        assert_eq!(parse_smbios(&blob), [RamModule { size_gb: 16.0, rated_mts: Some(5600), running_mts: Some(4800), kind: Some("DDR5"), slot: Some("DIMM0".into()) }]);
        for n in 0..blob.len() { parse_smbios(&blob[..n]); }
    }
    #[test]
    fn dates_and_guids() {
        assert_eq!(iso_date("8-24-2026").as_deref(), Some("2026-08-24"));
        assert_eq!(iso_date("garbage"), None);
        let g = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
        assert_eq!(ffi::Guid::parse(g).unwrap().to_string(), g);
    }
}
