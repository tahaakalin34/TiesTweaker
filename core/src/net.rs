//! Lag finder: is the delay between you and the modem, or beyond it? Only sends small echo requests; the load test
//! downloads and uploads through Cloudflare's public speed server and says so first.
use crate::lang::{tf, tr};
use crate::procs::{self, Paths};
use serde::Serialize;
use std::{collections::{HashMap, HashSet}, net::{Ipv4Addr, TcpStream, ToSocketAddrs}, os::windows::process::CommandExt, path::Path, process::Command, sync::atomic::{AtomicBool, Ordering}, time::{Duration, Instant}};
use windows_sys::{core::GUID, Win32::{
    Foundation::HANDLE,
    NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp, WiFi::*},
    Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_IN},
}};

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Adapter { pub name: String, pub wifi: bool, pub mbps: u64, pub gateway: Option<Ipv4Addr>, pub dns: Vec<Ipv4Addr>, #[serde(skip)] pub index: u32 }

/// The connection Windows uses for the internet.
pub fn adapter() -> Option<Adapter> {
    unsafe fn ip(a: *const SOCKADDR_IN) -> Option<Ipv4Addr> { (!a.is_null() && (*a).sin_family == AF_INET).then(|| Ipv4Addr::from((*a).sin_addr.S_un.S_addr.to_ne_bytes())) }
    let (mut size, mut buf) = (32_768u32, vec![0u64; 4096]);
    unsafe {
        let mut r;
        loop {
            r = GetAdaptersAddresses(AF_INET as u32, GAA_FLAG_INCLUDE_GATEWAYS, std::ptr::null(), buf.as_mut_ptr().cast(), &mut size);
            if r != 111 || buf.len() > 1 << 20 { break; }
            buf = vec![0; size as usize / 8 + 512]; size = buf.len() as u32 * 8;
        }
        if r != 0 { return None; }
        let (mut p, mut best): (*const IP_ADAPTER_ADDRESSES_LH, Option<(u32, Adapter)>) = (buf.as_ptr().cast(), None);
        while let Some(a) = p.as_ref() {
            p = a.Next;
            let gateway = a.FirstGatewayAddress.as_ref().and_then(|g| ip(g.Address.lpSockaddr.cast()));
            if a.OperStatus != IfOperStatusUp || gateway.is_none() || best.as_ref().is_some_and(|b| b.0 <= a.Ipv4Metric) { continue; }
            let (mut dns, mut d) = (vec![], a.FirstDnsServerAddress);
            while let Some(x) = d.as_ref() { dns.extend(ip(x.Address.lpSockaddr.cast())); d = x.Next; }
            let mut n = 0; while *a.Description.add(n) != 0 { n += 1; }
            best = Some((a.Ipv4Metric, Adapter { name: String::from_utf16_lossy(std::slice::from_raw_parts(a.Description, n)), wifi: a.IfType == 71, mbps: a.ReceiveLinkSpeed / 1_000_000, gateway, dns, index: a.Anonymous1.Anonymous.IfIndex }));
        }
        best.map(|b| b.1)
    }
}

/// One echo request. None = no answer in time.
pub fn ping(ip: Ipv4Addr, timeout: u32) -> Option<f64> {
    struct H(HANDLE); impl Drop for H { fn drop(&mut self) { unsafe { IcmpCloseHandle(self.0) }; } }
    unsafe {
        let h = H(IcmpCreateFile());
        if h.0 as isize == -1 { return None; }
        let (data, mut reply) = ([0x54u8; 32], [0u64; 32]);
        let t = Instant::now();
        let n = IcmpSendEcho(h.0, u32::from_ne_bytes(ip.octets()), data.as_ptr().cast(), 32, std::ptr::null(), reply.as_mut_ptr().cast(), 256, timeout);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let r = &*reply.as_ptr().cast::<ICMP_ECHO_REPLY>();
        (n > 0 && r.Status == 0).then_some(ms)
    }
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line { pub sent: usize, pub lost: usize, pub median: f64, pub worst: f64, /** average step between neighbouring answers */ pub jitter: f64, pub graph: Vec<Option<f64>> }

pub fn line(graph: Vec<Option<f64>>) -> Line {
    let got: Vec<f64> = graph.iter().flatten().copied().collect();
    let mut s = got.clone(); s.sort_by(f64::total_cmp);
    let at = |q: f64| s.get(((s.len() as f64 - 1.0) * q).round().max(0.0) as usize).copied().unwrap_or(0.0);
    let jitter = if got.len() > 1 { got.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (got.len() - 1) as f64 } else { 0.0 };
    Line { sent: graph.len(), lost: graph.len() - got.len(), median: at(0.5), worst: at(1.0), jitter, graph }
}
/// Told how far a measurement is, 0 to 1.
pub type Tick<'a> = &'a (dyn Fn(f64) + Sync);
/// Steady echo requests until `stop`, or `count` of them.
fn beat(ip: Ipv4Addr, count: usize, gap: u64, stop: Option<&AtomicBool>, tick: Tick) -> Line {
    let mut out = vec![];
    while out.len() < count && !stop.is_some_and(|s| s.load(Ordering::Relaxed)) {
        let t = Instant::now();
        out.push(ping(ip, 1000));
        tick(out.len() as f64 / count as f64);
        std::thread::sleep(Duration::from_millis(gap).saturating_sub(t.elapsed()));
    }
    line(out)
}

const OUTSIDE: Ipv4Addr = Ipv4Addr::new(1, 1, 1, 1);

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Idle { pub adapter: Option<Adapter>, pub home: Option<Line>, pub outside: Line }
/// About five seconds, next to no data.
pub fn idle(tick: Tick) -> Idle {
    let adapter = adapter();
    let (home, outside) = std::thread::scope(|s| {
        let gw = adapter.as_ref().and_then(|a| a.gateway);
        let h = s.spawn(move || gw.map(|g| beat(g, 40, 120, None, &|_| {})));
        let o = beat(OUTSIDE, 40, 120, None, tick);
        (h.join().ok().flatten(), o)
    });
    // Some modems never answer echo requests; that says nothing about the line.
    Idle { adapter, home: home.filter(|h| h.lost < h.sent), outside }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Load { pub mbps: f64, pub used_mb: f64, pub ping: Line }
/// Fills the line for a few seconds and watches the ping meanwhile. `scratch` holds the file that is uploaded.
/// `quick`: only long enough to tell the speed, at most 100 MB for both directions together.
pub fn load(up: bool, quick: bool, scratch: &Path, tick: Tick) -> Result<Load, String> {
    // The server answers only to certain sizes (10, 25 and 50 MB), anything else is refused.
    let (most, lanes, each_down, each_up) = if quick { (4u64, if up { 4 } else { 3 }, 25_000_000u64, 6usize) } else { (7, 4, 50_000_000, 12) };
    let curl = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into()) + r"\System32\curl.exe";
    let file = scratch.join("upload.tmp");
    if up { std::fs::create_dir_all(scratch).and_then(|_| std::fs::write(&file, vec![0x5Au8; each_up * 1_000_000])).map_err(|e| e.to_string())?; }
    let data = format!("@{}", file.display());
    let stop = AtomicBool::new(false);
    let start = Instant::now();
    let (limit, from) = (most.to_string(), format!("https://speed.cloudflare.com/__down?bytes={each_down}"));
    let (sent, ping) = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..lanes).map(|_| {
            let mut c = Command::new(&curl);
            c.args(["-s", "-o", "NUL", "--connect-timeout", "4", "--max-time", &limit, "--proto", "=https", "-A", "TiesTweaker"]).creation_flags(0x0800_0000);
            if up { c.args(["-w", "%{size_upload} %{time_pretransfer} %{time_total}", "-H", "Content-Type: application/octet-stream", "--data-binary", &data, "https://speed.cloudflare.com/__up"]); }
            else { c.args(["-w", "%{size_download} %{time_starttransfer} %{time_total}", &from]); }
            s.spawn(move || { let at = start.elapsed().as_secs_f64(); c.output().ok().and_then(|o| part(&String::from_utf8_lossy(&o.stdout), at)) })
        }).collect();
        let p = s.spawn(|| { std::thread::sleep(Duration::from_millis(500)); beat(OUTSIDE, 200, 100, Some(&stop), &|_| tick((start.elapsed().as_secs_f64() / most as f64).min(0.98))) });
        let sent: Vec<(f64, f64, f64)> = jobs.into_iter().filter_map(|j| j.join().ok().flatten()).collect();
        stop.store(true, Ordering::Relaxed);
        tick(1.0);
        (sent, p.join().unwrap_or_default())
    });
    let _ = std::fs::remove_file(&file);
    let (bytes, mbps) = speed(&sent);
    if bytes < 50_000.0 { return Err(tr("Hız sunucusuna ulaşılamadı").into()); }
    Ok(Load { mbps, used_mb: bytes / 1e6, ping })
}
/// What curl says about one transfer that began `at`: (bytes, first byte, last byte).
fn part(said: &str, at: f64) -> Option<(f64, f64, f64)> {
    let n: Vec<f64> = said.split_whitespace().filter_map(|x| x.replace(',', ".").parse().ok()).collect();
    (n.len() == 3 && n[0] > 0.0).then(|| (n[0], at + n[1], at + n[2]))
}
/// (bytes, Mbps) of transfers side by side, counted from the first byte: setting up the connections is not the line's speed.
fn speed(parts: &[(f64, f64, f64)]) -> (f64, f64) {
    let bytes: f64 = parts.iter().map(|p| p.0).sum();
    let secs = parts.iter().map(|p| p.2).fold(0.0, f64::max) - parts.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    (bytes, if secs > 0.0 { bytes * 8.0 / 1e6 / secs.max(0.05) } else { 0.0 })
}

