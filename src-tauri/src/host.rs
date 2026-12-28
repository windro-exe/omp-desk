//! Owns the omp processes and answers the interface's requests.
use crate::{link, log, notes, open, plugins, services, sessions, shell, shop};
use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine, prelude::BASE64_STANDARD as B64, prelude::BASE64_URL_SAFE_NO_PAD as URL64};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    net::{SocketAddr, UdpSocket},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpListener,
    process::Command,
    sync::{Semaphore, mpsc, oneshot},
};

const REMOTE_PORT: u16 = 4816;
/// Test builds can stay out of the way of an app that is in use.
fn port() -> u16 {
    std::env::var("OMP_DESK_PORT").ok().filter(|_| cfg!(debug_assertions)).and_then(|p| p.parse().ok()).unwrap_or(REMOTE_PORT)
}
/// Frames a client may fall behind by before it is dropped; it reconnects and resyncs.
const CLIENT_BACKLOG: usize = 8192;
/// Of a file that goes to a phone, as much as goes in one answer.
const PART: u64 = 256 * 1024;
const MAX_FILE: u64 = 2 * 1024 * 1024;

struct Tab {
    cwd: String,
    path: Option<String>,
    /// Signs in and out for the settings page; it holds no conversation and is never listed.
    service: bool,
    stdin: mpsc::UnboundedSender<String>,
    ready: bool,
    busy: bool,
    /// Told to go on where it was cut off, and not yet at work again.
    back: bool,
    /// How its last answer ended, when that was not the usual way: with an error, or stopped by you.
    cut: Option<Result<(), String>>,
    title: Option<String>,
    /// A restart would drop plan mode without a word.
    plan: bool,
    /// Started before the plugins changed.
    old: bool,
    /// When it set to work, and the start of what it said last.
    began: Option<std::time::Instant>,
    said: String,
    /// Dialogs waiting for an answer, replayed to clients that connect later.
    asks: BTreeMap<String, Value>,
    /// Latest status and widget frames by key, replayed likewise.
    chrome: BTreeMap<String, Value>,
    /// Dropped with the tab, which starts the countdown to killing a process that will not exit.
    _open: oneshot::Sender<()>,
    /// Told once its omp has ended, and so has saved for the last time.
    ended: Arc<tokio::sync::Notify>,
}

struct Client {
    tx: mpsc::Sender<Arc<str>>,
    /// Who it is, for one that came in from outside.
    phone: Option<Value>,
    /// A phone's background part: it hears what needs you and nothing else, so it can sleep.
    watch: Arc<AtomicBool>,
}

/// A phone that was paired. Each has a key of its own, so one can be forgotten alone.
struct Phone {
    id: String,
    key: link::Key,
    name: String,
    app: bool,
    seen: u64,
}
/// Something you should know of, whether or not you are at the computer.
#[derive(Clone, Default)]
pub struct Alert {
    pub kind: &'static str,
    pub title: String,
    pub body: String,
    /// The folder it is in, and how long it took.
    pub about: String,
    /// What the notification on this computer offers: the words on a button, and the answer it gives.
    pub offers: Vec<(String, String)>,
    /// What omp said at the end, for this computer: a phone may show its messages to anyone while it is locked.
    pub said: String,
    /// The question it is about, and the answer that lets this one call through.
    pub ask: Option<String>,
    pub yes: Option<String>,
    pub no: Option<String>,
}
/// After this long without a key or the pointer moving, you are not at the computer.
const AWAY: Duration = Duration::from_secs(120);

fn now_ms() -> u64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis() as u64)
}
/// Text without the colour codes of a terminal.
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut c = text.chars().peekable();
    while let Some(x) = c.next() {
        match (x, c.peek()) {
            ('\x1b', Some('[')) => drop(c.by_ref().skip(1).find(|x| ('@'..='~').contains(x))),
            ('\x1b', Some(']')) => drop(c.by_ref().find(|x| matches!(x, '\x07' | '\\'))),
            ('\n', _) => out.push(x),
            _ if x.is_control() => {}
            _ => out.push(x),
        }
    }
    out.trim().into()
}
/// The start of an answer as plain words, for the few lines a notification has.
fn gist(text: &str) -> String {
    let mut out = String::new();
    let mut code = false;
    for l in text.lines().map(str::trim) {
        if l.starts_with("```") {
            code = !code;
            continue;
        }
        let l = l.trim_start_matches(['#', '>', '*', '-', ' ']).replace("**", "").replace('`', "");
        if code || l.is_empty() || l.starts_with('|') {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&l);
    }
    if out.chars().count() > 160 { out.chars().take(159).chain(['…']).collect() } else { out }
}
fn took(d: Duration) -> String {
    match d.as_secs() {
        s @ 0..60 => format!("{s} s"),
        s @ 60..3600 => format!("{} min", s / 60),
        s => format!("{} h {} min", s / 3600, s / 60 % 60),
    }
}
/// Answers for the buttons of a notification. A call can only be let through where all of it shows: Windows cuts off
/// what goes beyond three lines.
fn offers(ask: &Value, a: &Alert) -> Vec<(String, String)> {
    let lines: usize = a.body.lines().map(|l| l.chars().count().div_ceil(36).max(1)).sum();
    if lines > 3 {
        return vec![];
    }
    if let (Some(yes), Some(no)) = (&a.yes, &a.no) {
        return vec![("Approve once".into(), yes.clone()), ("Deny".into(), no.clone())];
    }
    let all: Vec<&str> = ask["options"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let short = ask["method"] == "select" && ask["approval"] != true && ask["planFilePath"].is_null() && ask["options"].as_array().is_some_and(|o| o.len() == all.len());
    if short && (1..=3).contains(&all.len()) && all.iter().all(|o| o.chars().count() <= 24) { all.iter().map(|o| (o.to_string(), o.to_string())).collect() } else { vec![] }
}
fn alert_of(name: &str, ask: &Value) -> Alert {
    let text = clean(ask["title"].as_str().unwrap_or_default());
    // Only for one call, and only when a phone shows all of what would run.
    let whole = ask["approval"] == true && text.chars().count() <= 300 && text.lines().count() <= 8;
    let find = |names: &[&str]| ask["options"].as_array().filter(|_| whole)?.iter().filter_map(Value::as_str).find(|o| names.contains(&o.to_ascii_lowercase().as_str())).map(String::from);
    let (yes, no) = (find(&["approve", "approve once", "approve file"]), find(&["deny", "reject"]));
    let body = if text.is_empty() { "Needs your answer".into() } else { text.chars().take(600).collect() };
    let mut a = Alert { kind: "ask", title: name.into(), body, ask: ask["id"].as_str().map(String::from), yes, no, ..Default::default() };
    a.offers = offers(ask, &a);
    a
}

pub struct Host {
    app: shell::App,
    config: Mutex<Config>,
    tabs: Mutex<BTreeMap<String, Tab>>,
    clients: Mutex<HashMap<u64, Client>>,
    /// The window's key, new on every start. Phones use the saved one, so they can be unpaired alone.
    local_key: link::Key,
    remote: Mutex<Option<tokio::task::JoinHandle<()>>>,
    next: AtomicU64,
    /// The latest alerts, for a phone that was out of reach.
    alerts: Mutex<VecDeque<Value>>,
    /// The kinds of alerts that are switched off in the settings.
    muted: Mutex<HashSet<String>>,
    /// The sessions at work, as last written down. `None` once the app is on its way out.
    at_work: Mutex<Option<Value>>,
}

struct Config {
    key: link::Key,
    remote: bool,
    /// Where a tunnel or proxy brings phones to this computer, such as `https://name.trycloudflare.com`.
    address: Option<String>,
    phones: Vec<Phone>,
}

/// The origin of a typed address. A path cannot work: the page asks for its files at the root.
fn origin(typed: &str) -> Result<String, String> {
    let typed = typed.trim();
    let full = if typed.contains("://") { typed.to_string() } else { format!("https://{typed}") };
    let url = url::Url::parse(&full).map_err(|_| "That is not a web address")?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() || !url.username().is_empty() || url.password().is_some() {
        return Err("Use an address such as https://desk.example.com".into());
    }
    if url.path() != "/" || url.query().is_some() || url.fragment().is_some() {
        return Err("Leave out everything after the name, such as /path".into());
    }
    Ok(url.origin().ascii_serialization())
}

/// Strangers can knock at a public address: this many at once may be without a proven key.
static KNOCKING: Semaphore = Semaphore::const_new(16);

/// How a phone is listed that has only the shared key, as omp before 0.6 leaves it. A name that no phone can give itself.
fn by_code(name: &Value) -> String {
    format!("by code {}", name.as_str().unwrap_or_default())
}

impl Config {
    fn file() -> PathBuf {
        sessions::agent_dir().join("desk.json")
    }
    fn load() -> Self {
        let saved: Value = std::fs::read(Self::file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let key = saved["key"].as_str().and_then(|k| URL64.decode(k).ok()).and_then(|k| k.try_into().ok());
        let address = saved["address"].as_str().and_then(|a| origin(a).ok());
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let phones = saved["phones"].as_array().into_iter().flatten();
        let phones = phones.filter_map(|p| Some(Phone { id: text(&p["id"]), key: URL64.decode(p["key"].as_str()?).ok()?.try_into().ok()?, name: text(&p["name"]), app: p["app"] == true, seen: p["seen"].as_u64()? })).collect();
        let config = Self { phones, remote: key.is_some() && saved["remote"] == true, address, key: key.unwrap_or_else(link::random) };
        let _ = config.save();
        config
    }
    fn save(&self) -> Result<(), String> {
        let body = json!({ "key": URL64.encode(self.key), "remote": self.remote, "address": self.address,
            "phones": self.phones.iter().map(|p| json!({ "id": p.id, "key": URL64.encode(p.key), "name": p.name, "app": p.app, "seen": p.seen })).collect::<Vec<_>>() });
        std::fs::create_dir_all(sessions::agent_dir()).map_err(err)?;
        std::fs::write(Self::file(), body.to_string()).map_err(err)
    }
}

fn err(e: impl ToString) -> String {
    e.to_string()
}

/// What omp was doing, for the next start. Gone once you quit the app yourself.
fn unfinished() -> PathBuf {
    sessions::agent_dir().join("desk-unfinished.json")
}
type Place = (String, String);
/// The sessions that were at work and the one on show, as far as they still exist.
fn cut_off(saved: &[u8]) -> (Vec<Place>, Option<Place>) {
    let saved: Value = serde_json::from_slice(saved).unwrap_or_default();
    let place = |v: &Value| Some((v["cwd"].as_str()?.to_string(), v["path"].as_str()?.to_string())).filter(|(cwd, path)| Path::new(cwd).is_dir() && Path::new(path).is_file());
    (saved["work"].as_array().into_iter().flatten().filter_map(place).collect(), place(&saved["front"]))
}

/// omp on this computer. Looked for each time, as it may be installed while the app runs.
pub fn omp_at() -> Option<PathBuf> {
    let name = if cfg!(windows) { "omp.exe" } else { "omp" };
    let home = std::env::home_dir().unwrap_or_default();
    let known = [std::env::var_os("LOCALAPPDATA").map_or_else(PathBuf::new, PathBuf::from).join("omp"), home.join(".bun/bin"), home.join(".local/bin")];
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(known).map(|d| d.join(name)).find(|p| p.is_file())
}
fn omp() -> PathBuf {
    omp_at().unwrap_or_else(|| "omp".into())
}

/// Whether omp has something open that ends with it: vibe mode and its workers, or a mode, a run or a plan that
/// desk.ts tells of. The name it gave the session, and a run that is over, are no reason to wait.
fn holds(chrome: &BTreeMap<String, Value>) -> bool {
    let of = |key: &str| chrome.get(&format!("s:\"{key}\"")).and_then(|f| f["statusText"].as_str()).unwrap_or_default();
    let desk: Value = serde_json::from_str(of("desk")).unwrap_or_default();
    !of("vibe-mode").is_empty() || desk.as_object().into_iter().flatten().any(|(k, v)| k != "named" && v["end"].is_null())
}

/// A session as the log calls it: the end of its number tells it from the others of a day.
fn in_log(tab: &str) -> String {
    format!("Session {}", &tab[tab.len().saturating_sub(4)..])
}

/// A random version 4 UUID.
fn new_session_id() -> String {
    let mut n = u128::from_be_bytes(link::random());
    n = n & !(0xf << 76) & !(0x3 << 62) | 0x4 << 76 | 0x2 << 62;
    let h = format!("{n:032x}");
    [&h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]].join("-")
}

/// Pairing is managed at the computer: a phone cannot read the key again, reopen the port or unpair others.
/// A window would open, or a command run, where nobody asked for it.
fn permitted(op: &str, remote: bool) -> bool {
    !remote || !matches!(op, "remote" | "unpair" | "forget" | "terminal" | "reveal" | "open-file" | "console" | "main-agent-save" | "main-agent-remove")
}

/// Some of omp exists only in its terminal; this file adds it for the sessions opened here.
fn bridge() -> Option<PathBuf> {
    let desk = sessions::agent_dir().join("desk-vibe.ts");
    let code = include_str!("desk.ts");
    (std::fs::read_to_string(&desk).is_ok_and(|t| t == code) || std::fs::write(&desk, code).is_ok()).then_some(desk)
}

/// Opens a session in omp's own terminal, with `type_in` waiting in its message box.
fn terminal(omp: &Path, cwd: &str, path: Option<&str>, type_in: &str) -> Result<(), String> {
    let mut c = std::process::Command::new(omp);
    c.args(["--cwd", cwd]).current_dir(cwd).env("OMP_DESK_TYPE", type_in);
    if let Some(desk) = bridge() {
        c.arg("--extension").arg(desk);
    }
    if let Some(path) = path {
        c.args(["--resume", path]);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0000_0010); // its own console window
    // shortcut: a window only opens on Windows, start a terminal program here once omp desk ships elsewhere.
    c.spawn().map(drop).map_err(err)
}

/// The message in what `omp commit --dry-run` prints.
fn drafted(text: &str) -> Option<&str> {
    text.split_once("Generated commit message:").map(|(_, m)| m.trim()).filter(|m| !m.is_empty())
}

/// A child process that never flashes a console window.
fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    c.creation_flags(0x0800_0000);
    c.stdin(Stdio::null()).kill_on_drop(true);
    c
}

