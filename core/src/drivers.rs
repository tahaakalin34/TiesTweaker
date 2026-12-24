//! Understands what NVIDIA and AMD answer about their newest driver. Pure: the network part lives in the app.
use crate::lang::tr;
use serde::Serialize;

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Latest {
    pub version: String, pub date: String, pub page: String,
    /// Always on the maker's own download server; see `trusted`.
    pub url: String, pub file: String,
    /// Security-only driver for an old card.
    pub security: bool,
    /// None = the installer decides itself (AMD).
    pub newer: Option<bool>,
}

/// Only the makers' own servers, only https, only a plain .exe name.
pub fn trusted(url: &str) -> Option<String> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let host_ok = host == "drivers.amd.com" || (host.ends_with(".download.nvidia.com") && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'));
    let file = path.rsplit('/').next()?;
    let plain = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c));
    (host_ok && plain(path) && file.to_lowercase().ends_with(".exe") && file.len() > 4).then(|| file.to_string())
}

/// Windows says 32.0.16.1664, NVIDIA calls the same driver 616.64.
pub fn nvidia_version(windows: &str) -> Option<String> {
    let d: String = windows.chars().filter(char::is_ascii_digit).collect();
    let t = d.get(d.len().checked_sub(5)?..)?;
    (windows.split('.').count() == 4).then(|| format!("{}.{}", &t[..3], &t[3..]))
}
fn number(v: &str) -> Option<(u32, u32)> { let (a, b) = v.trim().split_once('.')?; Some((a.parse().ok()?, b.parse().ok()?)) }

/// (series id, product id) from NVIDIA's two lists. Old laptop chips share their name with the desktop card, so the series decides.
pub fn nvidia_product(series_xml: &str, products_xml: &str, name: &str, laptop: bool) -> Option<(u32, u32)> {
    let list = |xml: &str| -> Vec<(u32, String, u32)> {
        xml.split("<LookupValue ").skip(1).filter_map(|e| {
            let cut = |a: &str, b: &str| e.split_once(a)?.1.split_once(b).map(|x| x.0.trim().to_string());
            Some((cut("ParentID=\"", "\"").and_then(|p| p.parse().ok()).unwrap_or(0), cut("<Name>", "</Name>")?, cut("<Value>", "</Value>")?.parse().ok()?))
        }).collect()
    };
    let plain = |s: &str| s.to_uppercase().replace("NVIDIA", "").replace("(TM)", "").split_whitespace().filter(|w| !(w.ends_with("GB") && w.len() <= 4)).collect::<Vec<_>>().join(" ");
    let series = list(series_xml);
    let notebook = |id: u32| series.iter().any(|s| s.2 == id && s.1.to_uppercase().contains("NOTEBOOK"));
    let mut hits: Vec<_> = list(products_xml).into_iter().filter(|p| plain(&p.1) == plain(name)).collect();
    hits.sort_by_key(|p| notebook(p.0) != laptop);
    hits.first().map(|p| (p.0, p.2))
}

pub fn nvidia_latest(json: &str, installed: Option<&str>) -> Result<Latest, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| tr("NVIDIA'dan anlaşılır bir cevap gelmedi"))?;
    let d = &v["IDS"][0]["downloadInfo"];
    let s = |k: &str| d[k].as_str().unwrap_or_default().to_string();
    let (version, url) = (s("Version"), s("DownloadURL"));
    let file = trusted(&url).ok_or(tr("NVIDIA bu kart için sürücü göstermiyor"))?;
    let page = Some(s("DetailsURL")).filter(|p| p.starts_with("https://www.nvidia.com/")).unwrap_or_else(|| NVIDIA_PAGE.into());
    let newer = installed.and_then(nvidia_version).and_then(|i| Some(number(&version)? > number(&i)?));
    Ok(Latest { security: s("Name").contains("Security"), date: s("ReleaseDateTime"), version, page, url, file, newer })
}
pub const NVIDIA_PAGE: &str = "https://www.nvidia.com/en-us/drivers/";
pub const AMD_PAGE: &str = "https://www.amd.com/en/support/download/drivers.html";
pub const INTEL_PAGE: &str = "https://www.intel.com/content/www/us/en/support/detect.html";

