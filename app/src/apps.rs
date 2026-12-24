//! Every program in the Start menu, desktop or Store, through the one folder Windows keeps for them.
use ties_core::lang::tr;
use serde::{Deserialize, Serialize};
use windows::{core::{w, Interface, HSTRING}, Win32::{Foundation::SIZE, Graphics::Gdi::*, System::Com::*, UI::Shell::*}};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Pin { pub id: String, pub name: String }

/// The shell wants its own kind of thread.
fn sta<T: Send>(f: impl FnOnce() -> windows::core::Result<T> + Send) -> Result<T, String> {
    std::thread::scope(|s| s.spawn(|| unsafe {
        let ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = f();
        if ok { CoUninitialize(); }
        r
    }).join()).map_err(|_| tr("Uygulama listesi okunamadı").to_string())?.map_err(|e| e.message())
}
unsafe fn text(i: &IShellItem, kind: SIGDN) -> Option<String> {
    let p = i.GetDisplayName(kind).ok()?;
    let s = p.to_string().ok();
    CoTaskMemFree(Some(p.0.cast()));
    s
}
fn clutter(name: &str, id: &str) -> bool {
    let n = name.to_lowercase();
    id.contains("://") || ["uninstall", "kaldır", "readme", "release notes", "yardım", "help", "manual", "documentation", "website", "changelog", "license"].iter().any(|w| n.contains(w))
}

#[tauri::command(async)]
pub fn list_apps() -> Result<Vec<Pin>, String> {
    let mut all = sta(|| unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let (mut one, mut n) = ([None], 0);
            if items.Next(&mut one, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(i) = one[0].take() else { break };
            if let (Some(name), Some(id)) = (text(&i, SIGDN_NORMALDISPLAY), text(&i, SIGDN_PARENTRELATIVEPARSING)) { if !clutter(&name, &id) { out.push(Pin { id, name }); } }
        }
        Ok(out)
    })?;
    all.sort_by_key(|p| p.name.to_lowercase());
    all.dedup();
    Ok(all)
}

/// Where the Start menu's desktop programs really are. Store apps have no exe of their own, so they are not in here.
pub fn targets() -> Result<Vec<ties_core::programs::Program>, String> {
    let link = windows::Win32::Foundation::PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25), pid: 2 };
    sta(|| unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let (mut one, mut n) = ([None], 0);
            if items.Next(&mut one, Some(&mut n)).is_err() || n == 0 { break; }
            let Some(i) = one[0].take() else { break };
            let Some(exe) = i.cast::<IShellItem2>().ok().and_then(|i| i.GetString(&link).ok()).and_then(|p| { let s = p.to_string().ok(); CoTaskMemFree(Some(p.0.cast())); s }) else { continue };
            if let Some(name) = text(&i, SIGDN_NORMALDISPLAY) { if !clutter(&name, "") && ties_core::programs::fits(&exe) && std::path::Path::new(&exe).is_file() { out.push(ties_core::programs::Program { name, exe }); } }
        }
        Ok(out)
    })
}

/// The program's own icon as a picture address.
#[tauri::command(async)]
pub fn app_icon(id: String) -> Option<String> { picture(&format!(r"shell:AppsFolder\{id}")) }
/// `what`: a file, or a place in Windows' own folder of programs.
pub fn picture(what: &str) -> Option<String> {
    let (w, h, bgra) = sta(|| unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(what), None)?;
        let b = f.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)?;
        let mut info = BITMAP::default();
        GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some((&mut info as *mut BITMAP).cast()));
        let (w, h) = (info.bmWidth, info.bmHeight.abs());
        let mut head = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr().cast()), &mut head, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(b.into());
        Ok((w as u32, h as u32, px))
    }).ok()?;
    let mut rgba = bgra;
    let flat = rgba.chunks_exact(4).all(|p| p[3] == 0); // old icons without transparency
    for p in rgba.chunks_exact_mut(4) {
        let a = if flat { 255 } else { p[3] as u32 };
        let un = |c: u8| if a == 0 { 0 } else { (c as u32 * 255 / a).min(255) as u8 };
        (p[0], p[1], p[2], p[3]) = (un(p[2]), un(p[1]), un(p[0]), a as u8);
    }
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, h);
    e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(format!("data:image/png;base64,{}", ties_core::games::base64(&out)))
}

/// Starts a program from the list, exactly as a click in the Start menu would.
#[tauri::command(async)]
pub fn launch_app(id: String) -> Result<(), String> {
    if !list_apps()?.iter().any(|p| p.id == id) { return Err(tr("Bu uygulama artık yüklü değil").into()); }
    crate::host::start(&format!(r"shell:AppsFolder\{id}"), "", "")
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_programs_and_icons() {
        let all = super::list_apps().unwrap();
        assert!(all.len() > 10, "{}", all.len());
        let i = super::app_icon(all.iter().find(|p| p.name.contains("Edge")).unwrap_or(&all[0]).id.clone()).unwrap();
        assert!(i.starts_with("data:image/png;base64,iVBOR") && i.len() > 500);
        assert!(super::launch_app(r"..\..\Windows\System32\calc.exe".into()).is_err());
    }
}
