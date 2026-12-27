//! Updates from the project's releases: what the owner's key signed, and only a newer version. The new program is
//! tried before it takes the place of this one, which stays beside it until the new one runs.
use crate::{pen::*, theme::blend};
use eframe::egui::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const FROM: &str = "https://github.com/windro-exe/omp-desk/releases/";

#[derive(Clone, Copy, PartialEq, Default)]
pub enum Step {
    #[default]
    Idle,
    Check,
    Get,
    /// The new program stands beside this one and waits for the restart.
    Ready,
    Failed,
}
#[derive(Default)]
pub struct Up {
    pub step: Step,
    pub news: Value,
    pub done: u64,
    pub error: String,
    looked: Option<Instant>,
}
pub static UP: LazyLock<Mutex<Up>> = LazyLock::new(Default::default);

fn newer(a: &str, b: &str) -> bool {
    let n = |v: &str| v.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u32>>>().filter(|v| v.len() == 3);
    n(a).zip(n(b)).is_some_and(|(a, b)| a > b)
}
impl Up {
    pub fn offered(&self) -> Option<&str> {
        self.news["v"].as_str().filter(|v| newer(v, VERSION))
    }
    fn size(&self) -> u64 {
        self.news["files"]["omp-desk.exe"][0].as_u64().unwrap_or(0)
    }
}

