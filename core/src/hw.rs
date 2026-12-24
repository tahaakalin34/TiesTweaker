//! Advice for this exact processor and graphics card. Pure: works from names, so every model can be tested.
use crate::lang::{tf, tr};
use serde::Serialize;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Vendor { Nvidia, Amd, Intel, Other }

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Cpu {
    pub vendor: Vendor, pub label: String,
    /// Has fast and slow cores.
    pub hybrid: bool,
    /// Extra game cache on only one of its two halves.
    pub split_x3d: bool, pub x3d: bool,
    /// Runs Memory Integrity in hardware. None = model not recognised.
    pub fast_hvci: Option<bool>,
    /// Desktop 13th/14th gen Intel that can wear out on an old BIOS.
    pub needs_bios: bool,
}

/// First run of digits in a word, and what follows it.
fn digits(w: &str) -> Option<(u32, &str)> {
    let a = w.find(|c: char| c.is_ascii_digit())?;
    let b = w[a..].find(|c: char| !c.is_ascii_digit()).map_or(w.len(), |i| a + i);
    Some((w[a..b].parse().ok()?, &w[b..]))
}

pub fn cpu(name: &str) -> Cpu {
    let up = name.to_uppercase();
    let mut c = Cpu { vendor: Vendor::Other, label: tr("Tanınmayan işlemci").into(), hybrid: false, split_x3d: false, x3d: false, fast_hvci: None, needs_bios: false };
    if up.contains("INTEL") {
        c.vendor = Vendor::Intel;
        c.label = "Intel".into();
        if up.contains("ULTRA") { (c.label, c.hybrid, c.fast_hvci) = ("Intel Core Ultra".into(), true, Some(true)); return c; }
        // "i7-13700K", and since 11th gen also laptop names like "i7-1165G7" or "i5-1240P"
        let Some((tier, n, suffix)) = up.split_whitespace().find_map(|w| { let (t, m) = w.split_once('-')?; let t = t.strip_prefix('I')?.parse::<u32>().ok()?; let (n, s) = digits(m)?; Some((t, n, s)) }) else { return c };
        let gen = if n >= 10000 { n / 1000 } else if (1000..2000).contains(&n) { n / 100 } else { n / 1000 };
        c.label = tf("Intel {0}. nesil", &[&gen]);
        let plain = ["", "F", "T"].contains(&suffix);
        c.hybrid = gen >= 12 && !(plain && n >= 10000 && (tier == 3 || (gen == 12 && n < 12600) || n == 12600));
        c.fast_hvci = Some(gen >= 7);
        c.needs_bios = (gen == 13 || gen == 14) && n >= 10000 && ["", "F", "K", "KF", "KS"].contains(&suffix) && (tier >= 7 || (tier == 5 && n % 1000 >= 600 && suffix.starts_with('K')));
    } else if up.contains("AMD") || up.contains("RYZEN") {
        c.vendor = Vendor::Amd;
        c.label = "AMD".into();
        if up.contains("RYZEN AI") { (c.label, c.fast_hvci) = ("AMD Ryzen AI".into(), Some(true)); return c; }
        let Some((n, suffix)) = up.split("RYZEN").nth(1).and_then(|r| r.split_whitespace().find_map(|w| digits(w).filter(|(n, _)| *n >= 1000))) else { return c };
        c.x3d = suffix.contains("X3D");
        c.split_x3d = c.x3d && n % 1000 >= 900 && !suffix.contains("X3D2"); // X3D2 has the cache on both halves
        c.fast_hvci = Some(n >= 4000 || (n >= 3000 && !suffix.starts_with(['G', 'U', 'H'])));
        c.label = format!("AMD Ryzen {}000{}", n / 1000, if c.x3d { " X3D" } else { "" });
    }
    c
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub vendor: Vendor, pub label: String, pub laptop: bool,
    /// Frame generation that needs HAGS.
    pub frame_gen: bool,
    /// Can use Resizable BAR; `needs_bar` = loses a lot without it.
    pub bar: bool, pub needs_bar: bool,
    /// Only gets security drivers now.
    pub retired: bool,
}