async fn output(c: Command) -> Result<String, String> {
    output_within(60, c).await
}

async fn output_within(seconds: u64, mut c: Command) -> Result<String, String> {
    told(tokio::time::timeout(Duration::from_secs(seconds), c.output()).await.map_err(|_| "Timed out")?.map_err(err)?)
}

/// What a program that ended said; Git gives some of its reasons in the normal output.
fn told(out: std::process::Output) -> Result<String, String> {
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let text = [out.stderr, out.stdout].concat();
    Err(String::from_utf8_lossy(&text).trim().to_string())
}

/// Runs a program that reads what it needs, such as a secret, from its input instead of its arguments. A commit may
/// run the project's own checks, so it gets time.
async fn output_with(mut c: Command, input: &str) -> Result<String, String> {
    let mut child = c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(err)?;
    child.stdin.take().expect("piped").write_all(input.as_bytes()).await.map_err(err)?;
    told(tokio::time::timeout(Duration::from_secs(600), child.wait_with_output()).await.map_err(|_| "Timed out")?.map_err(err)?)
}

async fn git(cwd: &str, args: &[&str]) -> Result<String, String> {
    let mut c = command("git");
    c.args(["-c", "core.quotepath=off", "-C", cwd]).args(args);
    output(c).await
}

/// What changes are compared with: the last commit, or Git's empty tree before there is one.
async fn base(cwd: &str) -> &'static str {
    match git(cwd, &["rev-parse", "--verify", "-q", "HEAD"]).await {
        Ok(_) => "HEAD",
        Err(_) => "4b825dc642cb6eb9a060e54bf8d69288fbee4904",
    }
}

fn arg<'a>(req: &'a Value, key: &str) -> Result<&'a str, String> {
    req[key].as_str().ok_or_else(|| format!("Missing {key}"))
}

/// An address as a code to scan: its dark squares as a path, and how many there are along one side.
pub fn code(url: &str) -> Value {
    let qr = qrcodegen::QrCode::encode_text(url, qrcodegen::QrCodeEcc::Medium).expect("short text");
    let cells: String = (0..qr.size()).flat_map(|y| (0..qr.size()).map(move |x| (x, y))).filter(|&(x, y)| qr.get_module(x, y)).map(|(x, y)| format!("M{x} {y}h1v1h-1z")).collect();
    json!({ "url": url, "qr": cells, "size": qr.size() })
}

impl Host {
    pub async fn start(app: shell::App) -> Arc<Self> {
        let host = Arc::new(Self {
            app,
            config: Mutex::new(Config::load()),
            tabs: Default::default(),
            clients: Default::default(),
            local_key: link::random(),
            remote: Default::default(),
            // Ids must differ from the last run's: a phone may still hold a view of one of its sessions.
            next: AtomicU64::new(now_ms().max(1)),
            alerts: Default::default(),
            muted: Default::default(),
            at_work: Mutex::new(Some(json!([]))),
        });
        if host.config.lock().unwrap().remote
            && let Err(e) = host.set_remote(true).await
        {
            log::warn(format!("Phones cannot connect: {e}"));
        }
        host
    }

    /// Where a web view reaches the host: a loopback port of its own, so turning phone access off never cuts it off.
    #[allow(dead_code)] // the Rust window needs no port
    pub async fn door(self: &Arc<Self>) -> std::io::Result<String> {
        let local = TcpListener::bind("127.0.0.1:0").await?;
        let url = format!("ws://{}/ws", local.local_addr()?);
        tokio::spawn(axum::serve(local, self.router(false)).into_future());
        Ok(json!({ "url": url, "key": URL64.encode(self.local_key) }).to_string())
    }

    /// The Rust window is a client too, only without a socket in between.
    #[allow(dead_code)] // the web view comes in by its door
    pub fn join(&self) -> (u64, mpsc::Receiver<Arc<str>>) {
        let client = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel(CLIENT_BACKLOG);
        self.clients.lock().unwrap().insert(client, Client { tx, phone: None, watch: Default::default() });
        (client, rx)
    }

    /// Work that would be cut short by quitting, or a phone that expects the PC to answer.
    pub fn should_stay(&self) -> bool {
        self.remote.lock().unwrap().is_some() || self.tabs.lock().unwrap().values().any(|t| t.busy)
    }

    fn router(self: &Arc<Self>, remote: bool) -> Router {
        Router::new().route("/ws", get(upgrade)).fallback(asset).with_state((self.clone(), remote))
    }

