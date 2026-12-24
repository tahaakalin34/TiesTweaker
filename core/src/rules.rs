//! Turns facts into advice. Pure: no system access, so every rule can be tested with a made-up PC.
use crate::lang::{tf, tr};
use crate::scan::{self, Snapshot};
use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Level { Fix, Look, Ok }

/// `tweak` names the switch on the bench that fixes this, when we have one.
#[derive(Serialize, Clone, Debug)]
pub struct Finding { pub id: String, pub level: Level, pub title: String, pub detail: String, pub how: Option<&'static str>, pub tweak: Option<&'static str> }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report { pub taken_at: u64, pub snapshot: Snapshot, pub findings: Vec<Finding> }

pub fn report() -> Report {
    let (taken_at, snapshot) = (crate::now_ms(), scan::take());
    Report { findings: evaluate(&snapshot, (taken_at / 86_400_000) as i64), taken_at, snapshot }
}

fn num(v: f64) -> String { let s = format!("{v:.1}"); let n = s.strip_suffix(".0").map(String::from).unwrap_or(s); crate::lang::point(n) }

/// Days since 1970 for an ISO date (Howard Hinnant's civil calendar formula).
fn day_number(iso: &str) -> Option<i64> {
    let p: Vec<i64> = iso.split('-').map(str::parse).collect::<Result<_, _>>().ok()?;
    let [y, m, d] = p[..] else { return None };
    let y = if m <= 2 { y - 1 } else { y };
    let (era, mp) = (y.div_euclid(400), (m + 9) % 12);
    let yoe = y - era * 400;
    Some(era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * mp + 2) / 5 + d - 1 - 719468)
}