pub fn card(name: &str) -> Card {
    let up = name.to_uppercase();
    let mut c = Card { vendor: Vendor::Other, label: tr("Tanınmayan ekran kartı").into(), laptop: up.contains("LAPTOP") || up.contains("MAX-Q") || up.contains("MOBILE"), frame_gen: false, bar: false, needs_bar: false, retired: false };
    let after = |word: &str| up.split(word).nth(1).and_then(|r| digits(r.split_whitespace().next()?)).map(|x| x.0);
    if up.contains("NVIDIA") || up.contains("GEFORCE") {
        c.vendor = Vendor::Nvidia;
        c.label = "NVIDIA".into();
        if let Some(n) = after("RTX ").filter(|n| (2000..10000).contains(n)) {
            c.label = tf("GeForce RTX {0} serisi", &[&(n / 1000 * 10)]);
            (c.frame_gen, c.bar) = (n >= 4000, n >= 3000);
        } else if let Some(n) = after("GTX ") {
            c.label = tf("GeForce GTX {0} serisi", &[&(if n >= 1000 { n / 100 } else { n / 100 * 100 })]);
            c.retired = n < 1600; // Maxwell and Pascal: Game Ready drivers ended in October 2025
        }
    } else if up.contains("RADEON") || up.contains("AMD") {
        c.vendor = Vendor::Amd;
        c.label = "AMD Radeon".into();
        if let Some(n) = after("RX ") {
            c.laptop |= up.split("RX ").nth(1).and_then(digits).is_some_and(|(_, s)| s.starts_with('M') || s.starts_with('S'));
            c.label = tf("Radeon RX {0} serisi", &[&(if n >= 1000 { n / 1000 * 1000 } else { n / 100 * 100 })]);
            c.bar = n >= 5000;
        }
    } else if up.contains("INTEL") {
        c.vendor = Vendor::Intel;
        c.label = tr("Intel dahili grafik").into();
        if up.contains("ARC") && digits(&up).is_some() { (c.label, c.bar, c.needs_bar) = ("Intel Arc".into(), true, true); }
    }
    c
}

/// `want`: how the switch `tweak` should stand on this PC. None = information only.
#[derive(Serialize, Clone, Debug)]
pub struct Tip { pub tweak: Option<&'static str>, pub want: Option<bool>, pub title: String, pub why: String }

pub struct Pc<'a> { pub cpu: &'a Cpu, pub card: Option<&'a Card>, pub laptop: bool, pub vram_gb: Option<f64>,
    /// Resizable BAR is on; the screen hangs on the fast card. None = could not tell.
    pub bar: Option<bool>, pub direct: Option<bool> }

