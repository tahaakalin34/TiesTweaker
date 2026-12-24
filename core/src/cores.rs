//! Things held only while a game is open: which cores it may use, and a finer Windows clock. Both end with the game or with us.
use crate::lang::tr;
use crate::{ffi, hw, scan};
use std::{collections::HashMap, sync::OnceLock};
use windows_sys::Win32::{Foundation::CloseHandle, System::{SystemInformation::*, Threading::*}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Core { pub id: u32, /** higher = faster */ pub class: u8, /** cores with the same number share one cache */ pub cache: u8, pub index: u8 }

fn all() -> Vec<Core> {
    unsafe {
        let mut need = 0;
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut need, GetCurrentProcess(), 0);
        let mut buf = vec![0u64; need as usize / 8 + 1];
        if need == 0 || GetSystemCpuSetInformation(buf.as_mut_ptr().cast(), need, &mut need, GetCurrentProcess(), 0) == 0 { return vec![]; }
        let (mut out, mut at, base) = (vec![], 0usize, buf.as_ptr().cast::<u8>());
        while at < need as usize {
            let i = &*base.add(at).cast::<SYSTEM_CPU_SET_INFORMATION>();
            if i.Size == 0 { break; }
            let c = i.Anonymous.CpuSet;
            if i.Type == CpuSetInformation && c.Group == 0 { out.push(Core { id: c.Id, class: c.EfficiencyClass, cache: c.LastLevelCacheIndex, index: c.LogicalProcessorIndex }); }
            at += i.Size as usize;
        }
        out
    }
}
/// Size of the shared cache each core sits on.
fn caches() -> HashMap<u8, u32> {
    unsafe {
        let mut need = 0;
        GetLogicalProcessorInformationEx(RelationCache, std::ptr::null_mut(), &mut need);
        let mut buf = vec![0u64; need as usize / 8 + 1];
        if need == 0 || GetLogicalProcessorInformationEx(RelationCache, buf.as_mut_ptr().cast(), &mut need) == 0 { return HashMap::new(); }
        let (mut out, mut at, base) = (HashMap::new(), 0usize, buf.as_ptr().cast::<u8>());
        while at < need as usize {
            let i = &*base.add(at).cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
            if i.Size == 0 { break; }
            let c = &i.Anonymous.Cache;
            let mask = c.Anonymous.GroupMask;
            if c.Level == 3 && mask.Group == 0 { for n in (0..64u8).filter(|n| mask.Mask >> n & 1 == 1) { out.insert(n, c.CacheSize); } }
            at += i.Size as usize;
        }
        out
    }
}
/// The cores a game does best on, or nothing when they are all alike.
fn best(cores: &[Core], l3: &HashMap<u8, u32>, split_x3d: bool) -> Vec<u32> {
    let pick: Vec<u32> = if split_x3d {
        let top = l3.values().max().copied().unwrap_or(0);
        cores.iter().filter(|c| l3.get(&c.index) == Some(&top)).map(|c| c.id).collect()
    } else {
        let top = cores.iter().map(|c| c.class).max().unwrap_or(0);
        cores.iter().filter(|c| c.class == top).map(|c| c.id).collect()
    };
    if pick.len() >= 4 && pick.len() < cores.len() { pick } else { vec![] }
}
pub fn chosen() -> &'static [u32] {
    static ONCE: OnceLock<Vec<u32>> = OnceLock::new();
    ONCE.get_or_init(|| best(&all(), &caches(), hw::cpu(&scan::cpu_name().unwrap_or_default()).split_x3d))
}
/// For the page: "16 of 32", None when there is nothing to choose.
pub fn choice() -> Option<(usize, usize)> { (!chosen().is_empty()).then(|| (chosen().len(), all().len())) }

/// Tells Windows which cores the program should prefer. Nothing inside the program changes, and it forgets when it closes.
pub fn apply(pid: u32, on: bool) -> Result<(), String> {
    let ids: &[u32] = if on { chosen() } else { &[] };
    if on && ids.is_empty() { return Err(tr("Bu işlemcide çekirdeklerin hepsi aynı").into()); }
    unsafe {
        let h = OpenProcess(PROCESS_SET_LIMITED_INFORMATION, 0, pid);
        if h.is_null() { return Err(tr("Oyun buna izin vermedi").into()); }
        let ok = SetProcessDefaultCpuSets(h, if ids.is_empty() { std::ptr::null() } else { ids.as_ptr() }, ids.len() as u32) != 0;
        CloseHandle(h);
        if ok { Ok(()) } else { Err(tr("Windows çekirdek seçimini kabul etmedi").into()) }
    }
}
/// Windows' fine counter, the one PresentMon writes next to every frame.
pub fn ticks() -> i64 { let mut t = 0; unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut t); } t }

#[cfg(test)]
fn applied(pid: u32) -> usize {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let mut n = 0;
        GetProcessDefaultCpuSets(h, std::ptr::null_mut(), 0, &mut n);
        CloseHandle(h);
        n as usize
    }
}

/// Holds Windows' clock at half a millisecond, or lets it go. Answers with the step in use, in milliseconds.
pub fn fine_clock(on: bool) -> f64 {
    unsafe {
        if on {
            // Without this Windows ignores the wish of a program whose windows are not in sight.
            let mut s = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: 4, StateMask: 0 };
            SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, (&mut s as *mut PROCESS_POWER_THROTTLING_STATE).cast(), size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32);
        }
        let mut now = 0u32;
        ffi::NtSetTimerResolution(5000, on as u8, &mut now);
        now as f64 / 10_000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn c(id: u32, class: u8, cache: u8) -> Core { Core { id, class, cache, index: id as u8 } }
    #[test]
    fn picks_fast_cores_or_the_big_cache() {
        let hybrid: Vec<Core> = (0..8).map(|i| c(i, 1, 0)).chain((8..16).map(|i| c(i, 0, 0))).collect();
        assert_eq!(best(&hybrid, &HashMap::new(), false), (0..8).collect::<Vec<_>>());
        let x3d: Vec<Core> = (0..16).map(|i| c(i, 0, (i / 8) as u8)).collect();
        let l3 = (0..16u8).map(|i| (i, if i < 8 { 96 } else { 32 })).collect();
        assert_eq!(best(&x3d, &l3, true), (0..8).collect::<Vec<_>>());
        assert!(best(&x3d, &l3, false).is_empty() && best(&[], &HashMap::new(), false).is_empty());
    }
    /// On a program of our own, never on a game.
    #[test]
    fn windows_takes_the_choice() {
        use std::os::windows::process::CommandExt;
        let mut p = std::process::Command::new("ping.exe").args(["-n", "20", "127.0.0.1"]).creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).spawn().unwrap();
        let r = apply(p.id(), true);
        let n = applied(p.id());
        let _ = apply(p.id(), false);
        let after = applied(p.id());
        p.kill().unwrap();
        if chosen().is_empty() { assert!(r.is_err()); } else { assert_eq!((r, n), (Ok(()), chosen().len())); }
        assert_eq!(after, 0);
    }
    #[test]
    fn clock_gets_finer() { let v = fine_clock(true); fine_clock(false); assert!(v > 0.0 && v <= 1.0, "{v}"); }
}
