//! A program's own icon, shown on the Dictation, History and Style pages (owner, 11 Dec 2026). Read from the program on this
//! PC; nothing is downloaded. History keeps only the program's file name, so its file is found again: among the running
//! programs, else where Windows lists installed programs. A found icon is kept in the data folder, so it still shows
//! when the program is closed; deleting the history deletes these too.
use crate::settings;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SIZE: usize = 32; // shown at 18 and 20 px, so sharp up to 160% display scaling

fn dir() -> PathBuf {
    settings::data_dir().join("app-icons")
}

/// A bare file name such as "WINWORD.EXE": it becomes part of a path and a registry key.
fn plain(app: &str) -> bool {
    !app.is_empty() && app.len() < 128 && !app.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) && app.to_lowercase().ends_with(".exe")
}

/// Icons as BMP (or a Store app's PNG: the window tells them apart by their content), by the name asked for. Programs without one that can be found are left out.
pub fn find(apps: &[String]) -> HashMap<String, Vec<u8>> {
    let mut out = HashMap::new();
    let mut running: Option<HashMap<String, PathBuf>> = None;
    for app in apps.iter().filter(|a| plain(a)).take(64) {
        let key = app.to_lowercase();
        let saved = dir().join(format!("{key}.bmp"));
        if let Ok(b) = std::fs::read(&saved) {
            out.insert(app.clone(), b);
            continue;
        }
        let running = running.get_or_insert_with(running_programs);
        // WhatsApp.exe is WhatsApp.Root.exe in its Store version
        let path = running.get(&key).or_else(|| running.get(&key.replace(".exe", ".root.exe"))).cloned().or_else(|| installed(app));
        if let Some(b) = path.and_then(|p| bmp(&p).or_else(|| package_logo(&p))) {
            let _ = std::fs::create_dir_all(dir()).and_then(|_| std::fs::write(&saved, &b));
            out.insert(app.clone(), b);
        }
    }
    out
}

pub fn clear() {
    let _ = std::fs::remove_dir_all(dir());
}

fn running_programs() -> HashMap<String, PathBuf> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let Ok(mut s) = System::new() else { return HashMap::new() };
    s.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::Always));
    s.processes().values().filter_map(|p| p.exe()).filter_map(|p| Some((p.file_name()?.to_string_lossy().to_lowercase(), p.to_path_buf()))).collect()
}

fn installed(app: &str) -> Option<PathBuf> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let key = HSTRING::from(format!("Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\{app}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let mut buf = [0u16; 520];
        let mut len = std::mem::size_of_val(&buf) as u32;
        unsafe { RegGetValueW(root, &key, None, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut len)) }.ok().ok()?;
        let s = String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)]);
        Some(PathBuf::from(s.trim_matches('"'))).filter(|p| p.is_file())
    })
}

/// The program's first icon as a 32-bit BMP with transparency, which the window shows without any image library.
fn bmp(exe: &Path) -> Option<Vec<u8>> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO};
    let mut name = [0u16; 260];
    let wide: Vec<u16> = exe.as_os_str().encode_wide().collect();
    if wide.len() >= name.len() {
        return None;
    }
    name[..wide.len()].copy_from_slice(&wide);
    let mut px = vec![0u8; SIZE * SIZE * 4];
    let lines = unsafe {
        let mut icon = [HICON::default()];
        let n = PrivateExtractIconsW(&name, 0, SIZE as i32, SIZE as i32, Some(&mut icon), None, 0);
        if n == 0 || n == u32::MAX || icon[0].is_invalid() {
            return None;
        }
        let mut info = ICONINFO::default();
        let got = GetIconInfo(icon[0], &mut info);
        let _ = DestroyIcon(icon[0]);
        got.ok()?;
        let mut head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: SIZE as i32, biHeight: SIZE as i32, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let dc = GetDC(None);
        let lines = GetDIBits(dc, info.hbmColor, 0, SIZE as u32, Some(px.as_mut_ptr() as _), &mut head, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
        lines
    };
    // No alpha at all is an old icon without transparency (or nothing was drawn): the letter tile looks better.
    if lines != SIZE as i32 || px.chunks_exact(4).all(|p| p[3] == 0) {
        return None;
    }
    // BITMAPFILEHEADER, then BITMAPV4HEADER: the version that says where the transparency is
    let mut b = Vec::with_capacity(122 + px.len());
    b.extend(b"BM");
    for v in [122 + px.len() as u32, 0, 122, 108, SIZE as u32, SIZE as u32, 1 | 32 << 16, 3, px.len() as u32, 0, 0, 0, 0, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000, 0x7352_4742] {
        b.extend(v.to_le_bytes());
    }
    b.resize(122, 0); // colour space end points and gamma: unused with sRGB
    b.extend(px);
    Some(b)
}

/// A Store app whose program carries no icon (WhatsApp): the logo its package lists for the taskbar.
fn package_logo(exe: &Path) -> Option<Vec<u8>> {
    let (dir, manifest) = exe.ancestors().skip(1).take(3).find_map(|d| Some((d, std::fs::read_to_string(d.join("AppxManifest.xml")).ok()?)))?;
    let logo = manifest.split_once("Square44x44Logo=\"")?.1.split_once('"')?.0;
    let stem = dir.join(logo.strip_suffix(".png")?);
    [".targetsize-32_altform-unplated.png", ".targetsize-32.png", ".scale-200.png", ".png"].iter().find_map(|end| std::fs::read(format!("{}{end}", stem.display())).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_program_names() {
        assert!(plain("WINWORD.EXE") && plain("ms-teams.exe"));
        for bad in ["", "word", "..\\x.exe", "C:\\x.exe", "a/b.exe", "x.exe\\..", "*.exe"] {
            assert!(!plain(bad), "{bad}");
        }
    }

    #[test]
    fn logo_of_a_store_app() {
        let d = std::env::temp_dir().join(format!("esytype-logo-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Assets")).unwrap();
        std::fs::write(d.join("AppxManifest.xml"), r#"<VisualElements Square44x44Logo="Assets\AppList.png"/>"#).unwrap();
        std::fs::write(d.join("Assets/AppList.png"), "plain").unwrap();
        assert_eq!(package_logo(&d.join("app/x.exe")).unwrap(), b"plain");
        std::fs::write(d.join("Assets/AppList.targetsize-32.png"), "sized").unwrap();
        assert_eq!(package_logo(&d.join("x.exe")).unwrap(), b"sized");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn icon_of_a_windows_program() {
        let b = bmp(Path::new("C:\\Windows\\explorer.exe")).expect("File Explorer has an icon");
        assert_eq!((&b[..2], b.len()), (&b"BM"[..], 122 + SIZE * SIZE * 4));
        assert_eq!(u32::from_le_bytes(b[10..14].try_into().unwrap()), 122);
        assert!(bmp(Path::new("C:\\Windows\\win.ini")).is_none());
    }
}
