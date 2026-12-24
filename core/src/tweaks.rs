//! The switches, and the journal that makes every one of them reversible.
//! Order is always: read the old value, save it to the journal, write, read back. No journal, no change.
use crate::lang::{tf, tr};
use crate::{power::PROCESSOR, sys::{Hive, Place, Sys, Val}};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Shelf { Green, Yellow, Red }

pub struct Tweak {
    pub id: &'static str, pub shelf: Shelf, pub kind: &'static str, pub title: &'static str,
    pub what: &'static str, pub cost: &'static str,
    pub admin: bool, pub restart: bool, pub anticheat: bool, ops: &'static [Op],
}
#[derive(Clone, Copy)]
struct Op { place: Place, on: Target, off: Target, /** Windows behaves as "on" when the value is missing */ default_on: bool }
#[derive(Clone, Copy)]
enum Target { Absent, Num(u32), Text(&'static str), Mouse([i32; 3]), SetBits(u32), ClearBits(u32), /** in whichever plan the current value came from */ Power(u32) }

impl Target {
    fn value(self, current: &Val) -> Val {
        let bits = if let Val::Num(n) = current { *n } else { 0 };
        match self {
            Target::Absent => Val::Absent, Target::Num(n) => Val::Num(n), Target::Text(t) => Val::Text(t.into()), Target::Mouse(m) => Val::Mouse(m),
            Target::Power(n) => if let Val::Power { plan, .. } = current { Val::Power { plan: plan.clone(), value: n } } else { Val::Absent },
            Target::SetBits(b) => Val::Num(bits | b), Target::ClearBits(b) => Val::Num(bits & !b),
        }
    }
}

const fn user(path: &'static str, name: &'static str, on: u32, off: u32) -> Op { Op { place: Place::Dword { hive: Hive::User, path, name }, on: Target::Num(on), off: Target::Num(off), default_on: false } }
const fn machine(path: &'static str, name: &'static str, on: u32, off: u32) -> Op { Op { place: Place::Dword { hive: Hive::Machine, path, name }, on: Target::Num(on), off: Target::Num(off), default_on: false } }

/// A value of the power plan, plugged in only: on battery the user's own choice stays. Missing on this PC = nothing to do = "on".
const fn plan(sub: &'static str, setting: &'static str, on: u32, off: u32) -> Op { Op { place: Place::Power { sub, setting, plugged: true }, on: Target::Power(on), off: Target::Power(off), default_on: true } }

const DVR: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
pub const HIGH_PERFORMANCE: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";

pub static CATALOG: &[Tweak] = &[
    Tweak { id: "game_mode", shelf: Shelf::Green, kind: "FPS", title: "Oyun Modu'nu aç", what: "Oyun açıkken Windows arka plan işlerini ve güncellemeleri geri çeker.", cost: "Bilinen bir zararı yok.",
        admin: false, restart: false, anticheat: false, ops: &[Op { default_on: true, ..user(r"Software\Microsoft\GameBar", "AutoGameModeEnabled", 1, 0) }] },
    Tweak { id: "bg_recording", shelf: Shelf::Green, kind: "FPS", title: "Arka plan kaydını durdur", what: "Game Bar'ın son anları saklamak için sürekli kayıt yapmasını kapatır.", cost: "Game Bar ile \"az önce olanı kaydet\" çalışmaz.",
        admin: false, restart: false, anticheat: false, ops: &[Op { default_on: true, ..user(DVR, "HistoricalCaptureEnabled", 0, 1) }] },
    Tweak { id: "game_capture", shelf: Shelf::Green, kind: "FPS", title: "Game Bar yakalamayı kapat", what: "Windows'un oyun yakalama altyapısını tamamen kapatır.", cost: "Game Bar ile video çekemezsin. Medal, OBS ve ShadowPlay etkilenmez.",
        admin: false, restart: false, anticheat: false, ops: &[user(DVR, "AppCaptureEnabled", 0, 1), user(r"System\GameConfigStore", "GameDVR_Enabled", 0, 1)] },
    Tweak { id: "power_plan", shelf: Shelf::Green, kind: "FPS", title: "Yüksek performans planına geç", what: "İşlemcinin hızını düşürmesini zorlaştırır, ani yüklenmelerde takılmayı azaltabilir.", cost: "Daha çok ısı ve elektrik. Laptopta pil çabuk biter.",
        admin: false, restart: false, anticheat: false, ops: &[Op { place: Place::PowerPlan, on: Target::Text(HIGH_PERFORMANCE), off: Target::Text(BALANCED), default_on: false }] },
    Tweak { id: "power_fine", shelf: Shelf::Green, kind: "Takılma", title: "İnce güç ayarı", what: "Fişteyken USB girişleri, ekran kartının PCIe hattı ve işlemci çekirdekleri uykuya geçmez. Uyanma anındaki küçük takılmaları önler, planını değiştirmez.", cost: "Boşta biraz daha çok elektrik ve ısı. Pildeyken etkisi yok.",
        admin: false, restart: false, anticheat: false, ops: &[
            plan("2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226", 0, 1), plan("501a4d13-42af-4429-9fd1-a8218c268e20", "ee12f906-d277-404b-b6da-e5fa1a576df5", 0, 1),
            plan(PROCESSOR, "0cc5b647-c1df-4637-891a-dec35c318583", 100, 10), plan(PROCESSOR, "0cc5b647-c1df-4637-891a-dec35c318584", 100, 0)] },
    Tweak { id: "mouse_accel", shelf: Shelf::Green, kind: "Nişan", title: "Fare hızlandırmayı kapat", what: "İmleç, elini ne kadar hızlı oynattığına göre değil ne kadar oynattığına göre gider.", cost: "Masaüstünde imleç ilk günlerde yavaş gelebilir.",
        admin: false, restart: false, anticheat: false, ops: &[Op { place: Place::MouseAccel, on: Target::Mouse([0, 0, 0]), off: Target::Mouse([6, 10, 1]), default_on: false }] },
    Tweak { id: "sticky_keys", shelf: Shelf::Green, kind: "Rahatlık", title: "Shift'e 5 kez basma uyarısını sustur", what: "Yapışkan Tuşlar penceresi oyunun ortasında açılmaz.", cost: "Yapışkan Tuşlar'ı kısayolla açamazsın, Ayarlar'dan açılır.",
        admin: false, restart: false, anticheat: false, ops: &[Op { place: Place::StickyKeys, on: Target::ClearBits(4), off: Target::SetBits(4), default_on: false }] },
    Tweak { id: "guide_button", shelf: Shelf::Green, kind: "Rahatlık", title: "Kol tuşu Game Bar'ı açmasın", what: "Xbox tuşuna basınca Game Bar öne gelmez.", cost: "Game Bar'ı Win+G ile açarsın.",
        admin: false, restart: false, anticheat: false, ops: &[user(r"Software\Microsoft\GameBar", "UseNexusForGameBarEnabled", 0, 1)] },
    Tweak { id: "ads", shelf: Shelf::Green, kind: "Temizlik", title: "Windows reklamlarını sustur", what: "Başlat önerilerini, ipucu bildirimlerini, sessizce kurulan uygulamaları ve reklam kimliğini kapatır.", cost: "FPS vermez, sadece kafa rahatlatır.",
        admin: false, restart: false, anticheat: false, ops: &[
            user(CDM, "SilentInstalledAppsEnabled", 0, 1), user(CDM, "SystemPaneSuggestionsEnabled", 0, 1), user(CDM, "SoftLandingEnabled", 0, 1),
            user(CDM, "SubscribedContent-338388Enabled", 0, 1), user(CDM, "SubscribedContent-338389Enabled", 0, 1),
            user(r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0, 1)] },
    Tweak { id: "delivery_opt", shelf: Shelf::Green, kind: "Ağ", title: "Güncellemeleri başkalarına yollama", what: "Windows, indirdiği güncellemeleri başka bilgisayarlara da gönderebilir. Bunu kapatınca yükleme hattın oyuna kalır.", cost: "Evdeki başka Windows'lar güncellemeyi senden değil internetten indirir. Ayarlar'da \"kuruluşunuz yönetiyor\" yazabilir.",
        admin: true, restart: false, anticheat: false, ops: &[Op { place: Place::Dword { hive: Hive::Machine, path: r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", name: "DODownloadMode" }, on: Target::Num(0), off: Target::Absent, default_on: false }] },
    Tweak { id: "windowed", shelf: Shelf::Yellow, kind: "Gecikme", title: "Pencereli oyun optimizasyonunu aç", what: "Çerçevesiz DirectX 10 ve 11 oyunlarını yeni, daha az gecikmeli sunum yoluna alır.", cost: "Nadiren bir oyunda görüntü sorunu çıkarır.",
        admin: false, restart: false, anticheat: false, ops: &[Op { place: Place::DxFlag("SwapEffectUpgradeEnable"), on: Target::Text("1"), off: Target::Text("0"), default_on: false }] },
    Tweak { id: "hags", shelf: Shelf::Yellow, kind: "FPS", title: "HAGS'ı aç (GPU zamanlama)", what: "Kare sıralama işini ekran kartına verir. DLSS kare üretimi bunu ister.", cost: "Etkisi oyuna göre artı da eksi de olabilir.",
        admin: true, restart: true, anticheat: false, ops: &[machine(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 2, 1)] },
    Tweak { id: "vrr", shelf: Shelf::Yellow, kind: "Akıcılık", title: "Değişken yenileme hızını aç", what: "G-SYNC ya da FreeSync ekranlarda, çerçevesiz ve tam ekran DirectX 11 oyunlarında da ekran oyunun hızına uyar. Görüntü yırtılması azalır.", cost: "Ekranın desteklemiyorsa hiçbir şey değişmez.",
        admin: false, restart: false, anticheat: false, ops: &[Op { place: Place::DxFlag("VRROptimizeEnable"), on: Target::Text("1"), off: Target::Text("0"), default_on: false }] },
    Tweak { id: "mpo", shelf: Shelf::Red, kind: "Tamir", title: "MPO'yu kapat (katmanlı görüntü)", what: "Birden çok ekranda ya da pencereli oyunda görülen titreme ve kısa kararmalar için bilinen bir çare. Hız ayarı değil.", cost: "Pencereli oyunda gecikme artabilir, değişken yenileme hızı bozulabilir. Yeni Windows sürümlerinde işlemediğini yazanlar var.",
        admin: true, restart: true, anticheat: false, ops: &[Op { place: Place::Dword { hive: Hive::Machine, path: r"SOFTWARE\Microsoft\Windows\Dwm", name: "OverlayTestMode" }, on: Target::Num(5), off: Target::Absent, default_on: false }] },
    Tweak { id: "timer", shelf: Shelf::Red, kind: "Efsane?", title: "Zamanlayıcıyı hassaslaştır", what: "Oyun açıkken Windows'un saatini 0,5 milisaniyeye çeker. Forumlarda çok önerilir, düzgün bir ölçümünü bulamadık.", cost: "İşlemci daha sık uyanır, daha çok ısınır. Ties Tweaker'ın açık kalması gerekir. Sadece Windows 11.",
        admin: true, restart: true, anticheat: false, ops: &[Op { place: Place::Dword { hive: Hive::Machine, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel", name: "GlobalTimerResolutionRequests" }, on: Target::Num(1), off: Target::Absent, default_on: false }] },
    Tweak { id: "net_throttle", shelf: Shelf::Red, kind: "Efsane?", title: "Ağ kısıtlamasını kaldır", what: "Windows'un medya oynarken ağ paketlerini sınırlamasını kapatır. Forumların gözdesi, pinge etkisi kanıtlı değil.", cost: "Yoğun ağ trafiğinde ses cızırdayabilir.",
        admin: true, restart: true, anticheat: false, ops: &[machine(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", "NetworkThrottlingIndex", 0xFFFF_FFFF, 10)] },
    Tweak { id: "memory_integrity", shelf: Shelf::Red, kind: "FPS", title: "Bellek bütünlüğünü kapat", what: "Çekirdek yalıtımını kapatır. İşlemciye bağlı oyunlarda birkaç FPS verebilir.", cost: "Güvenliğini düşürür: zararlı bir sürücü Windows'un çekirdeğine daha kolay girer.",
        admin: true, restart: true, anticheat: true, ops: &[Op { default_on: true, ..machine(r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", "Enabled", 0, 1) }] },
];

pub fn find(id: &str) -> Option<&'static Tweak> { CATALOG.iter().find(|t| t.id == id) }

/// Settings Windows keeps per program. Their id is `name@C:\path\game.exe`.
pub struct GameTweak { pub id: &'static str, pub title: &'static str, pub what: &'static str, pub cost: &'static str, op: fn(&'static str) -> Op }
pub static GAME_CATALOG: &[GameTweak] = &[
    GameTweak { id: "gpu", title: "Güçlü ekran kartını kullan", what: "İki ekran kartı olan bilgisayarlarda oyunu her zaman hızlı olanla açar.", cost: "Laptopta pil çabuk biter.",
        op: |exe| Op { place: Place::AppDx { exe, key: "GpuPreference" }, on: Target::Text("2"), off: Target::Absent, default_on: false } },
    GameTweak { id: "windowed", title: "Pencereli oyun optimizasyonu", what: "Bu oyunu çerçevesiz modda daha az gecikmeli sunum yoluna alır. DirectX 10 ve 11 oyunlarında işe yarar.", cost: "Nadiren görüntü sorunu çıkarır.",
        op: |exe| Op { place: Place::AppDx { exe, key: "SwapEffectUpgradeEnable" }, on: Target::Text("1"), off: Target::Text("0"), default_on: false } },
    GameTweak { id: "fso", title: "Tam ekran optimizasyonunu kapat", what: "Oyunu eski tip, gerçek tam ekranda çalıştırır. Eski DirectX 9 ve 11 oyunlarında takılmayı çözebilir.", cost: "Alt+Tab yavaşlar. Yeni oyunlarda faydası olmaz.",
        op: |exe| Op { place: Place::AppLayer { exe, flag: "DISABLEDXMAXIMIZEDWINDOWEDMODE" }, on: Target::Num(1), off: Target::Absent, default_on: false } },
    GameTweak { id: "dpi", title: "Windows ölçeklemesini kapat", what: "Yüksek çözünürlüklü ekranda bulanık açılan eski oyunları netleştirir.", cost: "Oyunun menüsü küçük kalabilir.",
        op: |exe| Op { place: Place::AppLayer { exe, flag: "HIGHDPIAWARE" }, on: Target::Num(1), off: Target::Absent, default_on: false } },
];
/// Settings with a value instead of on and off. NVIDIA's are kept per game, `name@C:\path\game.exe`; None always means "leave it to Windows or the driver".
pub struct Dial {
    pub id: &'static str, pub title: &'static str, pub what: &'static str, pub cost: &'static str,
    pub choices: &'static [(u32, &'static str)], /** any number in here is fine too */ pub range: Option<(u32, u32)>,
    /// NVIDIA's own number for the setting. None = lives in the power plan.
    pub nvidia: Option<u32>,
}
const COOL: &[Op] = &[cap("75b0ae3f-bce0-45a7-8c89-c9611c25e100", true), cap("75b0ae3f-bce0-45a7-8c89-c9611c25e100", false), cap("75b0ae3f-bce0-45a7-8c89-c9611c25e101", true), cap("75b0ae3f-bce0-45a7-8c89-c9611c25e101", false)];
/// Highest speed in MHz, for ordinary or slow cores and (…e101) for the fast ones. 0 = no limit.
const fn cap(setting: &'static str, plugged: bool) -> Op { Op { place: Place::Power { sub: PROCESSOR, setting, plugged }, on: Target::Power(0), off: Target::Power(0), default_on: true } }
pub static DIALS: &[Dial] = &[
    Dial { id: "cool", title: "Serin mod", what: "İşlemcinin en yüksek hızını sınırlar. Laptopta ısı ve fan sesi düşer, ekran kartına daha çok soğutma ve güç kalır.", cost: "İşlemciye bağlı oyunlarda FPS düşer. Ne kadar düşük seçersen o kadar serin ve o kadar yavaş.",
        choices: &[(4000, "Hafif"), (3500, "Orta"), (3000, "Serin"), (2500, "Çok serin")], range: Some((1500, 6000)), nvidia: None },
    Dial { id: "nv_fps", title: "FPS sınırı", what: "Kare hızını sürücü sabitler. Kart boşuna ısınmaz, kare aralığı düzelir.", cost: "Sınırın üstündeki kareleri görmezsin. Oyunun kendi sınırı varsa önce onu kullan, gecikmesi daha azdır.", choices: &[], range: Some((20, 1000)), nvidia: Some(0x1083_5002) },
    Dial { id: "nv_power", title: "Güç yönetimi", what: "Kartın bu oyunda hızını düşürmesini engeller. Hafif oyunlarda hız gidip geliyorsa işe yarar.", cost: "Daha çok ısı ve elektrik.", choices: &[(1, "En yüksek performans"), (0, "Uyarlamalı")], range: None, nvidia: Some(0x1057_EB71) },
    Dial { id: "nv_vsync", title: "Dikey eşitleme", what: "Oyunun V-Sync ayarını ezer. Hızlı: yırtılmayı önler, FPS'i ekranın hızına düşürmez.", cost: "Açıkken gecikme artar. Hızlı, FPS ekran hızının çok üstündeyse işe yarar.", choices: &[(0x0841_6747, "Kapalı"), (0x4781_4940, "Açık"), (0x1888_8888, "Hızlı")], range: None, nvidia: Some(0x00A8_79CF) },
    Dial { id: "nv_queue", title: "Kare kuyruğu", what: "İşlemcinin önden hazırladığı kareyi bire indirir, tuşla görüntü arası kısalır. DirectX 11 ve öncesi için.", cost: "İşlemci sınırdaysa FPS biraz düşebilir. Reflex olan oyunda gerek yok.", choices: &[(1, "1 kare")], range: None, nvidia: Some(0x007B_A09E) },
    Dial { id: "nv_texture", title: "Doku filtreleme", what: "Uzaktaki yüzeylerin ne kadar net çizildiği. Zayıf kartta birkaç kare kazandırabilir.", cost: "Performansta uzak yüzeyler biraz titrer.", choices: &[(20, "En hızlı"), (10, "Hızlı"), (0xFFFF_FFF6, "En net")], range: None, nvidia: Some(0x00CE_2691) },
];
pub fn dial(id: &str) -> Option<&'static Dial> { let name = id.split('@').next()?; DIALS.iter().find(|d| d.id == name && d.nvidia.is_some() == id.contains('@')) }
impl Dial {
    pub fn named(&self) -> Vec<(u32, &'static str)> { self.choices.iter().map(|c| (c.0, tr(c.1))).collect() }
    pub fn takes(&self, v: u32) -> bool { self.choices.iter().any(|c| c.0 == v) || self.range.is_some_and(|(a, b)| (a..=b).contains(&v)) }
    fn label(&self, v: u32) -> String {
        let name = self.choices.iter().find(|c| c.0 == v).map(|c| c.1);
        match self.id { "cool" => tf(tr("en çok {0} GHz"), &[&crate::lang::point(format!("{}.{}", v / 1000, v % 1000 / 100))]), "nv_fps" => format!("{v} FPS"), _ => name.map_or(v.to_string(), |n| tr(n).into()) }
    }
}
/// `cool=3500`, the way a game profile notes a dial.
fn held(id: &str) -> Option<(&'static Dial, u32)> { let (d, v) = id.split_once('=')?; Some((dial(d).filter(|d| d.id == "cool")?, v.parse().ok()?)).filter(|(d, v)| d.takes(*v)) }

/// Whether changing it takes the Windows admin prompt.
pub fn needs_admin(id: &str) -> bool { find(id).is_some_and(|t| t.admin) || id.strip_prefix(BOOT).is_some_and(crate::startup::admin) }
/// Programs that start with Windows are switched and undone like any other setting.
const BOOT: &str = "boot@";
pub fn boot_id(item: &str) -> String { format!("{BOOT}{item}") }

/// Tweaks a game profile may hold while the game runs: no admin prompt, no restart.
pub fn session_ok(id: &str) -> bool { held(id).is_some() || find(id).is_some_and(|t| !t.admin && !t.restart && !["ads", "windowed", "vrr"].contains(&t.id)) }

/// `Place` wants names that live forever. Each different path is kept once, so this stays tiny.
fn keep(s: &str) -> &'static str {
    static ALL: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(vec![]);
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(x) = all.iter().find(|x| **x == s) { return x; }
    let x: &'static str = Box::leak(s.to_owned().into_boxed_str());
    all.push(x);
    x
}
/// What an id changes, or None if the id is not one of ours.
fn ops(id: &str) -> Option<Vec<Op>> {
    if let Some(item) = id.strip_prefix(BOOT) { return Some(vec![Op { place: Place::Boot(keep(item)), on: Target::Num(1), off: Target::Num(0), default_on: false }]); }
    if id == "cool" { return Some(COOL.to_vec()); }
    if let Some((g, exe)) = id.split_once('@') {
        let full = exe.len() > 7 && exe.as_bytes()[1..3] == *b":\\" && exe.to_lowercase().ends_with(".exe") && !exe.chars().any(|c| c.is_control() || "\"<>|*?".contains(c));
        if let (true, Some(nv)) = (full, dial(id).and_then(|d| d.nvidia)) { return Some(vec![Op { place: Place::Nvidia { exe: keep(exe), id: nv }, on: Target::Absent, off: Target::Absent, default_on: false }]); }
        return full.then(|| GAME_CATALOG.iter().find(|t| t.id == g).map(|t| vec![(t.op)(keep(exe))])).flatten();
    }
    find(id).map(of)
}
/// Some processors only play well while their second half sleeps, so there the cores keep their naps.
fn of(t: &Tweak) -> Vec<Op> {
    static NAPS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let naps = t.id == "power_fine" && *NAPS.get_or_init(|| crate::hw::cpu(&crate::scan::cpu_name().unwrap_or_default()).split_x3d);
    t.ops.iter().filter(|o| !naps || !matches!(o.place, Place::Power { sub: PROCESSOR, .. })).copied().collect()
}
pub fn title(id: &str) -> String {
    if let Some(item) = id.strip_prefix(BOOT) { return tf("Açılış programı: {0}", &[&(item.splitn(3, ':').nth(2).unwrap_or(item).split('|').next().unwrap_or(item).trim_end_matches(".lnk"))]); }
    if let Some((d, v)) = held(id) { return format!("{}, {}", tr(d.title), d.label(v)); }
    if let Some(d) = dial(id) { return match id.split_once('@') { Some((_, exe)) => format!("{}: NVIDIA {}", exe.rsplit('\\').next().unwrap_or(exe), tr(d.title)), None => tr(d.title).into() }; }
    match id.split_once('@') {
        Some((g, exe)) => format!("{}: {}", exe.rsplit('\\').next().unwrap_or(exe), GAME_CATALOG.iter().find(|t| t.id == g).map_or(tr("eski ayar"), |t| tr(t.title))),
        None => find(id).map_or(tr("Eski ayar"), |t| t.title).into(),
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Status { Pending, Applied, Undone, Failed, /** a game profile's change that somebody else changed since */ Kept }

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry { pub id: u64, pub tweak: String, pub on: bool, pub at: u64, pub before: Vec<Val>, pub after: Vec<Val>, pub status: Status,
    /// Name of the game whose profile made this change; it is undone when the game closes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String> }

/// Everything NVIDIA lets us set for one game, asked in one go.
pub fn nvidia_dials(sys: &crate::sys::Real, exe: &str) -> Result<Vec<DialView>, String> {
    let list: Vec<(&Dial, u32)> = DIALS.iter().filter_map(|d| Some((d, d.nvidia?))).collect();
    let now = sys.nvidia(exe, &list.iter().map(|x| x.1).collect::<Vec<_>>())?;
    Ok(list.iter().zip(now).map(|((d, _), value)| DialView { id: format!("{}@{exe}", d.id), title: tr(d.title), what: tr(d.what), cost: tr(d.cost), choices: d.named(), range: d.range, value }).collect())
}
/// `Serin mod: en çok 3,5 GHz`, for receipts and comparisons.
pub fn dial_text(v: &DialView) -> Option<String> { let d = dial(&v.id)?; Some(format!("{}{}: {}", if d.nvidia.is_some() { "NVIDIA " } else { "" }, tr(d.title), d.label(v.value?))) }

impl Entry {
    /// What a dial was turned to, for the journal.
    pub fn detail(&self) -> Option<String> {
        let d = dial(&self.tweak)?;
        Some(match self.after.first()? { Val::Num(v) | Val::Power { value: v @ 1.., .. } => d.label(*v), _ => tr("sınır yok").into() }).map(|s| if self.on { s } else { tr("varsayılan").into() })
    }
}

#[derive(Serialize)]
pub struct DialView { pub id: String, title: &'static str, what: &'static str, cost: &'static str, choices: Vec<(u32, &'static str)>, range: Option<(u32, u32)>, pub value: Option<u32> }

#[derive(Serialize)]
pub struct View {
    pub id: &'static str, shelf: Shelf, kind: &'static str, title: &'static str, what: &'static str, cost: &'static str,
    admin: bool, restart: bool, anticheat: bool, pub on: Option<bool>, problem: Option<String>,
}

pub struct Engine<S: Sys> { pub sys: S, pub journal: PathBuf }

impl<S: Sys> Engine<S> {
    // ---------- journal ----------
    pub fn entries(&self) -> Result<Vec<Entry>, String> {
        match std::fs::read(&self.journal) {
            Ok(b) => serde_json::from_slice(&b).map_err(|_| tr("Tamirci Günlüğü bozuk. Geri alma garanti edilemediği için değişiklik yapılmıyor.").into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(e) => Err(tf("Günlük okunamadı: {0}", &[&e])),
        }
    }
    fn save(&self, list: &[Entry]) -> Result<(), String> { crate::write_json(&self.journal, list).map_err(|e| tf("Günlüğe yazılamadı: {0}", &[&e])) }

    // ---------- state ----------
    fn read_all(&self, ops: &[Op]) -> Result<Vec<Val>, String> { ops.iter().map(|o| self.sys.read(o.place)).collect() }
    fn read_like(&self, ops: &[Op], like: &[Val]) -> Result<Vec<Val>, String> { ops.iter().zip(like).map(|(o, v)| self.sys.read_like(o.place, v)).collect() }
    fn is_on(&self, ops: &[Op], now: &[Val]) -> bool {
        ops.iter().zip(now).all(|(o, v)| if *v == Val::Absent { self.sys.unset(o.place).unwrap_or(o.default_on) } else { *v == o.on.value(v) })
    }
    /// Always the live Windows value, never what we remember doing.
    pub fn state(&self, t: &Tweak) -> Result<bool, String> { let o = of(t); Ok(self.is_on(&o, &self.read_all(&o)?)) }
    pub fn state_of(&self, id: &str) -> Result<bool, String> { let o = ops(id).ok_or(tr("Böyle bir ayar yok"))?; Ok(self.is_on(&o, &self.read_all(&o)?)) }

    pub fn list(&self) -> Vec<View> {
        CATALOG.iter().map(|t| {
            let st = self.state(t);
            let missing = t.id == "power_plan" && st != Ok(true) && !self.sys.plan_exists(HIGH_PERFORMANCE);
            let none = t.id == "power_fine" && self.read_all(&of(t)).is_ok_and(|v| v.iter().all(|v| *v == Val::Absent));
            View { id: t.id, shelf: t.shelf, kind: tr(t.kind), title: tr(t.title), what: tr(t.what), cost: tr(t.cost), admin: t.admin, restart: t.restart, anticheat: t.anticheat,
                on: if missing || none { None } else { st.as_ref().ok().copied() },
                problem: if missing { Some(tr("Bu bilgisayarda böyle bir plan yok.").into()) } else if none { Some(tr("Bu bilgisayarda bu güç ayarları yok.").into()) } else { st.err() } }
        }).collect()
    }

    // ---------- change ----------
    pub fn set(&self, id: &str, on: bool) -> Result<(), String> { self.change(id, on, None) }
    fn change(&self, id: &str, on: bool, session: Option<&str>) -> Result<(), String> {
        let t = &ops(id).ok_or(tr("Böyle bir ayar yok"))?[..];
        let before = self.read_all(t)?;
        if self.is_on(t, &before) == on { return Ok(()); }
        let after: Vec<Val> = t.iter().zip(&before).map(|(o, v)| if on { o.on } else { o.off }.value(v)).collect();
        self.commit(id, t, on, before, after, session)
    }
    /// One dial as it stands. The same number everywhere, or None.
    pub fn dial_value(&self, id: &str) -> Result<Option<u32>, String> {
        let now = self.read_all(&ops(id).filter(|_| dial(id).is_some()).ok_or(tr("Böyle bir ayar yok"))?)?;
        Ok(now.iter().find_map(|v| match v { Val::Num(n) => Some(*n), Val::Power { value, .. } => Some(*value), _ => None }).filter(|n| id.contains('@') || *n != 0))
    }
    pub fn dial_view(&self, id: &str) -> Option<DialView> { let d = dial(id)?; Some(DialView { id: id.into(), title: tr(d.title), what: tr(d.what), cost: tr(d.cost), choices: d.named(), range: d.range, value: self.dial_value(id).ok()? }) }
    pub fn turn(&self, id: &str, to: Option<u32>) -> Result<(), String> { self.turn_for(id, to, None) }
    fn turn_for(&self, id: &str, to: Option<u32>, session: Option<&str>) -> Result<(), String> {
        let (d, t) = (dial(id).ok_or(tr("Böyle bir ayar yok"))?, ops(id).ok_or(tr("Böyle bir ayar yok"))?);
        if to.is_some_and(|v| !d.takes(v)) { return Err(tr("Bu değer kullanılamaz").into()); }
        let before = self.read_all(&t)?;
        let after: Vec<Val> = before.iter().map(|v| match v { Val::Power { .. } => Target::Power(to.unwrap_or(0)).value(v), _ if d.nvidia.is_none() => Val::Absent, _ => to.map_or(Val::Absent, Val::Num) }).collect();
        if d.nvidia.is_none() && after.iter().all(|v| *v == Val::Absent) { return Err(tr("Bu bilgisayarda işlemci hızı sınırlanamıyor").into()); }
        if before == after { return Ok(()); }
        self.commit(id, &t, to.is_some(), before, after, session)
    }
    fn commit(&self, id: &str, t: &[Op], on: bool, before: Vec<Val>, after: Vec<Val>, session: Option<&str>) -> Result<(), String> {
        let mut log = self.entries()?;
        // Our own last change still in place? Then go back to exactly what was there before it.
        // A game profile always writes its own entry instead, so the user's change is still there after the game.
        if let Some(e) = log.iter().rev().find(|e| e.tweak == id && e.status == Status::Applied) {
            if session.is_none() && dial(id).is_none() && e.after == before && e.on != on { return self.undo(e.id); }
        }
        // A dial may have been turned several times. Back at a value it had before one of those, everything since then is undone.
        if session.is_none() && dial(id).is_some() {
            let (mut now, mut back) = (&before, None);
            for e in log.iter().rev().filter(|e| e.tweak == id && e.status == Status::Applied) { if e.after != *now || e.session.is_some() { break; } if e.before == after { back = Some(e.id); } now = &e.before; }
            if let Some(first) = back {
                if let Err(x) = self.write_all(t, &after) { let _ = self.write_all(t, &before); return Err(x); }
                for e in log.iter_mut().filter(|e| e.tweak == id && e.id >= first && e.status == Status::Applied) { e.status = Status::Undone; }
                return self.save(&log);
            }
        }
        let entry = Entry { id: log.iter().map(|e| e.id).max().unwrap_or(0) + 1, tweak: id.into(), on, at: crate::now_ms(), before, after, status: Status::Pending, session: session.map(String::from) };
        log.push(entry.clone());
        self.save(&log)?;
        let done = self.write_all(t, &entry.after);
        if done.is_err() { let _ = self.write_all(t, &entry.before); }
        log.last_mut().unwrap().status = if done.is_ok() { Status::Applied } else { Status::Failed };
        self.save(&log)?;
        done
    }
    fn write_all(&self, t: &[Op], vals: &[Val]) -> Result<(), String> {
        if vals.len() != t.len() { return Err(tr("Günlük kaydı bu sürüme uymuyor").into()); }
        for (o, v) in t.iter().zip(vals) { if self.sys.read_like(o.place, v)? != *v { self.sys.write(o.place, v)?; } }
        if self.read_like(t, vals)? == vals { Ok(()) } else { Err(tr("Windows ayarı kabul etmedi, eski hâline döndürüldü").into()) }
    }

    pub fn undo(&self, entry: u64) -> Result<(), String> {
        let mut log = self.entries()?;
        let e = log.iter().find(|e| e.id == entry).cloned().ok_or(tr("Kayıt bulunamadı"))?;
        if e.status != Status::Applied { return Err(tr("Bu kayıt zaten geri alınmış").into()); }
        if log.iter().any(|x| x.id > entry && x.tweak == e.tweak && x.status == Status::Applied) { return Err(tr("Önce bu ayarın daha yeni değişikliğini geri al").into()); }
        let t = &ops(&e.tweak).ok_or(tr("Bu ayar artık yok"))?[..];
        if self.read_like(t, &e.after)? != e.after { return Err(tr("Bu ayar bizden sonra başka bir yerden değiştirilmiş, üstüne yazmadım").into()); }
        if let Err(x) = self.write_all(t, &e.before) { let _ = self.write_all(t, &e.after); return Err(x); }
        log.iter_mut().find(|x| x.id == entry).unwrap().status = Status::Undone;
        self.save(&log)
    }

    /// Puts back changes that were cut off halfway (crash, power loss). Admin ones need the helper, so they are only reported.
    pub fn recover(&self) -> Result<usize, String> {
        let mut log = self.entries()?;
        let mut fixed = 0;
        for e in log.iter_mut().filter(|e| e.status == Status::Pending) {
            if needs_admin(&e.tweak) { continue; }
            let Some(t) = &ops(&e.tweak) else { continue };
            if self.write_all(t, &e.before).is_ok() { e.status = Status::Undone; fixed += 1; }
        }
        if fixed > 0 { self.save(&log)?; }
        Ok(fixed)
    }

    // ---------- game profiles ----------
    /// Puts a game's settings in place. One that fails does not stop the rest; its message comes back.
    pub fn begin_session(&self, game: &str, want: impl IntoIterator<Item = (String, bool)>) -> Vec<String> {
        let mut want: Vec<_> = want.into_iter().filter(|(id, _)| session_ok(id)).collect();
        want.sort_by_key(|(id, _)| id != "power_plan"); // the others belong into the plan the game will run with
        want.into_iter().filter_map(|(id, on)| match held(&id) { Some((d, v)) if on => self.turn_for(d.id, Some(v), Some(game)), Some(_) => Ok(()), None => self.change(&id, on, Some(game)) }.err().map(|e| format!("{}: {e}", title(&id)))).collect()
    }
    /// Undoes whatever game profiles changed. Something changed by hand since then is left as it is.
    pub fn end_session(&self) -> Result<usize, String> {
        let open: Vec<u64> = self.entries()?.iter().rev().filter(|e| e.session.is_some() && e.status == Status::Applied).map(|e| e.id).collect();
        for id in &open {
            if self.undo(*id).is_err() {
                let mut log = self.entries()?;
                if let Some(e) = log.iter_mut().find(|e| e.id == *id) { e.status = Status::Kept; }
                self.save(&log)?;
            }
        }
        Ok(open.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{nvidia, power, sys::{dx_get, dx_set, Real}};
    use std::{cell::{Cell, RefCell}, collections::{HashMap, HashSet}};

    #[derive(Default)]
    struct Fake { unset: Cell<Option<bool>>, vals: RefCell<HashMap<Place, Val>>, plans: RefCell<HashMap<(String, Place), u32>>, fail_after: Cell<Option<u32>> }
    impl Sys for Fake {
        fn read_like(&self, p: Place, like: &Val) -> Result<Val, String> {
            let (Place::Power { .. }, Val::Power { plan, .. }) = (p, like) else { return self.read(p) };
            Ok(Val::Power { plan: plan.clone(), value: self.plans.borrow().get(&(plan.clone(), p)).copied().unwrap_or(7) })
        }
        fn read(&self, p: Place) -> Result<Val, String> {
            if let Place::Power { .. } = p { let Val::Text(plan) = self.read(Place::PowerPlan)? else { unreachable!() }; return self.read_like(p, &Val::Power { plan, value: 0 }); }
            Ok(self.vals.borrow().get(&p).cloned().unwrap_or(match p { Place::MouseAccel => Val::Mouse([6, 10, 1]), Place::StickyKeys => Val::Num(510), Place::PowerPlan => Val::Text("custom".into()), Place::Boot(_) => Val::Num(1), _ => Val::Absent }))
        }
        fn write(&self, p: Place, v: &Val) -> Result<(), String> {
            if let Some(n) = self.fail_after.get() { if n == 0 { self.fail_after.set(None); return Err("boom".into()); } self.fail_after.set(Some(n - 1)); }
            if let Val::Power { plan, value } = v { self.plans.borrow_mut().insert((plan.clone(), p), *value); return Ok(()); }
            self.vals.borrow_mut().insert(p, v.clone()); Ok(())
        }
        fn plan_exists(&self, _: &str) -> bool { true }
        fn unset(&self, _: Place) -> Option<bool> { self.unset.get() }
    }
    fn engine(name: &str) -> Engine<Fake> {
        // Each test owns a fresh folder. Never point `journal` at anything outside it.
        let dir = std::env::temp_dir().join(format!("ties-test-{}-{name}-{}", std::process::id(), crate::now_ms()));
        std::fs::create_dir(&dir).unwrap();
        let journal = dir.join("journal.json");
        Engine { sys: Fake::default(), journal }
    }

    #[test]
    fn every_tweak_goes_on_and_comes_back_exactly() {
        let e = engine("roundtrip");
        for t in CATALOG {
            let (before, was) = (e.read_all(t.ops).unwrap(), e.state(t).unwrap());
            e.set(t.id, !was).unwrap();
            assert_eq!(e.state(t), Ok(!was), "{}", t.id);
            e.set(t.id, was).unwrap();
            assert_eq!(e.read_all(t.ops).unwrap(), before, "{}", t.id);
        }
        assert!(e.entries().unwrap().iter().all(|x| x.status == Status::Undone));
    }
    #[test]
    fn failed_write_rolls_back() {
        let e = engine("fail");
        let t = find("ads").unwrap();
        e.sys.fail_after.set(Some(3));
        assert!(e.set("ads", true).is_err());
        assert!(e.read_all(t.ops).unwrap().iter().all(|v| *v == Val::Absent));
        assert_eq!(e.entries().unwrap()[0].status, Status::Failed);
    }
    #[test]
    fn broken_or_unwritable_journal_blocks_changes() {
        let mut e = engine("corrupt");
        std::fs::write(&e.journal, "{oops").unwrap();
        assert!(e.set("game_mode", false).is_err());
        e.journal = e.journal.with_file_name("folder");
        std::fs::create_dir(&e.journal).unwrap();
        assert!(e.set("game_mode", false).is_err());
        assert!(e.journal.is_dir());
        assert_eq!(e.state(find("game_mode").unwrap()), Ok(true));
    }
    /// Nothing is stored, but Windows does it by itself: shown as on, can be turned off, and undoing leaves nothing behind again.
    #[test]
    fn on_by_windows_own_choice() {
        for id in ["hags", "vrr", "windowed", r"windowed@C:\Games\G\g.exe"] {
            let e = engine("unset");
            assert_eq!(e.state_of(id), Ok(false), "{id}");
            e.sys.unset.set(Some(true));
            assert_eq!(e.state_of(id), Ok(true), "{id}");
            e.set(id, true).unwrap();
            assert!(e.entries().unwrap().is_empty(), "{id}");
            e.set(id, false).unwrap();
            assert_eq!(e.state_of(id), Ok(false), "{id}");
            e.set(id, true).unwrap();
            assert_eq!((e.state_of(id), e.read_all(&ops(id).unwrap()).unwrap().iter().all(|v| *v == Val::Absent)), (Ok(true), true), "{id}");
        }
    }
    #[test]
    fn game_profile_leaves_no_trace() {
        let e = engine("session");
        let plan = || e.sys.read(Place::PowerPlan).unwrap();
        e.set("power_plan", true).unwrap(); // the user's own choice
        let want = || [("power_plan".to_string(), false), ("mouse_accel".to_string(), true), ("hags".to_string(), true)];
        assert!(e.begin_session("G", want()).is_empty());
        assert_eq!((e.state_of("power_plan"), e.state_of("mouse_accel"), e.state_of("hags")), (Ok(false), Ok(true), Ok(false)));
        assert_eq!(e.end_session(), Ok(2));
        assert_eq!((plan(), e.state_of("mouse_accel")), (Val::Text(HIGH_PERFORMANCE.into()), Ok(false)));
        e.undo(1).unwrap(); // and the user's entry still works
        assert_eq!(plan(), Val::Text("custom".into()));
        // Changed by something else while playing: left alone, and not retried forever.
        e.begin_session("G", want());
        e.sys.write(Place::MouseAccel, &Val::Mouse([1, 2, 3])).unwrap();
        e.end_session().unwrap();
        assert_eq!((e.sys.read(Place::MouseAccel).unwrap(), e.end_session()), (Val::Mouse([1, 2, 3]), Ok(0)));
    }
    /// The game's profile switches the plan and turns values in the new plan. Afterwards both plans are as before.
    #[test]
    fn plan_values_return_to_their_own_plan() {
        let e = engine("plans");
        let all = |p: &str| COOL.iter().chain(of(find("power_fine").unwrap()).iter()).map(|o| e.sys.read_like(o.place, &Val::Power { plan: p.into(), value: 0 }).unwrap()).collect::<Vec<_>>();
        e.sys.plans.borrow_mut().extend(COOL.iter().flat_map(|o| ["custom", HIGH_PERFORMANCE].map(|p| ((p.to_string(), o.place), 0))));
        let was = (all("custom"), all(HIGH_PERFORMANCE));
        assert!(e.begin_session("G", [("cool=3500".to_string(), true), ("power_fine".into(), true), ("power_plan".into(), true), ("cool=9".into(), true), ("nv_fps=60".into(), true)]).is_empty());
        assert_eq!((e.dial_value("cool"), e.state_of("power_fine"), all("custom") == was.0), (Ok(Some(3500)), Ok(true), true));
        assert_eq!(e.end_session(), Ok(3));
        assert_eq!((all("custom"), all(HIGH_PERFORMANCE)), was);
    }
    #[test]
    fn dials_turn_and_return() {
        let e = engine("dials");
        let id = r"nv_fps@C:\Games\x.exe";
        for bad in [Some(5), Some(5000)] { assert!(e.turn(id, bad).is_err()); }
        assert!(e.turn(r"nv_power@C:\Games\x.exe", Some(7)).is_err() && e.turn("nv_fps", Some(60)).is_err() && e.turn(r"cool@C:\Games\x.exe", Some(3500)).is_err() && e.turn("nope", None).is_err());
        e.turn(id, Some(60)).unwrap(); e.turn(id, Some(120)).unwrap();
        assert_eq!((e.dial_value(id), e.entries().unwrap()[1].detail().as_deref()), (Ok(Some(120)), Some("120 FPS")));
        e.turn(id, Some(60)).unwrap(); // back to what was there: the same as undoing
        assert_eq!(e.entries().unwrap().iter().map(|x| x.status).collect::<Vec<_>>(), [Status::Applied, Status::Undone]);
        e.turn(id, Some(144)).unwrap(); e.turn(id, Some(90)).unwrap(); e.turn(id, None).unwrap(); // three turns further, straight back to the start
        assert_eq!((e.dial_value(id), e.entries().unwrap().iter().all(|x| x.status == Status::Undone), e.entries().unwrap().len()), (Ok(None), true, 4));
        assert_eq!((title(id).as_str(), title("cool=3500").as_str(), title("boot@run:u:Steam").as_str()), ("x.exe: NVIDIA FPS sınırı", "Serin mod, en çok 3,5 GHz", "Açılış programı: Steam"));
        assert!(needs_admin("boot@run:m:X") && needs_admin("hags") && !needs_admin("boot@run:u:X") && !needs_admin(id));
        e.set("boot@run:u:Steam", false).unwrap();
        assert_eq!(e.state_of("boot@run:u:Steam"), Ok(false));
    }
    #[test]
    fn only_real_program_paths_are_accepted() {
        assert!(ops(r"gpu@C:\Games\a b\x.exe").is_some());
        for bad in [r"gpu@x.exe", r"gpu@C:\x.dll", r"nope@C:\x\y.exe", "gpu@C:\\x\n.exe", "nope", "gpu@", "gpu@éé.exe"] { assert!(ops(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn layer_words_stay_separate() {
        use crate::sys::layer_set;
        assert_eq!(layer_set("", "A", true), "~ A");
        assert_eq!(layer_set("~ A", "A", false), "");
        assert_eq!(layer_set("HIGHDPIAWARE ", "A", true), "HIGHDPIAWARE A");
        assert_eq!(layer_set("~ RUNASADMIN A", "A", false), "~ RUNASADMIN");
    }
    #[test]
    fn undo_respects_outside_changes() {
        let e = engine("outside");
        e.set("power_plan", true).unwrap();
        e.sys.write(Place::PowerPlan, &Val::Text("other".into())).unwrap();
        assert!(e.undo(1).is_err());
        assert_eq!(e.sys.read(Place::PowerPlan), Ok(Val::Text("other".into())));
    }
    #[test]
    fn interrupted_change_is_recovered() {
        let e = engine("crash");
        e.set("mouse_accel", true).unwrap();
        let mut log = e.entries().unwrap();
        log[0].status = Status::Pending;
        e.save(&log).unwrap();
        assert_eq!(e.recover(), Ok(1));
        assert_eq!(e.state(find("mouse_accel").unwrap()), Ok(false));
    }
    #[test]
    fn dx_string_keeps_other_flags() {
        let s = dx_set("VRROptimizeEnable=0;SwapEffectUpgradeEnable=0;", "SwapEffectUpgradeEnable", Some("1"));
        assert_eq!(s, "VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;");
        assert_eq!(dx_get(&s, "VRROptimizeEnable").as_deref(), Some("0"));
        assert_eq!(dx_set("A=1;", "A", None), "");
    }
    #[test]
    fn catalog_is_sane() {
        assert_eq!(CATALOG.iter().map(|t| t.id).collect::<HashSet<_>>().len(), CATALOG.len());
        for t in CATALOG {
            let machine = t.ops.iter().any(|o| matches!(o.place, Place::Dword { hive: Hive::Machine, .. }));
            assert_eq!(machine, t.admin, "{}", t.id);
        }
    }
    /// Mouse, Sticky Keys and power plan have no sandbox, so this writes each one's current value back to real Windows:
    /// it proves Windows accepts our calls and leaves nothing changed.
    #[test]
    fn windows_accepts_our_system_calls() {
        let s = Real::default();
        for p in [Place::MouseAccel, Place::StickyKeys, Place::PowerPlan].into_iter().chain(COOL.iter().chain(find("power_fine").unwrap().ops).map(|o| o.place)) {
            let v = s.read(p).unwrap();
            s.write(p, &v).unwrap();
            assert_eq!(s.read(p).unwrap(), v, "{p:?}");
        }
    }
    /// Same round trip through the real Windows registry, inside a throwaway key.
    #[test]
    fn real_registry_round_trip_in_sandbox() {
        let root = format!(r"Software\TiesTweakerTest{}", std::process::id());
        let journal = engine("registry").journal;
        let e = Engine { sys: Real { sandbox: Some(root.clone()) }, journal };
        for t in CATALOG.iter().filter(|t| t.ops.iter().all(|o| matches!(o.place, Place::Dword { .. } | Place::DxFlag(_)))) {
            let (before, was) = (e.read_all(t.ops).unwrap(), e.state(t).unwrap());
            e.set(t.id, !was).unwrap();
            assert_eq!(e.state(t), Ok(!was), "{}", t.id);
            e.set(t.id, was).unwrap();
            assert_eq!(e.read_all(t.ops).unwrap(), before, "{}", t.id);
        }
        for t in GAME_CATALOG {
            let id = format!(r"{}@C:\Games\Test Game\game.exe", t.id);
            assert_eq!(e.state_of(&id), Ok(false));
            e.set(&id, true).unwrap();
            assert_eq!(e.state_of(&id), Ok(true));
        }
        for t in GAME_CATALOG { e.set(&format!(r"{}@C:\Games\Test Game\game.exe", t.id), false).unwrap(); }
        // Power values go to the throwaway key too, NVIDIA settings to a copy of the driver's profiles.
        let plan = power::active();
        e.turn("cool", Some(3000)).unwrap(); e.set("power_fine", !e.state_of("power_fine").unwrap()).unwrap();
        assert_eq!((e.dial_value("cool"), power::read(plan.as_deref().unwrap(), PROCESSOR, "75b0ae3f-bce0-45a7-8c89-c9611c25e100", true) != Some(3000)), (Ok(Some(3000)), true));
        if nvidia::present() {
            for d in DIALS.iter().filter(|d| d.nvidia.is_some()) { let id = format!(r"{}@C:\Games\Test Game\game.exe", d.id); let v = d.choices.first().map_or(90, |c| c.0); e.turn(&id, Some(v)).unwrap(); assert_eq!(e.dial_value(&id), Ok(Some(v)), "{id}"); }
            let _ = std::fs::remove_file(std::env::temp_dir().join(format!("{}.nvidia", root.replace('\\', "-"))));
        }
        for x in e.entries().unwrap().iter().rev().filter(|x| x.status == Status::Applied && !x.tweak.starts_with("nv_")) { e.undo(x.id).unwrap(); }
        assert!(e.entries().unwrap().iter().all(|x| x.status == Status::Undone || x.tweak.starts_with("nv_")));
        winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).delete_subkey_all(root).unwrap();
    }
}
