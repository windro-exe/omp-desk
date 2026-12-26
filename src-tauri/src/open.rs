//! Files, folders and commands named in a conversation: whether they are real, and opening them on this computer.
use crate::shell;
use serde_json::{Value, json};
use std::path::{Component, Path, PathBuf, Prefix};

/// What a model wrote, as a path on this computer. A network path is refused unseen: only looking at one
/// would hand the user's Windows sign-in to whoever runs that server.
fn local(cwd: &str, text: &str) -> Option<PathBuf> {
    let text = text.strip_prefix("file:///").unwrap_or(text);
    let path = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => std::env::home_dir()?.join(rest.trim_start_matches(['/', '\\'])),
        _ => Path::new(cwd).join(text),
    };
    match path.components().next()? {
        Component::Prefix(p) if !matches!(p.kind(), Prefix::Disk(_)) => return None,
        Component::Prefix(_) | Component::RootDir => {}
        _ => return None,
    }
    // A colon further on names a hidden stream of a file.
    if cfg!(windows) && path.to_string_lossy().chars().skip(2).any(|c| c == ':') {
        return None;
    }
    // `a/../b` and forward slashes come out as Windows writes them.
    std::path::absolute(path).ok()
}

/// For each name its full path and what it is, or null.
pub fn find(cwd: &str, names: &[Value]) -> Value {
    let one = |name: &Value| {
        let path = local(cwd, name.as_str()?)?;
        let dir = std::fs::metadata(&path).ok()?.is_dir();
        Some(json!({ "path": path, "dir": dir, "opens": !dir && harmless(&path) }))
    };
    names.iter().take(50).map(|n| one(n).unwrap_or(Value::Null)).collect()
}

/// Where people keep files: name and path. The drives come after the folders of this user.
pub fn places() -> Value {
    let folders = ["Desktop", "Documents", "Downloads"].into_iter().filter_map(|n| Some((n.to_string(), sys::folder(n).or_else(|| Some(std::env::home_dir()?.join(n)))?)));
    let drives = ('A'..='Z').filter(|_| cfg!(windows)).map(|d| (format!("{d}:"), PathBuf::from(format!("{d}:\\"))));
    folders.chain(drives).filter(|(_, p)| p.is_dir()).map(|(name, path)| json!({ "name": name, "path": path })).collect()
}

/// The files changed last, in the project (`files`, named from `cwd`) and lying in the user's own folders.
pub fn recent(cwd: &str, files: &Value) -> Value {
    let own = ["Desktop", "Documents", "Downloads"].into_iter().filter_map(sys::folder).filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|d| d.flatten().map(|e| e.path()));
    let mut all: Vec<_> = files
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| std::path::absolute(Path::new(cwd).join(f.as_str()?)).ok())
        .chain(own)
        .filter_map(|p| {
            let m = std::fs::metadata(&p).ok().filter(|m| m.is_file())?;
            let name = p.file_name()?.to_string_lossy().into_owned();
            (!name.starts_with(['.', '~']) && name != "desktop.ini").then_some((m.modified().ok()?, p))
        })
        .collect();
    all.sort_by(|a, b| b.0.cmp(&a.0));
    all.dedup_by(|a, b| a.1 == b.1);
    all.iter().take(60).map(|a| json!(a.1)).collect()
}

/// Opening one of these would run it, or run something inside it.
const RUNS: &str = " py pyw pyz pyc jar sh bash zsh rb pl php lua ahk au3 docm dotm xlsm xltm xlam pptm potm ppam sldm appx msix appinstaller application gadget ";

fn harmless(path: &Path) -> bool {
    // The real name: Windows ignores dots and blanks at the end, and a link has the name of what it leads to elsewhere.
    let Ok(real) = path.canonicalize() else { return false };
    let Some(ext) = real.extension().map(|e| e.to_string_lossy().to_lowercase()) else { return false };
    !RUNS.contains(&format!(" {ext} ")) && !sys::dangerous(&ext)
}

/// The program that opens folders here: its name and its command line.
pub fn explorer() -> Option<(String, String)> {
    Some((sys::folder_app(4)?, sys::folder_app(1)?))
}

