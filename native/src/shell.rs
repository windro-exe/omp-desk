//! What the host needs from the window it lives in. The web app has a file of its own by this name.

use include_dir::{Dir, include_dir};
use std::{
    path::Path,
    process::Command,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
};

/// The page a phone's browser asks for: the same one the web app shows.
static PAGE: Dir = include_dir!("$CARGO_MANIFEST_DIR/../dist");
const CSP: &str = include_str!("../../public/csp.txt");

/// Whether the window is in front. The window says so as it draws.
#[derive(Clone, Default)]
pub struct App {
    pub front: Arc<AtomicBool>,
    /// The session on show, by its tab.
    pub shows: Arc<Mutex<Option<String>>>,
    /// The session whose message was pressed. The window takes it when it next wakes.
    pub wanted: Arc<Mutex<Option<String>>>,
}
pub struct Asset {
    pub mime: String,
    pub csp: String,
    pub bytes: Vec<u8>,
}
/// Every omp this app starts. Windows ends them the moment the app is gone, however it went: cut off like that, their
/// work can go on later. What omp itself has started, such as a server you asked for, is let be.
#[cfg(windows)]
static JOB: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| {
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: a new job of our own, and a structure of the size that is given. It stays open until the app ends.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut how: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        how.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_SILENT_BREAKAWAY_OK;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const how).cast(), size_of_val(&how) as u32);
        job as usize
    }
});
impl App {
    pub fn hold(&self, omp: &tokio::process::Child) {
        #[cfg(windows)]
        if let Some(h) = omp.raw_handle() {
            // SAFETY: both handles are open. Without a job omp only ends the slower way.
            unsafe { windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(*JOB as _, h as _) };
        }
        #[cfg(not(windows))]
        let _ = omp;
    }
    /// Ends every omp at once.
    pub fn cut(&self) {
        #[cfg(windows)]
        // SAFETY: the job is ours.
        unsafe {
            windows_sys::Win32::System::JobObjects::TerminateJobObject(*JOB as _, 1);
        }
    }
    pub fn focused(&self) -> bool {
        self.front.load(Ordering::Relaxed)
    }
    pub fn looking(&self, tab: &str) -> bool {
        self.focused() && self.shows.lock().unwrap().as_deref() == Some(tab)
    }
    /// How long nobody has touched this computer.
    pub fn idle(&self) -> std::time::Duration {
        #[cfg(windows)]
        // SAFETY: the structure is two numbers, and its size is given.
        unsafe {
            use windows_sys::Win32::{System::SystemInformation::GetTickCount, UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO}};
            let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
            if GetLastInputInfo(&mut last) != 0 {
                return std::time::Duration::from_millis(GetTickCount().wrapping_sub(last.dwTime) as u64);
            }
        }
        std::time::Duration::ZERO
    }
    /// A press on it brings the window to that session.
    pub fn notify(&self, title: &str, body: &str, tab: &str) {
        #[cfg(windows)]
        {
            use tauri_winrt_notification::Toast;
            // Windows knows the app by name once it is installed; until then the message comes under PowerShell's.
            let id = if crate::install::here() { crate::install::ID } else { Toast::POWERSHELL_APP_ID };
            let (app, tab) = (self.clone(), tab.to_string());
            let _ = Toast::new(id).title(title).text1(body).on_activated(move |_| {
                *app.wanted.lock().unwrap() = Some(tab.clone());
                crate::tray::ask(&crate::tray::SHOW);
                Ok(())
            }).show();
        }
        #[cfg(not(windows))]
        let _ = (title, body, tab);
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
