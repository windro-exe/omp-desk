//! What the host needs from the window it lives in. The web app has a file of its own by this name.

pub use crate::page::Asset;
use std::{
    path::Path,
    process::Command,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
};

/// Whether the window is in front. The window says so as it draws.
#[derive(Clone, Default)]
pub struct App {
    pub front: Arc<AtomicBool>,
    /// The session on show, by its tab.
    pub shows: Arc<Mutex<Option<String>>>,
    /// The session whose message was pressed. The window takes it when it next wakes.
    pub wanted: Arc<Mutex<Option<String>>>,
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
    pub fn listen(&self) -> std::net::IpAddr {
        std::net::Ipv4Addr::UNSPECIFIED.into()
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
    /// A press on it brings the window to that session; one on a button gives its answer and leaves the window where it is.
    pub fn notify(&self, a: &crate::host::Alert, tab: &str, answer: impl Fn(String) + Send + 'static) {
        #[cfg(windows)]
        {
            use tauri_winrt_notification::{IconCrop, Toast};
            // Windows knows the app by name once it is installed; until then the message comes under PowerShell's.
            let id = if crate::install::here() { crate::install::ID } else { Toast::POWERSHELL_APP_ID };
            let (app, tab, offers) = (self.clone(), tab.to_string(), a.offers.clone());
            let body = if a.kind == "done" && !a.said.is_empty() { &a.said } else { &a.body };
            let mut t = Toast::new(id).title(&a.title).text1(&body.lines().take(3).collect::<Vec<_>>().join("\n")).text2(&a.about);
            if let Some(at) = sign(if a.kind == "ask" && a.yes.is_some() { "approve" } else { a.kind }) {
                t = t.icon(&at, IconCrop::Square, "");
            }
            for (i, (name, _)) in offers.iter().enumerate() {
                t = t.add_button(&in_quotes(name), &i.to_string());
            }
            if a.kind == "ask" && offers.is_empty() {
                t = t.add_button("Open", "open");
            }
            let _ = t.on_activated(move |pressed| {
                if let Some((_, value)) = pressed.and_then(|i| offers.get(i.parse::<usize>().ok()?)) {
                    answer(value.clone());
                    return Ok(());
                }
                *app.wanted.lock().unwrap() = Some(tab.clone());
                crate::tray::ask(&crate::tray::SHOW);
                Ok(())
            }).show();
        }
        #[cfg(not(windows))]
        let _ = (a, tab, answer);
    }
    pub fn asset(&self, path: &str) -> Option<Asset> {
        crate::page::asset(path)
    }
}

/// The library puts the words of a button into its markup as they are, and a model may have chosen them.
#[cfg(windows)]
fn in_quotes(t: &str) -> String {
    t.chars().filter(|c| !c.is_control()).map(|c| match c { '&' | '<' | '>' | '\'' | '"' => format!("&#{};", c as u32), c => c.into() }).collect()
}
/// The sign of a notification in halftone dots, as a file: Windows takes no other picture.
#[cfg(windows)]
fn sign(kind: &str) -> Option<std::path::PathBuf> {
    use crate::art::{ASKS, CROSS, PI, TICK};
    let (rows, ink): (&[&str], [u8; 3]) = match kind {
        "done" => (TICK, [0x7f, 0xc9, 0x8b]),
        "error" => (CROSS, [0xf0, 0x7a, 0x74]),
        "approve" | "update" => (PI, [0x4c, 0x9d, 0xff]),
        _ => (ASKS, [0x4c, 0x9d, 0xff]),
    };
    let to = std::env::temp_dir().join(format!("omp-desk-{}-{kind}.png", env!("CARGO_PKG_VERSION")));
    if to.is_file() {
        return Some(to);
    }
    const N: u32 = 192;
    let (w, h) = (rows[0].len() as f32, rows.len() as f32);
    let gap = N as f32 * 0.62 / w.max(h);
    let left = [(N as f32 - w * gap) / 2.0, (N as f32 - h * gap) / 2.0];
    let mut img = image::RgbaImage::new(N, N);
    for (x, y, p) in img.enumerate_pixels_mut() {
        let [x, y] = [x as f32 + 0.5, y as f32 + 0.5];
        // How far outside of the rounded plate, then of the nearest dot.
        let side = |v: f32| ((v - N as f32 / 2.0).abs() - (N as f32 / 2.0 - 44.0)).max(0.0);
        let plate = (44.0 - side(x).hypot(side(y)) + 0.5).clamp(0.0, 1.0);
        let (i, j) = (((x - left[0]) / gap).floor(), ((y - left[1]) / gap).floor());
        let on = i >= 0.0 && j >= 0.0 && rows.get(j as usize).is_some_and(|r| r.as_bytes().get(i as usize) == Some(&b'1'));
        let far = (x - left[0] - (i + 0.5) * gap).hypot(y - left[1] - (j + 0.5) * gap);
        let dot = if on { (gap * 0.42 - far + 0.5).clamp(0.0, 1.0) } else { 0.0 };
        let mix = |k: usize| (0x24 as f32 * (1.0 - dot) + ink[k] as f32 * dot) as u8;
        *p = image::Rgba([mix(0), mix(1), mix(2), (plate * 255.0) as u8]);
    }
    img.save(&to).ok().map(|()| to)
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

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn a_button_stays_one_button() {
        assert_eq!(super::in_quotes("a' b=\"<x>\"&\n"), "a&#39; b=&#34;&#60;x&#62;&#34;&#38;");
    }
}
