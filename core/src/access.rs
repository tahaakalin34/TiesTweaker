//! Reading frame times normally needs an admin prompt for every recording. Windows has a group for exactly this,
//! "Performance Log Users": a member may record performance events but is no administrator. Joining and leaving it happens in the admin helper.
use crate::lang::{tf, tr};
use crate::ffi::wide;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree, HANDLE},
    NetworkManagement::NetManagement::{NetApiBufferFree, NetLocalGroupAddMembers, NetLocalGroupDelMembers, NetLocalGroupGetMembers, LOCALGROUP_MEMBERS_INFO_0},
    Security::{Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW}, CheckTokenMembership, EqualSid, GetTokenInformation, LookupAccountSidW, SidTypeUser, TokenUser, PSID, TOKEN_QUERY, TOKEN_USER},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

const GROUP: &str = "S-1-5-32-559";
const ADMINS: &str = "S-1-5-32-544";

struct Sid(PSID);
impl Sid { fn parse(s: &str) -> Option<Sid> { let mut p = null_mut(); (unsafe { ConvertStringSidToSidW(wide(s).as_ptr(), &mut p) } != 0 && !p.is_null()).then_some(Sid(p)) } }
impl Drop for Sid { fn drop(&mut self) { unsafe { LocalFree(self.0); } } }

/// Name and kind of an account. The group is called something else in every language.
fn account(s: &Sid) -> Option<(String, i32)> {
    let (mut name, mut dom, mut n, mut d, mut kind) = ([0u16; 256], [0u16; 256], 256, 256, 0);
    (unsafe { LookupAccountSidW(null(), s.0, name.as_mut_ptr(), &mut n, dom.as_mut_ptr(), &mut d, &mut kind) } != 0).then(|| (String::from_utf16_lossy(&name[..n as usize]), kind))
}
fn holds(group: &str) -> bool { let mut yes = 0; Sid::parse(group).is_some_and(|s| unsafe { CheckTokenMembership(null_mut(), s.0, &mut yes) } != 0 && yes != 0) }
/// This run of the program may record right now.
pub fn ready() -> bool { holds(GROUP) || holds(ADMINS) }

/// The signed-in user, as text.
pub fn me() -> Option<String> {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 { return None; }
        let (mut buf, mut got) = ([0u64; 64], 0);
        let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), 512, &mut got) != 0;
        CloseHandle(token);
        let mut p = null_mut();
        if !ok || ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut p) == 0 { return None; }
        let len = (0..).take_while(|i| *p.add(*i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        LocalFree(p.cast());
        Some(s)
    }
}
/// On the group's list. Counts for programs only after the next sign-in.
pub fn listed(user: &str) -> bool {
    let (Some(u), Some((name, _))) = (Sid::parse(user), Sid::parse(GROUP).and_then(|g| account(&g))) else { return false };
    unsafe {
        let (mut buf, mut n, mut total) = (null_mut::<u8>(), 0, 0);
        let st = NetLocalGroupGetMembers(null(), wide(&name).as_ptr(), 0, &mut buf, u32::MAX, &mut n, &mut total, null_mut());
        let yes = st == 0 && !buf.is_null() && std::slice::from_raw_parts(buf.cast::<LOCALGROUP_MEMBERS_INFO_0>(), n as usize).iter().any(|m| EqualSid(m.lgrmi0_sid, u.0) != 0);
        if !buf.is_null() { NetApiBufferFree(buf.cast()); }
        yes
    }
}

/// Admin side. Accepts a person's account and this one group, nothing else.
pub fn change(user: &str, join: bool) -> Result<(), String> {
    let bad = || tr("Geçersiz istek").to_string();
    if user.len() > 100 || !user.starts_with("S-1-") || !user[4..].chars().all(|c| c.is_ascii_digit() || c == '-') { return Err(bad()); }
    let sid = Sid::parse(user).ok_or_else(bad)?;
    if account(&sid).ok_or_else(bad)?.1 != SidTypeUser { return Err(bad()); }
    let group = Sid::parse(GROUP).and_then(|g| account(&g)).ok_or(tr("Windows grubu bulunamadı"))?.0;
    let m = LOCALGROUP_MEMBERS_INFO_0 { lgrmi0_sid: sid.0 };
    let p = (&m as *const LOCALGROUP_MEMBERS_INFO_0).cast();
    const ALREADY: u32 = 1378; const NOT_IN: u32 = 1377;
    match unsafe { if join { NetLocalGroupAddMembers(null(), wide(&group).as_ptr(), 0, p, 1) } else { NetLocalGroupDelMembers(null(), wide(&group).as_ptr(), 0, p, 1) } } {
        0 => Ok(()), ALREADY if join => Ok(()), NOT_IN if !join => Ok(()), e => Err(tf("Windows hatası {0}", &[&e])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_the_user_and_the_group() {
        let me = me().unwrap();
        assert!(me.starts_with("S-1-") && account(&Sid::parse(&me).unwrap()).unwrap().1 == SidTypeUser);
        println!("group {:?}, listed {}, ready {}", account(&Sid::parse(GROUP).unwrap()), listed(&me), ready());
    }
    #[test]
    fn refuses_anything_but_a_person() { for bad in ["", "S-1-", "S-1-5-32-544", "Everyone", "S-1-1-0", "S-1-5-18; x", "S-1-5-32-559"] { assert!(change(bad, true).is_err(), "{bad}"); } }
}
