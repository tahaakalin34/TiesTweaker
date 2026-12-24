//! Records frame times with Intel's PresentMon (MIT licence, see app/bin). It listens to Windows' own frame events, which needs
//! admin rights, so the recording runs in our `--elevated` helper. Nothing is injected into the game.
use ties_core::lang::tr;
use crate::{base, elevate};
use std::{fs, io::{Read, Write}, os::windows::{fs::OpenOptionsExt, process::CommandExt}, path::PathBuf, process::{Child, Command, Stdio}};
use ties_core::{access, proof::{self, Run}};

const TOOL: &[u8] = include_bytes!("../bin/PresentMon.exe");
fn csv(token: u64) -> PathBuf { base().join("captures").join(format!("{token}.csv")) }

pub fn record(pid: u32, delay: u32, seconds: u32) -> Result<Run, String> { proof::parse(&raw(pid, delay, seconds, false, ties_core::now_ms())?) }
/// The recording has started. Its file is made just before the first frame.
pub fn begun(token: u64) -> bool { csv(token).is_file() }
/// The recording as PresentMon wrote it. With `clock` every frame carries Windows' own counter.
pub fn raw(pid: u32, delay: u32, seconds: u32, clock: bool, token: u64) -> Result<String, String> {
    let (delay, seconds) = (delay.min(30), seconds.clamp(5, 600));
    if let Some(p) = pretend() { return imitate(p, seconds, clock, token); }
    let n = [pid as u64, delay as u64, seconds as u64, token, clock as u64].map(|n| n.to_string());
    // No question when the user already gave the lasting permission for receipts.
    if access::ready() { elevated(&n).map_err(|_| tr("Ölçüm başlatılamadı"))?; }
    else { elevate::run(&["--elevated", "measure", &n[0], &n[1], &n[2], &n[3], &n[4]], delay + seconds + 60).map_err(|e| if e == tr(elevate::FAILED) { tr("Ölçüm başlatılamadı").into() } else { e })?; }
    let text = fs::read_to_string(csv(token)).map_err(|_| tr("Ölçüm dosyası oluşmadı. Oyun kapanmış olabilir."))?;
    let _ = fs::remove_file(csv(token));
    Ok(text)
}
/// The stand-in for tests, with the clock written in front of every line.
fn imitate(tool: PathBuf, seconds: u32, clock: bool, token: u64) -> Result<String, String> {
    use std::io::BufRead;
    let mut c = Command::new(tool).stdout(Stdio::piped()).creation_flags(NO_WINDOW).spawn().map_err(|e| e.to_string())?;
    let _ = fs::create_dir_all(csv(token).parent().unwrap()).and_then(|_| fs::write(csv(token), ""));
    let (t, mut out) = (std::time::Instant::now(), String::new());
    for (i, l) in std::io::BufReader::new(c.stdout.take().unwrap()).lines().map_while(Result::ok).enumerate() {
        if clock { out += &if i == 0 { "CPUStartQPC,".into() } else { format!("{},", ties_core::cores::ticks()) }; }
        out += &l; out.push('\n');
        if t.elapsed().as_secs() >= seconds as u64 { break; }
    }
    let _ = (c.kill(), c.wait(), fs::remove_file(csv(token)));
    Ok(out)
}

/// Our copy of PresentMon, checked byte for byte. Held open for reading only, so nobody can swap it between the check and the start.
fn tool() -> Result<(PathBuf, fs::File), String> {
    let text = |e: std::io::Error| e.to_string();
    let dir = base().join("bin");
    fs::create_dir_all(&dir).map_err(text)?;
    let tool = dir.join("PresentMon.exe");
    let open = || fs::OpenOptions::new().read(true).share_mode(1).open(&tool);
    let same = |mut f: &fs::File| { let mut b = vec![]; f.read_to_end(&mut b).is_ok() && b == TOOL };
    let held = match open() {
        Ok(f) if same(&f) => f,
        _ => {
            fs::File::create(&tool).and_then(|mut f| f.write_all(TOOL)).map_err(text)?;
            let f = open().map_err(text)?;
            if !same(&f) { return Err(tr("PresentMon doğrulanamadı").into()); }
            f
        }
    };
    Ok((tool, held))
}
const NO_WINDOW: u32 = 0x0800_0000; // nothing may pop up over the game

/// Records one length of time into a file. Runs in the admin helper, or here when Windows lets us. Every argument is a number.
pub fn elevated(args: &[String]) -> Result<(), String> {
    let n: Vec<u64> = args.iter().map(|a| a.parse().map_err(|_| tr("Geçersiz istek"))).collect::<Result<_, _>>()?;
    let [pid, delay, seconds, token, clock] = n[..] else { return Err(tr("Geçersiz istek").into()) };
    if pid == 0 || pid > u32::MAX as u64 || delay > 30 || clock > 1 || !(5..=600).contains(&seconds) { return Err(tr("Geçersiz istek").into()); }
    let out = csv(token);
    fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
    let (tool, held) = tool()?;
    let status = Command::new(&tool).args(["--session_name", "TiesTweaker", "--stop_existing_session", "--no_console_stats", "--terminate_after_timed", "--terminate_on_proc_exit"])
        .args(["--process_id", &pid.to_string(), "--delay", &delay.to_string(), "--timed", &seconds.to_string(), "--output_file"]).arg(&out).args(if clock == 1 { &["--qpc_time"][..] } else { &[] })
        .creation_flags(NO_WINDOW).status().map_err(|e| e.to_string())?;
    drop(held);
    if status.success() { Ok(()) } else { Err(format!("PresentMon: {status}")) }
}

/// A test can hand over a program that talks like PresentMon, because the real one needs rights no test has.
fn pretend() -> Option<PathBuf> { if crate::quiet() { std::env::var_os("TIES_FRAMES").map(PathBuf::from) } else { None } }
pub fn stand_in() -> bool { pretend().is_some() }
/// Follows a game until it closes and writes its frames to our pipe. Tracks only what the receipt needs, to stay light.
pub fn follow(pid: u32, token: u64) -> Result<Child, String> {
    let (tool, _held) = match pretend() { Some(p) => (p, None), None => { let (t, h) = tool()?; (t, Some(h)) } };
    Command::new(tool).args(["--session_name", &format!("TiesTweakerSeans{token}"), "--stop_existing_session", "--no_console_stats", "--no_track_gpu", "--no_track_input", "--no_track_display", "--terminate_on_proc_exit", "--output_stdout", "--process_id", &pid.to_string()])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().map_err(|e| e.to_string())
}
/// Tells Windows to end that recording; PresentMon then finishes on its own.
pub fn unfollow(token: u64) {
    if stand_in() { return; }
    if let Ok((tool, _held)) = tool() { let _ = Command::new(tool).args(["--session_name", &format!("TiesTweakerSeans{token}"), "--terminate_existing_session"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status(); }
}
