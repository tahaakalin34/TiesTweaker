//! Single values inside a Windows power plan, for example "sleep USB ports". Reads and writes one plan's copy of a value.
use crate::lang::{tf, tr};
use crate::ffi::{self, Guid, Ptr};
use std::ptr::null_mut;

pub const PROCESSOR: &str = "54533251-82be-4824-96c1-47b60b740d00";
fn ids(sub: &str, setting: &str) -> Option<(Guid, Guid)> { Some((Guid::parse(sub)?, Guid::parse(setting)?)) }

/// None = this Windows or this processor has no such setting.
pub fn read(plan: &str, sub: &str, setting: &str, plugged: bool) -> Option<u32> {
    let ((s, x), p, mut v) = (ids(sub, setting)?, Guid::parse(plan)?, 0u32);
    let ask = if plugged { ffi::PowerReadACValueIndex } else { ffi::PowerReadDCValueIndex };
    (unsafe { ask(null_mut(), &p, &s, &x, &mut v) } == 0).then_some(v)
}
pub fn write(plan: &str, sub: &str, setting: &str, plugged: bool, v: u32) -> Result<(), String> {
    let ((s, x), p) = (ids(sub, setting).ok_or(tr("Geçersiz güç ayarı"))?, Guid::parse(plan).ok_or(tr("Geçersiz güç planı"))?);
    let put = if plugged { ffi::PowerWriteACValueIndex } else { ffi::PowerWriteDCValueIndex };
    match unsafe { put(null_mut(), &p, &s, &x, v) } {
        0 => {}
        5 => return Err(tr("Windows bu güç ayarını yönetici izni olmadan değiştirtmiyor").into()),
        e => return Err(tf("Güç ayarı yazılamadı ({0})", &[&e])),
    }
    // Values of the plan in use only count once the plan is set again.
    if ffi::active_plan() == Some(p) && unsafe { ffi::PowerSetActiveScheme(null_mut(), &p) } != 0 { return Err(tr("Güç planı yenilenemedi").into()); }
    Ok(())
}
pub fn active() -> Option<String> { ffi::active_plan().map(|g| g.to_string()) }

/// How fast the processor runs right now, in MHz, averaged over all cores for a moment. The number Task Manager shows.
pub fn speed() -> Option<f64> {
    use windows_sys::Win32::System::Performance::*;
    unsafe {
        let (mut q, mut perf, mut base): (Ptr, Ptr, Ptr) = (null_mut(), null_mut(), null_mut());
        if PdhOpenQueryW(std::ptr::null(), 0, (&mut q as *mut Ptr).cast()) != 0 { return None; }
        let add = |name: &str, c: &mut Ptr| PdhAddEnglishCounterW(q as _, ffi::wide(name).as_ptr(), 0, (c as *mut Ptr).cast()) == 0;
        let get = |c: Ptr| { let mut v: PDH_FMT_COUNTERVALUE = std::mem::zeroed(); (PdhGetFormattedCounterValue(c as _, PDH_FMT_DOUBLE | 0x8000, null_mut(), &mut v) == 0).then(|| v.Anonymous.doubleValue) };
        let ok = add(r"\Processor Information(_Total)\% Processor Performance", &mut perf) && add(r"\Processor Information(_Total)\Processor Frequency", &mut base);
        let out = if ok && PdhCollectQueryData(q as _) == 0 {
            std::thread::sleep(std::time::Duration::from_millis(400));
            if PdhCollectQueryData(q as _) == 0 { get(perf).zip(get(base)).map(|(p, b)| p / 100.0 * b) } else { None }
        } else { None };
        PdhCloseQuery(q as _);
        out.filter(|v| *v > 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// On a copy of the plan that is never switched on, so the running PC is not affected.
    #[test]
    fn windows_takes_new_values_in_a_spare_plan() {
        let (now, mut spare) = (ffi::active_plan().unwrap(), null_mut::<Guid>());
        assert_eq!(unsafe { ffi::PowerDuplicateScheme(null_mut(), &now, &mut spare) }, 0);
        let g = unsafe { *spare };
        unsafe { ffi::LocalFree(spare.cast()) };
        let plan = g.to_string();
        let result = std::panic::catch_unwind(|| {
            for (sub, set, v) in [(PROCESSOR, "75b0ae3f-bce0-45a7-8c89-c9611c25e100", 3500), (PROCESSOR, "0cc5b647-c1df-4637-891a-dec35c318583", 100), ("2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226", 0), ("501a4d13-42af-4429-9fd1-a8218c268e20", "ee12f906-d277-404b-b6da-e5fa1a576df5", 0)] {
                for plugged in [true, false] {
                    let old = read(&plan, sub, set, plugged).expect(set);
                    write(&plan, sub, set, plugged, v).unwrap();
                    assert_eq!(read(&plan, sub, set, plugged), Some(v), "{set}");
                    write(&plan, sub, set, plugged, old).unwrap();
                    assert_eq!(read(&plan, sub, set, plugged), Some(old));
                }
            }
            assert_eq!(read(&plan, PROCESSOR, PROCESSOR, true), None);
        });
        unsafe { ffi::PowerDeleteScheme(null_mut(), &g) };
        result.unwrap();
        assert!(ffi::active_plan() == Some(now) && ffi::plan_name(&g).is_none());
    }
    #[test]
    fn speed_is_plausible() { let v = speed().unwrap(); assert!((200.0..9000.0).contains(&v), "{v}"); }
}