/// AMD's small installer finds the right driver for the card by itself.
pub fn amd_latest(html: &str) -> Result<Latest, String> {
    let url = html.split('"').find(|s| s.starts_with("https://drivers.amd.com/") && s.contains("minimalsetup") && trusted(s).is_some()).ok_or(tr("AMD sayfasında yükleyici bulunamadı"))?;
    let file = trusted(url).unwrap();
    let version = file.split("edition-").nth(1).and_then(|r| r.split('-').next()).unwrap_or("").to_string();
    Ok(Latest { version, date: String::new(), page: AMD_PAGE.into(), url: url.into(), file, security: false, newer: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_makers_servers() {
        assert_eq!(trusted("https://us.download.nvidia.com/Windows/621.47/a-b.exe").as_deref(), Some("a-b.exe"));
        assert!(trusted("https://drivers.amd.com/drivers/x_web.exe").is_some());
        for bad in ["http://us.download.nvidia.com/a.exe", "https://evil.com/a.exe", "https://download.nvidia.com.evil.com/a.exe", "https://evil.com#.download.nvidia.com/a.exe", "https://a@evil.com/.download.nvidia.com/a.exe",
            "https://drivers.amd.com/a.exe?x=1", "https://drivers.amd.com/a.msi", "https://drivers.amd.com/a b.exe", "https://drivers.amd.com/.exe"] { assert!(trusted(bad).is_none(), "{bad}"); }
    }
    #[test]
    fn versions() {
        assert_eq!(nvidia_version("32.0.16.1664").as_deref(), Some("616.64"));
        assert_eq!(nvidia_version("31.0.15.3699").as_deref(), Some("536.99"));
        assert_eq!((nvidia_version("1.2"), nvidia_version("")), (None, None));
    }
    #[test]
    fn picks_the_right_product() {
        let e = |p: u32, n: &str, v: u32| format!("<LookupValue ParentID=\"{p}\"><Name>{n}</Name><Value>{v}</Value></LookupValue>");
        let series = e(1, "GeForce 10 Series", 101) + &e(1, "GeForce 10 Series (Notebooks)", 102) + &e(1, "GeForce RTX 40 Series (Notebooks)", 129);
        let products = e(101, "GeForce GTX 1060", 817) + &e(102, "GeForce GTX 1060", 821) + &e(129, "GeForce RTX 4070 Laptop GPU", 1006) + &e(127, "NVIDIA GeForce RTX 4070", 1015);
        let f = |n, l| nvidia_product(&series, &products, n, l);
        assert_eq!(f("NVIDIA GeForce GTX 1060 6GB", false), Some((101, 817)));
        assert_eq!(f("NVIDIA GeForce GTX 1060", true), Some((102, 821)));
        assert_eq!(f("NVIDIA GeForce RTX 4070 Laptop GPU", true), Some((129, 1006)));
        assert_eq!(f("NVIDIA GeForce RTX 4070", false), Some((127, 1015)));
        assert_eq!(f("NVIDIA GeForce RTX 9990", false), None);
    }
    #[test]
    fn reads_the_answers() {
        let json = r#"{"Success":"1","IDS":[{"downloadInfo":{"Version":"621.47","ReleaseDateTime":"Tue Dec 01, 2026","DownloadURL":"https://us.download.nvidia.com/Windows/621.47/x.exe","DetailsURL":"https://www.nvidia.com/en-us/drivers/details/288951/","Name":"GeForce%20Game%20Ready%20Driver"}}]}"#;
        assert_eq!(nvidia_latest(json, Some("32.0.16.1664")).unwrap().newer, Some(true));
        assert_eq!(nvidia_latest(json, Some("32.0.16.2147")).unwrap().newer, Some(false));
        assert!(nvidia_latest("{}", None).is_err() && nvidia_latest(&json.replace("us.download.nvidia.com", "evil.com"), None).is_err());
        let a = amd_latest(r#"<a href="https://drivers.amd.com/drivers/installer/26.20/whql/amd-software-adrenalin-edition-26.12.1-minimalsetup-261214_web.exe">"#).unwrap();
        assert_eq!((a.version.as_str(), a.newer), ("26.12.1", None));
    }
}
