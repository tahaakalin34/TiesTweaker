//! "İçeri al": what plays in another browser goes on in our own player. Windows only tells us its title, so the address is read
//! from that browser's address bar, once, when the user asks for it. That works while the tab is in front of its window.
use ties_core::lang::tr;
use crate::{browser, media};
use serde::Serialize;
use std::collections::VecDeque;
use tauri::{AppHandle, Url};
use windows::{core::Interface, Win32::{Foundation::HWND, System::Com::*, UI::Accessibility::*}};

/// The address shown by the browser window whose title has `title` in it and which is on `site`.
fn address_of(title: &str, site: &str) -> Option<Url> {
    let windows = media::windows_with(title);
    std::thread::scope(|s| s.spawn(|| unsafe {
        let ok = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let found = (|| {
            let ui: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let walk = ui.ControlViewWalker().ok()?;
            windows.iter().find_map(|w| bar(&walk, &ui.ElementFromHandle(HWND(*w as _)).ok()?, site))
        })();
        if ok { CoUninitialize(); }
        found
    }).join()).ok()?
}
/// Looks through the window's own controls, never into the page.
unsafe fn bar(walk: &IUIAutomationTreeWalker, top: &IUIAutomationElement, site: &str) -> Option<Url> {
    let (mut queue, mut left) = (VecDeque::from([top.clone()]), 700);
    while let Some(e) = queue.pop_front() {
        let mut next = walk.GetFirstChildElement(&e).ok();
        while let Some(c) = next {
            left -= 1;
            if left == 0 { return None; }
            let kind = c.CurrentControlType().unwrap_or_default();
            if kind == UIA_EditControlTypeId {
                let text = c.GetCurrentPattern(UIA_ValuePatternId).and_then(|p| p.cast::<IUIAutomationValuePattern>()).and_then(|p| p.CurrentValue()).map(|v| v.to_string()).unwrap_or_default();
                if let Some(u) = page(&text, site) { return Some(u); }
            }
            next = walk.GetNextSiblingElement(&c).ok();
            if kind != UIA_DocumentControlTypeId { queue.push_back(c); }
        }
    }
    None
}
/// Browsers leave out "https://". Only an address on the site we were told about counts.
fn page(text: &str, site: &str) -> Option<Url> { browser::address(text).filter(|u| u.host_str() != Some("duckduckgo.com") && media::site_of(u.as_str()) == site) }

/// Goes on from where it was.
fn from(mut u: Url, at: f64, length: f64) -> Url {
    if media::site_of(u.as_str()) == "YouTube" && u.path() == "/watch" && length > 0.0 && at > 10.0 && at < length - 10.0 {
        let keep: Vec<(String, String)> = u.query_pairs().filter(|(k, _)| k != "t").map(|(k, v)| (k.into(), v.into())).collect();
        u.query_pairs_mut().clear().extend_pairs(keep).append_pair("t", &format!("{}s", at as u64));
    }
    u
}
/// Without an address: a search on YouTube, the channel on Twitch and Kick. None = we would only be guessing.
fn guess(title: &str, artist: &str, site: &str) -> Option<Url> {
    let name = |t: &str| { let n = t.split(" - ").next().unwrap_or_default().split(" | ").next().unwrap_or_default().trim().to_lowercase(); ((3..=25).contains(&n.len()) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then_some(n) };
    match site {
        "YouTube" => Url::parse_with_params("https://www.youtube.com/results", [("search_query", format!("{title} {artist}").trim())]).ok(),
        "Twitch" => name(title).or_else(|| name(artist)).and_then(|n| Url::parse(&format!("https://www.twitch.tv/{n}")).ok()),
        "Kick" => title.split(" Stream").next().and_then(name).and_then(|n| Url::parse(&format!("https://kick.com/{}", n.replace('_', "-"))).ok()),
        _ => None,
    }
}

#[derive(Serialize)]
pub struct Pulled { exact: bool }
#[tauri::command(async)]
pub fn media_pull(app: AppHandle, id: String, pop: Option<bool>) -> Result<Pulled, String> {
    if media::outside(&id) { return Err(tr("Testler başka programların videosuna dokunmaz").into()); }
    let p = media::media_now(app.clone())?.into_iter().find(|p| p.id == id).ok_or(tr("Bu oynatıcı kapanmış"))?;
    let (url, exact) = match address_of(&p.title, &p.site) {
        Some(u) => (from(u, p.position, p.length), true),
        None => (guess(&p.title, &p.artist, &p.site).ok_or(tr("Adresi okunamadı. O sekmeyi tarayıcıda öne getirip tekrar dene."))?, false),
    };
    if pop == Some(true) { browser::pop_open(app.clone(), Some(url.to_string()), None)?; } else { browser::dock_open(app.clone(), url.to_string(), Some(crate::screens::over(&app)), Some(true))?; }
    let _ = media::media_do(app, id, "pause".into(), None);
    Ok(Pulled { exact })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_right_page() {
        assert_eq!(page("youtube.com/watch?v=abc", "YouTube").unwrap().as_str(), "https://youtube.com/watch?v=abc");
        assert!(page("https://evil.example/youtube.com", "YouTube").is_none() && page("kedi videoları", "YouTube").is_none() && page("", "YouTube").is_none());
        assert_eq!(from(page("youtube.com/watch?v=abc&t=5s", "YouTube").unwrap(), 93.4, 300.0).as_str(), "https://youtube.com/watch?v=abc&t=93s");
        assert_eq!(from(page("youtube.com/watch?v=abc", "YouTube").unwrap(), 93.4, 0.0).query(), Some("v=abc"));
        assert_eq!(guess("jahrein - Twitch", "", "Twitch").unwrap().as_str(), "https://www.twitch.tv/jahrein");
        assert_eq!(guess("wtcN Stream - Watch Live on Kick", "", "Kick").unwrap().as_str(), "https://kick.com/wtcn");
        assert!(guess("Uzun bir yayın başlığı", "", "Twitch").is_none() && guess("x", "", "Netflix").is_none());
    }
    /// Needs a browser window with the title in TIES_TITLE; run by hand.
    #[test] #[ignore]
    fn reads_an_address() { let t = std::env::var("TIES_TITLE").unwrap(); let u = address_of(&t, &std::env::var("TIES_SITE").unwrap()); println!("ADDRESS {u:?}"); assert!(u.is_some()); }
}
