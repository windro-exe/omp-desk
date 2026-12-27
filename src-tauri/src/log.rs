//! What happened here and when, so that a crash can be found out about later. It names folders, versions and errors;
//! never messages, the contents of files, or keys.
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    io::Write,
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant, SystemTime},
};

/// The log is this long at most, and the one before it is kept beside it.
const MOST: u64 = 4 * 1024 * 1024;
/// Where it is written. Nothing is, before `start`: not by tests, nor by the window that installs the app.
static AT: OnceLock<PathBuf> = OnceLock::new();
static WRITING: Mutex<()> = Mutex::new(());

pub fn dir() -> PathBuf {
    crate::sessions::agent_dir().join("desk-log")
}
pub fn file() -> PathBuf {
    dir().join("desk.log")
}

/// A moment as `2026-12-27T10:12:03Z`.
pub fn stamp(at: SystemTime) -> String {
    let s = at.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // Days since March of the year 0, in stretches of 400 years.
    let z = s / 86400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", yoe + era * 400 + u64::from(m <= 2), s / 3600 % 24, s / 60 % 60, s % 60)
}

/// Words of others, such as an error of omp, made fit to keep: short, in one line, and without anything that may be a key.
pub fn plain(text: &str) -> String {
    let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_');
    let mut out = String::new();
    let mut rest = text.trim();
    while !rest.is_empty() && out.len() < 300 {
        let n = rest.find(|c| !word(c)).unwrap_or(rest.len());
        if n == 0 {
            let c = rest.chars().next().expect("not empty");
            if c == '\n' { out.push_str(" | ") } else if !c.is_control() { out.push(c) }
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let w = &rest[..n];
        let secret = w.starts_with("sk-") || n >= 24 && w.bytes().any(|b| b.is_ascii_digit()) && w.bytes().any(|b| b.is_ascii_alphabetic());
        out.push_str(if secret { "[hidden]" } else { w });
        rest = &rest[n..];
    }
    if out.len() >= 300 { out.chars().take(300).chain(['…']).collect() } else { out }
}

fn put(level: &str, text: &str) {
    let Some(to) = AT.get() else { return };
    let home = std::env::home_dir().map(|h| h.display().to_string()).filter(|h| h.len() > 3);
    let text = home.map_or_else(|| text.to_string(), |h| text.replace(&h, "~"));
    // A crash may come while another thread writes; it is written all the same.
    let _one = WRITING.try_lock();
    if fs::metadata(to).is_ok_and(|m| m.len() > MOST) {
        let _ = fs::rename(to, to.with_file_name("desk.old.log"));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(to) {
        let _ = f.write_all(format!("{} {level} {}\n", stamp(SystemTime::now()), text.replace(['\n', '\r'], " ")).as_bytes());
    }
}
pub fn info(text: impl AsRef<str>) {
    put("info", text.as_ref());
}
pub fn warn(text: impl AsRef<str>) {
    put("warn", text.as_ref());
}
/// For what may fail over and over, such as a question the window asks every few seconds: once in ten minutes.
pub fn once(text: String) {
    static SAID: Mutex<VecDeque<(Instant, String)>> = Mutex::new(VecDeque::new());
    let mut said = SAID.lock().unwrap();
    said.retain(|s| s.0.elapsed() < Duration::from_secs(600));
    if said.iter().any(|s| s.1 == text) {
        return;
    }
    warn(&text);
    said.push_back((Instant::now(), text));
    if said.len() > 50 {
        said.pop_front();
    }
}

/// The last thing a crash does. The next start reads it back.
fn crashed(text: &str) {
    put("crash", text);
    if AT.get().is_some() {
        let _ = fs::write(dir().join("crashed"), text);
    }
}

/// Begins the log of this run. Gives back the crash that ended the one before.
pub fn start(what: &str) -> Option<String> {
    let dir = dir();
    fs::create_dir_all(&dir).ok()?;
    AT.set(file()).ok()?;
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        let text = p.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        // Behind this Rust quotes the text it was working on.
        let text = text.split(" of `").next().unwrap_or_default();
        let at = p.location().map_or(String::new(), |l| format!(" at {}:{}", l.file(), l.line()));
        crashed(&format!("{}{at}, in {}", plain(text), std::thread::current().name().unwrap_or("a thread")));
        before(p);
    }));
    #[cfg(windows)]
    faults::watch();
    let crash = fs::read_to_string(dir.join("crashed")).ok();
    let _ = fs::remove_file(dir.join("crashed"));
    let running = dir.join("running");
    if let Ok(was) = fs::read_to_string(&running) && crash.is_none() {
        warn(format!("The last run ({was}) did not end by itself: it was stopped from outside, or the computer went off"));
    }
    let version = env!("CARGO_PKG_VERSION");
    let _ = fs::write(running, version);
    info(format!("{what} {version} started on {} {}", std::env::consts::OS, std::env::consts::ARCH));
    crash
}
/// The way out that was meant.
pub fn end(why: &str) {
    info(why);
    if AT.get().is_some() {
        let _ = fs::remove_file(dir().join("running"));
    }
}

