//! The few Win32 calls we need, declared by hand to keep the dependency list short.
#![allow(clippy::upper_case_acronyms)]
use std::ffi::c_void;

pub type Ptr = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

impl Guid {
    pub fn parse(s: &str) -> Option<Guid> {
        let h: String = s.chars().filter(|c| *c != '-').collect();
        if h.len() != 32 || !h.is_ascii() { return None; }
        let mut tail = [0u8; 8];
        for (i, b) in tail.iter_mut().enumerate() { *b = u8::from_str_radix(&h[16 + i * 2..18 + i * 2], 16).ok()?; }
        Some(Guid(u32::from_str_radix(&h[..8], 16).ok()?, u16::from_str_radix(&h[8..12], 16).ok()?, u16::from_str_radix(&h[12..16], 16).ok()?, tail))
    }
}
impl std::fmt::Display for Guid {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let t = self.3;
        write!(f, "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-", self.0, self.1, self.2, t[0], t[1])?;
        t[2..].iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

#[repr(C)]
#[derive(Default)]
pub struct MemoryStatusEx { pub length: u32, pub load: u32, pub total: u64, pub avail: u64, pub rest: [u64; 5] }

#[repr(C)]
#[derive(Default)]
pub struct PowerStatus { pub ac: u8, pub flag: u8, pub percent: u8, pub saver: u8, pub life: i32, pub full: i32 }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DisplayDevice { pub size: u32, pub name: [u16; 32], pub text: [u16; 128], pub flags: u32, pub id: [u16; 128], pub key: [u16; 128] }

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DevMode {
    pub device: [u16; 32], pub spec: u16, pub driver: u16, pub size: u16, pub extra: u16, pub fields: u32,
    pub union1: [u8; 16], pub color: [i16; 5], pub form: [u16; 32], pub log_pixels: u16,
    pub bpp: u32, pub width: u32, pub height: u32, pub flags: u32, pub hz: u32, pub rest: [u32; 8],
}
const _: () = assert!(std::mem::size_of::<DevMode>() == 220 && std::mem::size_of::<DisplayDevice>() == 840);

/// Question and answer for "which file is process N", asked without opening the process.
#[repr(C)]
pub struct ProcessIdInfo { pub pid: usize, pub len: u16, pub max: u16, pub name: *mut u16 }

#[link(name = "kernel32")]
extern "system" {
    pub fn GlobalMemoryStatusEx(m: *mut MemoryStatusEx) -> i32;
    pub fn GetSystemPowerStatus(p: *mut PowerStatus) -> i32;
    pub fn GetSystemFirmwareTable(provider: u32, table: u32, buf: *mut u8, size: u32) -> u32;
    pub fn LocalFree(p: Ptr) -> Ptr;
    pub fn GetLogicalDrives() -> u32;
    pub fn LoadLibraryExW(name: *const u16, none: Ptr, flags: u32) -> Ptr;
    pub fn GetProcAddress(lib: Ptr, name: *const u8) -> *const c_void;
    pub fn QueryDosDeviceW(name: *const u16, out: *mut u16, max: u32) -> u32;
    pub fn GetDriveTypeW(root: *const u16) -> u32;
    pub fn GetDiskFreeSpaceExW(root: *const u16, user: *mut u64, total: *mut u64, free: *mut u64) -> i32;
}
#[link(name = "ntdll")]
extern "system" {
    pub fn NtSetTimerResolution(want: u32, set: u8, now: *mut u32) -> i32;
    pub fn NtQuerySystemInformation(class: u32, buf: *mut u8, len: u32, needed: *mut u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    pub fn EnumDisplayDevicesW(dev: *const u16, i: u32, out: *mut DisplayDevice, flags: u32) -> i32;
    pub fn EnumDisplaySettingsW(dev: *const u16, mode: u32, out: *mut DevMode) -> i32;
    pub fn SystemParametersInfoW(action: u32, param: u32, data: Ptr, ini: u32) -> i32;
}
#[link(name = "powrprof")]
extern "system" {
    pub fn PowerGetActiveScheme(root: Ptr, out: *mut *mut Guid) -> u32;
    pub fn PowerSetActiveScheme(root: Ptr, scheme: *const Guid) -> u32;
    pub fn PowerReadFriendlyName(root: Ptr, scheme: *const Guid, sub: Ptr, setting: Ptr, buf: *mut u8, size: *mut u32) -> u32;
    pub fn PowerReadACValueIndex(root: Ptr, scheme: *const Guid, sub: *const Guid, setting: *const Guid, out: *mut u32) -> u32;
    pub fn PowerReadDCValueIndex(root: Ptr, scheme: *const Guid, sub: *const Guid, setting: *const Guid, out: *mut u32) -> u32;
    pub fn PowerWriteACValueIndex(root: Ptr, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: u32) -> u32;
    pub fn PowerWriteDCValueIndex(root: Ptr, scheme: *const Guid, sub: *const Guid, setting: *const Guid, value: u32) -> u32;
    #[cfg(test)]
    pub fn PowerDuplicateScheme(root: Ptr, from: *const Guid, to: *mut *mut Guid) -> u32;
    #[cfg(test)]
    pub fn PowerDeleteScheme(root: Ptr, scheme: *const Guid) -> u32;
}
#[link(name = "cfgmgr32")]
extern "system" {
    pub fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
    pub fn CM_Get_Device_ID_ListW(filter: *const u16, buf: *mut u16, len: u32, flags: u32) -> u32;
    pub fn CM_Locate_DevNodeW(dev: *mut u32, id: *const u16, flags: u32) -> u32;
    pub fn CM_Get_First_Log_Conf(conf: *mut usize, dev: u32, flags: u32) -> u32;
    pub fn CM_Free_Log_Conf_Handle(conf: usize) -> u32;
    pub fn CM_Get_Next_Res_Des(next: *mut usize, from: usize, kind: u32, found: *mut u32, flags: u32) -> u32;
    pub fn CM_Get_Res_Des_Data(res: usize, buf: Ptr, len: u32, flags: u32) -> u32;
    pub fn CM_Free_Res_Des_Handle(res: usize) -> u32;
}

pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
pub fn text(w: &[u16]) -> String { String::from_utf16_lossy(&w[..w.iter().position(|c| *c == 0).unwrap_or(w.len())]) }

pub fn active_plan() -> Option<Guid> {
    unsafe {
        let mut p = std::ptr::null_mut();
        if PowerGetActiveScheme(std::ptr::null_mut(), &mut p) != 0 || p.is_null() { return None; }
        let g = *p;
        LocalFree(p.cast());
        Some(g)
    }
}
/// None when the plan does not exist on this PC.
pub fn plan_name(g: &Guid) -> Option<String> {
    unsafe {
        let (n, mut size) = (std::ptr::null_mut(), 0u32);
        PowerReadFriendlyName(n, g, n, n, n.cast(), &mut size);
        if size < 2 { return None; }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        (PowerReadFriendlyName(n, g, n, n, buf.as_mut_ptr().cast(), &mut size) == 0).then(|| text(&buf))
    }
}

// ---------- graphics kernel: only used to read the temperature ----------
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct KmtAdapter { pub handle: u32, pub luid: [u32; 2], pub sources: u32, pub precise: i32 }
#[repr(C)]
pub struct KmtEnum { pub count: u32, pub list: *mut KmtAdapter }
#[repr(C)]
pub struct KmtQuery { pub adapter: u32, pub kind: i32, pub data: Ptr, pub size: u32 }
#[repr(C)]
#[derive(Default)]
pub struct KmtPerf { pub index: u32, pub rates: [u64; 5], pub fan: u32, pub power: u32, /** tenths of a degree */ pub temperature: u32, pub state: u8 }
#[repr(C)]
#[derive(Default)]
pub struct KmtCaps { pub index: u32, pub rates: [u64; 2], pub fan: u32, /** tenths of a degree */ pub hottest: u32, pub warning: u32 }
const _: () = assert!(std::mem::size_of::<KmtCaps>() == 40);
const _: () = assert!(std::mem::size_of::<KmtAdapter>() == 20 && std::mem::size_of::<KmtPerf>() == 64);
#[link(name = "gdi32")]
extern "system" {
    pub fn D3DKMTEnumAdapters2(e: *mut KmtEnum) -> i32;
    pub fn D3DKMTQueryAdapterInfo(q: *const KmtQuery) -> i32;
    pub fn D3DKMTCloseAdapter(a: *const u32) -> i32;
}