/// Where releases are. Test builds can be sent to a computer of their own.
fn from() -> String {
    #[cfg(debug_assertions)]
    if let Ok(at) = std::env::var("OMP_DESK_FROM") {
        return at;
    }
    FROM.into()
}
/// Windows brings a program that fetches; it knows the system's certificates and proxies.
pub fn curl() -> Command {
    let mut c = Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32\\curl.exe"));
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let web = if from().starts_with("https:") { "=https" } else { "=http" };
    // No settings of the user's own, which could turn the checks off.
    c.args(["-q", "-fsSL", "--proto", web, "--proto-redir", web, "--connect-timeout", "15", "-A", "omp-desk"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}
fn why(code: Option<i32>) -> String {
    match code {
        Some(22) => "There is no release to update to yet.".into(),
        Some(5..=7 | 28 | 35) => "GitHub cannot be reached right now.".into(),
        c => format!("The download stopped (curl {}).", c.unwrap_or(-1)),
    }
}

#[cfg(windows)]
fn signed(text: &[u8], sig: &[u8]) -> bool {
    use windows_sys::Win32::Security::Cryptography::*;
    const KEY: &[u8] = include_bytes!("../assets/update.key");
    let sum = Sha256::digest(text);
    let pad = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
    let mut key = std::ptr::null_mut();
    // SAFETY: every pointer goes with its own length and outlives its call; the key is given back.
    unsafe {
        if BCryptImportKeyPair(BCRYPT_RSA_ALG_HANDLE, std::ptr::null_mut(), BCRYPT_RSAPUBLIC_BLOB, &mut key, KEY.as_ptr(), KEY.len() as u32, 0) != 0 {
            return false;
        }
        let ok = BCryptVerifySignature(key, &pad as *const _ as _, sum.as_ptr(), 32, sig.as_ptr(), sig.len() as u32, BCRYPT_PAD_PKCS1) == 0;
        BCryptDestroyKey(key);
        ok
    }
}
#[cfg(not(windows))]
fn signed(_: &[u8], _: &[u8]) -> bool {
    false
}
/// What a release says about itself, once its signature holds.
fn checked(note: &[u8]) -> Result<Value, String> {
    use base64::Engine;
    let v: Value = serde_json::from_slice(note).map_err(|_| "The release has no note about updates.")?;
    let text = v["signed"].as_str().unwrap_or_default();
    let sig = base64::engine::general_purpose::STANDARD.decode(v["sig"].as_str().unwrap_or_default()).unwrap_or_default();
    if !signed(text.as_bytes(), &sig) {
        return Err("This update is not signed by omp desk. It was not used.".into());
    }
    serde_json::from_str(text).map_err(|e| e.to_string())
}
fn check() -> Result<Value, String> {
    let out = curl().args(["--max-time", "40", "--max-filesize", "262144"]).arg(format!("{}latest/download/update.json", from())).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(why(out.status.code()));
    }
    checked(&out.stdout)
}

fn beside(end: &str) -> Result<(PathBuf, PathBuf), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut to = me.clone().into_os_string();
    to.push(end);
    Ok((me, to.into()))
}
fn get(news: &Value) -> Result<(), String> {
    let v = news["v"].as_str().filter(|v| newer(v, VERSION)).ok_or("You already have the newest version.")?;
    let file = &news["files"]["omp-desk.exe"];
    let (size, sum) = file[0].as_u64().zip(file[1].as_str()).ok_or("This release has no app for Windows.")?;
    let (_, to) = beside(".new.exe")?;
    let _ = std::fs::remove_file(&to);
    let mut c = curl().args(["--max-filesize", &size.to_string(), "--speed-limit", "200", "--speed-time", "40", "-o"]).arg(&to).arg(format!("{}download/v{v}/omp-desk.exe", from())).spawn().map_err(|e| e.to_string())?;
    let ended = loop {
        UP.lock().unwrap().done = std::fs::metadata(&to).map_or(0, |m| m.len());
        if let Some(s) = c.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        std::thread::sleep(Duration::from_millis(60));
    };
    let tried = if ended.success() { fits(&to, size, sum, v) } else { Err(if ended.code() == Some(23) { "The new version cannot be saved beside this one. Is its folder read-only?".into() } else { why(ended.code()) }) };
    if tried.is_err() {
        let _ = std::fs::remove_file(&to);
    }
    tried
}
/// It is what was signed, and it runs on this computer.
fn fits(file: &Path, size: u64, sum: &str, v: &str) -> Result<(), String> {
    let all = std::fs::read(file).map_err(|e| e.to_string())?;
    let is: String = Sha256::digest(&all).iter().map(|b| format!("{b:02x}")).collect();
    if all.len() as u64 != size || is != sum {
        return Err("The download is damaged. Try again.".into());
    }
    let mut c = Command::new(file);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
    let said = c.arg("--version").stdin(Stdio::null()).output().map_err(|e| format!("The new version does not start here: {e}"))?;
    if String::from_utf8_lossy(&said.stdout).trim() != v { Err("The new version does not start here.".into()) } else { Ok(()) }
}
/// Puts the new program in this one's place and starts it; it waits until this one has ended.
fn swap() -> Result<(), String> {
    let (me, new) = beside(".new.exe")?;
    let (_, old) = beside(".old")?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old).map_err(|e| format!("This app could not be moved aside: {e}"))?;
    let start = || std::fs::rename(&new, &me).and_then(|()| Command::new(&me).args(["--after", &std::process::id().to_string()]).spawn());
    if let Err(e) = start() {
        let _ = std::fs::remove_file(&me);
        std::fs::rename(&old, &me).map_err(|e| format!("Put {} back by hand: {e}", old.display()))?;
        return Err(format!("The new version did not start: {e}"));
    }
    Ok(())
}
/// Before anything else: `--version`, and the wait for the version this one replaces. True when the program is done.
pub fn first() -> bool {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--version") => {
            println!("{VERSION}");
            return true;
        }
        #[cfg(windows)]
        Some("--after") => {
            use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};
            let pid = args.next().and_then(|p| p.parse().ok()).unwrap_or(0);
            // SAFETY: a handle of nothing is not waited for, and a real one is closed.
            unsafe {
                let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
                if !p.is_null() {
                    WaitForSingleObject(p, 30_000);
                    CloseHandle(p);
                }
            }
        }
        _ => {}
    }
    false
}

