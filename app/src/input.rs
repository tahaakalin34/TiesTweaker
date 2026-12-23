//! Global shortcuts, and the gamepad while no page of ours can hear it: holding View+Menu opens the overlay, and in the
//! console's browser the sticks move the mouse. Reading a gamepad does not touch the game.
use crate::{browser::Web, screens, Prefs};
use std::{collections::BTreeMap, sync::{atomic::{AtomicU32, Ordering::Relaxed}, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Manager};
use windows_sys::Win32::{System::Threading::GetCurrentThreadId, UI::{Input::{KeyboardAndMouse::*, XboxController::*}, WindowsAndMessaging::*}};

/// `ctrl+alt+o` -> modifier bits and key code. At least one modifier, so no plain key is ever taken from a game.
pub fn parse(text: &str) -> Option<(u32, u32)> {
    let (mut mods, mut key) = (0, 0);
    for t in text.to_lowercase().split('+') {
        match t { "ctrl" => mods |= MOD_CONTROL, "alt" => mods |= MOD_ALT, "shift" => mods |= MOD_SHIFT,
            t if key == 0 => key = match t.as_bytes() { b"left" => VK_LEFT as u32, b"right" => VK_RIGHT as u32, b"up" => VK_UP as u32, b"down" => VK_DOWN as u32, b"space" => VK_SPACE as u32, b"pgup" => VK_PRIOR as u32, b"pgdn" => VK_NEXT as u32, b"home" => VK_HOME as u32, b"end" => VK_END as u32, [c] if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u32, [b'f', n @ ..] => std::str::from_utf8(n).ok()?.parse::<u32>().ok().filter(|n| (1..=12).contains(n))? + 111, _ => return None },
            _ => return None }
    }
    (mods != 0 && key != 0).then_some((mods, key))
}

/// AltGr is Ctrl+Alt, so on a Turkish keyboard Ctrl+Alt+Q would swallow the @ sign. Such keys are refused.
pub fn types_a_letter(mods: u32, key: u32) -> bool {
    if mods & (MOD_CONTROL | MOD_ALT) != MOD_CONTROL | MOD_ALT { return false; }
    let (mut state, mut out) = ([0u8; 256], [0u16; 8]);
    for k in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] { state[k as usize] = 0x80; }
    if mods & MOD_SHIFT != 0 { state[VK_SHIFT as usize] = 0x80; }
    // Bit 2: look only, leave the keyboard's own state alone.
    unsafe { let l = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), std::ptr::null_mut())); let n = ToUnicodeEx(key, MapVirtualKeyExW(key, MAPVK_VK_TO_VSC, l), state.as_ptr(), out.as_mut_ptr(), 8, 4, l); n != 0 && out[0] >= 32 }
}

static THREAD: AtomicU32 = AtomicU32::new(0);
/// What came of each shortcut: ok, taken (another program has it), types (it writes a character), off. None = not tried yet.
static STATE: Mutex<Option<BTreeMap<String, &'static str>>> = Mutex::new(None);
const RELOAD: u32 = WM_APP + 1;