    async fn set_remote(self: &Arc<Self>, on: bool) -> Result<(), String> {
        if let Some(old) = self.remote.lock().unwrap().take() {
            old.abort();
            // Stopping the listener leaves open connections alone, so they are ended here.
            self.drop_phones();
        }
        if on {
            let listener = TcpListener::bind(SocketAddr::new(self.app.listen(), port()))
                .await
                .map_err(|_| format!("Something else on this computer already uses port {}. Is another omp desk open?", port()))?;
            let server = axum::serve(listener, self.router(true)).into_future();
            *self.remote.lock().unwrap() = Some(tokio::spawn(async { drop(server.await) }));
        }
        log::info(if on { format!("Phones can connect, on port {}", port()) } else { "Phones can no longer connect".into() });
        let mut config = self.config.lock().unwrap();
        config.remote = on;
        config.save()
    }

    fn drop_phones(&self) {
        self.clients.lock().unwrap().retain(|_, c| c.phone.is_none());
    }

    fn remote_info(&self) -> Value {
        let on = self.remote.lock().unwrap().is_some();
        let (key, address) = {
            let config = self.config.lock().unwrap();
            (URL64.encode(config.key), config.address.clone())
        };
        // Connecting a UDP socket sends nothing; it only asks the system which address it would use.
        let ip = |probe: &str| {
            let s = UdpSocket::bind("0.0.0.0:0").ok()?;
            s.connect(probe).ok()?;
            Some(s.local_addr().ok()?.ip())
        };
        let lan = ip("192.0.2.1:9");
        let tail = ip("100.100.100.100:9").filter(|ip| Some(ip) != lan.as_ref());
        let near = |ip: std::net::IpAddr| format!("http://{}", SocketAddr::new(ip, port()));
        // A server may be told to listen at one address alone.
        let only = Some(self.app.listen()).filter(|ip| !ip.is_unspecified());
        let link = |name: &str, at: String| {
            let mut v = code(&format!("{at}/#k={key}"));
            v["name"] = name.into();
            v
        };
        let links: Vec<Value> = if on {
            [address.clone().map(|a| link("Your address", a)), only.map(|ip| link(if ip.is_loopback() { "On the server" } else { "This address" }, near(ip))), lan.filter(|_| only.is_none()).map(|ip| link("Same Wi-Fi", near(ip))), tail.filter(|_| only.is_none()).map(|ip| link("Tailscale", near(ip)))].into_iter().flatten().collect()
        } else {
            vec![]
        };
        // Every paired one, with whether it is here now: with omp open, or only its background part.
        let here: Vec<(Value, bool)> = self.clients.lock().unwrap().values().filter_map(|c| Some((c.phone.clone()?, c.watch.load(Ordering::Relaxed)))).collect();
        let mut phones: Vec<Value> = self.config.lock().unwrap().phones.iter().map(|p| {
            let mine = |watch: bool| here.iter().filter(move |(v, w)| (v["id"] == *p.id || v["id"].is_null() && by_code(&v["name"]) == p.id) && *w == watch).filter_map(|(v, _)| v["since"].as_u64()).min();
            let open = mine(false);
            json!({ "id": p.id, "name": p.name, "app": p.app, "on": open.is_some(), "watch": mine(true).is_some(), "since": open.unwrap_or(p.seen) })
        }).collect();
        phones.sort_by_key(|p| (p["on"] != true, p["watch"] != true, std::cmp::Reverse(p["since"].as_u64())));
        json!({ "on": on, "address": address, "port": port(), "links": links, "phones": phones })
    }

    fn broadcast(&self, v: &Value) {
        let text: Arc<str> = v.to_string().into();
        self.clients.lock().unwrap().retain(|_, c| c.watch.load(Ordering::Relaxed) || c.tx.try_send(text.clone()).is_ok());
    }
    /// To the background part of every phone.
    fn tell(&self, v: &Value) {
        let text: Arc<str> = v.to_string().into();
        self.clients.lock().unwrap().retain(|_, c| !c.watch.load(Ordering::Relaxed) || c.tx.try_send(text.clone()).is_ok());
    }
    /// What an alert was about is over.
    fn hush(&self, tab: &str) {
        self.alerts.lock().unwrap().retain(|a| a["tab"] != tab);
        self.tell(&json!({ "ev": "hush", "tab": tab }));
    }
    fn key_of(&self, phone: Option<&str>) -> Option<link::Key> {
        let config = self.config.lock().unwrap();
        match phone {
            None => Some(config.key),
            Some(id) => config.phones.iter().find(|p| p.id == id).map(|p| p.key),
        }
    }

    fn tabs_json(&self) -> Value {
        let tabs = self.tabs.lock().unwrap();
        tabs.iter()
            .map(|(id, t)| {
                json!({ "id": id, "cwd": t.cwd, "path": t.path, "service": t.service, "ready": t.ready, "busy": t.busy, "title": t.title,
                        "asks": t.asks.values().collect::<Vec<_>>(), "chrome": t.chrome.values().collect::<Vec<_>>() })
            })
            .collect()
    }

    fn announce(&self) {
        self.broadcast(&json!({ "ev": "tabs", "tabs": self.tabs_json() }));
        let now: Value = self.tabs.lock().unwrap().values().filter(|t| (t.busy || t.back) && !t.service).filter_map(|t| Some(json!({ "cwd": t.cwd, "path": t.path.as_ref()? }))).collect();
        let mut last = self.at_work.lock().unwrap();
        if last.as_ref().is_some_and(|l| *l != now) {
            let _ = std::fs::write(unfinished(), json!({ "work": now }).to_string());
            *last = Some(now);
        }
    }

    /// The app ends. `front` is the session on show when it comes right back: then what works is cut off as it stands,
    /// which omp can go on from. Its own way out would write down that you stopped it.
    #[allow(dead_code)] // the web app has no update of its own
    pub fn leave(&self, back: bool, front: Option<(String, String)>) {
        let work = self.at_work.lock().unwrap().take().unwrap_or_default();
        if !back {
            let _ = std::fs::remove_file(unfinished());
            return;
        }
        let front = front.map(|(cwd, path)| json!({ "cwd": cwd, "path": path }));
        let _ = std::fs::write(unfinished(), json!({ "work": work, "front": front }).to_string());
        self.app.cut();
    }

    /// Goes on with what an update or a crash cut off. Returns the session to show, and how many are at work again.
    #[allow(dead_code)]
    pub fn carry_on(self: &Arc<Self>) -> (Option<(String, String, Option<String>)>, usize) {
        let (work, front) = cut_off(&std::fs::read(unfinished()).unwrap_or_default());
        let _ = std::fs::remove_file(unfinished());
        let mut on = vec![];
        for (cwd, path) in work {
            let Ok(tab) = self.open(&cwd, Some(&path), false, false) else { continue };
            if let Some(t) = self.tabs.lock().unwrap().get_mut(&tab) {
                t.back = true;
                let _ = t.stdin.send(json!({ "id": "host", "type": "prompt", "message": "/desk-restore" }).to_string());
            }
            on.push((cwd, path, Some(tab)));
        }
        self.announce();
        let n = on.len();
        if n > 0 {
            log::info(format!("omp goes on with what was cut off, in {n} of its sessions"));
        }
        let shown = match front {
            Some((cwd, path)) => Some(on.into_iter().find(|o| o.1 == path).unwrap_or((cwd, path, None))),
            None => on.into_iter().next(),
        };
        (shown, n)
    }

