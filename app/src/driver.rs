//! Finds, downloads, checks and starts the maker's own graphics driver installer.
//! We never install silently: the installer opens and the user decides. Nothing runs unless its signature belongs to the maker.
use ties_core::lang::{tf, tr};
use crate::{base, host, lock};
use serde::Serialize;
use std::{fs, os::windows::{fs::OpenOptionsExt, process::CommandExt}, path::PathBuf, process::{Command, Stdio}, sync::{atomic::{AtomicBool, Ordering}, Mutex}, time::Duration};
use tauri::{AppHandle, Emitter, State};
use ties_core::{drivers::{self, Latest}, hw::{self, Card, Cpu, Pc, Tip, Vendor}, scan};

#[derive(Default)]
pub struct Drivers { found: Mutex<Option<(Vendor, Latest)>>, busy: Mutex<()>, cancel: AtomicBool }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuView { name: String, card: Card, integrated: bool, driver: Option<String>, date: Option<String>, vram_gb: Option<f64> }
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware { cpu_name: String, cpu: Cpu, gpus: Vec<GpuView>, laptop: bool, tips: Vec<Tip>, downloaded: Option<String> }

fn gpus() -> Vec<GpuView> {
    let mut v: Vec<_> = scan::gpus().into_iter().map(|g| { let card = hw::card(&g.name);
        GpuView { driver: g.driver_version.map(|d| if card.vendor == Vendor::Nvidia { drivers::nvidia_version(&d).unwrap_or(d) } else { d }), date: g.driver_date, vram_gb: g.vram_gb, integrated: g.integrated, name: g.name, card } }).collect();
    v.sort_by_key(|g| g.integrated);
    v
}

#[tauri::command(async)]
pub fn hardware(d: State<Drivers>) -> Hardware {
    let (cpu_name, gpus, laptop) = (scan::cpu_name().unwrap_or_else(|| tr("Okunamadı").into()), gpus(), scan::laptop());
    let cpu = hw::cpu(&cpu_name);
    let main = gpus.first();
    let tips = hw::advice(&Pc { cpu: &cpu, card: main.map(|g| &g.card), laptop, vram_gb: main.filter(|g| !g.integrated).and_then(|g| g.vram_gb),
        bar: main.and_then(|g| scan::gpus().into_iter().find(|x| x.name == g.name)?.bar), direct: scan::displays().iter().find(|d| d.primary).map(|d| !scan::integrated(&d.card)) });
    let downloaded = lock(&d.found).as_ref().filter(|f| file(&f.1).is_file()).map(|f| f.1.version.clone());
    Hardware { cpu_name, cpu, gpus, laptop, tips, downloaded }
}

fn system32(exe: &str) -> PathBuf { PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(exe) }
/// Windows' own curl. Sends nothing about the user: a plain program name and the address.
fn curl() -> Command {
    let mut c = Command::new(system32("curl.exe"));
    c.args(["-q", "--silent", "--show-error", "--fail", "--proto", "=https", "--user-agent", "TiesTweaker", "--referer", "https://www.amd.com/"]).creation_flags(0x0800_0000).stdin(Stdio::null());
    c
}
fn get(url: &str) -> Result<String, String> {
    let o = curl().args(["--compressed", "--max-time", "30", "--max-filesize", "8000000", url]).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(tr("Üreticinin sitesine ulaşılamadı. İnternetini kontrol et.").into()) }
}
fn file(l: &Latest) -> PathBuf { base().join("drivers").join(&l.file) }

#[tauri::command(async)]
pub fn driver_check(d: State<Drivers>) -> Result<Latest, String> {
    let g = gpus().into_iter().find(|g| !g.integrated || g.card.vendor == Vendor::Amd).ok_or(tr("Harici ekran kartı bulunamadı"))?;
    let latest = match g.card.vendor {
        Vendor::Nvidia => {
            const LISTS: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=";
            let (series, product) = drivers::nvidia_product(&get(&format!("{LISTS}2"))?, &get(&format!("{LISTS}3"))?, &g.name, g.card.laptop || scan::laptop()).ok_or(tr("NVIDIA'nın listesinde bu model yok"))?;
            let os = if scan::windows_build() >= 22000 { 135 } else { 57 };
            let raw = scan::gpus().into_iter().find(|x| x.name == g.name).and_then(|x| x.driver_version);
            drivers::nvidia_latest(&get(&format!("https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psfid={series}&pfid={product}&osID={os}&languageCode=1033&beta=0&isWHQL=1&dltype=-1&dch=1&upCRD=0&sort1=0&numberOfResults=1"))?, raw.as_deref())?
        }
        Vendor::Amd => drivers::amd_latest(&get(drivers::AMD_PAGE)?)?,
        _ => return Err(tr("Bu kartın sürücüsü için üreticinin sayfasını kullan").into()),
    };
    *lock(&d.found) = Some((g.card.vendor, latest.clone()));
    Ok(latest)
}

#[derive(Serialize, Clone)]
struct Progress { done: u64, total: u64 }