pub fn start(app: AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || unsafe {
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let names: std::cell::RefCell<Vec<String>> = Default::default();
        let set = || {
            let p = Prefs::load();
            for id in 0..names.borrow().len() { UnregisterHotKey(std::ptr::null_mut(), id as i32 + 1); }
            let mut all = vec![("overlay".to_string(), p.overlay, p.overlay_key.clone()), ("console".into(), true, p.console_key.clone()), ("clip".into(), p.clips, p.clip_key.clone())];
            all.extend(p.keys.iter().map(|(n, k)| (n.clone(), p.media_keys, k.clone())));
            let done = all.iter().enumerate().map(|(i, (name, on, key))| (name.clone(), match parse(key) {
                Some(_) if !on => "off", None => "off",
                Some((m, k)) if types_a_letter(m, k) => "types",
                // Volume may repeat while the keys are held down.
                Some((m, k)) => if RegisterHotKey(std::ptr::null_mut(), i as i32 + 1, m | if ["up", "down"].contains(&name.as_str()) { 0 } else { MOD_NOREPEAT }, k) != 0 { "ok" } else { "taken" },
            })).collect();
            *names.borrow_mut() = all.into_iter().map(|a| a.0).collect();
            *crate::lock(&STATE) = Some(done);
        };
        // Tests must not take real shortcuts away from whoever is using the PC.
        if crate::quiet() { *crate::lock(&STATE) = Some(Default::default()); } else { set(); }
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
            match (m.message, m.wParam) {
                (RELOAD, 1) => for id in 0..names.borrow().len() { UnregisterHotKey(std::ptr::null_mut(), id as i32 + 1); },
                (RELOAD, _) => if crate::quiet() { *crate::lock(&STATE) = Some(Default::default()); } else { set() },
                (WM_HOTKEY, i) if i > 0 => { if let Some(n) = names.borrow().get(i - 1).cloned() { press(&a, &n); } }
                _ => {}
            }
        }
    });
    std::thread::spawn(move || pads(&app));
}
/// What a shortcut does; the settings page can try it without the keys.
fn press(app: &AppHandle, name: &str) {
    match name { "overlay" => screens::overlay_toggle(app), "console" => screens::console_toggle(app), "clip" => { let a = app.clone(); std::thread::spawn(move || crate::clips::save(&a)); } n => { let (a, n) = (app.clone(), n.to_string()); std::thread::spawn(move || crate::media::shortcut(&a, &n)); } }
}
#[tauri::command(async)]
pub fn hotkey_try(app: AppHandle, name: String) { press(&app, &name); }
/// Lets go of every shortcut while new keys are being chosen; otherwise the old ones would never reach the settings page.
#[tauri::command(async)]
pub fn hotkeys_rest() { unsafe { PostThreadMessageW(THREAD.load(Relaxed), RELOAD, 1, 0) }; }
/// Takes the shortcuts again after a settings change and tells how each one went.
#[tauri::command(async)]
pub fn hotkeys(reload: bool) -> BTreeMap<String, &'static str> {
    if reload {
        *crate::lock(&STATE) = None;
        unsafe { PostThreadMessageW(THREAD.load(Relaxed), RELOAD, 0, 0) };
    }
    for _ in 0..50 { if let Some(s) = crate::lock(&STATE).clone() { return s; } std::thread::sleep(Duration::from_millis(10)); }
    Default::default()
}

fn send(flags: u32, dx: i32, dy: i32, data: i32) {
    let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(1, &i, size_of::<INPUT>() as i32) };
}
/// Stick to speed: a dead middle, then gentle, then fast.
fn curve(v: i16, max: f64) -> f64 { let n = v as f64 / 32767.0; if n.abs() < 0.18 { 0.0 } else { n.signum() * ((n.abs() - 0.18) / 0.82).powi(2) * max } }