    /// At the computer Windows says it, unless you are looking at that session. The phone is told once you are not using omp here.
    fn alert(self: &Arc<Self>, tab: &str, a: Alert) {
        if self.muted.lock().unwrap().contains(match a.kind { "done" => "completion.notify", "error" => "error.notify", _ => "ask.notify" }) {
            return;
        }
        if !self.app.looking(tab) {
            let (host, at, ask) = (self.clone(), tab.to_string(), a.ask.clone());
            self.app.notify(&a, tab, move |value| {
                let frame = json!({ "type": "extension_ui_response", "id": ask, "value": value });
                if let Err(e) = host.send(0, &at, frame) {
                    host.app.notify(&Alert { kind: "error", title: "Your answer came too late".into(), body: e, ..Default::default() }, &at, |_| ());
                }
            });
        }
        let (host, tab, began) = (self.clone(), tab.to_string(), std::time::Instant::now());
        tokio::spawn(async move {
            while host.app.focused() && host.app.idle() < AWAY {
                if host.app.idle() < began.elapsed() && began.elapsed() > Duration::from_secs(5) {
                    return; // you did something here since, so you have seen it
                }
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            let of = {
                let tabs = host.tabs.lock().unwrap();
                let t = tabs.get(&tab).filter(|t| a.ask.as_ref().map_or(!t.busy, |id| t.asks.contains_key(id)));
                t.map(|t| (t.cwd.clone(), t.path.clone()))
            };
            let Some((cwd, path)) = of else { return };
            let n = host.next.fetch_add(1, Ordering::Relaxed);
            let v = json!({ "ev": "alert", "n": n, "at": now_ms(), "tab": tab, "cwd": cwd, "path": path, "kind": a.kind, "title": a.title, "body": a.body, "ask": a.ask, "yes": a.yes, "no": a.no });
            {
                let mut all = host.alerts.lock().unwrap();
                all.push_back(v.clone());
                if all.len() > 30 {
                    all.pop_front();
                }
            }
            host.tell(&v);
        });
    }

    /// Opens a session in its own omp process, or returns the tab that already has it.
    fn open(self: &Arc<Self>, cwd: &str, path: Option<&str>, service: bool, bare: bool) -> Result<String, String> {
        if !Path::new(cwd).is_dir() {
            return Err(format!("Folder not found: {cwd}"));
        }
        if (service || path.is_some())
            && let Some((id, _)) = self.tabs.lock().unwrap().iter().find(|(_, t)| if service { t.service } else { t.path.as_deref() == path })
        {
            return Ok(id.clone());
        }
        let mut c = command(&omp());
        c.args(["--mode", "rpc-ui", "--cwd", cwd]).current_dir(cwd);
        if let Some(desk) = bridge() {
            c.arg("--extension").arg(desk);
        }
        if bare {
            // omp does not start without a model, and signing in needs it running. This one is not in its list of logins, so
            // nothing looks signed in that is not.
            c.args(["--model", "groq/openai/gpt-oss-120b", "--api-key", "none"]);
        }
        match path {
            _ if service => c.arg("--no-session"),
            // One without a message has no file yet, and omp does not start on a file that is not there.
            Some(path) if Path::new(path).is_file() => c.args(["--resume", path]),
            // A named session is always a new one, even when omp is set to resume the last by itself.
            _ => c.args(["--session-id", &new_session_id()]),
        };
        #[cfg(target_os = "linux")]
        {
            unsafe extern "C" {
                fn prctl(what: i32, signal: usize) -> i32;
            }
            // SAFETY: a plain call in the new process. However this app ends, the system then ends omp at once, and its
            // work can go on later; left alone, it would write down that you stopped it.
            unsafe { c.pre_exec(|| { prctl(1, 9); Ok(()) }) };
        }
        let mut child = c
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start omp ({}): {e}", omp().display()))?;

        self.app.hold(&child);

        let id = format!("t{}", self.next.fetch_add(1, Ordering::Relaxed));
        log::info(format!("{} opened: {}{}", in_log(&id), if service { "omp for the settings" } else if path.is_some() { "a saved session in " } else { "a new session in " }, if service { "" } else { cwd }));
        let (stdin, mut lines) = mpsc::unbounded_channel::<String>();
        let mut pipe = child.stdin.take().expect("piped");
        tokio::spawn(async move {
            while let Some(mut line) = lines.recv().await {
                line.push('\n');
                if pipe.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });
        for setup in [
            json!({ "id": "host", "type": "negotiate_protocol", "protocolVersion": 2 }),
            json!({ "id": "host", "type": "set_ask_dialog", "enabled": true }),
            json!({ "id": "host", "type": "set_subagent_subscription", "level": "progress" }),
            json!({ "id": "host", "type": "set_event_filter", "events": null, "messageUpdates": "delta" }),
            json!({ "id": "host-state", "type": "get_state" }),
        ] {
            let _ = stdin.send(setup.to_string());
        }
        let (open, closed) = oneshot::channel();
        let ended = Arc::new(tokio::sync::Notify::new());
        self.tabs.lock().unwrap().insert(
            id.clone(),
            Tab {
                cwd: cwd.into(),
                path: path.map(String::from),
                service,
                stdin,
                ready: false,
                busy: false,
                back: false,
                cut: None,
                title: None,
                plan: false,
                old: false,
                began: None,
                said: String::new(),
                asks: Default::default(),
                chrome: Default::default(),
                _open: open,
                ended: ended.clone(),
            },
        );
        self.announce();

        let stderr = BufReader::new(child.stderr.take().expect("piped"));
        let tail = tokio::spawn(async move {
            let mut tail = VecDeque::new();
            let mut lines = stderr.lines();
            while let Ok(Some(line)) = lines.next_line().await {
                tail.push_back(line);
                if tail.len() > 20 {
                    tail.pop_front();
                }
            }
            tail.into_iter().collect::<Vec<_>>().join("\n")
        });
        let stdout = BufReader::new(child.stdout.take().expect("piped"));
        let (host, tab) = (self.clone(), id.clone());
        tokio::spawn(async move {
            let frames = async {
                let mut lines = stdout.lines();
                let mut joined = Vec::new();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(mut frame) = serde_json::from_str::<Value>(&line) else { continue };
                    if frame["type"] == "rpc_chunk" {
                        if frame["index"] == 0 {
                            joined.clear();
                        }
                        joined.extend(frame["data"].as_str().and_then(|d| B64.decode(d).ok()).unwrap_or_default());
                        if frame["index"].as_u64().map(|i| i + 1) != frame["count"].as_u64() {
                            continue;
                        }
                        let Ok(whole) = serde_json::from_slice(&joined) else { continue };
                        frame = whole;
                    }
                    host.on_frame(&tab, frame);
                }
            };
            let overdue = async {
                let _ = closed.await;
                tokio::time::sleep(Duration::from_secs(15)).await;
            };
            tokio::select! {
                _ = frames => {}
                _ = overdue => drop(child.start_kill()),
            }
            let code = child.wait().await.ok().and_then(|s| s.code());
            let detail = tail.await.unwrap_or_default();
            ended.notify_one();
            let was_open = host.tabs.lock().unwrap().remove(&tab).is_some();
            // This program cuts omp off itself when it leaves for an update.
            if was_open && host.at_work.lock().unwrap().is_some() {
                let last: Vec<String> = clean(&detail).lines().rev().take(5).map(log::plain).collect();
                let said = if last.is_empty() { "It said nothing".into() } else { format!("Its last words: {}", last.into_iter().rev().collect::<Vec<_>>().join(" | ")) };
                log::warn(format!("{}: omp ended by itself, code {}. {said}", in_log(&tab), code.map_or("none".into(), |c| c.to_string())));
            } else {
                log::info(format!("{} closed", in_log(&tab)));
            }
            host.broadcast(&json!({ "ev": "exit", "tab": tab, "code": code, "detail": detail, "unexpected": was_open }));
            host.announce();
        });
        Ok(id)
    }

    /// omp reads plugins only as it starts. Sessions at rest are closed, and start again when they are used; the others
    /// follow once they rest. Returns how many of those there are.
    async fn renew(self: &Arc<Self>) -> usize {
        let waits = {
            let mut tabs = self.tabs.lock().unwrap();
            let waits = tabs.values().any(|t| t.old);
            tabs.values_mut().filter(|t| !t.service).for_each(|t| t.old = true);
            waits
        };
        let left = self.close_old().await;
        if left > 0 && !waits {
            let host = self.clone();
            tokio::spawn(async move {
                while host.close_old().await > 0 {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            });
        }
        left
    }
    async fn close_old(&self) -> usize {
        let (done, left) = {
            let mut tabs = self.tabs.lock().unwrap();
            let rests = |t: &Tab| t.ready && !t.busy && !t.back && !t.plan && t.asks.is_empty() && !holds(&t.chrome);
            let ids: Vec<String> = tabs.iter().filter(|(_, t)| t.old && rests(t)).map(|(id, _)| id.clone()).collect();
            let done: Vec<Tab> = ids.iter().filter_map(|id| tabs.remove(id)).collect();
            (done, tabs.values().filter(|t| t.old).count())
        };
        if !done.is_empty() {
            let ended: Vec<_> = done.iter().map(|t| t.ended.clone()).collect();
            drop(done);
            // It writes its file once more; nobody is told to start the next one before that.
            for e in ended {
                let _ = tokio::time::timeout(Duration::from_secs(16), e.notified()).await;
            }
            self.announce();
        }
        left
    }

    fn on_frame(self: &Arc<Self>, tab: &str, mut frame: Value) {
        let kind = frame["type"].as_str().unwrap_or_default().to_string();
        let id = frame["id"].as_str().unwrap_or_default().to_string();
        let mut changed = false;
        let mut alert = None;
        let mut quiet = false;
        let mut over = false;
        if let Some(t) = self.tabs.lock().unwrap().get_mut(tab) {
            quiet = t.service;
            let name = || t.title.clone().unwrap_or_else(|| Path::new(&t.cwd).file_name().map_or(t.cwd.clone(), |n| n.to_string_lossy().into()));
            match kind.as_str() {
                "agent_start" => {
                    changed = !std::mem::replace(&mut t.busy, true);
                    if changed {
                        (t.began, t.said) = (Some(std::time::Instant::now()), String::new());
                    }
                    t.back = false;
                    over = changed;
                }
                "message_end" if frame["message"]["role"] == "assistant" => {
                    let text: Vec<&str> = frame["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect();
                    if !text.is_empty() {
                        t.said = gist(&text.join("\n"));
                    }
                    t.cut = match frame["message"]["stopReason"].as_str() {
                        Some("error") => Some(Err(clean(frame["message"]["errorMessage"].as_str().unwrap_or("The request failed")))),
                        Some("aborted") => Some(Ok(())),
                        _ => None,
                    };
                }
                // omp says it both ways after a message of yours; the first one counts.
                "session_settled" | "prompt_result" if kind != "prompt_result" || frame["sessionSettled"] == true => {
                    let cut = t.cut.take();
                    if std::mem::replace(&mut t.busy, false) {
                        changed = true;
                        let of = |kind, body| Alert { kind, title: name(), body, ..Default::default() };
                        if let Some(Err(why)) = &cut {
                            log::warn(format!("{}: omp stopped with an error: {}", in_log(tab), log::plain(why)));
                        }
                        alert = match cut {
                            None => Some(of("done", "Finished".into())),
                            Some(Err(why)) => Some(of("error", format!("Stopped with an error: {}", why.chars().take(300).collect::<String>()))),
                            Some(Ok(())) => None,
                        };
                    }
                }
                "extension_ui_request" => match frame["method"].as_str().unwrap_or_default() {
                    "cancel" => {
                        changed = t.asks.remove(frame["targetId"].as_str().unwrap_or_default()).is_some();
                        over = changed;
                    }
                    "setStatus" => drop(t.chrome.insert(format!("s:{}", frame["statusKey"]), frame.clone())),
                    "setWidget" => drop(t.chrome.insert(format!("w:{}", frame["widgetKey"]), frame.clone())),
                    "select" | "confirm" | "input" | "editor" | "ask" | "form" => {
                        alert = Some(alert_of(&name(), &frame));
                        t.asks.insert(id.clone(), frame.clone());
                        changed = true;
                    }
                    _ => {}
                },
                "response" if frame["command"] == "get_state" && frame["success"] == true => {
                    let data = &frame["data"];
                    let path = data["sessionFile"].as_str().map(String::from);
                    let title = data["sessionName"].as_str().map(String::from);
                    let busy = data["isStreaming"] == true || data["isSettled"] == false;
                    t.plan = data["planModeEnabled"] == true;
                    changed = !t.ready || t.path != path || t.title != title || t.busy != busy;
                    (t.ready, t.path, t.title, t.busy) = (true, path, title, busy);
                }
                _ => {}
            }
        }
        if over && !quiet {
            self.hush(tab);
        }
        if let Some(mut a) = alert.filter(|_| !quiet) {
            if let Some(t) = self.tabs.lock().unwrap().get(tab) {
                a.about = Path::new(&t.cwd).file_name().map_or(t.cwd.clone(), |n| n.to_string_lossy().into());
                if let Some(d) = t.began.filter(|_| a.kind != "ask") {
                    a.about += &format!(" · {}", took(d.elapsed()));
                }
                a.said = t.said.clone();
            }
            self.alert(tab, a);
        }
        if changed {
            self.announce();
        }
        if id.starts_with("host") {
            return;
        }
        for key in ["message", "result", "partialResult"] {
            if let Some(m) = frame.get_mut(key).and_then(Value::as_object_mut) {
                sessions::slim_message(m);
            }
        }
        // The full system prompt and tool schemas ride along with every state reply; nobody shows them.
        if frame["command"] == "get_state"
            && let Some(data) = frame["data"].as_object_mut()
        {
            data.remove("systemPrompt");
            data.remove("dumpTools");
        }
        if kind == "agent_end" {
            frame["messages"] = json!([]); // already delivered one by one
        }
        let out = json!({ "ev": "frame", "tab": tab, "frame": frame });
        // A response goes to the client that asked; its id starts with that client's number.
        let owner = (kind == "response").then(|| id.split(':').next().and_then(|c| c.parse::<u64>().ok())).flatten();
        match owner {
            Some(c) => {
                if let Some(client) = self.clients.lock().unwrap().get(&c) {
                    let _ = client.tx.try_send(out.to_string().into());
                }
            }
            None => self.broadcast(&out),
        }
    }

    fn send(&self, client: u64, tab: &str, mut frame: Value) -> Result<(), String> {
        let mut tabs = self.tabs.lock().unwrap();
        let t = tabs.get_mut(tab).ok_or("This session is closed")?;
        if frame["type"] == "extension_ui_response" {
            let id = frame["id"].as_str().unwrap_or_default().to_string();
            t.asks.remove(&id).ok_or("Already answered")?;
            let _ = t.stdin.send(frame.to_string());
            drop(tabs);
            self.broadcast(&json!({ "ev": "answered", "tab": tab, "id": id }));
            self.hush(tab);
            self.announce();
            return Ok(());
        }
        if let Some(id) = frame["id"].as_str() {
            frame["id"] = json!(format!("{client}:{id}"));
        }
        t.stdin.send(frame.to_string()).map_err(|_| "omp is no longer running".to_string())
    }

    async fn omp(&self, args: &[&str]) -> Result<String, String> {
        let mut c = command(&omp());
        c.args(args).current_dir(std::env::home_dir().unwrap_or_default());
        output(c).await
    }

    /// Runs in the session's folder, where a project may have plugins of its own. Installing can take minutes.
    /// One of omp's own managers, run in the folder it is about.
    async fn manage(&self, what: &str, req: &Value, args: &[&str]) -> Result<String, String> {
        let mut c = command(&omp());
        c.arg(what).args(args);
        c.current_dir(req["cwd"].as_str().map_or_else(|| std::env::home_dir().unwrap_or_default(), PathBuf::from));
        output_within(600, c).await
    }

    /// A request that fails is written down. What some of them say could hold your own words or a key, so of those only the name is.
    pub async fn answer(self: &Arc<Self>, client: u64, remote: bool, req: &Value) -> Result<Value, String> {
        let done = self.handle(client, remote, req).await;
        if let Err(e) = &done {
            let op = log::plain(req["op"].as_str().unwrap_or("?"));
            let private = matches!(&*op, "commit" | "commit-message" | "note-save" | "main-agent-save" | "set" | "secret-add" | "secret-remove" | "service-add" | "plugin" | "skill" | "send");
            log::once(format!("\"{op}\" failed{}{}", if private { "" } else { ": " }, if private { String::new() } else { log::plain(e) }));
        }
        done
    }

    async fn handle(self: &Arc<Self>, client: u64, remote: bool, req: &Value) -> Result<Value, String> {
        let json = |text: String| serde_json::from_str::<Value>(&text).map_err(err);
        let s = |k| arg(req, k);
        let op = s("op")?;
        if !permitted(op, remote) {
            return Err("Only the computer itself can do this".into());
        }
        Ok(match op {
            "hello" => json!({
                "tabs": self.tabs_json(), "home": std::env::home_dir(), "omp": omp(),
                "name": std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|n| n.trim().into())),
                "sep": std::path::MAIN_SEPARATOR_STR, "explorer": open::explorer().map(|e| e.0), "themes": user_themes(),
            }),
            "sessions" => {
                let open: Vec<String> = self.tabs.lock().unwrap().values().filter_map(|t| t.path.clone()).collect();
                blocking(move || Ok(sessions::list(&open))).await?
            }
            "read" => {
                let (path, leaf, before) = (s("path")?.to_string(), req["leaf"].as_str().map(String::from), req["before"].as_str().map(String::from));
                let limit = req["limit"].as_u64().unwrap_or(150).min(1000) as usize;
                blocking(move || sessions::read(&path, leaf.as_deref(), before.as_deref(), limit)).await?
            }
            "outline" => {
                let path = s("path")?.to_string();
                blocking(move || sessions::outline(&path)).await?
            }
            "log" => {
                let mut ver = command(if cfg!(windows) { "cmd" } else { "uname" });
                ver.args(if cfg!(windows) { ["/c", "ver"] } else { ["-s", "-r"] });
                let (system, omp) = tokio::join!(output(ver), self.omp(&["--version"]));
                let one = |r: Result<String, String>, or: &str| r.ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or(or.into());
                let about = format!("omp desk {}, {}, {}", env!("CARGO_PKG_VERSION"), one(omp, "omp not found"), one(system, std::env::consts::OS));
                json!({ "about": about, "path": log::file(), "lines": blocking(|| Ok(log::shown())).await? })
            }
            // Something broke in the page of a phone.
            "trouble" => {
                log::once(format!("In the page on {}: {}", if remote { "a phone" } else { "this computer" }, log::plain(s("text")?)));
                Value::Null
            }
            "blob" => json!(B64.encode(sessions::blob(s("ref")?)?)),
            "open" => {
                {
                let service = req["service"] == true;
                let bare = service && json(self.omp(&["models", "--json"]).await?)?["models"].as_array().is_none_or(Vec::is_empty);
                json!(self.open(s("cwd")?, req["path"].as_str(), service, bare)?)
            }
            }
            // Dropping the sender closes stdin; omp then saves the session and exits by itself.
            "close" => {
                if let Some(t) = self.tabs.lock().unwrap().remove(s("tab")?) {
                    let _ = t.stdin.send(json!({ "id": "host", "type": "abort" }).to_string());
                }
                self.announce();
                Value::Null
            }
            // omp writes the file once more as it ends, so that has to be over first.
            "delete" => {
                let path = s("path")?.to_string();
                sessions::saved(&path)?;
                // An app from before 0.7.1 speaks of one file only, so it gets no more than that.
                let all = if req["all"] == true { blocking(move || Ok(sessions::versions(&path))).await? } else { vec![path] };
                let files = all.iter().map(|p| sessions::saved(p)).collect::<Result<Vec<_>, _>>()?;
                let open: Vec<_> = {
                    let mut tabs = self.tabs.lock().unwrap();
                    let ids: Vec<_> = tabs.iter().filter(|(_, t)| t.path.as_deref().is_some_and(|p| sessions::saved(p).is_ok_and(|p| files.contains(&p)))).map(|(id, _)| id.clone()).collect();
                    ids.iter().filter_map(|id| tabs.remove(id)).collect()
                };
                // Every one has ended before the first file goes.
                for t in open {
                    let ended = t.ended.clone();
                    let _ = t.stdin.send(json!({ "id": "host", "type": "abort" }).to_string());
                    drop(t);
                    self.announce();
                    tokio::time::timeout(Duration::from_secs(20), ended.notified()).await.map_err(|_| "omp has not closed this session yet. Try again in a moment.")?;
                }
                for path in all {
                    let file = path.clone();
                    blocking(move || sessions::bin(&file)).await?;
                    self.broadcast(&json!({ "ev": "deleted", "path": path }));
                }
                Value::Null
            }
            "send" => {
                self.send(client, s("tab")?, req["frame"].clone())?;
                Value::Null
            }
            "ls" => {
                let path = s("path")?.to_string();
                blocking(move || list_dir(&path)).await?
            }
            "file" => {
                let path = s("path")?.to_string();
                blocking(move || read_file(&path)).await?
            }
            "part" => {
                let (path, from) = (s("path")?.to_string(), req["from"].as_u64().unwrap_or(0));
                blocking(move || read_part(&path, from)).await?
            }
            "new-folder" => {
                let (path, name) = (s("path")?.to_string(), s("name")?.to_string());
                blocking(move || notes::folder(&path, &name)).await?
            }
            "notes" | "note" | "note-save" => {
                let cwd = s("cwd")?.to_string();
                let md = if cwd.is_empty() { json!([]) } else { files(&cwd).await? };
                let (op, req) = (op.to_string(), req.clone());
                blocking(move || {
                    let all = notes::list(&cwd, &md);
                    if op == "notes" {
                        return Ok(all);
                    }
                    let path = notes::known(&all, req["path"].as_str().unwrap_or_default())?;
                    if op == "note" { notes::read(&path) } else { notes::write(&path, req["text"].as_str().ok_or("Missing text")?, req["at"].as_u64()) }
                }).await?
            }
            "main-agents" => blocking(crate::agents::list).await?,
            "main-agent-save" => {
                let req = req.clone();
                blocking(move || crate::agents::save(&req)).await?
            }
            "main-agent-remove" => {
                let name = s("name")?.to_string();
                blocking(move || crate::agents::remove(&name)).await?
            }
            "files" => files(s("cwd")?).await?,
            "places" => blocking(|| Ok(open::places())).await?,
            "recent" => {
                let cwd = s("cwd")?.to_string();
                let list = files(&cwd).await?;
                blocking(move || Ok(open::recent(&cwd, &list))).await?
            }
            "git" => {
                let cwd = s("cwd")?;
                let (branch, base) = tokio::join!(git(cwd, &["branch", "--show-current"]), base(cwd));
                let branch = branch?;
                let numstat = ["diff", "--numstat", base];
                let (status, stat) = tokio::join!(git(cwd, &["status", "--porcelain=v1", "-uall"]), git(cwd, &numstat));
                json!({ "branch": branch.trim(), "status": status?, "stat": stat.unwrap_or_default() })
            }
            "diff" => {
                // Git names changed files from the top of the repository, not from the session's folder.
                let top = git(s("cwd")?, &["rev-parse", "--show-toplevel"]).await?;
                let (cwd, file) = (top.trim_end(), s("file")?);
                let text = if req["untracked"] == true {
                    let shown = read_file(&Path::new(cwd).join(file).to_string_lossy())?;
                    shown["text"].as_str().unwrap_or("(binary file)").lines().map(|l| format!("+{l}\n")).collect()
                } else {
                    git(cwd, &["diff", base(cwd).await, "--", file]).await?
                };
                json!(text)
            }
            "stage" => {
                let top = git(s("cwd")?, &["rev-parse", "--show-toplevel"]).await?;
                let files = req["files"].as_array().into_iter().flatten().filter_map(Value::as_str);
                let args = if req["on"] == true { ["add", "-A", "--"] } else { ["reset", "-q", "--"] };
                json!(git(top.trim_end(), &args.into_iter().chain(files).collect::<Vec<_>>()).await?)
            }
            "commit" => {
                let mut c = command("git");
                c.args(["-C", s("cwd")?, "commit", "-F", "-"]);
                json!(output_with(c, s("message")?).await?)
            }
            "commit-message" => {
                let mut said = self.manage("commit", req, &["--dry-run"]).await;
                // omp picks a small model it knows by name; with only providers of your own it finds none.
                if let (Err(e), Some(model)) = (&said, req["model"].as_str())
                    && e.contains("No model available")
                {
                    said = self.manage("commit", req, &["--dry-run", "--model", model]).await;
                }
                // After trouble on the way omp still prints a simple message, but ends as a failure.
                let said = said.unwrap_or_else(|e| e);
                json!(drafted(&said).ok_or(&said)?)
            }
            "terminal" => {
                terminal(&omp(), s("cwd")?, req["path"].as_str(), req["type"].as_str().unwrap_or(""))?;
                Value::Null
            }
            "settings" => {
                let (all, own) = tokio::try_join!(self.omp(&["config", "list", "--json"]), self.omp(&["config", "list", "--json", "--scope=global"]))?;
                let (mut all, own) = (json(all)?, json(own)?);
                for key in own.as_object().into_iter().flat_map(Map::keys) {
                    if all[key].is_object() {
                        all[key]["mine"] = json!(true);
                    }
                }
                // omp redacts credentials itself; anything it marks must not carry a value onward.
                for v in all.as_object_mut().into_iter().flat_map(Map::values_mut) {
                    if v.get("redacted").is_some() {
                        v.as_object_mut().map(|o| o.remove("value"));
                    }
                }
                *self.muted.lock().unwrap() = all.as_object().into_iter().flatten().filter(|(k, v)| k.ends_with(".notify") && v["value"] == "off").map(|(k, _)| k.clone()).collect();
                all
            }
            "set" => {
                let (key, value) = (s("key")?, s("value")?);
                let said = self.omp(&["config", "set", key, "--", value]).await?;
                let mut muted = self.muted.lock().unwrap();
                if value == "off" { muted.insert(key.into()); } else { muted.remove(key); }
                json!(said)
            }
            "reset" => {
                let said = self.omp(&["config", "reset", s("key")?]).await?;
                self.muted.lock().unwrap().remove(s("key")?);
                json!(said)
            }
            "usage" => json(self.omp(&["usage", "--json"]).await?)?,
            "models" => json(self.omp(&["models", "--json"]).await?)?["models"].take(),
            "services" => json!(services::list(&std::fs::read_to_string(models_file()).unwrap_or_default())),
            "service-add" | "service-remove" => {
                let (file, id) = (models_file(), s("name")?);
                let before = if file.exists() { std::fs::read_to_string(&file).map_err(err)? } else { String::new() };
                let after = if op == "service-add" { services::add(&before, id, &req["entry"])? } else { services::remove(&before, id)? };
                // Written beside it first, so a full disk cannot leave half a file.
                let next = file.with_extension("desk-new");
                std::fs::write(&next, after).and_then(|_| std::fs::rename(&next, &file)).map_err(err)?;
                Value::Null
            }
            "secrets" => {
                let text = self.omp(&["secrets", "list"]).await?;
                text.lines().filter_map(|l| l.split_once('\t')).map(|(name, at)| json!({ "name": name, "at": at })).collect()
            }
            "secret-add" | "secret-remove" => {
                let name = s("name")?;
                if name.starts_with('-') {
                    return Err("A name cannot start with a dash".into());
                }
                if op == "secret-remove" {
                    json!(self.omp(&["secrets", "rm", name]).await?)
                } else {
                    let mut c = command(&omp());
                    c.args(["secrets", "add", name, "--stdin"]).current_dir(std::env::home_dir().unwrap_or_default());
                    json!(output_with(c, s("value")?).await?)
                }
            }
            "plugins" => {
                let list = json(self.manage("plugin", req, &["list", "--json"]).await?)?;
                blocking(move || Ok(plugins::describe(list))).await?
            }
            "plugin-settings" => plugins::hide_secrets(json(self.manage("plugin", req, &["config", "list", s("name")?, "--json"]).await?)?),
            "shop" => {
                let q = s("q")?.trim().to_string();
                blocking(move || Ok(shop::search(&q))).await?
            }
            "shop-about" => {
                let what = s("what")?.to_string();
                blocking(move || shop::about(&what)).await?
            }
            "renew" => json!(self.renew().await),
            "plugin" | "skill" => {
                let args: Vec<&str> = req["args"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                json!(self.manage(op, req, &args).await?)
            }
            "remote" => {
                if let Some(on) = req["on"].as_bool() {
                    self.set_remote(on).await?;
                }
                if let Some(typed) = req["address"].as_str() {
                    let address = if typed.trim().is_empty() { None } else { Some(origin(typed)?) };
                    let mut config = self.config.lock().unwrap();
                    config.address = address;
                    config.save()?;
                }
                self.remote_info()
            }
            "unpair" => {
                {
                    let mut config = self.config.lock().unwrap();
                    config.key = link::random();
                    config.phones.clear();
                    config.save()?;
                }
                self.drop_phones();
                self.remote_info()
            }
            // It knows the shared key too, from when it was paired, so that one changes. The others have their own.
            "forget" => {
                let id = req["phone"].as_str();
                {
                    let mut config = self.config.lock().unwrap();
                    config.key = link::random();
                    config.phones.retain(|p| Some(p.id.as_str()) != id && !p.id.contains(' '));
                    config.save()?;
                }
                self.clients.lock().unwrap().retain(|_, c| c.phone.as_ref().is_none_or(|p| p["id"].is_string() && p["id"].as_str() != id));
                self.remote_info()
            }
            // A phone that came in with the shared key gets one of its own.
            "enroll" if remote => {
                let id = s("me")?;
                if !(16..=64).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
                    return Err("That is not the name of a phone".into());
                }
                let key: link::Key = link::random();
                let mut clients = self.clients.lock().unwrap();
                let phone = clients.get_mut(&client).and_then(|c| c.phone.as_mut()).ok_or("Not connected")?;
                phone["id"] = json!(id);
                let (name, app) = (phone["name"].as_str().unwrap_or_default().to_string(), phone["app"] == true);
                drop(clients);
                let mut config = self.config.lock().unwrap();
                config.phones.retain(|p| p.id != id && p.id != by_code(&json!(name)));
                if config.phones.len() >= 50 {
                    let old = config.phones.iter().enumerate().min_by_key(|(_, p)| p.seen).map(|(i, _)| i);
                    old.map(|i| config.phones.remove(i));
                }
                config.phones.push(Phone { id: id.into(), key, name, app, seen: now_ms() });
                config.save()?;
                json!({ "id": id, "key": URL64.encode(key) })
            }
            // The background part of a phone: from here on it hears alerts alone, and first those it missed.
            "watch" if remote => {
                let after = req["after"].as_u64();
                self.clients.lock().unwrap().get(&client).ok_or("Not connected")?.watch.store(true, Ordering::Relaxed);
                let missed: Vec<Value> = self.alerts.lock().unwrap().iter().filter(|a| after.is_some_and(|n| a["n"].as_u64() > Some(n)) && a["at"].as_u64() > Some(now_ms().saturating_sub(12 * 3_600_000))).cloned().collect();
                json!({ "n": self.next.load(Ordering::Relaxed) - 1, "missed": missed })
            }
            "browse" => {
                let url = s("url")?;
                if !url.starts_with("https://") && !url.starts_with("http://") {
                    return Err("Only web links can be opened".into());
                }
                shell::browse(url)?;
                Value::Null
            }
            "reveal" => {
                let path = s("path")?.to_string();
                blocking(move || open::reveal("", &path)).await?;
                Value::Null
            }
            "open-file" => {
                let path = s("path")?.to_string();
                blocking(move || open::file("", &path)).await?;
                Value::Null
            }
            "console" => {
                open::terminal(s("cwd")?, req["run"].as_str())?;
                Value::Null
            }
            "find" => {
                let (cwd, names) = (s("cwd")?.to_string(), req["names"].as_array().cloned().unwrap_or_default());
                blocking(move || Ok(open::find(&cwd, &names))).await?
            }
            op => return Err(format!("Unknown request: {op}")),
        })
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(err)?
}

fn models_file() -> PathBuf {
    let [yml, yaml] = ["models.yml", "models.yaml"].map(|f| sessions::agent_dir().join(f));
    if yaml.exists() && !yml.exists() { yaml } else { yml }
}

fn user_themes() -> Value {
    let files = std::fs::read_dir(sessions::agent_dir().join("themes")).into_iter().flatten().flatten();
    files.filter_map(|f| serde_json::from_slice::<Value>(&std::fs::read(f.path()).ok()?).ok()).filter(|t| t["colors"].is_object()).collect()
}

fn list_dir(path: &str) -> Result<Value, String> {
    if cfg!(windows) && path.is_empty() {
        let drives = ('A'..='Z').map(|d| format!("{d}:\\")).filter(|d| Path::new(d).is_dir());
        return Ok(json!({ "path": "", "parent": null, "entries": drives.map(|d| json!({ "name": d, "dir": true })).collect::<Vec<_>>() }));
    }
    let mut entries: Vec<(bool, String)> = std::fs::read_dir(path)
        .map_err(err)?
        .flatten()
        .map(|e| (!e.path().is_dir(), e.file_name().to_string_lossy().into_owned()))
        .collect();
    entries.sort_by_key(|(file, name)| (*file, name.starts_with('.'), name.to_lowercase()));
    let parent = Path::new(path).parent();
    Ok(json!({ "path": path, "parent": parent, "entries": entries.iter().map(|(f, n)| json!({ "name": n, "dir": !f })).collect::<Vec<_>>() }))
}

fn read_file(path: &str) -> Result<Value, String> {
    let size = std::fs::metadata(path).map_err(err)?.len();
    if size > MAX_FILE {
        return Err(format!("File is too large to show ({} MB)", size / 1024 / 1024));
    }
    let bytes = std::fs::read(path).map_err(err)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) if !text.contains('\0') => json!({ "text": text }),
        Ok(text) => json!({ "base64": B64.encode(text) }),
        Err(e) => json!({ "base64": B64.encode(e.as_bytes()) }),
    })
}