fn begin(ctx: &Context, step: Step, work: impl FnOnce() -> Result<Step, String> + Send + 'static) {
    let mut up = UP.lock().unwrap();
    if matches!(up.step, Step::Check | Step::Get) {
        return;
    }
    (up.step, up.done, up.error) = (step, 0, String::new());
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let r = work();
        let mut up = UP.lock().unwrap();
        match &r {
            Err(e) => crate::log::once(format!("Update: {}", crate::log::plain(e))),
            Ok(Step::Ready) => crate::log::info(format!("Version {} is here and waits for the restart", up.offered().unwrap_or("?"))),
            Ok(_) => {}
        }
        (up.step, up.error) = r.map_or_else(|e| (Step::Failed, e), |s| (s, String::new()));
        ctx.request_repaint();
    });
}
pub fn look(ctx: &Context) {
    begin(ctx, Step::Check, || {
        let news = check()?;
        let mut up = UP.lock().unwrap();
        (up.news, up.looked) = (news, Some(Instant::now()));
        Ok(Step::Idle)
    });
}
/// Looks soon after the start and every few hours, and clears away the version before. Gives back whether there was one.
pub fn start(ctx: &Context) -> bool {
    let old = beside(".old").is_ok_and(|(_, old)| std::fs::remove_file(old).is_ok());
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(4));
        loop {
            // What waits for the restart stays as it is.
            if UP.lock().unwrap().step != Step::Ready {
                look(&ctx);
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
    old
}
fn restart(ctx: &Context) {
    match swap() {
        Ok(()) => {
            #[cfg(windows)]
            for on in [&crate::tray::BACK, &crate::tray::QUIT] {
                on.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            ctx.request_repaint();
        }
        Err(e) => {
            crate::log::warn(format!("Update: {}", crate::log::plain(&e)));
            let mut up = UP.lock().unwrap();
            (up.step, up.error) = (Step::Failed, e);
        }
    }
}

const N: usize = 33;
/// How full each dot of the sign is.
static SIGN: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let lines = crate::art::letter('π');
    let near = |q: Pos2, a: Pos2, b: Pos2| {
        let d = b - a;
        q.distance(a + d * ((q - a).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0))
    };
    (0..N * N)
        .map(|i| {
            let q = (pos2((i % N) as f32, (i / N) as f32) + vec2(0.5, 0.5)).to_vec2() * (26.0 / N as f32) - vec2(1.0, 1.0);
            let far = lines.iter().flat_map(|l| l.windows(2)).map(|w| near(q.to_pos2(), w[0], w[1])).fold(99.0, f32::min);
            ((1.75 - far) / 0.6).clamp(0.0, 1.0)
        })
        .collect()
});
/// omp's own sign in halftone dots: `level` of it is there. While `busy`, rings of dots run out from it.
fn filling(p: &Painter, r: Rect, look: &crate::theme::Look, level: f32, busy: bool, now: f64) {
    let k = r.width() / N as f32;
    for (i, a) in SIGN.iter().enumerate() {
        let q = pos2((i % N) as f32 + 0.5, (i / N) as f32 + 0.5);
        let half = N as f32 / 2.0;
        let far = q.distance(pos2(half, half)) / half;
        // The top of what is there dissolves over three rows.
        let full = ((q.y - (N as f32 * 0.8 - level * N as f32 * 0.62)) / 3.0 + if level > 0.995 { 1.0 } else { 0.0 }).clamp(0.0, 1.0);
        let ring = if busy { ((far as f64 * 11.0 - now * 3.85).sin() as f32).max(0.0).powi(3) * (1.0 - far) } else { 0.0 };
        let (size, color) = if *a > 0.15 {
            (a * (0.27 + 0.19 * full), blend(look.bg, if full > 0.5 { look.accent } else { look.fg }, 0.3 + 0.7 * full))
        } else {
            ((1.0 - far).max(0.0) * 0.13 + ring.max(0.0) * 0.2, blend(look.bg, look.fg, 0.28))
        };
        if size >= 0.04 {
            p.circle_filled(r.min + q.to_vec2() * k, size * k, color);
        }
    }
}

