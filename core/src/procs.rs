//! Running programs. Reads the system-wide list only: no handle to any process is ever opened, so games are not touched.
use crate::ffi;

pub struct Proc {
    pub pid: u32, pub parent: u32, pub name: String, pub private: u64,
    /// 0 = Windows' own services, which run outside every signed-in user.
    pub session: u32,
    /// Bytes written to files so far.
    pub written: u64,
    /// Processor time used so far, in 100 ns steps.
    pub cpu: u64,
}

pub fn list() -> Vec<Proc> {
    const LEN_MISMATCH: i32 = 0xC0000004u32 as i32;
    let (mut buf, mut need) = (vec![0u64; 1 << 16], 0u32); // u64 keeps the records aligned
    loop {
        let st = unsafe { ffi::NtQuerySystemInformation(5, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut need) };
        if st == 0 { break; }
        if st != LEN_MISMATCH || buf.len() > 1 << 23 { return vec![]; }
        buf = vec![0; (need as usize / 8 + 8192).max(buf.len() * 2)];
    }
    let (mut out, mut at) = (vec![], 0usize);
    let base = buf.as_ptr().cast::<u8>();
    // Offsets of the 64-bit SYSTEM_PROCESS_INFORMATION record.
    while at + 0x100 <= buf.len() * 8 {
        unsafe {
            let p = base.add(at);
            let (next, private, pid) = (p.cast::<u32>().read() as usize, p.add(8).cast::<u64>().read(), p.add(0x50).cast::<u64>().read() as u32);
            let (len, name) = (p.add(0x38).cast::<u16>().read() as usize / 2, p.add(0x40).cast::<*const u16>().read());
            if !name.is_null() && len > 0 { out.push(Proc { pid, parent: p.add(0x58).cast::<u64>().read() as u32, session: p.add(0x64).cast::<u32>().read(), written: p.add(0xF0).cast::<u64>().read(), cpu: p.add(0x28).cast::<u64>().read() + p.add(0x30).cast::<u64>().read(), name: String::from_utf16_lossy(std::slice::from_raw_parts(name, len)), private }); }
            if next == 0 { break; }
            at += next;
        }
    }
    out
}

/// `C:\...\game.exe` of a process, from its id alone.
pub struct Paths { drives: Vec<(String, String)> }
impl Paths {
    pub fn new() -> Self {
        let mask = unsafe { ffi::GetLogicalDrives() };
        let drives = (0..26u8).filter(|i| mask >> i & 1 == 1).filter_map(|i| {
            let (dos, mut buf) = (format!("{}:", (b'A' + i) as char), [0u16; 512]);
            let n = unsafe { ffi::QueryDosDeviceW(ffi::wide(&dos).as_ptr(), buf.as_mut_ptr(), 512) };
            (n > 0).then(|| (ffi::text(&buf) + "\\", dos + "\\"))
        }).collect();
        Paths { drives }
    }
    pub fn of(&self, pid: u32) -> Option<String> {
        let mut buf = [0u16; 1024];
        let mut q = ffi::ProcessIdInfo { pid: pid as usize, len: 0, max: 2048, name: buf.as_mut_ptr() };
        if unsafe { ffi::NtQuerySystemInformation(88, (&mut q as *mut ffi::ProcessIdInfo).cast(), std::mem::size_of::<ffi::ProcessIdInfo>() as u32, std::ptr::null_mut()) } != 0 { return None; }
        let nt = String::from_utf16_lossy(&buf[..(q.len as usize / 2).min(1024)]);
        self.drives.iter().find_map(|(dev, dos)| nt.strip_prefix(dev.as_str()).map(|rest| format!("{dos}{rest}")))
    }
}
impl Default for Paths { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    #[test]
    fn finds_itself() {
        let me = std::env::current_exe().unwrap().to_string_lossy().to_lowercase();
        assert!(super::list().iter().any(|p| p.pid == std::process::id()));
        assert_eq!(super::Paths::new().of(std::process::id()).unwrap().to_lowercase(), me);
    }
}
