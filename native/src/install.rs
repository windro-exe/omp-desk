//! Puts the app into Windows and takes it out again, and gets omp itself with omp's own installer.
//! Everything goes to places of the user, so nobody is asked for an administrator.
use crate::{host, update};
use std::{
    io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{LazyLock, Mutex},
    time::Duration,
};
use windows_sys::Win32::System::Registry::*;

const GONE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\omp-desk";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
/// Under this name Windows shows the app's messages.
pub const ID: &str = "omp.desk";
const QUIET: u32 = 0x0800_0000;

/// Test builds can be sent to a folder and a part of the registry of their own.
fn apart() -> Option<PathBuf> {
    if cfg!(debug_assertions) { std::env::var_os("OMP_DESK_PLACES").map(PathBuf::from) } else { None }
}
fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(|| std::env::home_dir().unwrap_or_default().join("AppData\\Local"), PathBuf::from)
}
pub fn folder() -> PathBuf {
    apart().unwrap_or_else(local).join("Programs\\omp desk")
}
pub fn exe() -> PathBuf {
    folder().join("omp-desk.exe")
}
/// Whether this very program is the installed one.
pub fn here() -> bool {
    std::env::current_exe().and_then(|me| Ok(me.canonicalize()? == exe().canonicalize()?)).unwrap_or(false)
}

fn wide(t: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    t.as_ref().encode_wide().chain([0]).collect()
}
fn key(path: &str) -> Vec<u16> {
    wide(if apart().is_some() { format!("Software\\omp-desk-test\\{path}") } else { path.into() })
}
fn write(path: &str, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) -> Result<(), String> {
    // SAFETY: both texts end in a zero, and the bytes go with their length.
    let e = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, key(path).as_ptr(), wide(name).as_ptr(), kind, bytes.as_ptr() as _, bytes.len() as u32) };
    if e == 0 { Ok(()) } else { Err(format!("Windows did not take the app in: {}", io::Error::from_raw_os_error(e as i32))) }
}
fn text(path: &str, name: &str, value: &str) -> Result<(), String> {
    write(path, name, REG_SZ, &wide(value).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<_>>())
}
fn number(path: &str, name: &str, value: u32) -> Result<(), String> {
    write(path, name, REG_DWORD, &value.to_le_bytes())
}
fn read(path: &str, name: &str) -> Option<String> {
    let mut to = [0u16; 512];
    let mut size = size_of_val(&to) as u32;
    // SAFETY: the buffer goes with its size, and `RRF_RT_REG_SZ` makes sure that it ends in a zero.
    let e = unsafe { RegGetValueW(HKEY_CURRENT_USER, key(path).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), to.as_mut_ptr() as _, &mut size) };
    (e == 0).then(|| String::from_utf16_lossy(&to[..to.iter().position(|c| *c == 0).unwrap_or(0)]))
}
/// The version that is installed, if one is.
pub fn version() -> Option<String> {
    exe().is_file().then(|| read(GONE, "DisplayVersion").unwrap_or_default())
}
/// Ends an omp desk that is running.
fn alone() -> Result<(), String> {
    if !crate::tray::leave() {
        return Err("omp desk is still running. Quit it from its icon by the clock, then try again.".into());
    }
    Ok(())
}
/// An update changes the program alone, so the list of apps learns its version from the next start.
pub fn started() {
    if here() && read(GONE, "DisplayVersion").is_some_and(|v| v != update::VERSION) {
        let _ = text(GONE, "DisplayVersion", update::VERSION);
    }
}