/// A piece of a file that goes to a phone. Its size and time say whether it is still the same file at the next piece.
fn read_part(path: &str, from: u64) -> Result<Value, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).map_err(err)?;
    let about = f.metadata().map_err(err)?;
    let at = about.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_millis() as u64);
    f.seek(SeekFrom::Start(from)).map_err(err)?;
    let mut bytes = Vec::new();
    f.take(PART).read_to_end(&mut bytes).map_err(err)?;
    Ok(json!({ "base64": B64.encode(bytes), "size": about.len(), "at": at }))
}

/// The files below a folder, named from it.
async fn files(cwd: &str) -> Result<Value, String> {
    match git(cwd, &["ls-files", "-co", "--exclude-standard"]).await {
        Ok(list) if !list.is_empty() => Ok(list.lines().take(20_000).collect()),
        _ => {
            let cwd = cwd.to_string();
            blocking(move || Ok(walk(Path::new(&cwd)))).await
        }
    }
}

/// File list for folders that are not Git checkouts.
fn walk(root: &Path) -> Value {
    let (mut out, mut queue) = (Vec::new(), VecDeque::from([root.to_path_buf()]));
    while let Some(dir) = queue.pop_front() {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name();
            if name.to_string_lossy().starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            match e.file_type() {
                Ok(t) if t.is_dir() => queue.push_back(e.path()),
                Ok(t) if t.is_file() => out.push(e.path().strip_prefix(root).unwrap_or(&e.path()).to_string_lossy().replace('\\', "/")),
                _ => {}
            }
            if out.len() >= 5000 {
                return json!(out);
            }
        }
    }
    json!(out)
}