/// The page itself, in a column as wide as `w`.
pub fn page(ui: &mut Ui, kit: &mut Kit, d: &crate::desk::Desk, w: f32) {
    let look = kit.look;
    let up = UP.lock().unwrap();
    let (step, new) = (up.step, up.offered().map(String::from));
    let (size, done, error, notes, looked) = (up.size(), up.done, up.error.clone(), up.news.clone(), up.looked);
    drop(up);
    let busy = matches!(step, Step::Check | Step::Get);
    kit.alive |= busy;
    let mb = |n: u64| format!("{:.1} MB", n as f64 / 1e6);
    let col = w.min(520.0);
    let left = ui.cursor().min.x + (w - col) / 2.0;
    let mid_x = left + col / 2.0;
    let level = match step {
        Step::Get => done as f32 / size.max(1) as f32,
        Step::Ready => 1.0,
        _ if new.is_some() => 0.0,
        _ => 1.0,
    };
    let level = ui.ctx().animate_value_with_time(Id::unique("filling"), level, if kit.moving { 0.45 } else { 0.0 });
    let (_, h) = ui.allocate_space(vec2(w, 264.0));
    filling(ui.painter(), Rect::from_center_size(pos2(mid_x, h.center().y), vec2(260.0, 260.0)), look, level, busy && kit.moving, kit.now);

    let (_, h) = ui.allocate_space(vec2(w, 60.0));
    let (a, b) = (crate::art::lettering_width(VERSION, 34.0), new.as_ref().map_or(0.0, |v| crate::art::lettering_width(v, 34.0) + 54.0));
    let x = mid_x - (a + b) / 2.0;
    crate::art::lettering(ui.painter(), pos2(x, h.min.y + 14.0), VERSION, 34.0, if new.is_some() { blend(look.bg, look.fg, 0.45) } else { look.fg }, 9.0);
    if let Some(v) = &new {
        crate::art::icon(ui.painter(), "arrow-right", pos2(x + a + 27.0, h.min.y + 31.0), 18.0, look.ink3);
        crate::art::lettering(ui.painter(), pos2(x + a + 54.0, h.min.y + 14.0), v, 34.0, look.fg, 9.0);
    }

    let working = d.tabs.iter().filter(|t| t.busy).count();
    let (title, says) = match (step, &new) {
        (Step::Get, _) => ("On its way".into(), format!("{} of {}", mb(done), mb(size))),
        (Step::Check, _) => ("Looking for a new version".into(), String::new()),
        (Step::Ready, _) if working > 0 => ("Ready when you are".into(), format!("omp is working in {working} {}. It goes on after the restart.", if working == 1 { "session" } else { "sessions" })),
        (Step::Ready, _) => ("Restarting".into(), String::new()),
        (Step::Failed, None) => ("Could not look".into(), error.clone()),
        (Step::Failed, _) => ("A new version is here".into(), error.clone()),
        (_, Some(_)) => ("A new version is here".to_string(), format!("{}. The app restarts; your sessions are saved.", mb(size))),
        (_, None) => match looked {
            Some(t) if t.elapsed().as_secs() < 60 => ("You have the newest version".into(), "Looked just now".into()),
            Some(t) if t.elapsed().as_secs() < 3600 => ("You have the newest version".into(), format!("Looked {} min ago", t.elapsed().as_secs() / 60)),
            Some(t) => ("You have the newest version".into(), format!("Looked {} h ago", t.elapsed().as_secs() / 3600)),
            None => ("Not looked yet".into(), String::new()),
        },
    };
    let (_, h) = ui.allocate_space(vec2(w, 34.0));
    ui.painter().text(pos2(mid_x, h.center().y), Align2::CENTER_CENTER, title, bold(21.0), look.fg);
    let mut job = say(&says, sans(14.0), 21.0, if step == Step::Failed { look.bad } else { look.ink2 }, col);
    job.halign = Align::Center;
    let g = ui.painter().layout_job(job);
    let (_, h) = ui.allocate_space(vec2(w, g.size().y.max(21.0) + 6.0));
    ui.painter().galley(pos2(mid_x, h.min.y + 2.0), g, look.ink2);

    let (_, h) = ui.allocate_space(vec2(w, 60.0));
    let label = match (step, &new) {
        (Step::Ready, _) => "Restart now",
        (Step::Failed, Some(_)) => "Try again",
        (_, Some(_)) => "Update",
        _ => "Look again",
    };
    if !busy && (step != Step::Ready || working > 0) {
        let bw = wide(ui.painter(), label, mid(14.0)) + 32.0;
        if crate::composer::pill(ui, kit, pos2(mid_x - bw / 2.0, h.min.y + 12.0), label, new.is_some(), false).clicked() {
            match (step, new.is_some()) {
                (Step::Ready, _) => restart(ui.ctx()),
                (_, true) => begin(ui.ctx(), Step::Get, move || get(&notes).map(|()| Step::Ready)),
                _ => crate::update::look(ui.ctx()),
            }
            return;
        }
    }
    if step == Step::Ready && working == 0 {
        restart(ui.ctx());
        return;
    }
    let news = &UP.lock().unwrap().news;
    if let Some(v) = news["v"].as_str() {
        ui.add_space(14.0);
        let top = pos2(left, ui.cursor().min.y);
        let back = ui.painter().add(Shape::Noop);
        let mut c = ui.new_child(UiBuilder::new().id_salt("news").max_rect(Rect::from_min_size(top + vec2(24.0, 20.0), vec2(col - 48.0, 9000.0))));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let (_, h) = c.allocate_space(vec2(col - 48.0, 32.0));
        c.painter().text(h.left_center() - vec2(0.0, 4.0), Align2::LEFT_CENTER, format!("New in {v}"), mid(14.0), look.fg);
        c.painter().text(h.right_center() - vec2(0.0, 4.0), Align2::RIGHT_CENTER, news["date"].as_str().unwrap_or_default(), sans(13.0), look.ink3);
        for t in news["notes"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let g = c.painter().layout_job(say(t, sans(14.0), 21.0, look.ink2, col - 68.0));
            let (_, h) = c.allocate_space(vec2(col - 48.0, g.size().y + 10.0));
            c.painter().circle_filled(pos2(h.min.x + 5.0, h.min.y + 15.5), 3.0, look.accent);
            c.painter().galley(h.min + vec2(20.0, 5.0), g, look.ink2);
        }
        let r = Rect::from_min_size(top, vec2(col, c.min_rect().height() + 40.0));
        ui.painter().set(back, epaint::RectShape::filled(r, 20.0, look.lift));
        ui.allocate_space(vec2(w, r.height()));
    }
    if !crate::install::here() {
        let t = "Install omp desk on this computer";
        let (_, h) = ui.allocate_space(vec2(w, 44.0));
        if link(ui, kit, pos2(mid_x - wide(ui.painter(), t, sans(14.0)) / 2.0, h.center().y), t, look.accent_text).clicked() {
            kit.kept.act = Some("install");
        }
    }
    let (_, h) = ui.allocate_space(vec2(w, 44.0));
    ui.painter().text(pos2(mid_x, h.center().y), Align2::CENTER_CENTER, "Looked for at GitHub and checked before use.", sans(12.6), look.ink3);
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_newer_and_only_ours() {
        assert!(newer("0.2.0", "0.1.9") && newer("0.10.0", "0.9.9") && !newer("0.2.0", "0.2.0") && !newer("0.1.0", "0.2.0") && !newer("../x", "0.1.0") && !newer("9.0", "0.1.0"));
        let good = include_bytes!("../assets/update-test.json");
        assert_eq!(checked(good).unwrap()["v"], "0.0.1");
        let bad = String::from_utf8_lossy(good).replace("0.0.1", "9.0.1");
        assert!(checked(bad.as_bytes()).unwrap_err().contains("not signed"));
        assert!(checked(b"{}").is_err());
    }
    #[test]
    fn a_damaged_download_is_refused() {
        let f = std::env::temp_dir().join(format!("omp-update-{}", std::process::id()));
        std::fs::write(&f, b"abc").unwrap();
        let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(fits(&f, 3, &sum.replace('b', "c"), "0.0.1").unwrap_err().contains("damaged"));
        assert!(fits(&f, 4, sum, "0.0.1").unwrap_err().contains("damaged"));
        // The right file, but nothing that runs.
        assert!(!fits(&f, 3, sum, "0.0.1").unwrap_err().contains("damaged"));
        std::fs::remove_file(f).unwrap();
    }
}