/// Shows a file or folder in the program that opens folders, whichever the user chose.
pub fn reveal(cwd: &str, name: &str) -> Result<(), String> {
    let path = local(cwd, name).filter(|p| p.exists()).ok_or("This is not there any more")?;
    let open = |p: &Path| shell::show(p);
    if path.is_dir() {
        return open(&path);
    }
    match explorer().and_then(|(_, command)| own_program(&command).map(str::to_owned)) {
        // Windows' own shows the file in its folder.
        None => shell::point_at(&path),
        // shortcut: other file managers are given the file, as Arke expects it. Give one its own line if it wants something else.
        Some(program) => std::process::Command::new(program).arg(&path).spawn().map(drop).or_else(|_| open(path.parent().unwrap_or(&path))),
    }
}

/// The program in `"C:\…\arke.exe" "%1"`; none for Windows' own explorer.
fn own_program(command: &str) -> Option<&str> {
    let program = command.strip_prefix('"')?.split_once('"')?.0;
    (!program.to_lowercase().ends_with("\\explorer.exe")).then_some(program)
}

/// Opens a file with the program its type belongs to.
pub fn file(cwd: &str, name: &str) -> Result<(), String> {
    let path = local(cwd, name).filter(|p| p.is_file()).ok_or("This is not there any more")?;
    if !harmless(&path) {
        return Err("This would run a program, so it is not opened from here".into());
    }
    shell::show(&path)
}

