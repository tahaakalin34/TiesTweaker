//! The language of the app. The code is written in Turkish and that text is also the key: `lang/en.json` and its neighbours hold
//! what to show instead. A text without a translation stays Turkish, so a half finished language never breaks anything.
use std::{cell::Cell, collections::HashMap, fmt::Display, sync::{atomic::{AtomicUsize, Ordering}, OnceLock}};

/// Code, file, and Windows' number for the language. Turkish needs no file. To add a language: one file, one line here, its name in `ui/js/settings.js`.
const ALL: &[(&str, &str, u16)] = &[
    ("tr", "{}", 0x1f), ("en", include_str!("../../lang/en.json"), 0x09), ("de", include_str!("../../lang/de.json"), 0x07),
    ("es", include_str!("../../lang/es.json"), 0x0a), ("it", include_str!("../../lang/it.json"), 0x10), ("fr", include_str!("../../lang/fr.json"), 0x0c),
];
static NOW: AtomicUsize = AtomicUsize::new(0);
thread_local! { static PLAIN: Cell<bool> = const { Cell::new(false) }; }

#[link(name = "kernel32")]
extern "system" { fn GetUserDefaultUILanguage() -> u16; }

pub fn known(code: &str) -> bool { code == "auto" || ALL.iter().any(|l| l.0 == code) }
/// `auto` follows Windows, and English stands in for a language we do not have.
pub fn set(code: &str) {
    let i = if code == "auto" { let w = unsafe { GetUserDefaultUILanguage() } & 0x3ff; ALL.iter().position(|l| l.2 == w) } else { ALL.iter().position(|l| l.0 == code) };
    NOW.store(i.unwrap_or(1), Ordering::Relaxed);
}
pub fn code() -> &'static str { ALL[NOW.load(Ordering::Relaxed)].0 }
/// Tests can put their own file in place of a language, to see which texts were forgotten.
fn file(i: usize) -> &'static str {
    static OWN: OnceLock<Option<String>> = OnceLock::new();
    if cfg!(debug_assertions) && i > 0 { if let Some(t) = OWN.get_or_init(|| std::fs::read_to_string(std::env::var_os("TIES_LANG_FILE")?).ok()) { return t; } }
    ALL[i].1
}
/// What the pages get: `{"code":"en","texts":{…}}`.
pub fn page() -> String { let i = NOW.load(Ordering::Relaxed); format!(r#"{{"code":"{}","texts":{}}}"#, ALL[i].0, file(i)) }

type Texts = HashMap<String, String>;
fn texts() -> Option<&'static Texts> {
    static READ: [OnceLock<Texts>; ALL.len()] = [const { OnceLock::new() }; ALL.len()];
    let i = NOW.load(Ordering::Relaxed);
    if i == 0 || PLAIN.get() { return None; }
    Some(READ[i].get_or_init(|| serde_json::from_str(file(i)).unwrap_or_default()))
}
/// `text§note`: the note tells two meanings of one Turkish word apart and is never shown.
fn bare(key: &str) -> &str { key.split('§').next().unwrap_or(key) }

pub fn tr(key: &'static str) -> &'static str { texts().and_then(|t| t.get(key)).map_or_else(|| bare(key), |s| s.as_str()) }
/// With parts: `{0}`, or `{0|game|games}` for one and for more.
pub fn tf(key: &str, parts: &[&dyn Display]) -> String {
    let text = texts().and_then(|t| t.get(key)).map_or_else(|| bare(key), |s| s.as_str());
    let (mut out, mut rest) = (String::with_capacity(text.len() + 16), text);
    while let Some(a) = rest.find('{') {
        out.push_str(&rest[..a]);
        let Some(b) = rest[a..].find('}').map(|b| a + b) else { break };
        let mut bits = rest[a + 1..b].splitn(3, '|');
        let part = bits.next().and_then(|n| n.parse::<usize>().ok()).and_then(|n| parts.get(n)).map(|p| p.to_string());
        match (part, bits.next(), bits.next()) {
            (Some(p), Some(one), Some(many)) => out.push_str(if p == "1" { one } else { many }),
            (Some(p), ..) => out.push_str(&p),
            _ => out.push_str(&rest[a..=b]),
        }
        rest = &rest[b + 1..];
    }
    out + rest
}
/// Runs with Turkish texts whatever the language is: for what gets stored and compared later.
pub fn plain<R>(f: impl FnOnce() -> R) -> R { let old = PLAIN.replace(true); let r = f(); PLAIN.set(old); r }
/// A text stored in Turkish (see `plain`), in the language of now: `Oyun Modu'nu aç`, `NVIDIA Kare kuyruğu: 1 kare`, `Serin mod: en çok 3,5 GHz`.
pub fn stored(s: &str) -> String {
    let Some(t) = texts() else { return s.into() };
    if let Some(x) = t.get(s) { return x.clone(); }
    if let Some(r) = s.strip_prefix("NVIDIA ") { return format!("NVIDIA {}", stored(r)); }
    if let Some((a, b)) = s.split_once(": ") { return format!("{}: {}", stored(a), stored(b)); }
    if let Some(n) = s.strip_prefix("en çok ").and_then(|r| r.strip_suffix(" GHz")) { return tf("en çok {0} GHz", &[&point(n.replace(',', "."))]); }
    s.into()
}
/// A number written with a decimal point, the way the language writes it.
pub fn point(n: String) -> String { if code() == "en" && !PLAIN.get() { n } else { n.replace('.', ",") } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    /// `{0}` and `{1|a|b}` as a set of numbers.
    fn parts(s: &str) -> BTreeSet<String> { s.split('{').skip(1).filter_map(|x| x.split(['}', '|']).next()).filter(|n| n.chars().all(|c| c.is_ascii_digit())).map(String::from).collect() }

    #[test]
    fn every_language_says_the_same_things() {
        let all: Vec<(&str, Texts)> = ALL[1..].iter().map(|l| (l.0, serde_json::from_str(l.1).unwrap_or_else(|e| panic!("{}: {e}", l.0)))).collect();
        let keys = |t: &Texts| t.keys().cloned().collect::<BTreeSet<_>>();
        let first = keys(&all[0].1);
        for (code, t) in &all {
            let own = keys(t);
            let odd: Vec<_> = first.symmetric_difference(&own).take(5).collect();
            assert!(odd.is_empty(), "{code}: {odd:?}");
            for (k, v) in t {
                assert!(!v.trim().is_empty() && parts(k) == parts(v), "{code}: {k} -> {v}");
                // These land in the page: marks the Turkish text does not have could break it.
                for c in ['<', '>', '"', '`'] { assert!(k.contains(c) || !v.contains(c), "{code}: {c} in {v}"); }
                assert!(!v.contains('§') && k.starts_with(' ') == v.starts_with(' ') && k.ends_with(' ') == v.ends_with(' '), "{code}: {k} -> {v}");
            }
        }
    }
    #[test]
    fn parts_and_plurals() {
        assert_eq!(tf("{0} oyun, {1}§x", &[&3, &"a"]), "3 oyun, a");
        assert_eq!(tf("{0} {0|game|games} {x}", &[&1]), "1 game {x}");
        assert_eq!(tf("{0} {0|game|games}", &[&2]), "2 games");
        assert_eq!((tr("Açık§tema"), point("3.5".into()).as_str()), ("Açık", "3,5"));
        assert!(known("auto") && known("fr") && !known("xx"));
    }
}
