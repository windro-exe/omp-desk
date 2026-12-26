//! What the host needs from the window it lives in. The web app has a file of its own by this name.

use include_dir::{Dir, include_dir};
use std::{
    path::Path,
    process::Command,
    sync::{Arc, atomic::{AtomicBool, Ordering}},
};

/// The page a phone's browser asks for: the same one the web app shows.
static PAGE: Dir = include_dir!("$CARGO_MANIFEST_DIR/../dist");
const CSP: &str = "default-src 'self'; connect-src ws: wss:; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; font-src 'self' data:; script-src 'self'";

/// Whether the window is in front. The window says so as it draws.
#[derive(Clone, Default)]
pub struct App(pub Arc<AtomicBool>);
pub struct Asset {
    pub mime: String,
    pub csp: String,
    pub bytes: Vec<u8>,
}
impl App {
    pub fn focused(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
    pub fn notify(&self, title: &str, body: &str) {
        #[cfg(windows)]
        {
            use tauri_winrt_notification::Toast;
            // shortcut: without an installer Windows knows no app of ours, so the message comes under PowerShell's name. Register one with an installer.
            let _ = Toast::new(Toast::POWERSHELL_APP_ID).title(title).text1(body).show();
        }
        #[cfg(not(windows))]
        let _ = (title, body);
    }
    pub fn asset(&self, path: &str) -> Option<Asset> {
        let file = PAGE.get_file(path.trim_start_matches('/'))?;
        let mime = match path.rsplit('.').next()? {
            "html" => "text/html",
            "js" => "text/javascript",
            "css" => "text/css",
            "png" => "image/png",
            "svg" => "image/svg+xml",
            "woff2" => "font/woff2",
            "webmanifest" => "application/manifest+json",
            _ => "application/octet-stream",
        };
        Some(Asset { mime: mime.into(), csp: CSP.into(), bytes: file.contents().to_vec() })
    }
}

fn run(c: &mut Command) -> Result<(), String> {
    c.spawn().map(drop).map_err(|e| e.to_string())
}
/// Hands a file, folder or link to Windows, as a double click does. No shell reads it, so nothing in it can be a command.
#[cfg(windows)]
fn hand(what: &std::ffi::OsStr) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide: Vec<u16> = what.encode_wide().chain([0]).collect();
    let open: Vec<u16> = "open\0".encode_utf16().collect();
    // SAFETY: both texts end in a zero and live until the call returns.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), open.as_ptr(), wide.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if r as usize > 32 { Ok(()) } else { Err("Windows could not open this".into()) }
}
#[cfg(not(windows))]
fn hand(what: &std::ffi::OsStr) -> Result<(), String> {
    run(Command::new("xdg-open").arg(what))
}
pub fn browse(url: &str) -> Result<(), String> {
    hand(url.as_ref())
}
/// Opens a file or folder in the program chosen for it.
pub fn show(path: &Path) -> Result<(), String> {
    hand(path.as_os_str())
}
/// Shows a file in its folder.
pub fn point_at(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        run(Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())))
    }
    #[cfg(not(windows))]
    show(path.parent().unwrap_or(path))
}
