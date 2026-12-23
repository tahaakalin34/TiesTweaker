//! Adds up a whole evening of PresentMon lines without keeping them: a long session is millions of frames.
use std::collections::HashMap;

/// Frame time groups, each 1% wider than the last, from 0.1 ms up to the pause limit.
const FIRST: f64 = 0.1;
const STEP: f64 = 1.01;
/// Longer than this is not a slow frame: the game was minimised or loading without drawing.
const PAUSE_MS: f64 = 2000.0;
/// Frames are judged against their neighbours in pieces of this length.
const PIECE_MS: f64 = 30_000.0;
const MAX_GRAPH: usize = 240;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sum {
    pub seconds: f64, pub frames: u64, pub avg: f64, pub low1: f64, pub stutters: f64,
    /// The middle 30 seconds of the session. Menus and loading screens cannot pull it up or down, so sessions are compared with these two.
    pub usual: f64, pub usual_low: f64,
    pub graph: Vec<f32>,
}

#[derive(Default)]
struct Chain { count: Vec<u64>, ms: Vec<f64>, frames: u64, total: f64, stutters: u64, piece: Vec<f64>, piece_ms: f64, pieces: Vec<(f32, f32)>, bars: Vec<(u32, f64)>, bar_ms: f64 }

fn low(slow_first: impl Iterator<Item = (u64, f64)>, frames: u64) -> f64 {
    let want = (frames / 100).max(1);
    let (mut n, mut t) = (0u64, 0.0);
    for (c, ms) in slow_first {
        if c == 0 { continue; }
        let take = c.min(want - n);
        n += take; t += ms * take as f64 / c as f64;
        if n == want { break; }
    }
    if t > 0.0 { 1000.0 * n as f64 / t } else { 0.0 }
}
pub fn median(v: &[f64]) -> f64 {
    if v.is_empty() { return 0.0; }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    if s.len() % 2 == 1 { s[s.len() / 2] } else { (s[s.len() / 2 - 1] + s[s.len() / 2]) / 2.0 }
}

impl Chain {
    fn add(&mut self, ms: f64) {
        let i = ((ms / FIRST).ln() / STEP.ln()).max(0.0) as usize;
        if self.count.len() <= i { self.count.resize(i + 1, 0); self.ms.resize(i + 1, 0.0); }
        self.count[i] += 1; self.ms[i] += ms; self.frames += 1; self.total += ms;
        if self.bar_ms == 0.0 { self.bar_ms = 10_000.0; }
        let at = (self.total / self.bar_ms) as usize;
        if self.bars.len() <= at { self.bars.resize(at + 1, (0, 0.0)); }
        self.bars[at].0 += 1; self.bars[at].1 += ms;
        if self.bars.len() > MAX_GRAPH { // twice as coarse, and on we go
            self.bars = self.bars.chunks(2).map(|c| c.iter().fold((0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))).collect();
            self.bar_ms *= 2.0;
        }
        self.piece.push(ms); self.piece_ms += ms;
        if self.piece_ms >= PIECE_MS { self.close_piece(); }
    }
    fn close_piece(&mut self) {
        let mut p = std::mem::take(&mut self.piece);
        let total = std::mem::take(&mut self.piece_ms);
        if p.is_empty() { return; }
        p.sort_by(f64::total_cmp);
        let mid = p[p.len() / 2];
        self.stutters += p.iter().rev().take_while(|m| **m > 2.0 * mid && **m > mid + 4.0).count() as u64;
        // The last, short piece only counts when there is nothing better.
        if total >= PIECE_MS / 2.0 || self.pieces.is_empty() { self.pieces.push(((1000.0 * p.len() as f64 / total) as f32, low(p.iter().rev().map(|m| (1, *m)), p.len() as u64) as f32)); }
    }
}