pub fn advice(p: &Pc) -> Vec<Tip> {
    let mut out = vec![];
    let mut set = |tweak, want, title: &str, why: String| out.push(Tip { tweak: Some(tweak), want: Some(want), title: title.into(), why });
    let c = p.cpu;

    set("game_mode", true, tr("Oyun Modu açık olsun"), if c.split_x3d { tf("{0} işlemcinde oyunu ek önbellekli çekirdeklere Oyun Modu yönlendirir. Kapalıysa ciddi FPS kaybedersin.", &[&c.label]) }
        else if c.hybrid { tr("İşlemcinde hızlı ve yavaş çekirdekler var. Oyun Modu, arka plan işlerini oyunun önünden çeker.").into() } else { tr("Arka plan işleri oyunun önüne geçmez.").into() });
    if c.split_x3d { set("power_plan", false, tr("Dengeli güç planında kal"), tr("Bu modelde Windows, oyunda kullanılmayan çekirdekleri uyutarak çalışır. Yüksek performans planı buna engel olur.").into()); }
    else if p.laptop { set("power_plan", false, tr("Dengeli güç planında kal"), tr("Laptopta işlemci ve ekran kartı aynı soğutmayı paylaşır. Sürekli yüksek hız ısıtır ve oyunda hız düşürtür. İstersen yalnızca bir oyunun profiline koy.").into()); }
    if let Some(g) = p.card.filter(|g| g.frame_gen) { set("hags", true, tr("HAGS açık olsun"), tf("{0} kartların kare üretimi (Frame Generation) HAGS olmadan çalışmaz.", &[&g.label])); }
    set("bg_recording", true, tr("Game Bar arka plan kaydı kapalı olsun"), tr("Son anları saklamak için oyun boyunca ekran kartının kodlayıcısını kullanır.").into());
    set("windowed", true, tr("Pencereli oyun optimizasyonu açık olsun"), tr("Çerçevesiz oynadığın DirectX 10 ve 11 oyunlarında gecikmeyi azaltır.").into());
    if c.fast_hvci == Some(true) { set("memory_integrity", false, tr("Bellek bütünlüğü açık kalsın"), tr("İşlemcin bu korumayı donanımla hızlandırıyor. Kapatmanın getirisi küçük, riski büyük.").into()); }

    let mut note = |title: &str, why: String| out.push(Tip { tweak: None, want: None, title: title.into(), why });
    if c.fast_hvci == Some(false) { note(tr("Bellek bütünlüğü bu işlemcide pahalı"), tr("Bu nesilde koruma yazılımla yapılır ve FPS'e etkisi daha büyüktür. Kapatmadan önce Kanıt Makinesi ile ölç, güvenlik bedelini oku.").into()); }
    if c.needs_bios { note(tr("BIOS'unu güncelle"), tr("13. ve 14. nesil masaüstü Intel işlemciler eski BIOS'ta fazla voltaj alıp kalıcı olarak bozulabiliyor. Düzeltme anakart üreticisinin güncel BIOS'unda.").into()); }
    if c.split_x3d { note(tr("AMD yonga seti sürücüsünü kur, Game Bar'ı kaldırma"), tr("İşlemcinin iki yarısından yalnızca birinde ek önbellek var. Doğru yarıyı seçen parça bu ikisiyle gelir.").into()); }
    if let Some(g) = p.card {
        if g.bar && p.bar != Some(true) { note(if p.bar == Some(false) { tr("Resizable BAR kapalı") } else { tr("Resizable BAR açık mı, bak") }, tf("{0} BIOS'ta Resizable BAR (ya da Smart Access Memory) açıkken {1}.", &[&g.label, &(if g.needs_bar { tr("tasarlandığı hızda çalışır, kapalıyken çok yavaşlar") } else { tr("bazı oyunlarda birkaç FPS kazanır") })])); }
        if g.retired { note(tr("Bu kart için oyun sürücüsü dönemi bitti"), tf("{0} artık en fazla güvenlik güncellemesi alıyor. Yeni sürücüden FPS bekleme, yine de güvenlik için kur.", &[&g.label])); }
        if p.laptop && g.vendor == Vendor::Nvidia && p.direct != Some(true) { note(tr("MUX anahtarın varsa kullan"), tr("Laptopunun kendi programında \"yalnızca NVIDIA GPU\" gibi bir seçenek varsa, oyunda görüntü dahili karttan dolaşmaz. FPS artar, pil daha çabuk biter.").into()); }
    }
    if let Some(v) = p.vram_gb.filter(|v| *v > 0.0 && *v <= 8.5) { note(tr("Doku kalitesini en üstte tutma"), tf("{0} GB ekran belleği yeni oyunlarda dolabiliyor. Dolunca ortalama FPS iyi görünse de oyun takılır. Dokuyu bir kademe düşür.", &[&(v.round())])); }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn processors() {
        let c = |n: &str| { let c = cpu(n); (c.label, c.hybrid, c.split_x3d, c.fast_hvci, c.needs_bios) };
        assert_eq!(c("13th Gen Intel(R) Core(TM) i9-13900HX"), ("Intel 13. nesil".into(), true, false, Some(true), false));
        assert_eq!(c("Intel(R) Core(TM) i7-14700K"), ("Intel 14. nesil".into(), true, false, Some(true), true));
        assert_eq!(c("12th Gen Intel(R) Core(TM) i5-12400F"), ("Intel 12. nesil".into(), false, false, Some(true), false));
        assert_eq!(c("12th Gen Intel(R) Core(TM) i5-12500H").1, true);
        assert_eq!(c("Intel(R) Core(TM) i5-13400F"), ("Intel 13. nesil".into(), true, false, Some(true), false));
        assert_eq!(c("11th Gen Intel(R) Core(TM) i7-1165G7 @ 2.80GHz").0, "Intel 11. nesil");
        assert_eq!(c("Intel(R) Core(TM) i7-6700K CPU @ 4.00GHz"), ("Intel 6. nesil".into(), false, false, Some(false), false));
        assert_eq!(c("Intel(R) Core(TM) Ultra 9 285K").0, "Intel Core Ultra");
        assert_eq!(c("AMD Ryzen 7 7800X3D 8-Core Processor"), ("AMD Ryzen 7000 X3D".into(), false, false, Some(true), false));
        assert!(c("AMD Ryzen 9 7950X3D 16-Core Processor").2 && c("AMD Ryzen 9 7945HX3D with Radeon Graphics").2 && !c("AMD Ryzen 7 9800X3D 8-Core Processor").2 && !c("AMD Ryzen 9 9950X3D2 16-Core Processor").2);
        assert_eq!((c("AMD Ryzen 5 2600 Six-Core Processor").3, c("AMD Ryzen 5 3600 6-Core Processor").3, c("AMD Ryzen 5 3500U with Radeon Vega Mobile Gfx").3), (Some(false), Some(true), Some(false)));
        assert_eq!(c("Snapdragon(R) X Elite").3, None);
    }
    #[test]
    fn cards() {
        let g = card("NVIDIA GeForce RTX 4070 Laptop GPU");
        assert_eq!((g.label.as_str(), g.laptop, g.frame_gen, g.bar, g.retired), ("GeForce RTX 40 serisi", true, true, true, false));
        assert_eq!((card("NVIDIA GeForce GTX 1060 6GB").label, card("NVIDIA GeForce GTX 1060 6GB").retired), ("GeForce GTX 10 serisi".into(), true));
        assert_eq!((card("NVIDIA GeForce GTX 1660 SUPER").label, card("NVIDIA GeForce GTX 1660 SUPER").retired), ("GeForce GTX 16 serisi".into(), false));
        assert_eq!((card("NVIDIA GeForce GTX 970").label.as_str(), card("NVIDIA GeForce RTX 2060").frame_gen), ("GeForce GTX 900 serisi", false));
        assert_eq!((card("AMD Radeon RX 7800 XT").label.as_str(), card("AMD Radeon RX 7800 XT").laptop, card("AMD Radeon RX 7600M XT").laptop), ("Radeon RX 7000 serisi", false, true));
        assert_eq!((card("AMD Radeon RX 580 Series").label.as_str(), card("AMD Radeon RX 580 Series").bar), ("Radeon RX 500 serisi", false));
        assert!(card("Intel(R) Arc(TM) A770 Graphics").needs_bar && !card("Intel(R) UHD Graphics").needs_bar);
    }
    #[test]
    fn advice_fits_the_model() {
        let want = |c: &str, g: &str, laptop, id| { let (c, g) = (cpu(c), card(g)); advice(&Pc { cpu: &c, card: Some(&g), laptop, vram_gb: None, bar: None, direct: None }).iter().find(|t| t.tweak == Some(id)).and_then(|t| t.want) };
        assert_eq!(want("AMD Ryzen 9 7950X3D", "NVIDIA GeForce RTX 4090", false, "power_plan"), Some(false));
        assert_eq!(want("AMD Ryzen 7 7800X3D", "NVIDIA GeForce RTX 4090", false, "power_plan"), None);
        assert_eq!(want("AMD Ryzen 7 7800X3D", "NVIDIA GeForce RTX 4090", false, "hags"), Some(true));
        assert_eq!(want("AMD Ryzen 7 7800X3D", "NVIDIA GeForce RTX 3080", false, "hags"), None);
        assert_eq!(want("Intel(R) Core(TM) i7-6700K", "NVIDIA GeForce GTX 970", false, "memory_integrity"), None);
        let (c, g) = (cpu("x"), card("NVIDIA GeForce RTX 4070 Laptop GPU"));
        for t in advice(&Pc { cpu: &c, card: Some(&g), laptop: true, vram_gb: Some(8.0), bar: None, direct: None }) { assert!(t.tweak.is_none_or(|id| crate::tweaks::find(id).is_some())); }
    }
}