/// The newest lines, oldest first.
pub fn lines() -> Vec<String> {
    let read = |name: &str| fs::read(dir().join(name)).map(|b| String::from_utf8_lossy(&b).lines().map(String::from).collect::<Vec<_>>()).unwrap_or_default();
    let mut all = read("desk.log");
    if all.len() < 500 {
        all = [read("desk.old.log"), all].concat();
    }
    all.split_off(all.len().saturating_sub(500))
}
/// For the interface: each line as its time, its kind and its words.
pub fn shown() -> Value {
    lines().iter().filter_map(|l| {
        let mut p = l.splitn(3, ' ');
        Some(json!([p.next()?, p.next()?, p.next()?]))
    }).collect()
}

/// Faults below Rust, such as in the driver of a graphics card, never reach its own hook.
#[cfg(windows)]
mod faults {
    #[repr(C)]
    struct Record {
        code: u32,
        flags: u32,
        inner: *const Record,
        at: *const u8,
    }
    type Filter = unsafe extern "system" fn(*const *const Record) -> i32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(f: Option<Filter>) -> Option<Filter>;
        fn GetModuleHandleExW(flags: u32, at: *const u8, out: *mut *mut u8) -> i32;
        fn GetModuleFileNameW(module: *mut u8, out: *mut u16, len: u32) -> u32;
    }
    unsafe extern "system" fn note(p: *const *const Record) -> i32 {
        // SAFETY: Windows hands over a pointer to its record of the fault, which is there while this runs.
        unsafe {
            let r = &**p;
            let (mut module, mut name) = (std::ptr::null_mut(), [0u16; 260]);
            // By an address inside it, and without holding on to it.
            GetModuleHandleExW(4 | 2, r.at, &mut module);
            let n = GetModuleFileNameW(module, name.as_mut_ptr(), 260) as usize;
            let path = String::from_utf16_lossy(&name[..n.min(260)]);
            super::crashed(&format!("Fault {:#010x} in {} at {:#x}", r.code, path.rsplit('\\').next().unwrap_or("?"), (r.at as usize).wrapping_sub(module as usize)));
        }
        0 // and on to Windows, as without this
    }
    pub fn watch() {
        // SAFETY: the function stays for as long as the program.
        unsafe { SetUnhandledExceptionFilter(Some(note)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_moment_is_written_out() {
        let at = |s| stamp(SystemTime::UNIX_EPOCH + Duration::from_secs(s));
        assert_eq!((at(0).as_str(), at(951_827_696).as_str(), at(1_798_329_599).as_str()), ("1970-01-01T00:00:00Z", "2000-02-29T12:34:56Z", "2026-12-26T23:59:59Z"));
    }
    #[test]
    fn no_key_gets_into_it() {
        assert_eq!(plain("bad key sk-abc for groq\nline two"), "bad key [hidden] for groq | line two");
        assert_eq!(plain("http://a.b/#k=ZWxsbyB3b3JsZCBoZWxsbyB3b3Js1234567890abcde"), "http://a.b/#k=[hidden]");
        assert_eq!(plain("Folder not found: C:\\some\\project-2"), "Folder not found: C:\\some\\project-2");
        assert!(plain(&"é ".repeat(900)).chars().count() <= 301);
    }
}
