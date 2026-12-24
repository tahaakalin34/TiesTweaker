//! Kanıt Makinesi: turns a PresentMon recording into numbers a player understands.
use crate::lang::tr;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: u64, pub game: String, pub at: u64, pub note: String,
    pub seconds: f64, pub frames: usize,
    pub avg_fps: f64,
    /// Average FPS over the slowest 1% of frames.
    pub low1: f64,
    /// Frames that took over twice as long as usual, per minute.
    pub stutters: f64,
    /// Share of the frame time the graphics card was busy. Near 1 = the card is the limit.
    pub gpu_share: Option<f64>,
    /// Slowest frame (ms) in each of up to 240 equal slices.
    pub graph: Vec<f32>,
    /// Tweaks that were on, so two runs can be told apart.
    pub tweaks: Vec<String>,
    /// The PC at that moment. Older measurements have none.
    #[serde(default)]
    pub ctx: Option<crate::sessions::Context>,
}

/// Reads PresentMon's CSV. A game can have several swap chains; the busiest one is the game picture.
pub fn parse(csv: &str) -> Result<Run, String> {
    let mut lines = csv.trim_start_matches('\u{feff}').lines();
    let head: Vec<&str> = lines.next().unwrap_or_default().split(',').map(str::trim).collect();
    let col = |names: &[&str]| head.iter().position(|h| names.iter().any(|n| h.eq_ignore_ascii_case(n)));
    let time = col(&["MsBetweenPresents", "FrameTime"]).ok_or(tr("Ölçüm dosyası beklenen biçimde değil"))?;
    let (chain, gpu) = (col(&["SwapChainAddress"]), col(&["MsGPUBusy", "GPUBusy"]));
    let mut chains: std::collections::HashMap<&str, Vec<(f64, Option<f64>)>> = Default::default();
    for l in lines {
        let v: Vec<&str> = l.split(',').map(str::trim).collect();
        let Some(ms) = v.get(time).and_then(|x| x.parse::<f64>().ok()).filter(|x| x.is_finite() && *x > 0.0) else { continue };
        chains.entry(chain.and_then(|c| v.get(c)).copied().unwrap_or("")).or_default().push((ms, gpu.and_then(|g| v.get(g)?.parse().ok())));
    }
    let rows = chains.into_values().max_by_key(Vec::len).unwrap_or_default();
    if rows.len() < 100 { return Err(tr("Yeterli kare yakalanamadı. Ölçüm sırasında oyunun içinde ve ekranda açık olduğundan emin ol.").into()); }
    let ms: Vec<f64> = rows.iter().map(|r| r.0).collect();
    let total: f64 = ms.iter().sum();
    let mut sorted = ms.clone();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let worst = &sorted[sorted.len() - (sorted.len() / 100).max(1)..];
    let busy: Vec<f64> = rows.iter().filter_map(|r| r.1).collect();
    let n = ms.len().min(240);
    let (mut graph, mut t, slice) = (vec![0f32; n], 0.0, total / n as f64);
    for m in &ms {
        let i = ((t / slice) as usize).min(n - 1);
        graph[i] = graph[i].max(*m as f32);
        t += m;
    }
    for i in 1..graph.len() { if graph[i] == 0.0 { graph[i] = graph[i - 1]; } } // a frame longer than its slice
    Ok(Run {
        seconds: total / 1000.0, frames: ms.len(), avg_fps: 1000.0 * ms.len() as f64 / total,
        low1: 1000.0 * worst.len() as f64 / worst.iter().sum::<f64>(),
        stutters: 60_000.0 * ms.iter().filter(|m| **m > 2.0 * median && **m > median + 4.0).count() as f64 / total,
        gpu_share: (!busy.is_empty()).then(|| (busy.iter().sum::<f64>() / total).min(1.0)), graph, ..Default::default()
    })
}

/// Only the frames that began between two readings of Windows' counter. Needs a recording made with that clock.
pub fn between(csv: &str, from: i64, to: i64) -> Result<Run, String> {
    let (head, body) = csv.split_once('\n').ok_or(tr("Ölçüm dosyası boş"))?;
    let clock = head.trim_start_matches('\u{feff}').split(',').position(|h| ["cpustartqpc", "timeinqpc", "qpctime"].contains(&h.trim().to_lowercase().as_str())).ok_or(tr("Ölçüm dosyasında saat yok"))?;
    let inside = body.lines().filter(|l| l.split(',').nth(clock).and_then(|v| v.trim().parse::<f64>().ok()).is_some_and(|t| t >= from as f64 && t < to as f64));
    parse(&inside.fold(format!("{head}\n"), |mut s, l| { s += l; s.push('\n'); s }))
}
/// One recording as several equal ones, to see how much it differs from itself.
pub fn parts(csv: &str, n: usize) -> Result<Vec<crate::trial::Mark>, String> {
    let (head, body) = csv.split_once('\n').ok_or(tr("Ölçüm dosyası boş"))?;
    let lines: Vec<&str> = body.lines().collect();
    lines.chunks(lines.len().div_ceil(n).max(1)).map(|c| parse(&format!("{head}\n{}", c.join("\n"))).map(|r| (&r).into())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn csv(frames: &[f64]) -> String {
        let mut s = String::from("Application,ProcessID,SwapChainAddress,MsBetweenPresents,MsGPUBusy\n");
        for f in frames { s += &format!("game.exe,1,0xA,{f},{}\n", f * 0.9); }
        s + "game.exe,1,0xB,500,1\ngame.exe,1,0xA,NA,NA\n"
    }
    #[test]
    fn numbers_are_right() {
        // 990 frames of 10 ms and 10 of 50 ms: 1000 frames in 10.4 s, slowest 1% = 20 FPS.
        let mut f = vec![10.0; 990];
        f.extend([50.0; 10]);
        let r = parse(&csv(&f)).unwrap();
        assert_eq!(r.frames, 1000);
        assert!((r.avg_fps - 96.15).abs() < 0.01 && (r.low1 - 20.0).abs() < 1e-6, "{r:?}");
        assert!((r.stutters - 57.7).abs() < 0.1 && (r.gpu_share.unwrap() - 0.9).abs() < 1e-6);
        assert!(r.graph.len() == 240 && r.graph.iter().all(|x| *x >= 10.0));
    }
    /// A recording in which every second quarter ran at double speed.
    #[test]
    fn cuts_by_time() {
        let (mut s, mut t) = (String::from("SwapChainAddress,CPUStartQPC,FrameTime\n"), 1_000_000i64);
        let mut cut = vec![t];
        for ms in [10, 5, 5, 10] { for _ in 0..2000 / ms { s += &format!("0xA,{t},{ms}\n"); t += ms * 10_000; } cut.push(t); }
        let fps: Vec<f64> = cut.windows(2).map(|w| between(&s, w[0], w[1]).unwrap().avg_fps.round()).collect();
        assert_eq!(fps, [100.0, 200.0, 200.0, 100.0]);
        assert!(between(&s, 0, 1).is_err() && between(&csv(&[10.0; 200]), 0, i64::MAX).is_err());
        let p = parts(&csv(&[10.0; 900]), 3).unwrap();
        assert!(p.len() == 3 && p.iter().all(|m| (m.avg - 100.0).abs() < 1e-6), "{p:?}");
        assert!(parts(&csv(&[10.0; 100]), 3).is_err() && parts("", 3).is_err());
    }
    #[test]
    fn refuses_empty_or_strange_files() {
        assert!(parse("").is_err() && parse("a,b\n1,2").is_err() && parse(&csv(&[10.0; 20])).is_err());
    }
}