#[derive(Serialize, Clone, Debug)]
pub struct Region { pub name: &'static str, pub ms: Option<f64> }
/// Time to open a connection to cloud data centres, where most game servers live. Close to in-game ping, never the same.
pub fn regions() -> Vec<Region> {
    const AT: &[(&str, &str)] = &[("Frankfurt", "eu-central-1"), ("Milano", "eu-south-1"), ("Paris", "eu-west-3"), ("Londra", "eu-west-2"), ("Stockholm", "eu-north-1"), ("Bahreyn", "me-south-1"), ("Dubai", "me-central-1"), ("ABD Doğu", "us-east-1"), ("Singapur", "ap-southeast-1")];
    let mut out: Vec<Region> = std::thread::scope(|s| AT.iter().map(|(name, id)| (name, s.spawn(move || {
        let at = format!("dynamodb.{id}.amazonaws.com:443").to_socket_addrs().ok()?.find(|a| a.is_ipv4())?;
        let mut t: Vec<f64> = (0..5).filter_map(|_| { let t = Instant::now(); TcpStream::connect_timeout(&at, Duration::from_millis(1500)).ok()?; Some(t.elapsed().as_secs_f64() * 1000.0) }).collect();
        t.sort_by(f64::total_cmp);
        t.first().copied()
    }))).collect::<Vec<_>>().into_iter().map(|(name, j)| Region { name: tr(name), ms: j.join().ok().flatten() }).collect());
    out.sort_by(|a, b| a.ms.unwrap_or(1e9).total_cmp(&b.ms.unwrap_or(1e9)));
    out
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Busy { pub down_mbps: f64, pub up_mbps: f64, pub apps: Vec<BusyApp> }
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BusyApp { pub name: String, pub path: String, pub mbps: f64 }
/// Who is probably downloading: programs with a connection to the internet that are also writing files quickly.
/// Windows shows exact per-program traffic to admins only, so this is a guess and the page says so.
pub fn busy() -> Busy {
    let (index, start) = (adapter().map(|a| a.index), Instant::now());
    let counted = || index.map_or((0, 0), |i| unsafe { let mut r: MIB_IF_ROW2 = std::mem::zeroed(); r.InterfaceIndex = i; GetIfEntry2(&mut r); (r.InOctets, r.OutOctets) });
    let (a, before): (_, HashMap<u32, u64>) = (counted(), procs::list().into_iter().map(|p| (p.pid, p.written)).collect());
    std::thread::sleep(Duration::from_millis(1500));
    let (b, online, paths, secs) = (counted(), connected(), Paths::new(), start.elapsed().as_secs_f64());
    let mbps = |n: u64| n as f64 * 8.0 / 1e6 / secs;
    let mut by: HashMap<String, BusyApp> = HashMap::new();
    for p in procs::list().into_iter().filter(|p| online.contains(&p.pid)) {
        let rate = mbps(p.written.saturating_sub(*before.get(&p.pid).unwrap_or(&p.written)));
        if rate >= 2.0 { by.entry(p.name.to_lowercase()).or_insert_with(|| BusyApp { path: paths.of(p.pid).unwrap_or_default(), name: p.name, mbps: 0.0 }).mbps += rate; }
    }
    let down_mbps = mbps(b.0.saturating_sub(a.0));
    let mut apps: Vec<BusyApp> = if down_mbps < 2.0 { vec![] } else { by.into_values().collect() };
    apps.sort_by(|x, y| y.mbps.total_cmp(&x.mbps));
    Busy { down_mbps, up_mbps: mbps(b.1.saturating_sub(a.1)), apps }
}
/// Processes with an open connection that leaves this PC.
fn connected() -> HashSet<u32> {
    let table = |family: u32| -> Vec<u32> {
        let (mut size, mut buf) = (1u32 << 18, vec![0u32; 1 << 16]);
        for _ in 0..4 { match unsafe { GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, family, TCP_TABLE_OWNER_PID_CONNECTIONS, 0) } { 0 => return buf, _ => { buf = vec![0; size as usize / 4 + 1024]; size = buf.len() as u32 * 4; } } }
        vec![0]
    };
    let mut out = HashSet::new();
    let v4 = table(AF_INET as u32); // rows: state, local ip, port, remote ip, port, pid
    for r in v4[1..].chunks_exact(6).take(v4[0] as usize) { let ip = Ipv4Addr::from(r[3].to_ne_bytes()); if !ip.is_loopback() && !ip.is_private() && !ip.is_unspecified() { out.insert(r[5]); } }
    let v6 = table(AF_INET6 as u32); // rows: local ip (4), scope, port, remote ip (4), scope, port, state, pid
    for r in v6[1..].chunks_exact(14).take(v6[0] as usize) { let ip: Vec<u8> = r[6..10].iter().flat_map(|x| x.to_ne_bytes()).collect(); if ip[0] & 0xE0 == 0x20 { out.insert(r[13]); } }
    out
}

/// Wi-Fi without background searching. While this is alive the adapter stops looking for other networks, a known cause of
/// short lag spikes. Windows itself returns to normal when it is dropped, even if we crash.
pub struct SteadyWifi { h: HANDLE, id: GUID }
unsafe impl Send for SteadyWifi {}
impl SteadyWifi {
    pub fn start() -> Result<Self, String> {
        unsafe {
            let (mut ver, mut h) = (0, std::ptr::null_mut());
            if WlanOpenHandle(2, std::ptr::null(), &mut ver, &mut h) != 0 { return Err(tr("Wi-Fi hizmeti yok").into()); }
            let mut list = std::ptr::null_mut();
            let found = (WlanEnumInterfaces(h, std::ptr::null(), &mut list) == 0 && !list.is_null()).then(|| {
                let l = &*list;
                let id = std::slice::from_raw_parts(l.InterfaceInfo.as_ptr(), l.dwNumberOfItems as usize).iter().find(|i| i.isState == wlan_interface_state_connected).map(|i| i.InterfaceGuid);
                WlanFreeMemory(list.cast());
                id
            }).flatten();
            let Some(id) = found else { WlanCloseHandle(h, std::ptr::null()); return Err(tr("Bağlı bir Wi-Fi yok").into()) };
            let me = SteadyWifi { h, id };
            match me.set(false) { 0 => Ok(me), 5 => Err(tr("Windows bu ayara izin vermedi").into()), e => Err(tf("Wi-Fi sürücüsü kabul etmedi ({0})", &[&e])) }
        }
    }
    unsafe fn set(&self, normal: bool) -> u32 {
        let (scan, stream) = (normal as i32, !normal as i32);
        let a = WlanSetInterface(self.h, &self.id, wlan_intf_opcode_media_streaming_mode, 4, (&stream as *const i32).cast(), std::ptr::null());
        let b = WlanSetInterface(self.h, &self.id, wlan_intf_opcode_background_scan_enabled, 4, (&scan as *const i32).cast(), std::ptr::null());
        a.min(b) // one of the two is enough, older drivers know only one
    }
}
impl Drop for SteadyWifi { fn drop(&mut self) { unsafe { self.set(true); WlanCloseHandle(self.h, std::ptr::null()); } } }

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Tip { pub level: &'static str, pub title: String, pub detail: String, pub how: String }
/// What the numbers mean and what to do about it. `load`: ping under load.
pub fn verdict(wifi: bool, home: Option<&Line>, out: &Line, load: Option<&Line>) -> Vec<Tip> {
    let mut v = vec![];
    let mut say = |level, title: &str, detail: String, how: &str| v.push(Tip { level, title: title.into(), detail, how: how.into() });
    let pct = |l: &Line| 100.0 * l.lost as f64 / l.sent.max(1) as f64;
    let ms = |x: f64| format!("{x:.0} ms");
    if out.lost == out.sent { say("fix", tr("İnternete ulaşılamıyor"), tr("Hiçbir ping cevabı gelmedi.").into(), tr("Modemi ve kabloyu kontrol et. VPN ya da güvenlik duvarı pingi engelliyor olabilir.")); return v; }
    let home_bad = home.is_some_and(|h| h.jitter > 5.0 || h.median > 10.0 || pct(h) >= 2.0);
    if let Some(h) = home.filter(|_| home_bad) {
        say("fix", tr("Sorun evin içinde"), tf("Modemle arandaki ping {0}, oynama {1}, kayıp %{2}. Olması gereken 1-3 ms.", &[&(ms(h.median)), &(ms(h.jitter)), &format_args!("{:.0}", pct(h))]),
            if wifi { tr("En kesin çözüm kablo. Olmuyorsa modeme yaklaş, 5 GHz ya da 6 GHz ağa geç, Sabit Wi-Fi'yi aç.") } else { tr("Kabloyu ve modemin portunu değiştirip dene.") });
    }
    if pct(out) >= 2.0 && !home_bad { say("fix", tr("Paket kaybı var"), tf("Giden her 100 paketten {0} tanesi kayboluyor, modeme kadar sorun yok.", &[&format_args!("{:.0}", pct(out))]), tr("Kayıp hattın dışarısında. Bu ölçümü saatiyle birlikte internet sağlayıcına ilet.")); }
    if out.jitter > 8.0 && !home_bad { say("look", tr("Ping oynak"), tf("Cevap süresi {0} oynuyor. Karakterlerin ışınlanır gibi görünmesinin sebebi budur.", &[&(ms(out.jitter))]), tr("Aşağıdan indirme yapan programlara bak, akşam ve gündüz ayrı ölç.")); }
    if let Some(l) = load {
        let grow = l.median - out.median;
        if grow > 30.0 { say(if grow > 80.0 { "fix" } else { "look" }, tr("Hat dolunca ping fırlıyor"), tf("Boşta {0}, biri indirme yaparken {1}.", &[&(ms(out.median)), &(ms(l.median))]), tr("Modemin ayarında SQM ya da QoS varsa aç ve hızı hattının %90'ına ayarla. Yoksa oyun sırasında indirmeleri durdur.")); }
        else { say("ok", tr("Hat dolu olsa da ping sabit"), tf("Yük altında yalnızca {0} artıyor.", &[&(ms(grow.max(0.0)))]), ""); }
    }
    if wifi && !home_bad { say("look", tr("Wi-Fi kullanıyorsun"), tr("Şu an iyi görünüyor, ama Wi-Fi arada bir başka ağları arar ve o an ping sıçrar.").into(), tr("Sabit Wi-Fi'yi aç. Kablo yine de en iyisi.")); }
    if !home_bad && pct(out) < 2.0 && out.jitter <= 8.0 { say("ok", tr("Bağlantın oyun için uygun"), tf("Ping {0}, oynama {1}, kayıp %{2}. Oyunda ping yine de yüksekse sebep sunucunun uzaklığıdır.", &[&(ms(out.median)), &(ms(out.jitter)), &format_args!("{:.0}", pct(out))]), ""); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(ms: f64, jitter: f64, lost: usize) -> Line { Line { sent: 40, lost, median: ms, worst: ms, jitter, graph: vec![] } }
    #[test]
    fn sums_up_a_line() {
        let r = line(vec![Some(10.0), None, Some(14.0), Some(12.0)]);
        assert_eq!((r.sent, r.lost, r.median, r.worst, r.jitter), (4, 1, 12.0, 14.0, 3.0));
        assert_eq!(line(vec![None]).lost, 1);
    }
    #[test]
    fn works_out_the_speed() {
        assert_eq!(part("1000000 0.25 1.25", 0.5), Some((1e6, 0.75, 1.75)));
        assert_eq!((part("0 0 4", 0.0), part("", 0.0)), (None, None));
        // two transfers over the same second are twice as fast, not half as long
        assert_eq!(speed(&[(1e6, 0.5, 1.5), (1e6, 0.5, 1.5)]), (2e6, 16.0));
        assert_eq!(speed(&[]).1, 0.0);
    }
    #[test]
    fn blames_the_right_side() {
        let t = |v: Vec<Tip>| v.into_iter().map(|t| (t.level, t.title)).collect::<Vec<_>>();
        assert_eq!(t(verdict(false, Some(&l(1.0, 0.3, 0)), &l(20.0, 1.0, 0), None)), [("ok", "Bağlantın oyun için uygun".into())]);
        assert_eq!(t(verdict(true, Some(&l(18.0, 12.0, 0)), &l(40.0, 14.0, 0), None))[0].1, "Sorun evin içinde");
        assert_eq!(t(verdict(false, Some(&l(1.0, 0.3, 0)), &l(20.0, 1.0, 4), None)), [("fix", "Paket kaybı var".into())]);
        assert_eq!(t(verdict(false, None, &l(20.0, 1.0, 0), Some(&l(150.0, 9.0, 0))))[0], ("fix", "Hat dolunca ping fırlıyor".into()));
        assert_eq!(t(verdict(false, None, &l(0.0, 0.0, 40), None)).len(), 1);
    }
    /// `cargo test -p ties-core real_net -- --ignored --nocapture`: this PC's own line, without the load test.
    #[test]
    #[ignore]
    fn real_net() {
        let i = idle(&|_| {});
        println!("{:?}\nhome {:?}\nout {:?}", i.adapter, i.home.map(|l| (l.median, l.jitter, l.lost)), (i.outside.median, i.outside.jitter, i.outside.lost));
        println!("{:?}\n{:?}", regions(), busy());
        println!("steady wifi: {:?}", SteadyWifi::start().map(drop));
    }
}