#[derive(Default)]
pub struct Tally { time: Option<usize>, chain: Option<usize>, chains: HashMap<String, Chain> }
impl Tally {
    pub fn line(&mut self, l: &str) {
        let v: Vec<&str> = l.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace()).split(',').map(str::trim).collect();
        // Every recording starts with its column names; a second one in the same session does so again.
        if let Some(t) = v.iter().position(|h| h.eq_ignore_ascii_case("MsBetweenPresents") || h.eq_ignore_ascii_case("FrameTime")) {
            (self.time, self.chain) = (Some(t), v.iter().position(|h| h.eq_ignore_ascii_case("SwapChainAddress")));
            return;
        }
        let Some(ms) = self.time.and_then(|t| v.get(t)?.parse::<f64>().ok()).filter(|m| m.is_finite() && *m > 0.0 && *m < PAUSE_MS) else { return };
        let key = self.chain.and_then(|c| v.get(c)).copied().unwrap_or("");
        if !self.chains.contains_key(key) { if self.chains.len() >= 16 { return; } self.chains.insert(key.into(), Chain::default()); }
        if let Some(c) = self.chains.get_mut(key) { c.add(ms); }
    }
    /// A game makes a new picture chain when its resolution changes, so chains are joined: the busiest one first, small ones left out.
    pub fn sum(&self) -> Option<Sum> {
        let most = self.chains.values().map(|c| c.frames).max()?;
        let mine: Vec<&Chain> = self.chains.values().filter(|c| c.frames * 5 >= most).collect();
        let main = mine.iter().max_by_key(|c| c.frames)?;
        let (frames, total) = (mine.iter().map(|c| c.frames).sum::<u64>(), mine.iter().map(|c| c.total).sum::<f64>());
        if frames < 100 { return None; }
        let bins = mine.iter().map(|c| c.count.len()).max().unwrap_or(0);
        let at = |i: usize| mine.iter().fold((0, 0.0), |a, c| (a.0 + c.count.get(i).unwrap_or(&0), a.1 + c.ms.get(i).unwrap_or(&0.0)));
        let mut pieces: Vec<(f32, f32)> = mine.iter().flat_map(|c| c.pieces.iter().copied()).collect();
        let mut stutters: u64 = mine.iter().map(|c| c.stutters).sum();
        // What is still open is worked out on a copy, so counting can go on.
        for c in &mine {
            let mut rest = Chain { piece: c.piece.clone(), piece_ms: c.piece_ms, pieces: if pieces.is_empty() { vec![] } else { vec![(0.0, 0.0)] }, ..Default::default() };
            let had = rest.pieces.len();
            rest.close_piece();
            stutters += rest.stutters; pieces.extend(&rest.pieces[had..]);
        }
        let of = |f: fn(&(f32, f32)) -> f32| median(&pieces.iter().map(|p| f(p) as f64).collect::<Vec<_>>());
        Some(Sum {
            seconds: total / 1000.0, frames, avg: 1000.0 * frames as f64 / total, low1: low((0..bins).rev().map(at), frames), stutters: 60_000.0 * stutters as f64 / total,
            usual: of(|p| p.0), usual_low: of(|p| p.1),
            graph: main.bars.iter().filter(|b| b.0 > 0).map(|b| (1000.0 * b.0 as f64 / b.1) as f32).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn feed(t: &mut Tally, chain: &str, ms: f64, n: usize) { for _ in 0..n { t.line(&format!("game.exe,1,{chain},{ms},0.1")); } }
    fn new() -> Tally { let mut t = Tally::default(); t.line("Application,ProcessID,SwapChainAddress,MsBetweenPresents,X"); t }
    #[test]
    fn same_numbers_as_the_short_measurement() {
        let (mut t, mut csv) = (new(), String::from("Application,ProcessID,SwapChainAddress,MsBetweenPresents,X\n"));
        for i in 0..5000 { let l = format!("game.exe,1,A,{},0", if i % 97 == 0 { 41.0 } else { 5.0 + (i % 7) as f64 * 0.3 }); t.line(&l); csv += &(l + "\n"); }
        let (a, b) = (t.sum().unwrap(), crate::proof::parse(&csv).unwrap());
        assert!((a.avg - b.avg_fps).abs() < 0.01 && (a.low1 - b.low1).abs() < 0.3 && (a.stutters - b.stutters).abs() < 0.5, "{a:?} {} {} {}", b.avg_fps, b.low1, b.stutters);
        assert_eq!(a, t.sum().unwrap()); // asking does not change anything
    }
    #[test]
    fn menus_do_not_move_the_usual_fps() {
        let mut t = new();
        feed(&mut t, "A", 1.0, 60_000);  // a minute in the menu at 1000 FPS
        feed(&mut t, "A", 10.0, 60_000); // ten minutes of play at 100 FPS
        feed(&mut t, "A", 30_000.0, 1);  // minimised
        let s = t.sum().unwrap();
        assert!(s.avg > 170.0 && (s.usual - 100.0).abs() < 1.0 && (s.usual_low - 100.0).abs() < 1.0 && s.stutters < 0.01, "{s:?}");
        assert!((s.seconds - 660.0).abs() < 1.0);
    }
    #[test]
    fn hours_stay_small_and_other_pictures_are_left_out() {
        let mut t = new();
        feed(&mut t, "A", 4.0, 3_000_000); // three hours and twenty minutes
        feed(&mut t, "B", 100.0, 5_000);
        let s = t.sum().unwrap();
        assert!(s.graph.len() <= MAX_GRAPH && s.graph.len() > 100 && (s.avg - 250.0).abs() < 0.1, "{} {}", s.graph.len(), s.avg);
        assert!(t.chains.values().all(|c| c.count.len() < 1100 && c.piece.len() < 40_000));
    }
    #[test]
    fn nothing_from_nothing() { let mut t = Tally::default(); t.line("game.exe,1,A,5,0"); assert!(t.sum().is_none()); let mut t = new(); feed(&mut t, "A", 5.0, 20); t.line("game.exe,1,A,NA,0"); assert!(t.sum().is_none()); }
}