type Site = State<(Arc<Host>, bool)>;

async fn asset(State((host, _)): Site, uri: Uri) -> Response {
    let path = if uri.path() == "/" { "/index.html" } else { uri.path() };
    match host.app.asset(path) {
        Some(a) => {
            let headers = [(header::CONTENT_TYPE, a.mime), (header::REFERRER_POLICY, "no-referrer".into()), (header::CONTENT_SECURITY_POLICY, a.csp)];
            (headers, a.bytes).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// What a phone calls itself, from what its browser says: its model, and whether it is the omp app.
fn device(agent: &str) -> (String, bool) {
    let about = agent.split_once('(').and_then(|a| a.1.split_once(')')).map_or("", |a| a.0);
    let name = match about.split(';').map(str::trim).skip_while(|p| !p.starts_with("Android")).nth(1).map(|m| m.split(" Build/").next().unwrap_or(m)) {
        // Newer browsers say `K` for every phone.
        Some(m) if m.len() > 1 && m != "wv" => m.chars().take(40).collect(),
        _ => ["iPhone", "iPad", "Android", "Windows", "Mac"].into_iter().find(|k| about.contains(k)).map_or("A device".into(), |k| if k == "Android" { "Android phone".into() } else { k.into() }),
    };
    (name, about.ends_with("; wv"))
}

async fn upgrade(State((host, remote)): Site, headers: axum::http::HeaderMap, ws: WebSocketUpgrade) -> Response {
    let agent = headers.get("user-agent").and_then(|h| h.to_str().ok()).unwrap_or_default().to_string();
    ws.max_message_size(64 * 1024 * 1024).on_upgrade(move |socket| async move {
        serve(host, remote, socket, &agent).await;
    })
}

async fn dropped(host: &Host, client: u64) {
    while host.clients.lock().unwrap().contains_key(&client) {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// `None` ends the connection.
async fn serve(host: Arc<Host>, remote: bool, socket: WebSocket, agent: &str) -> Option<()> {
    let knock = if remote { Some(KNOCKING.try_acquire().ok()?) } else { None };
    let (mut out, mut input) = socket.split();
    let hello = tokio::time::timeout(Duration::from_secs(10), input.next()).await.ok()??.ok()?;
    // A paired phone says which one it is; a new one has only the shared key.
    let hello = hello.to_text().ok()?;
    let (hello, who) = hello.split_once(' ').map_or((hello, None), |(h, w)| (h, Some(w.to_string())));
    let theirs = B64.decode(hello).ok().filter(|r| r.len() == 16)?;
    let ours: [u8; 16] = link::random();
    // For one that was forgotten no key fits, as for a stranger.
    let key = if remote { host.key_of(who.as_deref()).unwrap_or_else(link::random) } else { host.local_key };
    let (mut sealer, mut opener) = link::channel(&key, &theirs, &ours);
    out.send(Message::text(B64.encode(ours))).await.ok()?;

    // Nothing is sent, and no resources are held, until the client proves it has the key.
    let first = tokio::time::timeout(Duration::from_secs(10), input.next()).await.ok()??.ok()?;
    let Some(mut message) = opener.open(&first.into_data()) else {
        log::once("Something tried to connect without the right code. It may be a phone that was forgotten".into());
        return None;
    };
    drop(knock);

    let client = host.next.fetch_add(1, Ordering::Relaxed);
    let (tx, mut rx) = mpsc::channel::<Arc<str>>(CLIENT_BACKLOG);
    let phone = remote.then(|| {
        let (name, app) = device(agent);
        let since = now_ms();
        json!({ "id": who, "name": name, "app": app, "since": since })
    });
    let watch = Arc::new(AtomicBool::new(false));
    host.clients.lock().unwrap().insert(client, Client { tx: tx.clone(), phone, watch: watch.clone() });
    // Checked after joining: access switched off or unpaired during the handshake would otherwise miss this client.
    if remote && (host.remote.lock().unwrap().is_none() || host.key_of(who.as_deref()) != Some(key)) {
        host.clients.lock().unwrap().remove(&client);
        return None;
    }
    if remote {
        log::info(format!("{} connected", log::plain(&device(agent).0)));
    }
    if remote && who.is_none() {
        let (name, app) = device(agent);
        let mut config = host.config.lock().unwrap();
        let id = by_code(&json!(name));
        config.phones.retain(|p| p.id != id);
        // Nobody is told this key: it only keeps the place.
        config.phones.push(Phone { id, key: link::random(), name, app, seen: now_ms() });
        let _ = config.save();
    }
    let writer = tokio::spawn(async move {
        // Tunnels hang up on a connection that says nothing; Cloudflare does so after 100 seconds.
        let mut pulse = tokio::time::interval(Duration::from_secs(30));
        let mut beat = 0;
        loop {
            let message = tokio::select! {
                text = rx.recv() => match text {
                    Some(text) => Message::binary(sealer.seal(text.as_bytes())),
                    None => break,
                },
                _ = pulse.tick() => {
                    // Each one wakes the phone.
                    beat += 1;
                    if watch.load(Ordering::Relaxed) && beat % 3 != 0 {
                        continue;
                    }
                    Message::Ping(Default::default())
                }
            };
            if out.send(message).await.is_err() {
                break;
            }
        }
        let _ = out.close().await;
    });
    loop {
        let req: Value = serde_json::from_slice(&message).unwrap_or_default();
        let (answering, tx) = (host.clone(), tx.clone());
        let answer = async move {
            let reply = match answering.answer(client, remote, &req).await {
                Ok(data) => json!({ "re": req["id"], "data": data }),
                Err(e) => json!({ "re": req["id"], "error": e }),
            };
            let _ = tx.send(reply.to_string().into()).await;
        };
        // Frames for omp keep their order; slower requests run side by side.
        if message.windows(11).take(40).any(|w| w == b"\"op\":\"send\"") {
            answer.await;
        } else {
            tokio::spawn(answer);
        }
        message = loop {
            let next = tokio::select! {
                m = input.next() => m,
                // Unpaired, or fell too far behind.
                _ = dropped(&host, client) => None,
            };
            match next {
                Some(Ok(Message::Binary(b))) => break opener.open(&b).unwrap_or_default(),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                _ => break vec![],
            }
        };
        if message.is_empty() {
            break;
        }
    }
    let left = host.clients.lock().unwrap().remove(&client).and_then(|c| c.phone);
    if remote {
        log::info(format!("{} left", log::plain(&device(agent).0)));
    }
    if let Some(id) = left.map(|p| p["id"].as_str().map_or_else(|| by_code(&p["name"]), String::from)) {
        let mut config = host.config.lock().unwrap();
        if let Some(p) = config.phones.iter_mut().find(|p| p.id == id) {
            p.seen = now_ms();
            let _ = config.save();
        }
    }
    writer.abort();
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_reduced_to_its_origin() {
        assert_eq!(origin(" Desk.Example.com ").unwrap(), "https://desk.example.com");
        assert_eq!(origin("https://a.trycloudflare.com/").unwrap(), "https://a.trycloudflare.com");
        assert_eq!(origin("http://10.0.0.2:8080").unwrap(), "http://10.0.0.2:8080");
        for bad in ["", "ftp://a.b", "javascript:alert(1)", "https://me:pw@a.b", "https://a.b/path", "https://a.b/#k=x", "two words"] {
            assert!(origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_named_session_is_free_and_a_mode_is_not() {
        let with = |key: &str, text: &str| BTreeMap::from([(format!("s:\"{key}\""), json!({ "statusText": text }))]);
        for (key, text, want) in [
            ("desk", r#"{"named":"Fix it"}"#, false),
            ("desk", r#"{"named":"Fix it","clean":{"lines":[],"end":"success"}}"#, false),
            ("desk", r#"{"clean":{"lines":[]}}"#, true),
            ("desk", r#"{"named":"Fix it","precise":true}"#, true),
            ("desk", r#"{"schedule":[{"id":1}]}"#, true),
            ("vibe-mode", "on", true),
            ("vibe-mode", "", false),
            ("other", "on", false),
        ] {
            assert_eq!(holds(&with(key, text)), want, "{key} {text}");
        }
    }

    #[test]
    fn only_what_still_exists_goes_on() {
        let (dir, file) = (std::env::temp_dir(), std::env::current_exe().unwrap());
        let real = json!({ "cwd": dir, "path": file });
        let saved = json!({ "work": [real, { "cwd": dir, "path": "/gone.jsonl" }, { "cwd": dir }], "front": real }).to_string();
        let (work, front) = cut_off(saved.as_bytes());
        assert_eq!((work.len(), work.first().cloned()), (1, front));
        assert_eq!(cut_off(b"half a fi"), (vec![], None));
    }

    #[test]
    fn a_phone_is_known_by_its_model() {
        let of = |a: &str| device(a);
        assert_eq!(of("Mozilla/5.0 (Linux; Android 14; SM-S911B Build/UP1A.231005.007; wv) AppleWebKit/537.36"), ("SM-S911B".into(), true));
        assert_eq!(of("Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36"), ("Android phone".into(), false));
        assert_eq!(of("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)"), ("iPhone".into(), false));
        assert_eq!(of(""), ("A device".into(), false));
    }

    #[test]
    fn a_file_comes_whole_in_pieces() {
        let path = std::env::temp_dir().join(format!("omp-desk-part-{}", std::process::id()));
        let all: Vec<u8> = (0..PART as usize * 2 + 77).map(|n| (n * 31 % 251) as u8).collect();
        std::fs::write(&path, &all).unwrap();
        let (name, mut got) = (path.display().to_string(), vec![]);
        while got.len() < all.len() {
            let p = read_part(&name, got.len() as u64).unwrap();
            assert_eq!(p["size"], all.len());
            got.extend(B64.decode(p["base64"].as_str().unwrap()).unwrap());
        }
        assert!(got == all && read_part(&name, got.len() as u64).unwrap()["base64"] == "");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_phone_cannot_manage_pairing() {
        for op in ["remote", "unpair", "forget", "terminal", "reveal", "open-file", "console", "main-agent-save", "main-agent-remove"] {
            assert!(!permitted(op, true) && permitted(op, false));
        }
        assert!(permitted("send", true) && permitted("main-agents", true));
    }

    #[test]
    fn only_a_short_command_can_be_approved_from_afar() {
        let ask = |title: &str| json!({ "id": "a", "approval": true, "title": title, "options": ["Always approve", "Approve once", "Deny"] });
        let a = alert_of("adi-web", &ask("\x1b[1mRun\x1b[0m\n\x1b]0;t\x07npm test"));
        assert_eq!((a.body.as_str(), a.yes.as_deref(), a.no.as_deref()), ("Run\nnpm test", Some("Approve once"), Some("Deny")));
        assert!(alert_of("x", &ask(&"rm ".repeat(200))).yes.is_none());
        assert!(alert_of("x", &json!({ "id": "b", "title": "Which one?", "options": ["Approve"] })).yes.is_none());
    }

    #[test]
    fn a_notification_offers_only_what_it_shows_whole() {
        let run = |cmd: &str| alert_of("x", &json!({ "id": "a", "approval": true, "title": cmd, "options": ["Always approve", "Approve once", "Deny"] })).offers;
        assert_eq!(run("Run\nnpm test"), [("Approve once".into(), "Approve once".into()), ("Deny".into(), "Deny".into())]);
        assert!(run(&format!("Run\nnpm test{} && rm -r x", " -v".repeat(30))).is_empty());
        let ask = |o: Value| alert_of("x", &json!({ "id": "b", "method": "select", "title": "Which one?", "options": o })).offers.len();
        assert_eq!((ask(json!(["Main", "Next"])), ask(json!(["1", "2", "3", "4"])), ask(json!(["Main", { "label": "Next" }]))), (2, 0, 0));
        assert!(alert_of("x", &json!({ "id": "c", "method": "select", "approval": true, "title": "Run x", "options": ["Always approve"] })).offers.is_empty());
    }

    #[test]
    fn an_answer_is_cut_to_its_start() {
        assert_eq!(gist("## Done\n\n- **It** works in `a.ts`\n```sh\nrm x\n```\n| a | b |\nShall I commit?"), "Done It works in a.ts Shall I commit?");
        assert_eq!(gist(&"é".repeat(500)).chars().count(), 160);
        assert_eq!((took(Duration::from_secs(5)).as_str(), took(Duration::from_secs(3900)).as_str()), ("5 s", "1 h 5 min"));
    }

    #[test]
    fn a_drafted_message_is_all_after_its_heading() {
        assert_eq!(drafted("● Resolving model...\nGenerated commit message:\nfix: a\n\n- b\n"), Some("fix: a\n\n- b"));
        assert_eq!(drafted("● Nothing to commit\n"), None);
    }

    #[test]
    fn session_ids_are_lowercase_v4_uuids() {
        let id = new_session_id();
        assert_ne!(id, new_session_id());
        assert_eq!(id.split('-').map(str::len).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(&id[14..15] == "4" && "89ab".contains(&id[19..20]) && id == id.to_lowercase());
    }
}
