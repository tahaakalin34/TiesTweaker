//! Ties Tweaker core. `scan`, `rules` and `net` only read; `tweaks` is the only module that writes settings; `ram` closes programs the user picks.
use crate::lang::tr;
mod ffi;
pub mod access;
pub mod badges;
pub mod cookies;
pub mod drivers;
pub mod frames;
pub mod games;
pub mod hw;
pub mod lang;
pub mod live;
pub mod net;
pub mod cores;
pub mod nvidia;
pub mod power;
pub mod procs;
pub mod programs;
pub mod proof;
pub mod ram;
pub mod rules;
pub mod scan;
pub mod sessions;
pub mod startup;
pub mod sys;
pub mod trial;
pub mod tweaks;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Saves in one step: a crash leaves either the old file or the new one, never half of it.
pub fn write_json<T: serde::Serialize + ?Sized>(file: &std::path::Path, data: &T) -> Result<(), String> {
    use std::io::Write;
    let text = |e: std::io::Error| e.to_string();
    if file.is_dir() { return Err(tr("bu yolda bir klasör var, üstüne yazılmadı").into()); } // rename could replace it
    if let Some(d) = file.parent() { std::fs::create_dir_all(d).map_err(text)?; }
    let tmp = file.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp).map_err(text)?;
    f.write_all(&serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?).and_then(|_| f.sync_all()).map_err(text)?;
    drop(f);
    std::fs::rename(&tmp, file).map_err(text)
}