fn menu_link() -> PathBuf {
    apart().unwrap_or_else(|| std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Microsoft\\Windows\\Start Menu\\Programs")).join("omp desk.lnk")
}
fn desktop_link() -> Option<PathBuf> {
    use windows::Win32::{System::Com::CoTaskMemFree, UI::Shell::*};
    if let Some(at) = apart() {
        return Some(at.join("desktop.lnk"));
    }
    // SAFETY: the text belongs to this call and is given back.
    unsafe {
        let at = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let path = at.to_string().ok();
        CoTaskMemFree(Some(at.0 as _));
        Some(PathBuf::from(path?).join("omp desk.lnk"))
    }
}
fn link(at: &Path) -> Result<(), String> {
    use windows::{Win32::{System::Com::*, UI::Shell::*}, core::{HSTRING, Interface}};
    let make = || -> windows::core::Result<()> {
        // SAFETY: the texts live until each call returns; the objects give themselves back before the library is let go.
        unsafe {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetPath(&HSTRING::from(exe().as_path()))?;
            l.SetDescription(&HSTRING::from("omp, the coding agent"))?;
            l.SetWorkingDirectory(&HSTRING::from(std::env::home_dir().unwrap_or_default().as_path()))?;
            l.cast::<IPersistFile>()?.Save(&HSTRING::from(at), true)
        }
    };
    // SAFETY: let go as often as it was taken.
    let r = unsafe {
        let had = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let r = make();
        if had {
            CoUninitialize();
        }
        r
    };
    r.map_err(|e| format!("The shortcut could not be made: {}", e.message()))
}

/// Copies this program to its place and tells Windows about it. An older one there is replaced.
pub fn put(desktop: bool, auto: bool) -> Result<(), String> {
    let no = |e: io::Error| format!("omp desk could not be saved in {}: {e}", folder().display());
    let me = std::env::current_exe().map_err(no)?;
    alone()?;
    std::fs::create_dir_all(folder()).map_err(no)?;
    let new = folder().join("omp-desk.exe.new.exe");
    std::fs::copy(me, &new).map_err(no)?;
    // The mark of a download would make Windows ask again at every start. You have already said yes to this file.
    let _ = std::fs::remove_file(format!("{}:Zone.Identifier", new.display()));
    std::fs::rename(&new, exe()).map_err(no)?;
    let picture = folder().join("icon.png");
    std::fs::write(&picture, include_bytes!("../../src-tauri/icons/128x128.png")).map_err(no)?;

    let app = exe().display().to_string();
    for (name, value) in [
        ("DisplayName", "omp desk"),
        ("DisplayVersion", update::VERSION),
        ("DisplayIcon", &app),
        ("Publisher", "windro-exe"),
        ("InstallLocation", &folder().display().to_string()),
        ("URLInfoAbout", "https://github.com/windro-exe/omp-desk"),
        ("UninstallString", &format!("\"{app}\" --uninstall")),
    ] {
        text(GONE, name, value)?;
    }
    number(GONE, "NoModify", 1)?;
    number(GONE, "NoRepair", 1)?;
    number(GONE, "EstimatedSize", (std::fs::metadata(exe()).map_or(0, |m| m.len()) / 1024) as u32)?;
    let id = format!("Software\\Classes\\AppUserModelId\\{ID}");
    text(&id, "DisplayName", "omp desk")?;
    text(&id, "IconUri", &picture.display().to_string())?;
    link(&menu_link())?;
    match desktop_link() {
        Some(at) if desktop => link(&at)?,
        // Installed again without it: the one from before goes.
        Some(at) => drop(std::fs::remove_file(at)),
        None => {}
    }
    if auto { text(RUN, "omp desk", &format!("\"{app}\" --hidden")) } else { forget(RUN, "omp desk"); Ok(()) }
}
fn forget(path: &str, name: &str) {
    // SAFETY: both texts end in a zero.
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key(path).as_ptr(), wide(name).as_ptr()) };
}
/// Whether the last installation put it on the desktop, and into what Windows starts.
pub fn chosen() -> (bool, bool) {
    (version().is_none() || desktop_link().is_some_and(|l| l.exists()), read(RUN, "omp desk").is_some())
}
/// Starts the installed program where this window stands; it waits until this one has ended.
pub fn hand_over(at: &str) -> Result<(), String> {
    Command::new(exe()).args(["--after", &std::process::id().to_string(), "--at", at]).current_dir(std::env::home_dir().unwrap_or_default()).spawn().map(drop).map_err(|e| format!("The installed app did not start: {e}"))
}