#[tauri::command(async)]
pub fn driver_download(app: AppHandle, d: State<Drivers>) -> Result<(), String> {
    let _one = d.busy.try_lock().map_err(|_| tr("Zaten iniyor"))?;
    let (vendor, l) = lock(&d.found).clone().ok_or(tr("Önce sürücüyü ara"))?;
    drivers::trusted(&l.url).ok_or(tr("Adres güvenilir değil"))?;
    let head = curl().args(["--head", "--max-time", "20", &l.url]).output().map_err(|e| e.to_string())?;
    let total: u64 = String::from_utf8_lossy(&head.stdout).lines().find_map(|x| x.to_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).ok_or(tr("Dosyaya ulaşılamadı"))?;
    let (out, part) = (file(&l), file(&l).with_extension("part"));
    fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
    let have = fs::metadata(&part).map_or(0, |m| m.len());
    if have > total { let _ = fs::remove_file(&part); }
    if scan::free_bytes(&base()).is_some_and(|f| f < total * 3) { return Err(tf("Diskte yer az. İndirme ve kurulum için {0} GB boş yer gerekiyor.", &[&((total * 3).div_ceil(1 << 30))])); }
    d.cancel.store(false, Ordering::Relaxed);
    if have != total {
        let mut child = curl().args(["--continue-at", "-", "--retry", "3", "--output"]).arg(&part).arg(&l.url).spawn().map_err(|e| e.to_string())?;
        let ok = loop {
            if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { break s.success(); }
            if d.cancel.load(Ordering::Relaxed) { let _ = child.kill(); let _ = child.wait(); return Err(tr("İndirme durduruldu. Tekrar başlatınca kaldığı yerden devam eder.").into()); }
            let _ = app.emit("driver", Progress { done: fs::metadata(&part).map_or(0, |m| m.len()), total });
            std::thread::sleep(Duration::from_millis(400));
        };
        if !ok || fs::metadata(&part).map_or(0, |m| m.len()) != total { return Err(tr("İndirme yarıda kesildi. Tekrar başlatınca kaldığı yerden devam eder.").into()); }
    }
    fs::rename(&part, &out).map_err(|e| e.to_string())?;
    let held = hold(&out)?;
    if let Err(e) = signed_by(&out, vendor) { drop(held); let _ = fs::remove_file(&out); return Err(e); }
    Ok(())
}
#[tauri::command]
pub fn driver_cancel(d: State<Drivers>) { d.cancel.store(true, Ordering::Relaxed); }

/// While this handle lives nobody can change or replace the file.
fn hold(p: &PathBuf) -> Result<fs::File, String> { fs::OpenOptions::new().read(true).share_mode(1).open(p).map_err(|e| e.to_string()) }
fn signed_by(p: &PathBuf, vendor: Vendor) -> Result<(), String> {
    let who = match vendor { Vendor::Nvidia => "O=NVIDIA Corporation", Vendor::Amd => "O=Advanced Micro Devices", _ => return Err(tr("Bilinmeyen üretici").into()) };
    let o = Command::new(system32("WindowsPowerShell\\v1.0\\powershell.exe")).creation_flags(0x0800_0000).stdin(Stdio::null()).env("TIES_FILE", p).env_remove("PSModulePath")
        .args(["-NoProfile", "-NonInteractive", "-Command", "$s = Get-AuthenticodeSignature -LiteralPath $env:TIES_FILE; \"$($s.Status)|$($s.SignerCertificate.Subject)\""]).output().map_err(|e| e.to_string())?;
    let s = String::from_utf8_lossy(&o.stdout);
    if s.trim().split_once('|').is_some_and(|(status, subject)| status == "Valid" && subject.replace('"', "").contains(who)) { Ok(()) } else { Err(tr("Dosyanın imzası üreticiye ait değil, silindi ve çalıştırılmadı").into()) }
}

#[tauri::command(async)]
pub fn driver_install(d: State<Drivers>) -> Result<(), String> {
    let _one = d.busy.try_lock().map_err(|_| tr("İndirme sürüyor"))?;
    let (vendor, l) = lock(&d.found).clone().ok_or(tr("Önce sürücüyü indir"))?;
    let p = file(&l);
    let _held = hold(&p)?;
    signed_by(&p, vendor)?;
    host::run(&p)
}
#[tauri::command(async)]
pub fn driver_delete(d: State<Drivers>) -> Result<(), String> {
    let l = lock(&d.found).clone().ok_or(tr("Silinecek dosya yok"))?.1;
    fs::remove_file(file(&l)).map_err(|_| tr("Dosya silinemedi. Kurulum açıksa önce onu bitir.").into())
}
#[tauri::command(async)]
pub fn driver_page(vendor: String) -> Result<(), String> {
    host::open_page(match vendor.as_str() { "nvidia" => drivers::NVIDIA_PAGE, "amd" => drivers::AMD_PAGE, "intel" => drivers::INTEL_PAGE, _ => return Err(tr("Bilinmeyen üretici").into()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signature_must_be_the_makers() {
        let tool = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/bin/PresentMon.exe")); // validly signed, but by Intel
        assert!(signed_by(&tool, Vendor::Nvidia).is_err() && signed_by(&tool, Vendor::Amd).is_err());
        // a real NVIDIA program, where there is one
        let own = PathBuf::from(r"C:\Program Files\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe");
        if own.is_file() { assert_eq!(signed_by(&own, Vendor::Nvidia), Ok(())); assert!(signed_by(&own, Vendor::Amd).is_err()); println!("checked a real NVIDIA signature"); }
        assert!(signed_by(&std::env::current_exe().unwrap(), Vendor::Nvidia).is_err()); // not signed at all
    }
}