pub fn evaluate(s: &Snapshot, today: i64) -> Vec<Finding> {
    use Level::*;
    let mut f: Vec<Finding> = vec![];
    let mut add = |id: &str, level, title: String, detail: String, how, tweak| f.push(Finding { id: id.into(), level, title, detail, how, tweak });

    for (i, d) in s.displays.iter().enumerate() {
        let (id, res) = (format!("hz{i}"), format!("{}×{}", d.width, d.height));
        if d.hz + 1 < d.max_hz { add(&id, Fix, tf("Ekranın {0} Hz'de kalmış", &[&d.hz]), tf("{0} çözünürlükte {1} Hz destekliyor.", &[&res, &d.max_hz]), Some(tr("Ayarlar > Sistem > Ekran > Gelişmiş ekran > Yenileme hızı")), None) }
        else { add(&id, Ok, tf("Ekran {0} Hz", &[&d.hz]), tf("{0} için en yüksek değer.", &[&res]), None, None) }
    }

    for (i, d) in s.displays.iter().enumerate().filter(|(_, d)| d.vrr.is_some()) {
        if d.vrr == Some(true) { add(&format!("vrr{i}"), Ok, tr("G-SYNC açık").into(), tf("{0} oyunun hızına uyuyor.", &[&d.name]), None, None) }
        else { add(&format!("vrr{i}"), Look, tr("G-SYNC kapalı").into(), tf("{0} destekliyor ama kapalı. Açınca görüntü yırtılmadan akıcı kalır.", &[&d.name]), Some(tr("NVIDIA Denetim Masası > Ekran > G-SYNC'i ayarla")), None) }
    }
    if s.windows.vrr == Some(false) && s.displays.iter().all(|d| d.vrr.is_none()) { add("vrr", Look, tr("Değişken yenileme hızı kapalı").into(), tr("Ekranın FreeSync ya da G-SYNC destekliyorsa çerçevesiz oyunlarda yırtılmayı azaltır.").into(), None, Some("vrr")) }

    let speeds: Vec<_> = s.ram_modules.iter().filter_map(|m| Some((m.running_mts?, m.rated_mts?))).collect();
    if let Some((run, rated)) = speeds.iter().find(|(run, rated)| run + 10 < *rated) {
        add("ramspeed", Fix, tr("RAM yavaş çalışıyor").into(), tf("{0} MT/s çalışıyor, {1} MT/s destekliyor.", &[&run, &rated]), Some(tr("BIOS'ta XMP ya da EXPO profilini aç. Laptoplarda bu ayar çoğu zaman yoktur.")), None);
    } else if let Some((run, _)) = speeds.first() { add("ramspeed", Ok, tr("RAM tam hızda").into(), format!("{run} MT/s."), None, None) }

    if s.ram_modules.len() == 1 { add("ramlayout", Look, tr("Tek RAM modülü takılı").into(), tr("İkinci modül bant genişliğini artırır, işlemciye bağlı oyunlarda fark edebilir.").into(), None, None) }
    else if s.ram_modules.windows(2).any(|w| w[0].size_gb != w[1].size_gb) {
        let sizes: Vec<_> = s.ram_modules.iter().map(|m| num(m.size_gb)).collect();
        add("ramlayout", Look, tr("RAM modülleri eşit değil").into(), tf("{0} GB. Fazla kalan kısım tek kanal çalışır. Acil değil, yükseltirken eşit çift al.", &[&(sizes.join(" + "))]), None, None);
    }
    if s.memory.load_percent >= 85 { add("ramload", Look, tf("RAM %{0} dolu", &[&s.memory.load_percent]), tf("{0} GB boş. Oyundan önce listeden kullanmadıklarını kapat.", &[&(num(s.memory.free_gb))]), None, None) }
    else { add("ramload", Ok, tr("RAM'de yer var").into(), tf("{0} GB'ın {1} GB'ı boş.", &[&(num(s.memory.total_gb)), &(num(s.memory.free_gb))]), None, None) }

    let strong = s.gpus.iter().find(|g| !g.integrated);
    if let (Some(g), true) = (strong, s.gpus.iter().any(|g| g.integrated)) {
        let n = s.windows.gpu_preference_count;
        add("hybrid", Look, tr("İki ekran kartın var").into(), if n > 0 { tf("{0} program güçlü karta atanmış. Oyunlarının listede olduğundan emin ol.", &[&n]) } else { tf("Hiçbir oyun elle {0} kartına atanmamış. Windows genelde doğru seçer ama garanti değil.", &[&g.name]) },
            Some(tr("Ayarlar > Sistem > Ekran > Grafikler > oyunu seç > Yüksek performans")), None);
    }
    if let (Some(g), Some(d), true) = (strong, s.displays.iter().find(|d| d.primary), s.gpus.iter().any(|g| g.integrated)) {
        let weak = scan::integrated(&d.card);
        if weak && s.laptop { add("path", Look, tr("Görüntü dahili karttan geçiyor").into(), tf("{0} kareyi çizer, dahili kart ekrana taşır. MUX anahtarlı laptoplarda bu ara durak kalkar, FPS genelde artar.", &[&g.name]), Some(tr("Laptop üreticisinin programında MUX, \"Ultimate\" ya da \"Yalnızca NVIDIA GPU\" seçeneği. Her laptopta yoktur, pil daha çabuk biter.")), None) }
        else if weak { add("path", Fix, tr("Monitör anakarta takılı").into(), tf("Görüntü {0} üzerinden değil, işlemcinin içindeki karttan çıkıyor.", &[&g.name]), Some(tr("Monitör kablosunu kasanın arkasında, ekran kartının üstündeki girişe tak.")), None) }
        else { add("path", Ok, tr("Ekran doğrudan güçlü karta bağlı").into(), tf("Görüntü {0} kartından çıkıyor.", &[&g.name]), None, None) }
    }
    if let Some((g, on)) = strong.and_then(|g| Some((g, g.bar?))).filter(|(g, _)| crate::hw::card(&g.name).bar) {
        if on { add("bar", Ok, tr("Resizable BAR açık").into(), tr("İşlemci, ekran kartı belleğinin tamamını tek seferde görüyor.").into(), None, None) }
        else { add("bar", Look, tr("Resizable BAR kapalı").into(), tf("{0} destekliyor. Çoğu oyunda yüzde birkaç FPS kazandırır, birkaç oyunu yavaşlatır.", &[&g.name]), Some(tr("BIOS'ta \"Above 4G Decoding\" ve \"Re-Size BAR\" (AMD'de \"Smart Access Memory\"). Laptoplarda bu ayar çoğu zaman yoktur.")), None) }
    }
    if let Some((build, rev)) = s.update.filter(|(b, _)| [26100, 26200, 26300].contains(b)) {
        if rev < 9711 { add("mouse", Look, tr("Fare takılması düzeltmesi eksik").into(), tf("Microsoft bazı oyunlarda farenin takılmasını Ekim 2026 güncellemesiyle düzeltti. Sende {0}.{1} kurulu, {2}.9711 ve üstü gerekiyor.", &[&build, &rev, &build]), Some(tr("Ayarlar > Windows Update > Güncelleştirmeleri denetle (KB5127648 ya da daha yenisi)")), None) }
        else { add("mouse", Ok, tr("Fare takılması düzeltmesi kurulu").into(), tf("Windows {0}.{1}, Ekim 2026 düzeltmesini içeriyor.", &[&build, &rev]), None, None) }
    }
    if let Some((g, day)) = strong.and_then(|g| Some((g, day_number(g.driver_date.as_ref()?)?))) {
        let age = today - day;
        if age > 180 { add("driver", Look, tr("Ekran kartı sürücüsü eski").into(), tf("{0}: {1} aylık.", &[&g.name, &(age / 30)]), Some(tr("Üreticinin kendi sitesinden güncelle.")), None) }
        else { add("driver", Ok, tr("Ekran kartı sürücüsü yeni sayılır").into(), tf("{0}: {1} günlük.", &[&g.name, &(age.max(0))]), None, None) }
    }

    let plan = s.power.plan_name.as_deref().unwrap_or(tr("Etkin plan"));
    if let Some(max @ 0..=99) = s.power.cpu_max_percent {
        add("cpumax", Fix, tf("İşlemci %{0} ile sınırlı", &[&max]), tf("\"{0}\" fişteyken işlemciyi kısıyor. Sıcaklık için bilerek yaptıysan kalsın.", &[&plan]), Some(tr("Denetim Masası > Güç Seçenekleri > Gelişmiş > İşlemci güç yönetimi > En yüksek durum")), None);
    }
    if s.power.plan_id.as_deref() == Some("a1841308-3541-4fab-bc81-f71556f20b4a") { add("plan", Fix, tr("Güç tasarrufu planı açık").into(), tr("Oyunda performansı düşürür.").into(), None, Some("power_plan")) }
    else if s.power.plan_id.is_some() { add("plan", Ok, tr("Güç planı uygun").into(), tf("\"{0}\" etkin.", &[&plan]), None, None) }
    if s.power.on_battery == Some(true) { add("battery", Look, tr("Pilde çalışıyorsun").into(), tr("Laptoplar pilde ekran kartını ciddi biçimde kısar. Oynarken fişe tak.").into(), None, None) }

    let w = &s.windows;
    if w.game_mode { add("gamemode", Ok, tr("Oyun Modu açık").into(), tr("Windows oyuna öncelik veriyor.").into(), None, None) }
    else { add("gamemode", Fix, tr("Oyun Modu kapalı").into(), tr("Oyun sırasında arka plan işlerini geri çeker.").into(), None, Some("game_mode")) }
    if w.background_recording { add("dvr", Fix, tr("Game Bar sürekli kayıtta").into(), tr("Son anları kaydetmek için oyun boyunca çalışır ve FPS yer.").into(), None, Some("bg_recording")) }
    match w.hags {
        Some(false) => add("hags", Look, tr("HAGS kapalı").into(), tr("DLSS kare üretimi bunu ister. Diğer oyunlarda etkisi değişir.").into(), None, Some("hags")),
        Some(true) => add("hags", Ok, tr("HAGS açık").into(), tr("Kare üretimi için gerekli ayar hazır.").into(), None, None),
        None => {}
    }
    if w.windowed_optimizations == Some(false) { add("windowed", Look, tr("Pencereli oyun optimizasyonu kapalı").into(), tr("Çerçevesiz oynanan DirectX 10 ve 11 oyunlarında gecikmeyi azaltır.").into(), None, Some("windowed")) }
    match w.memory_integrity {
        Some(true) => add("hvci", Ok, tr("Bellek bütünlüğü açık").into(), tr("Zararlı sürücülerden korur, bazı oyunlarda birkaç FPS yiyebilir. Açık kalması önerilir.").into(), None, None),
        Some(false) => add("hvci", Look, tr("Bellek bütünlüğü kapalı").into(), tr("Bir güvenlik koruman eksik. Bilerek kapatmadıysan aç.").into(), Some(tr("Windows Güvenliği > Cihaz güvenliği > Çekirdek yalıtımı")), None),
        None => {}
    }

    if s.recorders.is_empty() { add("recorders", Ok, tr("Kayıt programı açık değil").into(), tr("Bildiğimiz kaydedici ve overlay'lerden hiçbiri çalışmıyor.").into(), None, None) }
    else { add("recorders", Look, tf("{0} kayıt/overlay programı açık", &[&(s.recorders.len())]), tf("{0}. Kayıt almıyorsan oyundan önce kapat.", &[&(s.recorders.join(", "))]), None, None) }
    let on = s.startup.iter().filter(|x| x.enabled).count();
    if on > 8 { add("startup", Look, tf("{0} program Windows'la açılıyor", &[&on]), tr("Açılışı uzatır ve RAM tutar. Kullanmadıklarını tek tek kapat.").into(), None, None) }
    else { add("startup", Ok, tr("Açılış listesi makul").into(), tf("{0} program Windows'la açılıyor.", &[&on]), None, None) }

    for d in s.drives.iter().filter(|d| d.total_gb >= 20.0) { // skips recovery and driver partitions
        let (id, pct) = (format!("disk{}", d.name), 100.0 * d.free_gb / d.total_gb);
        if pct < 10.0 { add(&id, Fix, tf("{0} neredeyse dolu", &[&d.name]), tf("{0} GB (%{1}) boş. Dolu SSD yavaşlar, güncellemeler sığmaz.", &[&format_args!("{:.0}", d.free_gb), &format_args!("{:.0}", pct)]), Some(tr("Ayarlar > Sistem > Depolama")), None) }
        else { add(&id, Ok, tf("{0} diskinde yer var", &[&d.name]), tf("{0} GB'ın {1} GB'ı boş.", &[&format_args!("{:.0}", d.total_gb), &format_args!("{:.0}", d.free_gb)]), None, None) }
    }
    f.sort_by_key(|x| x.level);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::*;
    const TODAY: i64 = 20808; // 2026-12-21

    fn healthy() -> Snapshot {
        let ram = RamModule { size_gb: 16.0, rated_mts: Some(5600), running_mts: Some(5600), ..Default::default() };
        Snapshot {
            gpus: vec![Gpu { name: "RTX 4070".into(), driver_date: Some("2026-12-01".into()), ..Default::default() }],
            ram_modules: vec![ram.clone(), ram], memory: Memory { total_gb: 32.0, free_gb: 20.0, load_percent: 38 },
            displays: vec![Display { hz: 165, max_hz: 165, ..Default::default() }],
            power: Power { plan_id: Some("x".into()), cpu_max_percent: Some(100), on_battery: Some(false), ..Default::default() },
            windows: Windows { game_mode: true, hags: Some(true), windowed_optimizations: Some(true), memory_integrity: Some(true), ..Default::default() },
            drives: vec![Drive { name: "C:".into(), total_gb: 1000.0, free_gb: 500.0, system: true }],
            ..Default::default()
        }
    }
    fn level(change: impl Fn(&mut Snapshot), id: &str) -> Option<Level> {
        let mut s = healthy();
        change(&mut s);
        evaluate(&s, TODAY).into_iter().find(|f| f.id == id).map(|f| f.level)
    }

    #[test]
    fn healthy_pc_has_no_complaints() { assert!(evaluate(&healthy(), TODAY).iter().all(|f| f.level == Level::Ok)); }
    #[test]
    fn problems_are_found() {
        use Level::*;
        assert_eq!(level(|s| s.displays[0].hz = 60, "hz0"), Some(Fix));
        assert_eq!(level(|s| (s.displays[0].hz, s.displays[0].max_hz) = (59, 60), "hz0"), Some(Ok));
        assert_eq!(level(|s| s.ram_modules[1].running_mts = Some(4800), "ramspeed"), Some(Fix));
        assert_eq!(level(|s| { s.ram_modules.pop(); }, "ramlayout"), Some(Look));
        assert_eq!(level(|s| s.power.cpu_max_percent = Some(99), "cpumax"), Some(Fix));
        assert_eq!(level(|s| s.windows.game_mode = false, "gamemode"), Some(Fix));
        assert_eq!(level(|s| s.gpus[0].driver_date = Some("2026-01-01".into()), "driver"), Some(Look));
        assert_eq!(level(|s| s.drives[0].free_gb = 50.0, "diskC:"), Some(Fix));
    }
    #[test]
    fn screen_path_bar_mouse_and_refresh() {
        use Level::*;
        let two = |s: &mut Snapshot, laptop, card: &str| { s.laptop = laptop; s.gpus[0].name = "NVIDIA GeForce RTX 4070".into(); s.gpus.push(Gpu { name: "Intel(R) UHD Graphics".into(), integrated: true, ..Default::default() }); s.displays[0].primary = true; s.displays[0].card = card.into(); };
        assert_eq!(level(|s| two(s, true, "Intel(R) UHD Graphics"), "path"), Some(Look));
        assert_eq!(level(|s| two(s, false, "Intel(R) UHD Graphics"), "path"), Some(Fix));
        assert_eq!(level(|s| two(s, true, "NVIDIA GeForce RTX 4070"), "path"), Some(Ok));
        assert_eq!(level(|s| s.gpus[0].name = "NVIDIA GeForce RTX 4070".into(), "path"), None); // one card, nothing to say
        let bar = |on| level(move |s| { s.gpus[0].name = "NVIDIA GeForce RTX 4070".into(); s.gpus[0].bar = on; }, "bar");
        assert_eq!((bar(Some(true)), bar(Some(false)), bar(None)), (Some(Ok), Some(Look), None));
        assert_eq!(level(|s| { s.gpus[0].name = "NVIDIA GeForce GTX 1060".into(); s.gpus[0].bar = Some(false); }, "bar"), None); // cannot use it
        let mouse = |b, r| level(move |s| s.update = Some((b, r)), "mouse");
        assert_eq!((mouse(26200, 9710), mouse(26200, 9711), mouse(26300, 10251), mouse(22631, 1)), (Some(Look), Some(Ok), Some(Ok), None));
        assert_eq!((level(|s| s.displays[0].vrr = Some(false), "vrr0"), level(|s| s.displays[0].vrr = Some(true), "vrr0"), level(|s| s.windows.vrr = Some(false), "vrr")), (Some(Look), Some(Ok), Some(Look)));
        assert_eq!(level(|s| { s.windows.vrr = Some(false); s.displays[0].vrr = Some(true); }, "vrr"), None);
    }
    /// What this very PC answers. Run: cargo test this_pc -- --ignored --nocapture
    #[test]
    #[ignore]
    fn this_pc() {
        let t = std::time::Instant::now();
        let r = report();
        println!("{} ms, laptop {}, update {:?}, bars {:?}, screens {:?}, vrr flag {:?}", t.elapsed().as_millis(), r.snapshot.laptop, r.snapshot.update, r.snapshot.gpus.iter().map(|g| (&g.name, g.bar)).collect::<Vec<_>>(), r.snapshot.displays.iter().map(|d| (&d.card, d.vrr, d.primary)).collect::<Vec<_>>(), r.snapshot.windows.vrr);
        for f in r.findings.iter().filter(|f| ["path", "bar", "mouse", "vrr", "vrr0", "startup"].contains(&f.id.as_str())) { println!("{:?} {} | {}", f.level, f.title, f.detail); }
        let t = std::time::Instant::now();
        let l = crate::startup::list(&crate::sys::Real::default());
        println!("startup {} ms, speed {:?}, cores {:?}", t.elapsed().as_millis(), crate::power::speed(), crate::cores::choice());
        for i in l { println!("{} {} | {:?} | {} | {:.0} MB{}", if i.on { "+" } else { "-" }, i.name, i.maker, i.id, i.mb, if i.admin { " | admin" } else { "" }); }
        let t = std::time::Instant::now();
        println!("nvidia {:?} in {} ms", crate::nvidia::read(None, r"C:\Games\cs2.exe", &[0x1083_5002, 0x1057_EB71, 0x00A8_79CF, 0x007B_A09E, 0x00CE_2691]), t.elapsed().as_millis());
    }
    #[test]
    fn unreadable_values_stay_silent() {
        assert_eq!(level(|s| s.power.cpu_max_percent = None, "cpumax"), None);
        assert_eq!(level(|s| s.windows.hags = None, "hags"), None);
        assert_eq!(level(|s| s.ram_modules.iter_mut().for_each(|m| m.rated_mts = None), "ramspeed"), None);
    }
    #[test]
    fn calendar() { assert_eq!((day_number("1970-01-01"), day_number("2026-12-21")), (Some(0), Some(TODAY))); }
    #[test]
    fn linked_tweaks_exist() {
        let mut s = healthy();
        s.windows = Windows { hags: Some(false), windowed_optimizations: Some(false), background_recording: true, ..Default::default() };
        s.power.plan_id = Some("a1841308-3541-4fab-bc81-f71556f20b4a".into());
        let linked: Vec<_> = evaluate(&s, TODAY).into_iter().filter_map(|f| f.tweak).collect();
        assert_eq!(linked.len(), 5);
        assert!(linked.iter().all(|id| crate::tweaks::find(id).is_some()));
    }
}
