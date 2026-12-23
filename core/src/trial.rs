//! Is a risky setting worth it on this PC? Compares measurements with and without it, and only calls a difference real when it is
//! bigger than what the same setting shows between two of its own measurements.
use crate::proof::Run;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark { pub avg: f64, pub low: f64 }
impl From<&Run> for Mark { fn from(r: &Run) -> Mark { Mark { avg: r.avg_fps, low: r.low1 } } }

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Outcome { Better, Same, Worse, Mixed }
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Verdict { pub outcome: Outcome, /** percent */ pub avg: f64, pub low: f64, /** differences below this are luck */ pub noise: f64, pub before: Mark, pub after: Mark }

fn mean(v: &[Mark]) -> Mark { let n = v.len().max(1) as f64; Mark { avg: v.iter().map(|m| m.avg).sum::<f64>() / n, low: v.iter().map(|m| m.low).sum::<f64>() / n } }
/// Biggest distance from the middle, in percent.
fn spread(v: &[Mark], of: fn(&Mark) -> f64) -> f64 { let m = of(&mean(v)); if m <= 0.0 { return 0.0; } v.iter().map(|x| 200.0 * (of(x) / m - 1.0).abs()).fold(0.0, f64::max) }

pub fn judge(before: &[Mark], after: &[Mark]) -> Option<Verdict> {
    if before.is_empty() || after.is_empty() { return None; }
    let (a, b) = (mean(before), mean(after));
    if a.avg <= 0.0 || a.low <= 0.0 { return None; }
    let (avg, low) = (100.0 * (b.avg / a.avg - 1.0), 100.0 * (b.low / a.low - 1.0));
    let limit = |of: fn(&Mark) -> f64, floor: f64| spread(before, of).max(spread(after, of)).max(floor);
    let (la, ll) = (limit(|m| m.avg, 2.0), limit(|m| m.low, 5.0)); // the slowest 1% always jumps around more
    let (up, down) = (avg >= la || low >= ll, avg <= -la || low <= -ll);
    let outcome = match (up, down) { (true, true) => Outcome::Mixed, (true, _) => Outcome::Better, (_, true) => Outcome::Worse, _ => Outcome::Same };
    Some(Verdict { outcome, avg, low, noise: la, before: a, after: b })
}

/// When the PC last really started, in ms since 1970. Windows' fast start-up does not count as one, and settings do not apply after it.
pub fn boot_time() -> u64 { crate::now_ms().saturating_sub(unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }) }

#[cfg(test)]
mod tests {
    use super::*;
    fn m(avg: f64, low: f64) -> Mark { Mark { avg, low } }
    #[test]
    fn only_real_differences_count() {
        let out = |a: &[Mark], b: &[Mark]| judge(a, b).unwrap().outcome;
        assert_eq!(out(&[m(100.0, 60.0), m(101.0, 61.0)], &[m(110.0, 66.0), m(111.0, 67.0)]), Outcome::Better);
        assert_eq!(out(&[m(100.0, 60.0), m(101.0, 61.0)], &[m(101.5, 61.0), m(100.5, 60.0)]), Outcome::Same);
        assert_eq!(out(&[m(100.0, 60.0); 2], &[m(92.0, 60.0), m(92.0, 59.0)]), Outcome::Worse);
        assert_eq!(out(&[m(100.0, 60.0); 2], &[m(106.0, 50.0), m(106.0, 50.0)]), Outcome::Mixed);
        // The scene was too restless: 6% more means nothing when the same setting differs by 20% from itself.
        assert_eq!(out(&[m(90.0, 50.0), m(110.0, 70.0)], &[m(106.0, 62.0), m(106.0, 62.0)]), Outcome::Same);
        assert_eq!(judge(&[], &[m(1.0, 1.0)]), None);
    }
}