/// A terminal window in a folder. A command is run in it, and the window stays.
pub fn terminal(cwd: &str, run: Option<&str>) -> Result<(), String> {
    let dir = local(cwd, "").filter(|p| p.is_dir()).ok_or("This folder is not there any more")?;
    let mut last = String::new();
    // PowerShell 7 knows `&&`; the one every Windows has does not.
    for shell in ["pwsh.exe", "powershell.exe"] {
        let mut c = std::process::Command::new(shell);
        c.arg("-NoLogo").arg("-NoExit").current_dir(&dir);
        if let Some(run) = run {
            c.args(["-Command", run]);
        }
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0000_0010); // its own console window
        match c.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

/// Into the Recycle Bin, from where it can be put back.
#[cfg(windows)]
pub fn bin(path: &Path) -> Result<(), String> {
    if sys::bin(path) && !path.exists() { Ok(()) } else { Err(format!("Could not move {} to the Recycle Bin", path.display())) }
}
/// shortcut: other systems keep it in a folder beside the sessions; use their own bin once the app is built for them.
#[cfg(not(windows))]
pub fn bin(path: &Path) -> Result<(), String> {
    let to = crate::sessions::agent_dir().join("desk-deleted");
    std::fs::create_dir_all(&to).and_then(|()| std::fs::rename(path, to.join(path.file_name().unwrap_or_default()))).map_err(|e| e.to_string())
}

#[cfg(windows)]
mod sys {
    #[link(name = "shlwapi")]
    unsafe extern "system" {
        fn AssocQueryStringW(flags: u32, what: u32, assoc: *const u16, extra: *const u16, out: *mut u16, len: *mut u32) -> i32;
        fn AssocIsDangerous(ext: *const u16) -> i32;
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetKnownFolderPath(id: *const [u8; 16], flags: u32, token: *const u8, out: *mut *mut u16) -> i32;
        fn SHFileOperationW(what: *mut Move) -> i32;
    }
    #[repr(C)]
    struct Move {
        window: *mut u8,
        what: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        stopped: i32,
        names: *mut u8,
        title: *const u16,
    }
    /// Deletes with undo, without a window or a question of its own.
    pub fn bin(path: &std::path::Path) -> bool {
        // The list of files ends with a second zero.
        let from: Vec<u16> = path.display().to_string().encode_utf16().chain([0, 0]).collect();
        let mut m = Move { window: std::ptr::null_mut(), what: 3, from: from.as_ptr(), to: std::ptr::null(), flags: 0x40 | 0x10 | 0x4 | 0x400, stopped: 0, names: std::ptr::null_mut(), title: std::ptr::null() };
        // SAFETY: the structure is laid out as Windows has it, and the text outlives the call.
        unsafe { SHFileOperationW(&mut m) == 0 && m.stopped == 0 }
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoTaskMemFree(p: *mut u16);
    }
    /// One of the user's own folders, wherever it was moved to, such as into OneDrive.
    pub fn folder(name: &str) -> Option<std::path::PathBuf> {
        let id = match name {
            "Desktop" => 0xB4BFCC3A_DB2C_424C_B029_7FE99A87C641u128,
            "Documents" => 0xFDD39AD0_238F_46AF_ADB4_6C85480369C7,
            "Downloads" => 0x374DE290_123F_4565_9164_39C4925E467B,
            _ => return None,
        };
        // Windows keeps the first three groups of an id in its own byte order.
        let mut id = id.to_be_bytes();
        id[..4].reverse();
        id[4..6].reverse();
        id[6..8].reverse();
        let mut out = std::ptr::null_mut();
        // SAFETY: `out` is text that ends in a zero when the call succeeds, and is given back either way.
        unsafe {
            let done = SHGetKnownFolderPath(&id, 0, std::ptr::null(), &mut out);
            let text = (done == 0 && !out.is_null()).then(|| {
                let len = (0..).take_while(|i| *out.add(*i) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(out, len))
            });
            CoTaskMemFree(out);
            text.map(Into::into)
        }
    }
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }
    /// Whether Windows itself warns about files with this ending.
    pub fn dangerous(ext: &str) -> bool {
        // SAFETY: the text ends in a zero and outlives the call.
        unsafe { AssocIsDangerous(wide(&format!(".{ext}")).as_ptr()) != 0 }
    }
    /// What Windows knows of the program for folders: 1 is its command line, 4 its name.
    pub fn folder_app(what: u32) -> Option<String> {
        let mut out = [0u16; 1024];
        let mut len = out.len() as u32;
        // SAFETY: both names end in a zero, and `len` is the room there is in `out`.
        let done = unsafe { AssocQueryStringW(0, what, wide("Folder").as_ptr(), wide("open").as_ptr(), out.as_mut_ptr(), &mut len) };
        (done == 0).then(|| String::from_utf16_lossy(&out[..(len as usize).saturating_sub(1)]))
    }
}
#[cfg(not(windows))]
mod sys {
    pub fn dangerous(_: &str) -> bool {
        false
    }
    pub fn folder(_: &str) -> Option<std::path::PathBuf> {
        None
    }
    pub fn folder_app(_: u32) -> Option<String> {
        None
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_on_this_computer_is_looked_at() {
        // Both apps share this file.
        let cwd = std::path::absolute(concat!(env!("CARGO_MANIFEST_DIR"), "/../src-tauri")).unwrap();
        let cwd = cwd.to_str().unwrap();
        let found = find(cwd, &["src/open.rs", "src", "src/nope.rs", r"\\localhost\c$\Windows", "//localhost/c$/Windows", r"\\?\C:\Windows", "src/open.rs:stream", r"..\src-tauri\src\open.rs"].map(Value::from));
        assert_eq!(found[0]["path"], json!(Path::new(cwd).join("src").join("open.rs")));
        assert_eq!(found[0]["opens"], true);
        assert_eq!((&found[1]["dir"], &found[1]["opens"]), (&json!(true), &json!(false)));
        for refused in 2..7 {
            assert!(found[refused].is_null(), "{refused}");
        }
        assert_eq!(found[7]["path"], found[0]["path"]);
    }

    #[test]
    fn places_and_recent_files_are_real() {
        let places = places();
        assert!(places.as_array().unwrap().iter().any(|p| p["name"] == "Downloads") && places.as_array().unwrap().iter().any(|p| p["path"] == "C:\\"));
        assert!(places.as_array().unwrap().iter().all(|p| Path::new(p["path"].as_str().unwrap()).is_dir()));
        let cwd = env!("CARGO_MANIFEST_DIR");
        let found = recent(cwd, &json!(["src/open.rs", "src/nope.rs"]));
        assert!(found.as_array().unwrap().iter().all(|p| Path::new(p.as_str().unwrap()).is_file()));
    }

    #[test]
    fn nothing_that_runs_is_opened() {
        let dir = std::env::temp_dir().join(format!("omp-desk-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cwd = dir.to_str().unwrap();
        for name in ["a.exe", "a.bat", "a.PS1", "a.py", "a.lnk", "a.js", "a.jar", "a.docm", "a"] {
            std::fs::write(dir.join(name), "").unwrap();
            assert!(file(cwd, name).is_err() && file(cwd, &format!("{name}. ")).is_err(), "{name}");
        }
        std::fs::write(dir.join("a.txt"), "").unwrap();
        assert!(harmless(&dir.join("a.txt")));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn windows_own_explorer_is_told_apart() {
        assert_eq!(own_program(r#""C:\Program Files\Arke\arke.exe" "%1""#), Some(r"C:\Program Files\Arke\arke.exe"));
        assert_eq!(own_program(r"C:\WINDOWS\Explorer.exe"), None);
        assert_eq!(own_program(r#""C:\Windows\explorer.exe" "%1""#), None);
    }
}
