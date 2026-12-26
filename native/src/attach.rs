//! What the paperclip attaches: files, pictures and folders, chosen in the system's own window.
use crate::{
    desk::{Desk, Extra, Hand, Image, name_of, same},
    pen::*,
};
use eframe::egui::*;
use serde_json::json;
use std::path::MAIN_SEPARATOR_STR as SEP;

/// Something to put with the message, or to take out again if it is there.
pub enum Take {
    Extra(Extra),
    Image(Image),
}
pub fn toggle(images: &mut Vec<Image>, extras: &mut Vec<Extra>, t: Take) {
    match t {
        Take::Image(i) => images.push(i),
        Take::Extra(x) => if extras.contains(&x) { extras.retain(|y| *y != x) } else { extras.push(x) },
    }
}
/// Inside the project the short path is enough.
pub fn inside(cwd: &str, path: &str) -> String {
    let root = format!("{}{SEP}", cwd.trim_end_matches(['/', '\\']));
    match path.get(..root.len()) {
        Some(head) if same(head) == same(&root) && path.len() > root.len() => path[root.len()..].replace('\\', "/"),
        _ => path.into(),
    }
}
fn picture(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}
fn extra(kind: &'static str, value: &str) -> Extra {
    Extra { kind, name: name_of(value).into(), text: value.into() }
}
/// Files and folders let go over the window: pictures go in as pictures, the rest by their place on disk.
pub fn dropped(h: &Hand, cwd: String, paths: Vec<String>, put: impl Fn(&mut Desk, Take) + Send + 'static) {
    let me = h.clone();
    h.run(async move {
        for path in paths.into_iter().take(50) {
            let t = if std::path::Path::new(&path).is_dir() { Take::Extra(extra("folder", &inside(&cwd, &path))) } else { read(&me, &cwd, path).await? };
            me.with(|d| put(d, t));
        }
        Ok(())
    });
}
/// A picture from the clipboard.
pub fn pasted(h: &Hand, pic: std::sync::Arc<ColorImage>, put: impl FnOnce(&mut Desk, Image) + Send + 'static) {
    let me = h.clone();
    h.run(async move {
        let data = tokio::task::spawn_blocking(move || {
            let mut png = vec![];
            let raw: Vec<u8> = pic.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
            image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut png), &raw, pic.width() as u32, pic.height() as u32, image::ExtendedColorType::Rgba8).map(|()| base64::Engine::encode(&base64::engine::general_purpose::STANDARD, png))
        });
        let data = data.await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
        me.with(|d| put(d, Image { data, mime: "image/png".into() }));
        Ok(())
    });
}
async fn read(h: &Hand, cwd: &str, path: String) -> Result<Take, String> {
    if let Some(mime) = picture(&path) {
        let f = h.ask("file", json!({ "path": path })).await?;
        if let Some(data) = f["base64"].as_str() {
            return Ok(Take::Image(Image { data: data.into(), mime: mime.into() }));
        }
    }
    Ok(Take::Extra(extra("file", &inside(cwd, &path))))
}

/// The menu of the paperclip.
pub fn offer(kit: &mut Kit, at: Pos2, cwd: String, put: impl Fn(&mut Desk, Take) + Clone + Send + 'static) {
    let entry = |icon, name, folder| {
        let (cwd, put) = (cwd.clone(), put.clone());
        choice(icon, name, move |h, _, _| {
            // SAFETY: only asks which window of this thread is the active one.
            #[cfg(windows)]
            let owner = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow() } as isize;
            #[cfg(not(windows))]
            let owner = 0;
            let me = h.clone();
            h.run(async move {
                let from = cwd.clone();
                let paths = tokio::task::spawn_blocking(move || ask_system(folder, &from, owner)).await.map_err(|e| e.to_string())??;
                dropped(&me, cwd, paths, put);
                Ok(())
            });
        })
    };
    let list = vec![entry("file", "Files or pictures", false), entry("folder", "Folder", true)];
    kit.menu(at, list);
}
/// The system's window for choosing files or folders. Nothing comes back when it is closed.
#[cfg(windows)]
fn ask_system(folder: bool, from: &str, owner: isize) -> Result<Vec<String>, String> {
    use windows::{Win32::{Foundation::HWND, System::Com::*, UI::Shell::*}, core::HSTRING};
    let ask = || -> windows::core::Result<Vec<String>> {
        // SAFETY: COM was started on this thread; every object lives to the end of this block, and the texts it hands over are freed once.
        unsafe {
            let w: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            w.SetOptions(w.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | if folder { FOS_PICKFOLDERS } else { FOS_FILEMUSTEXIST })?;
            // Windows goes on where you were last; the project is only where it begins.
            if let Ok(at) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(from.replace('/', "\\")), None) {
                w.SetDefaultFolder(&at)?;
            }
            if w.Show((owner != 0).then_some(HWND(owner as _))).is_err() {
                return Ok(vec![]);
            }
            let all = w.GetResults()?;
            (0..all.GetCount()?).map(|i| {
                let t = all.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = t.to_string();
                CoTaskMemFree(Some(t.0 as _));
                Ok(path?)
            }).collect()
        }
    };
    // SAFETY: started and ended on the same thread, once each.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let r = ask();
        CoUninitialize();
        r.map_err(|e| e.message())
    }
}
#[cfg(not(windows))]
fn ask_system(_: bool, _: &str, _: isize) -> Result<Vec<String>, String> {
    Err("Drop files on the window to attach them".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_paths() {
        let cwd = format!("{SEP}a{SEP}b");
        assert_eq!(inside(&cwd, &format!("{cwd}{SEP}c{SEP}d.rs")), "c/d.rs");
        assert_eq!(inside(&cwd, &format!("{SEP}a{SEP}bc")), format!("{SEP}a{SEP}bc"));
    }
}
