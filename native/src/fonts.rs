//! The letters the app draws with: its own, or a font of this computer by its name.
use eframe::egui::*;
use std::sync::Arc;

/// Where a font of that name lies, such as `Segoe UI` or `Cascadia Mono`.
#[cfg(windows)]
pub fn find(name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::*;
    let want = name.trim().to_lowercase();
    let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut near = None;
    for (root, dir) in [(HKEY_CURRENT_USER, String::new()), (HKEY_LOCAL_MACHINE, format!("{}\\Fonts\\", std::env::var("WINDIR").unwrap_or("C:\\Windows".into())))] {
        let mut key = std::ptr::null_mut();
        let path = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts");
        // SAFETY: every pointer is to a buffer that lives through the call, with its length beside it.
        if unsafe { RegOpenKeyExW(root, path.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
            continue;
        }
        for i in 0.. {
            let (mut id, mut file) = ([0u16; 512], [0u16; 1024]);
            let (mut n, mut size, mut kind) = (512u32, 2048u32, 0u32);
            // SAFETY: as above; the sizes say how much room there is, and come back as what was used.
            if unsafe { RegEnumValueW(key, i, id.as_mut_ptr(), &mut n, std::ptr::null(), &mut kind, file.as_mut_ptr().cast(), &mut size) } != 0 {
                break;
            }
            let id = String::from_utf16_lossy(&id[..n as usize]).to_lowercase();
            let id = id.split(" (").next().unwrap_or_default();
            let file = String::from_utf16_lossy(&file[..(size as usize / 2).min(1024)]).trim_end_matches('\0').to_string();
            let full = if file.contains('\\') { file } else { format!("{dir}{file}") };
            // One file can hold a whole family: `Cambria & Cambria Math`.
            if id.split(" & ").any(|n| n == want) {
                near = Some(full);
                break;
            } else if near.is_none() && id.strip_prefix(&want).is_some_and(|r| r == " regular") {
                near = Some(full);
            }
        }
        // SAFETY: the key was opened above.
        unsafe { RegCloseKey(key) };
        if near.is_some() {
            break;
        }
    }
    near
}
#[cfg(not(windows))]
pub fn find(name: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match").args(["-f", "%{family}|%{file}", name]).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?;
    let (family, file) = text.split_once('|')?;
    // It always answers; another family means it does not have this one.
    family.to_lowercase().contains(&name.trim().to_lowercase()).then(|| file.into())
}

/// Signs, Chinese with Japanese, and Korean. These files are large, so they are mapped: only the letters in use take memory.
// shortcut: scripts whose letters join or stack, such as Arabic and Hindi, are missing; egui cannot set them.
static SYSTEM: std::sync::LazyLock<Vec<(String, &'static [u8])>> = std::sync::LazyLock::new(|| {
    ["C:/Windows/Fonts/seguisym.ttf", "C:/Windows/Fonts/msyh.ttc", "C:/Windows/Fonts/malgun.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"].into_iter().filter_map(|f| {
        // SAFETY: nobody writes to the system's fonts while they are in use; Windows does not even allow it.
        let map = unsafe { memmap2::Mmap::map(&std::fs::File::open(f).ok()?) }.ok()?;
        Some((f.into(), &**Box::leak(Box::new(map))))
    }).collect()
});
pub fn set(ctx: &Context, sans: &str, mono: &str) {
    let mut fonts = FontDefinitions::empty();
    let read = |name: &str| (!name.is_empty()).then(|| find(name)).flatten().and_then(|f| std::fs::read(f).ok()).filter(|b| b.len() > 12);
    let (own_sans, own_mono) = (read(sans), read(mono));
    for (name, bytes, family) in [
        ("sans", &include_bytes!("../assets/sans.ttf")[..], FontFamily::Proportional),
        ("mid", include_bytes!("../assets/sans-mid.ttf"), FontFamily::Name("mid".into())),
        ("bold", include_bytes!("../assets/sans-bold.ttf"), FontFamily::Name("bold".into())),
        ("mono", include_bytes!("../assets/mono.ttf"), FontFamily::Monospace),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
        let mut order: Vec<String> = vec![name.into(), "mono".into(), "sans".into()];
        // shortcut: a font of yours has one weight here, so headings look like its text; its other files would be needed.
        if name == "mono" && own_mono.is_some() {
            order.insert(0, "own mono".into());
        } else if name != "mono" && own_sans.is_some() {
            order.insert(0, "own sans".into());
        }
        fonts.families.insert(family, order);
    }
    for (name, b) in [("own sans", own_sans), ("own mono", own_mono)] {
        if let Some(b) = b {
            fonts.font_data.insert(name.into(), Arc::new(FontData::from_owned(b)));
        }
    }
    // Signs and scripts the app's own letters lack come from the system.
    for (name, bytes) in SYSTEM.iter() {
        fonts.font_data.insert(name.clone(), Arc::new(FontData::from_static(bytes)));
        fonts.families.values_mut().for_each(|f| f.push(name.clone()));
    }
    ctx.set_fonts(fonts);
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn finds_what_windows_comes_with() {
        assert!(super::find("Segoe UI").is_some_and(|f| std::path::Path::new(&f).is_file()));
        assert!(super::find("consolas").is_some() && super::find("No Such Font 9").is_none());
    }
}