fn pads(app: &AppHandle) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let (mut slot, mut looked, mut held, mut old, mut rest, mut on, mut read) = (None::<u32>, None::<Instant>, None::<Instant>, 0u16, (0.0, 0.0, 0.0), false, None::<Instant>);
    loop {
        if read.is_none_or(|r| r.elapsed().as_secs() >= 3) { let p = Prefs::load(); on = p.overlay && p.pad_overlay; read = Some(Instant::now()); }
        let mouse = app.state::<Web>().driven();
        std::thread::sleep(Duration::from_millis(if mouse { 12 } else { 100 }));
        if !on && !mouse { held = None; continue; }
        let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
        if slot.is_none_or(|i| unsafe { XInputGetState(i, &mut s) } != 0) {
            // Asking for a pad that is not there is slow, so look only now and then.
            slot = None;
            if looked.is_some_and(|t| t.elapsed().as_secs() < 4) { continue; }
            looked = Some(Instant::now());
            slot = (0..4).find(|i| unsafe { XInputGetState(*i, &mut s) } == 0);
            continue;
        }
        let (g, both) = (s.Gamepad, XINPUT_GAMEPAD_BACK | XINPUT_GAMEPAD_START);
        if on && g.wButtons & both == both {
            let since = *held.get_or_insert_with(Instant::now);
            let mut last = crate::lock(&LAST);
            if since.elapsed() > Duration::from_millis(600) && last.is_none_or(|l| l.elapsed().as_secs() >= 2) { *last = Some(Instant::now()); drop(last); screens::overlay_toggle(app); }
        } else { held = None; }
        if mouse {
            let hit = |b: u16| g.wButtons & b != 0 && old & b == 0;
            let let_go = |b: u16| g.wButtons & b == 0 && old & b != 0;
            rest = (rest.0 + curve(g.sThumbLX, 18.0), rest.1 - curve(g.sThumbLY, 18.0), rest.2 + curve(g.sThumbRY, 60.0));
            let whole = (rest.0.trunc(), rest.1.trunc(), rest.2.trunc());
            if whole.0 != 0.0 || whole.1 != 0.0 { send(MOUSEEVENTF_MOVE, whole.0 as i32, whole.1 as i32, 0); }
            if whole.2 != 0.0 { send(MOUSEEVENTF_WHEEL, 0, 0, whole.2 as i32); }
            rest = (rest.0 - whole.0, rest.1 - whole.1, rest.2 - whole.2);
            if hit(XINPUT_GAMEPAD_A) { send(MOUSEEVENTF_LEFTDOWN, 0, 0, 0); }
            if let_go(XINPUT_GAMEPAD_A) { send(MOUSEEVENTF_LEFTUP, 0, 0, 0); }
            if hit(XINPUT_GAMEPAD_B) { crate::browser::back(app); }
            if hit(XINPUT_GAMEPAD_Y) { let _ = crate::host::start("osk.exe", "", ""); }
            if hit(XINPUT_GAMEPAD_START) { crate::browser::hide(app); }
        }
        old = g.wButtons;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_shortcuts() {
        assert_eq!(parse("ctrl+alt+o"), Some((MOD_CONTROL | MOD_ALT, 0x4F)));
        assert_eq!(parse("Shift+F1"), Some((MOD_SHIFT, 0x70)));
        assert_eq!((parse("ctrl+alt+right"), parse("ctrl+alt+pgup")), (Some((MOD_CONTROL | MOD_ALT, 0x27)), Some((MOD_CONTROL | MOD_ALT, 0x21))));
        for k in crate::Prefs::default().keys.values() { let (m, key) = parse(k).unwrap(); assert!(!types_a_letter(m, key), "{k}"); }
        for bad in ["o", "ctrl", "ctrl+", "ctrl+a+b", "ctrl+f13", "ctrl+ö", ""] { assert_eq!(parse(bad), None, "{bad}"); }
        assert!(curve(3000, 10.0) == 0.0 && (curve(32767, 10.0) - 10.0).abs() < 1e-6);
    }
    /// Takes each default shortcut for a moment and gives it back at once.
    #[test]
    #[ignore]
    fn real_shortcuts() {
        let letters: String = (b'A'..=b'Z').chain(b'0'..=b'9').filter(|k| types_a_letter(MOD_CONTROL | MOD_ALT, *k as u32)).map(|k| k as char).collect();
        println!("typed with AltGr here: {letters}");
        let p = crate::Prefs::default();
        for (n, k) in p.keys.iter().chain([(&"overlay".to_string(), &p.overlay_key), (&"console".to_string(), &p.console_key), (&"clip".to_string(), &p.clip_key)]) {
            let (m, key) = parse(k).unwrap();
            let free = unsafe { let f = RegisterHotKey(std::ptr::null_mut(), 77, m, key) != 0; if f { UnregisterHotKey(std::ptr::null_mut(), 77); } f };
            println!("{n} {k}: {}", if free { "free" } else { "taken" });
        }
    }
}