/// Takes out everything `put` made. omp, its sessions and the settings stay.
pub fn remove() -> Result<(), String> {
    alone()?;
    let _ = std::fs::remove_file(menu_link());
    if let Some(at) = desktop_link() {
        let _ = std::fs::remove_file(at);
    }
    forget(RUN, "omp desk");
    for path in [GONE, &format!("Software\\Classes\\AppUserModelId\\{ID}")] {
        // SAFETY: the text ends in a zero.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key(path).as_ptr()) };
    }
    for f in ["icon.png", "omp-desk.exe.old", "omp-desk.exe.new.exe"] {
        let _ = std::fs::remove_file(folder().join(f));
    }
    // A running program can be moved, but not deleted: `last` does that once this window has closed.
    let _ = std::fs::rename(exe(), rest());
    let _ = std::fs::remove_dir(folder());
    Ok(())
}
fn rest() -> PathBuf {
    std::env::temp_dir().join(format!("omp-desk-removed-{}.exe", std::process::id()))
}
/// What is left of the program goes a moment after it has ended.
pub fn last() {
    let file = if rest().exists() { rest() } else { exe() };
    let sys = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32");
    let _ = Command::new(sys.join("cmd.exe")).raw_arg("/d /c ping -n 4 127.0.0.1 >nul & del /f /q \"%OMP_FILE%\" & rd \"%OMP_FOLDER%\"").env("OMP_FILE", file).env("OMP_FOLDER", folder()).current_dir(sys).creation_flags(QUIET).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

// ---- omp itself ----

#[derive(Clone, PartialEq, Default)]
pub enum Is {
    #[default]
    Looking,
    /// It is there and answers, with this version.
    Here(String),
    Missing,
    Getting,
    Failed(String),
}
#[derive(Default)]
pub struct Omp {
    pub is: Is,
    pub done: u64,
    pub size: u64,
    work: Option<Child>,
}
pub static OMP: LazyLock<Mutex<Omp>> = LazyLock::new(Default::default);
/// What omp's own page tells you to type, for those who would rather do it themselves.
pub const COMMAND: &str = "irm https://omp.sh/install.ps1 | iex";

fn answers(omp: &Path) -> Option<String> {
    let out = Command::new(omp).arg("--version").current_dir(std::env::home_dir().unwrap_or_default()).creation_flags(QUIET).stdin(Stdio::null()).output().ok()?;
    let said = String::from_utf8_lossy(&out.stdout);
    out.status.success().then(|| said.trim().trim_start_matches("omp/").to_string())
}
/// Looks for omp, and asks how large it is when there is none.
pub fn look(wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let found = host::omp_at().and_then(|at| answers(&at));
        let missing = found.is_none();
        OMP.lock().unwrap().is = found.map_or(Is::Missing, Is::Here);
        wake();
        if missing {
            let from = std::env::var("PI_BUILD_URL").unwrap_or("https://build.stencil.so".into());
            let kind = if cfg!(target_arch = "aarch64") { "windows-arm64" } else { "windows-x86_64" };
            let out = update::curl().args(["--max-time", "20"]).arg(format!("{from}/api/products/omp/latest/{kind}?channel=stable")).output();
            let v: serde_json::Value = out.ok().and_then(|o| serde_json::from_slice(&o.stdout).ok()).unwrap_or_default();
            OMP.lock().unwrap().size = v["file"]["size"].as_u64().unwrap_or(0);
            wake();
        }
    });
}
fn part() -> PathBuf {
    std::env::var_os("PI_INSTALL_DIR").map_or_else(|| local().join("omp"), PathBuf::from).join(".omp.download.exe")
}
/// Runs omp's own installer, which checks the signature of what it fetches and keeps omp where your terminal finds it.
pub fn get(wake: impl Fn() + Send + 'static) {
    {
        let mut o = OMP.lock().unwrap();
        if o.is == Is::Getting {
            return;
        }
        (o.is, o.done) = (Is::Getting, 0);
    }
    std::thread::spawn(move || {
        let r = run(&wake);
        let mut o = OMP.lock().unwrap();
        o.work = None;
        // Stopped by hand: then it says so already.
        if o.is == Is::Getting {
            o.is = r.and_then(|()| host::omp_at().and_then(|at| answers(&at)).ok_or("omp was installed, but it does not answer.".into())).map_or_else(Is::Failed, Is::Here);
        }
        drop(o);
        wake();
    });
}
fn run(wake: &impl Fn()) -> Result<(), String> {
    let line = std::env::var("OMP_DESK_SCRIPT").ok().filter(|_| cfg!(debug_assertions)).map_or(COMMAND.into(), |at| format!("irm {at} | iex"));
    // Drawing its own progress makes PowerShell many times slower.
    let whole = format!("$ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol='Tls12'; try {{ {line} }} catch {{ [Console]::Error.Write($_.Exception.Message); exit 1 }}");
    let shell = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    let mut c = Command::new(shell).args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &whole]).env_remove("PSModulePath").creation_flags(QUIET).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Windows PowerShell did not start: {e}"))?;
    let mut said = c.stderr.take();
    OMP.lock().unwrap().work = Some(c);
    let ended = loop {
        std::thread::sleep(Duration::from_millis(80));
        let mut o = OMP.lock().unwrap();
        o.done = std::fs::metadata(part()).map_or(o.done, |m| m.len());
        let Some(c) = &mut o.work else { return Err(String::new()) };
        if let Some(s) = c.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        drop(o);
        wake();
    };
    let mut why = String::new();
    if let Some(s) = &mut said {
        let _ = io::Read::read_to_string(s, &mut why);
    }
    if ended.success() { Ok(()) } else { Err(plain(&why)) }
}
/// The first thing it said, in one line that fits.
fn plain(why: &str) -> String {
    let line = why.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("omp's installer stopped without a reason.");
    if line.contains("could not be resolved") || line.contains("Unable to connect") {
        return "omp's server cannot be reached. Are you online?".into();
    }
    if line.contains("Checksum mismatch") {
        return "What came is not what omp's makers published, so it was thrown away.".into();
    }
    line.chars().take(220).collect()
}
/// Ends the download and clears away what came so far.
pub fn stop() {
    let mut o = OMP.lock().unwrap();
    if let Some(mut c) = o.work.take() {
        let _ = c.kill();
        let _ = c.wait();
        let _ = std::fs::remove_file(part());
        (o.is, o.done) = (Is::Missing, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_why_in_one_line() {
        assert_eq!(plain("\r\n  omp 19 has no valid release signature\r\nat line 4"), "omp 19 has no valid release signature");
        assert!(plain("The remote name could not be resolved: 'omp.sh'").contains("online"));
        assert!(plain("").contains("without a reason") && plain(&"x".repeat(900)).len() == 220);
    }
}
