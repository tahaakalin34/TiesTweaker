//! Rozetler. They count what really happened (a clip saved, a test finished, hours played), never how many settings were switched.
//! There is no streak: a day away costs nothing.
use crate::lang::{tf, tr};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, path::Path};

pub struct Family { pub id: &'static str, pub title: &'static str, /** `#` becomes the goal */ pub what: &'static str, pub goals: [u64; 3], /** one unit as shown, in counted units */ pub unit: u64 }
const fn f(id: &'static str, title: &'static str, what: &'static str, goals: [u64; 3], unit: u64) -> Family { Family { id, title, what, goals, unit } }
pub static FAMILIES: &[Family] = &[
    f("clip", "Klipçi", "{0} klip kaydet", [1, 25, 100], 1),
    f("hours", "Maratoncu", "Uygulama açıkken {0} saat oyna", [10, 100, 500], 3600),
    f("days", "Müdavim", "Uygulamayı {0} ayrı gün kullan", [3, 30, 180], 1),
    f("games", "Gezgin", "{0} farklı oyun oyna", [3, 10, 25], 1),
    f("proof", "Şüpheci", "Kanıt Makinesi'nde {0} ölçüm yap", [1, 10, 50], 1),
    f("trial", "Efsane Avcısı", "{0} riskli ayarı oyununda test et", [1, 4, 10], 1),
    f("cool", "Soğukkanlı", "Kartın 80 dereceyi geçmeden {0} uzun seans bitir", [1, 10, 50], 1),
    f("theme", "Terzi", "{0} tema tasarla", [1, 5, 15], 1),
    f("share", "Vitrin", "Toplulukta {0} tema paylaş", [1, 5, 10], 1),
    f("likes", "Sevilen", "Temaların toplam {0} beğeni alsın", [10, 50, 250], 1),
];
const TIERS: [&str; 3] = ["bronze", "silver", "gold"];

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Book { counts: BTreeMap<String, u64>, games: BTreeSet<String>, day: u64, /** "clip:0" -> when */ earned: BTreeMap<String, u64> }
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Won { pub id: String, pub family: &'static str, pub title: &'static str, pub what: String, pub tier: &'static str }
#[derive(Serialize)]
pub struct Shown { #[serde(flatten)] won: Won, goal: u64, have: u64, at: Option<u64> }

impl Book {
    pub fn load(file: &Path) -> Option<Book> { std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()) }
    pub fn save(&self, file: &Path) -> Result<(), String> { crate::write_json(&file.to_path_buf(), self) }
    pub fn add(&mut self, id: &str, n: u64) { *self.counts.entry(id.into()).or_default() += n; }
    /// For numbers someone else counts, such as likes. A badge once won stays, even if the number goes down.
    pub fn at_least(&mut self, id: &str, n: u64) { let c = self.counts.entry(id.into()).or_default(); *c = n.max(*c); }
    pub fn day(&mut self, now_ms: u64) { let d = now_ms / 86_400_000; if d != self.day { self.day = d; self.add("days", 1); } }
    pub fn game(&mut self, id: &str) { if self.games.len() < 500 && self.games.insert(id.into()) { self.add("games", 1); } }
    fn won(f: &'static Family, i: usize) -> Won { Won { id: format!("{}:{i}", f.id), family: f.id, title: tr(f.title), what: tf(f.what, &[&f.goals[i]]), tier: TIERS[i] } }
    /// What has been reached since the last time, best last.
    pub fn settle(&mut self, now_ms: u64) -> Vec<Won> {
        let mut out = vec![];
        for f in FAMILIES {
            let have = self.counts.get(f.id).copied().unwrap_or(0) / f.unit;
            for i in 0..3 { let w = Book::won(f, i); if have >= f.goals[i] && !self.earned.contains_key(&w.id) { self.earned.insert(w.id.clone(), now_ms); out.push(w); } }
        }
        out
    }
    pub fn show(&self) -> Vec<Shown> {
        FAMILIES.iter().flat_map(|f| (0..3).map(move |i| (f, i))).map(|(f, i)| { let won = Book::won(f, i); Shown { at: self.earned.get(&won.id).copied(), goal: f.goals[i], have: (self.counts.get(f.id).copied().unwrap_or(0) / f.unit).min(f.goals[i]), won } }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn badges_are_won_once_and_kept() {
        let mut b = Book::default();
        assert!(b.settle(1).is_empty());
        b.add("clip", 1);
        let w = b.settle(5);
        assert_eq!((w.len(), w[0].id.as_str(), w[0].what.as_str()), (1, "clip:0", "1 klip kaydet"));
        assert!(b.settle(6).is_empty());
        b.add("hours", 9 * 3600 + 3599); assert!(b.settle(7).is_empty());
        b.add("hours", 1); assert_eq!(b.settle(7)[0].id, "hours:0");
        b.at_least("likes", 60); assert_eq!(b.settle(8).len(), 2);
        b.at_least("likes", 3); assert_eq!(b.show().iter().find(|s| s.won.id == "likes:1").unwrap().at, Some(8));
        for d in [1, 1, 2, 5] { b.day(d * 86_400_000 + 7); } // three different days, not in a row
        assert_eq!(b.settle(9)[0].id, "days:0");
        for g in ["a", "a", "b", "c"] { b.game(g); } assert_eq!(b.settle(9)[0].id, "games:0");
        let s = b.show(); assert_eq!(s.len(), FAMILIES.len() * 3);
        assert!(s.iter().all(|s| s.have <= s.goal));
    }
}
