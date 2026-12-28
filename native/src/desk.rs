//! Everything the interface knows, and the few functions that change it. The twin of `src/store.ts`.
//! The state sits behind one lock: the window holds it while it draws, work in the background takes it for a moment.
use crate::{
    convo::{Convo, Kind, Level, Named, now_ms, s},
    host::Host,
    prefs::Prefs,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    future::Future,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};

type Reply = Result<Value, String>;

#[derive(Deserialize, Clone, Debug)]
pub struct Tab {
    pub id: String,
    pub cwd: String,
    pub path: Option<String>,
    #[serde(default)]
    pub service: bool,
    pub ready: bool,
    pub busy: bool,
    pub title: Option<String>,
    pub asks: Vec<Value>,
    pub chrome: Vec<Value>,
}
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Session {
    pub path: String,
    pub id: String,
    pub cwd: String,
    pub title: Option<String>,
    #[serde(default)]
    pub first: String,
    #[serde(default)]
    pub modified: f64,
    #[serde(default)]
    pub size: f64,
    /// An older version of another one here, or an agent's own.
    #[serde(default)]
    pub hidden: bool,
    /// What you left behind by going back in it, newest first.
    #[serde(default)]
    pub versions: Vec<Version>,
}
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Version {
    pub path: String,
    pub id: String,
    pub last: f64,
    pub said: String,
}
impl Session {
    /// Whether it is on a list of ids, the pinned or the hidden, now or as an earlier version.
    pub fn among(&self, ids: &[String]) -> bool {
        ids.contains(&self.id) || self.versions.iter().any(|v| ids.contains(&v.id))
    }
}
#[derive(Clone, Debug)]
pub struct Image {
    pub data: String,
    pub mime: String,
}
/// Something that goes along with a message: a file or folder by its path, a link, or pasted text.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub kind: &'static str,
    pub name: String,
    pub text: String,
}
#[derive(Clone, Debug, Default)]
pub struct Said {
    pub role: String,
    pub turn: i64,
    pub text: String,
}
/// The spoken conversation, while there is one.
#[derive(Clone, Debug, Default)]
pub struct Live {
    pub phase: String,
    pub input: f32,
    pub output: f32,
    pub said: Vec<Said>,
}

/// One open conversation. It may be only a saved file (`tab` unset) until something needs omp itself.
#[derive(Default)]
pub struct View {
    pub id: String,
    pub cwd: String,
    pub path: Option<String>,
    pub tab: Option<String>,
    pub convo: Convo,
    pub starting: bool,
    pub loading: bool,
    pub more: bool,
    pub leaf: Option<String>,
    /// omp's `get_state` reply.
    pub st: Value,
    pub stats: Value,
    pub commands: Vec<Value>,
    pub agents: Named,
    pub todos: Vec<Value>,
    pub queue: Value,
    pub asks: Vec<Value>,
    pub status: BTreeMap<String, String>,
    pub widgets: BTreeMap<String, Vec<String>>,
    pub btw: Vec<Value>,
    /// Waiting in the message box; they stay while you look at something else.
    pub images: Vec<Image>,
    pub extras: Vec<Extra>,
    /// Prompts handed to omp that it has not echoed yet.
    pub sending: Vec<String>,
    pub activity: String,
    pub since: f64,
    pub live: Option<Live>,
    pub git: Value,
    /// One start at a time.
    gate: Arc<tokio::sync::Mutex<()>>,
    /// One message at a time goes to omp.
    turn: Arc<tokio::sync::Mutex<()>>,
    looks: u64,
}
impl View {
    pub fn busy(&self) -> bool {
        self.starting || !self.sending.is_empty() || self.st["isStreaming"] == true || self.st["isCompacting"] == true
    }
    pub fn vibe(&self) -> bool {
        self.status.get(VIBE).is_some_and(|s| !s.is_empty())
    }
    /// What else `desk.ts` tells: precise mode, the pause, prompts for later, and runs of /omfg and /cleanse.
    pub fn told(&self) -> Value {
        self.status.get(DESK).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
    }
    fn act(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.activity.is_empty() || text.is_empty() {
            self.since = now_ms();
        }
        self.activity = text;
    }
}

/// omp says so through `src-tauri/src/desk.ts`, which adds the mode for the app.
pub const VIBE: &str = "vibe-mode";
pub const DESK: &str = "desk";
/// The omp behind the settings page: it signs in and out, holds no conversation and is never listed.
pub const SERVICE: &str = "service";
const PAGE: u64 = 120;

/// How strong a model a worker has that omp directs in vibe mode.
pub fn tier(agent: &Value) -> Option<&str> {
    let d = agent["description"].as_str()?.strip_prefix("vibe ")?.strip_suffix(" session")?;
    matches!(d, "fast" | "good").then_some(d)
}

pub struct Toast {
    pub id: u64,
    pub level: Level,
    pub text: String,
    pub until: Instant,
    /// What a click on it opens, if anything.
    pub to: &'static str,
}
/// While a command runs from its own dialog, its output is shown there and not in the conversation.
pub struct Capture {
    pub view: String,
    pub lines: Vec<String>,
    pub running: bool,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Join {
    Replace,
    Before,
    After,
}

#[derive(Default)]
pub struct Desk {
    pub home: String,
    pub sep: String,
    /// What opens folders on the computer, by name.
    pub explorer: String,
    pub omp: String,
    pub themes: Vec<Value>,
    pub tabs: Vec<Tab>,
    pub sessions: Vec<Session>,
    pub sessions_loaded: bool,
    pub views: Vec<View>,
    pub current: String,
    pub settings: Value,
    pub models: Vec<Value>,
    pub usage: Value,
    pub prefs: Prefs,
    pub toasts: Vec<Toast>,
    pub capture: Option<Capture>,
    /// Text for the composer. It replaces what is there unless told which side of it to join.
    pub editor: Option<(String, String, Join)>,
    /// A line from the start screen that opens a view in its new session.
    pub typed: Option<(String, String)>,
    /// The pictures that belong to that text.
    pub returned: Vec<Image>,
    /// What was dictated so far, for the composer that asked.
    pub dictated: Option<(String, bool)>,
    waiting: HashMap<String, Vec<oneshot::Sender<Result<(), String>>>>,
    count: u64,
    sessions_look: u64,
}

/// omp may start a title with a Nerd Font icon, which only a patched terminal font can draw.
pub fn readable(title: &str) -> String {
    title.chars().filter(|c| !matches!(*c as u32, 0xE000..=0xF8FF | 0xF0000..=0x10FFFD)).collect::<String>().trim().into()
}
pub fn name_of(path: &str) -> &str {
    path.split(['/', '\\']).rfind(|p| !p.is_empty()).unwrap_or(path)
}
/// Windows writes the same folder in several ways.
pub fn same(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

impl Desk {
    pub fn view(&self, id: &str) -> Option<&View> {
        self.views.iter().find(|v| v.id == id)
    }
    pub fn view_mut(&mut self, id: &str) -> Option<&mut View> {
        self.views.iter_mut().find(|v| v.id == id)
    }
    pub fn now(&self) -> Option<&View> {
        self.view(&self.current)
    }
    pub fn tab(&self, id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }
    pub fn toast(&mut self, text: impl Into<String>, level: Level) {
        let text = text.into();
        // Said once is enough, when two things fail for one reason.
        self.toasts.retain(|t| t.text != text);
        self.count += 1;
        let stay = if level == Level::Error { 8 } else { 4 };
        self.toasts.push(Toast { id: self.count, level, text, until: Instant::now() + Duration::from_secs(stay), to: "" });
        let extra = self.toasts.len().saturating_sub(4);
        self.toasts.drain(..extra);
    }
    fn drop_view(&mut self, id: &str) {
        self.views.retain(|v| v.id != id);
        if self.current == id {
            self.current = self.views.iter().rfind(|v| v.id != SERVICE).map(|v| v.id.clone()).unwrap_or_default();
        }
    }
    pub fn title(&self, v: &View) -> String {
        let named = readable(v.st["sessionName"].as_str().unwrap_or_default());
        if !named.is_empty() {
            return named;
        }
        if let Some(t) = self.sessions.iter().find(|x| Some(&x.path) == v.path.as_ref()).map(session_title).filter(|t| t != UNTITLED) {
            return t;
        }
        let said = v.convo.items.iter().find_map(|i| if let Kind::User(b) = &i.kind { b.iter().find_map(|b| if let crate::convo::Block::Text(t) = b { Some(t.clone()) } else { None }) } else { None });
        said.or(v.sending.first().cloned()).unwrap_or_else(|| "New session".into())
    }
    /// Folders with sessions in them, latest first.
    pub fn recent_folders(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        self.sessions.iter().filter(|x| seen.insert(same(&x.cwd))).map(|x| x.cwd.clone()).collect()
    }
    pub fn short(&self, path: &str) -> String {
        match path.strip_prefix(&self.home) {
            Some(rest) if !self.home.is_empty() => format!("~{rest}").replace('\\', "/"),
            _ => path.replace('\\', "/"),
        }
    }

    fn on_tabs(&mut self, list: &Value) {
        let before = std::mem::replace(&mut self.tabs, serde_json::from_value(list.clone()).unwrap_or_default());
        for t in &self.tabs {
            if let Some(v) = self.views.iter_mut().find(|v| v.tab.as_ref() == Some(&t.id)) {
                // Only this side knows about links to open; the host's list never has them.
                v.asks.retain(|a| a["method"] == "open_url");
                v.asks.extend(t.asks.iter().cloned());
                if t.path.is_some() {
                    v.path = t.path.clone();
                }
            }
            if t.ready {
                for w in self.waiting.remove(&t.id).unwrap_or_default() {
                    let _ = w.send(Ok(()));
                }
            }
        }
        for v in &mut self.views {
            // A tab that no list has named yet is still on its way, not gone.
            if v.tab.as_ref().is_some_and(|id| before.iter().any(|t| t.id == *id) && !self.tabs.iter().any(|t| t.id == *id)) {
                (v.tab, v.starting, v.activity) = (None, false, String::new());
                v.asks.clear();
                v.sending.clear();
                v.st["isStreaming"] = false.into();
                v.convo.cut_off();
            }
        }
    }
    /// Every file of the conversation this one belongs to.
    pub fn family(&self, path: &str) -> Vec<String> {
        match self.sessions.iter().find(|s| s.path == path || s.versions.iter().any(|v| v.path == path)) {
            Some(s) => std::iter::once(&s.path).chain(s.versions.iter().map(|v| &v.path)).cloned().collect(),
            None => vec![path.into()],
        }
    }

    /// Test builds: puts the open conversation into a state omp would have to be running for.
    #[cfg(debug_assertions)]
    pub fn pretend(&mut self, p: &Value) {
        for (k, m) in [("settings", &mut self.settings), ("usage", &mut self.usage)] {
            if !p[k].is_null() { *m = p[k].clone() }
        }
        if let Some(m) = p["models"].as_array() { self.models = m.clone() }
        if !p["prefs"].is_null() {
            let mut now = serde_json::to_value(&self.prefs).expect("plain settings");
            p["prefs"].as_object().into_iter().flatten().for_each(|(k, v)| now[k] = v.clone());
            self.prefs = serde_json::from_value(now).expect("known settings");
        }
        for f in list(&p["tabs"]) { self.tabs.push(serde_json::from_value(f).expect("a tab")) }
        let id = self.current.clone();
        for f in list(&p["ui"]) { self.on_ui(&id, &f) }
        let Some(v) = self.view_mut(&id) else { return };
        if !p["tab"].is_null() { v.tab = p["tab"].as_str().map(String::from) }
        for (k, m) in [("st", &mut v.st), ("stats", &mut v.stats), ("queue", &mut v.queue), ("git", &mut v.git)] {
            if !p[k].is_null() { *m = p[k].clone() }
        }
        if let Some(l) = p["asks"].as_array() { v.asks = l.clone() }
        if let Some(l) = p["todos"].as_array() { v.todos = l.clone() }
        if let Some(l) = p["commands"].as_array() { v.commands = l.clone() }
        if let Some(l) = p["agents"].as_object() { v.agents = l.clone() }
        for f in list(&p["frames"]) { v.convo.apply(&f) }
        if let Some(t) = p["activity"].as_str() { v.act(t) }
    }

    fn on_ui(&mut self, id: &str, f: &Value) {
        let key = |k: &str| s(&f[k]);
        if f["method"] == "notify" && id != SERVICE {
            return self.toast(key("message"), Level::of(&key("notifyType")));
        }
        if f["method"] == "set_editor_text" {
            self.editor = Some((id.into(), key("text"), Join::Replace));
            return;
        }
        let Some(v) = self.view_mut(id) else { return };
        match f["method"].as_str().unwrap_or_default() {
            "notify" => v.act(key("message")),
            "setStatus" => {
                let (k, text) = (key("statusKey"), key("statusText"));
                // Leaving vibe mode ends its workers.
                if k == VIBE && text.is_empty() {
                    v.agents.retain(|_, a| tier(a).is_none());
                }
                if text.is_empty() { v.status.remove(&k) } else { v.status.insert(k, text) };
            }
            "setWidget" => {
                let lines: Vec<String> = f["widgetLines"].as_array().into_iter().flatten().map(s).collect();
                if lines.is_empty() { v.widgets.remove(&key("widgetKey")) } else { v.widgets.insert(key("widgetKey"), lines) };
            }
            "open_url" => {
                v.asks.retain(|a| a["id"] != f["id"]);
                v.asks.push(f.clone());
            }
            "cancel" => v.asks.retain(|a| a["id"] != f["targetId"]),
            "setTitle" => {}
            _ if v.asks.iter().any(|a| a["id"] == f["id"]) => {}
            _ => v.asks.push(f.clone()),
        }
    }

    /// What a live frame changes. What has to be asked of omp because of it comes back.
    fn on_frame(&mut self, tab: &str, f: &Value) -> (String, Vec<Look>) {
        let Some(id) = self.views.iter().find(|v| v.tab.as_deref() == Some(tab)).map(|v| v.id.clone()) else { return (String::new(), vec![]) };
        let kind = f["type"].as_str().unwrap_or_default();
        if kind == "command_output"
            && let Some(c) = self.capture.as_mut().filter(|c| c.running && c.view == id)
        {
            c.lines.push(s(&f["text"]));
            return (id, vec![]);
        }
        if kind == "extension_ui_request" {
            self.on_ui(&id, f);
            // omp has just named the session.
            let named = f["statusKey"] == DESK && f["statusText"].as_str().is_some_and(|t| t.contains("\"named\""));
            return (id, if named { vec![Look::State] } else { vec![] });
        }
        let failed = f["error"].as_str().filter(|_| matches!(kind, "live_end" | "dictation_end")).map(String::from);
        if let Some(e) = failed {
            self.toast(e, Level::Error);
        }
        if matches!(kind, "dictation_transcript" | "dictation_end") {
            self.dictated = Some((s(&f["text"]), kind == "dictation_end"));
        }
        let v = self.view_mut(&id).expect("found above");
        v.convo.apply(f);
        match kind {
            "agent_start" | "turn_start" => v.act("Thinking"),
            "tool_execution_start" => v.act(f["intent"].as_str().filter(|i| !i.is_empty()).map_or_else(|| format!("Running {}", s(&f["toolName"])), String::from)),
            "auto_compaction_start" | "manual_compaction_start" => v.act("Compacting context"),
            "auto_retry_start" => v.act("Waiting to retry"),
            "advisor_catchup_start" => v.act("Waiting for the advisor"),
            _ => {}
        }
        let mut looks = vec![];
        match kind {
            "agent_start" => v.st["isStreaming"] = true.into(),
            "message_start" => match f["message"]["role"].as_str() {
                Some("user") if !v.sending.is_empty() => drop(v.sending.remove(0)),
                Some("assistant") => v.act("Writing"),
                _ => {}
            },
            "agent_end" => {
                v.act(if f["awaitingAsyncWork"] == true { "Waiting for background work" } else { "" });
                v.st["isStreaming"] = false.into();
                looks = vec![Look::State, Look::Git];
            }
            "prompt_result" => {
                v.sending.clear();
                if f["status"] == "error" && f["error"].is_object() && f["agentInvoked"] != true {
                    v.convo.note(Level::Error, s(&f["error"]["message"]), "");
                }
                looks = vec![Look::State];
            }
            "session_settled" => looks = vec![Look::State, Look::Sessions],
            "turn_end" | "model_changed" | "thinking_level_changed" | "config_update" | "session_info_update" | "manual_compaction_end" | "auto_compaction_end" => looks = vec![Look::State],
            "queue_update" => v.queue = json!({ "steering": f["steering"], "followUp": f["followUp"], "liveSteered": f["liveSteered"] }),
            "todo_updated" => v.todos = list(&f["phases"]),
            "todo_auto_clear" => v.todos.clear(),
            "tool_execution_end" => {
                let details = &f["result"]["details"];
                match f["toolName"].as_str().unwrap_or_default() {
                    "vibe_kill" => drop(details["killed"]["id"].as_str().and_then(|k| v.agents.shift_remove(k))),
                    "todo" if details["phases"].is_array() => v.todos = list(&details["phases"]),
                    "edit" | "write" | "bash" | "ast_edit" => looks = vec![Look::Git],
                    _ => {}
                }
            }
            "goal_updated" => v.st["goal"] = f["state"].clone(),
            "loop_updated" => v.st["loop"] = f["loop"].clone(),
            "available_commands_update" => v.commands = list(&f["commands"]),
            "subagent_lifecycle" | "subagent_progress" => {
                let p = &f["payload"];
                if let Some(key) = p["id"].as_str().or(p["progress"]["id"].as_str()) {
                    let a = v.agents.entry(key).or_insert_with(|| json!({}));
                    for (k, x) in p.as_object().into_iter().flatten() {
                        a[k] = x.clone();
                    }
                    a["id"] = key.into();
                    a["status"] = if p["status"].is_null() { p["progress"]["status"].clone() } else { p["status"].clone() };
                }
            }
            "btw_record" => {
                v.btw.retain(|r| r["id"] != f["record"]["id"]);
                v.btw.push(f["record"].clone());
            }
            "btw_delta" => {
                if let Some(r) = v.btw.iter_mut().find(|r| r["id"] == f["recordId"]) {
                    let turn = if r["followUps"].as_array().is_some_and(|l| !l.is_empty()) { r["followUps"].as_array_mut().and_then(|l| l.last_mut()).expect("not empty") } else { r };
                    turn["answer"] = format!("{}{}", s(&turn["answer"]), s(&f["delta"])).into();
                }
            }
            "live_phase" => v.live.get_or_insert_default().phase = s(&f["phase"]),
            "live_levels" => {
                if let Some(l) = &mut v.live {
                    (l.input, l.output) = (f["input"].as_f64().unwrap_or_default() as f32, f["output"].as_f64().unwrap_or_default() as f32);
                }
            }
            "live_transcript" => {
                if let Some(l) = &mut v.live {
                    let (role, turn) = (s(&f["role"]), f["turn"].as_i64().unwrap_or_default());
                    l.said.retain(|x| x.role != role || x.turn != turn);
                    let extra = l.said.len().saturating_sub(3);
                    l.said.drain(..extra);
                    l.said.push(Said { role, turn, text: s(&f["text"]) });
                }
            }
            "live_end" => v.live = None,
            _ => {}
        }
        (id, looks)
    }
}
const UNTITLED: &str = "Untitled";
pub fn session_title(x: &Session) -> String {
    let t = x.title.as_deref().map(readable).filter(|t| !t.is_empty());
    t.or_else(|| Some(x.first.clone()).filter(|f| !f.is_empty())).unwrap_or_else(|| UNTITLED.into())
}
fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
/// What omp or the disk is asked after a frame.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Look {
    State,
    Git,
    Sessions,
}

/// The way from anywhere in the app to the state, the host and omp.
#[derive(Clone)]
pub struct Hand {
    pub desk: Arc<Mutex<Desk>>,
    pub host: Arc<Host>,
    client: u64,
    replies: Arc<Mutex<HashMap<String, (String, oneshot::Sender<Reply>)>>>,
    rt: tokio::runtime::Handle,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Hand {
    /// Joins the host and keeps the state level with it.
    pub fn new(host: Arc<Host>, rt: tokio::runtime::Handle, prefs: Prefs, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let (client, events) = host.join();
        let desk = Desk { prefs, sep: std::path::MAIN_SEPARATOR_STR.into(), ..Desk::default() };
        let hand = Self { desk: Arc::new(Mutex::new(desk)), host, client, replies: Default::default(), rt, wake: Arc::new(wake) };
        hand.rt.spawn(hand.clone().listen(events));
        hand.run(hand.clone().hello());
        hand
    }
    /// Runs a user action; a failure becomes a toast instead of vanishing.
    pub fn run<T: Send + 'static>(&self, f: impl Future<Output = Result<T, String>> + Send + 'static) {
        let h = self.clone();
        self.rt.spawn(async move {
            if let Err(e) = f.await {
                h.with(|d| d.toast(e, Level::Error));
            }
        });
    }
    /// Changes the state, never from the window itself, which already holds it.
    pub fn item(&self, view: &str, key: &str) -> Option<crate::convo::Item> {
        self.with(|d| d.view_mut(view)?.convo.items.iter().find(|i| i.key == key).cloned())
    }
    pub fn path(&self, view: &str) -> Option<String> {
        self.with(|d| d.view_mut(view)?.path.clone())
    }
    pub fn with<R>(&self, f: impl FnOnce(&mut Desk) -> R) -> R {
        let r = f(&mut self.desk.lock().unwrap());
        (self.wake)();
        r
    }
    fn set(&self, id: &str, f: impl FnOnce(&mut View)) {
        self.with(|d| d.view_mut(id).map(f));
    }
    fn get<R>(&self, id: &str, f: impl FnOnce(&View) -> R) -> Result<R, String> {
        self.desk.lock().unwrap().view(id).map(f).ok_or_else(|| "This session is closed".into())
    }

    pub async fn ask(&self, op: &str, mut args: Value) -> Reply {
        args["op"] = op.into();
        self.host.answer(self.client, false, &args).await
    }
    pub async fn rpc(&self, id: &str, kind: &str, args: Value) -> Reply {
        self.rpc_in_turn(id, kind, args, ()).await
    }
    /// Lets go of `turn` as soon as omp has the command, not when it has answered.
    async fn rpc_in_turn<T>(&self, id: &str, kind: &str, mut args: Value, turn: T) -> Reply {
        let tab = self.get(id, |v| v.tab.clone())?.ok_or("This session is not running")?;
        let key = format!("r{}", self.with(|d| (d.count += 1, d.count).1));
        let (ok, answer) = oneshot::channel();
        self.replies.lock().unwrap().insert(key.clone(), (tab.clone(), ok));
        (args["id"], args["type"]) = (key.clone().into(), kind.into());
        if let Err(e) = self.ask("send", json!({ "tab": tab, "frame": args })).await {
            self.replies.lock().unwrap().remove(&key);
            return Err(e);
        }
        drop(turn);
        answer.await.unwrap_or_else(|_| Err("omp stopped".into()))
    }

    pub async fn hello(self) -> Result<(), String> {
        let hello = self.ask("hello", json!({})).await?;
        self.with(|d| {
            (d.home, d.omp) = (s(&hello["home"]), s(&hello["omp"]));
            d.explorer = hello["explorer"].as_str().unwrap_or("the file manager").into();
            d.themes = list(&hello["themes"]);
            d.on_tabs(&hello["tabs"]);
        });
        self.load_sessions().await?;
        // The setup gets omp and then says hello again.
        if crate::host::omp_at().is_none() {
            return Ok(());
        }
        let settings = self.ask("settings", json!({})).await?;
        self.with(|d| d.settings = settings);
        let models = self.ask("models", json!({})).await?;
        self.with(|d| d.models = list(&models));
        Ok(())
    }
    pub async fn load_sessions(&self) -> Result<(), String> {
        let all = self.ask("sessions", json!({})).await?;
        let all: Vec<Session> = serde_json::from_value(all).map_err(|e| e.to_string())?;
        self.with(|d| (d.sessions, d.sessions_loaded) = (all, true));
        Ok(())
    }

    async fn listen(self, mut events: mpsc::Receiver<Arc<str>>) {
        while let Some(text) = events.recv().await {
            let Ok(e) = serde_json::from_str::<Value>(&text) else { continue };
            let tab = e["tab"].as_str().unwrap_or_default();
            match e["ev"].as_str().unwrap_or_default() {
                "frame" if e["frame"]["type"] == "response" => {
                    let f = &e["frame"];
                    let key = f["id"].as_str().unwrap_or_default().rsplit(':').next().unwrap_or_default();
                    if let Some((_, w)) = self.replies.lock().unwrap().remove(key) {
                        let failed = || f["error"].as_str().or(f["error"]["message"].as_str()).unwrap_or("omp could not do this").to_string();
                        let _ = w.send(if f["success"] == true { Ok(f["data"].clone()) } else { Err(failed()) });
                    }
                }
                "frame" => {
                    let (id, looks) = self.with(|d| d.on_frame(tab, &e["frame"]));
                    looks.into_iter().for_each(|l| self.look(&id, l));
                }
                "tabs" => {
                    self.with(|d| d.on_tabs(&e["tabs"]));
                    self.look("", Look::Sessions);
                }
                "deleted" => {
                    self.with(|d| {
                        if let Some(id) = d.views.iter().find(|v| v.path.as_deref() == e["path"].as_str()).map(|v| v.id.clone()) {
                            d.drop_view(&id);
                        }
                    });
                    self.look("", Look::Sessions);
                }
                "answered" => self.with(|d| {
                    if let Some(v) = d.views.iter_mut().find(|v| v.tab.as_deref() == Some(tab)) {
                        v.asks.retain(|a| a["id"] != e["id"]);
                    }
                }),
                // What it was asked has no answer any more; dropping the way back says so.
                "exit" => {
                    self.replies.lock().unwrap().retain(|_, (of, _)| of != tab);
                    self.with(|d| {
                    let detail = e["detail"].as_str().filter(|t| !t.is_empty()).map(String::from);
                    let why = detail.unwrap_or_else(|| format!("omp stopped (code {})", e["code"]));
                    for w in d.waiting.remove(tab).unwrap_or_default() {
                        let _ = w.send(Err(why.clone()));
                    }
                    if e["unexpected"] == true
                        && let Some(v) = d.views.iter_mut().find(|v| v.tab.as_deref() == Some(tab))
                    {
                        v.convo.note(Level::Error, why, "omp stopped");
                    }
                    })
                }
                _ => {}
            }
        }
        self.with(|d| d.toast("The app lost touch with its own engine. Close it and open it again.", Level::Error));
    }
    /// Asks again a moment later; of several wishes in a row only the last is carried out.
    fn look(&self, id: &str, what: Look) {
        if what == Look::Git {
            let (h, id) = (self.clone(), id.to_string());
            return drop(self.rt.spawn(async move { h.refresh_git(&id).await }));
        }
        let sessions = what == Look::Sessions;
        let mine = self.with(|d| {
            let n = if sessions { Some(&mut d.sessions_look) } else { d.view_mut(id).map(|v| &mut v.looks) };
            n.map(|n| (*n += 1, *n).1)
        });
        let (h, id) = (self.clone(), id.to_string());
        self.rt.spawn(async move {
            tokio::time::sleep(Duration::from_millis(if sessions { 600 } else { 120 })).await;
            let latest = { let d = h.desk.lock().unwrap(); if sessions { Some(d.sessions_look) } else { d.view(&id).map(|v| v.looks) } };
            if latest == mine {
                // It is asked again after the next change; one failure is nothing to report.
                let _ = if sessions { h.load_sessions().await } else { h.load_state(&id).await };
            }
        });
    }
    async fn load_state(&self, id: &str) -> Result<(), String> {
        let (st, stats) = tokio::try_join!(self.rpc(id, "get_state", json!({})), self.rpc(id, "get_session_stats", json!({})))?;
        self.set(id, |v| {
            (v.todos, v.queue, v.stats) = (list(&st["todoPhases"]), st["queuedMessages"].clone(), stats);
            if let Some(p) = st["sessionFile"].as_str() {
                v.path = Some(p.into());
            }
            if st["isStreaming"] != true && st["hasPendingAsyncWork"] != true {
                v.act("");
            }
            v.st = st;
        });
        Ok(())
    }
    pub async fn refresh_git(&self, id: &str) {
        let Ok(cwd) = self.get(id, |v| v.cwd.clone()) else { return };
        let git = self.ask("git", json!({ "cwd": cwd })).await.unwrap_or_default();
        self.set(id, |v| v.git = git);
    }

    // ---- conversations ----

    /// Shows a saved session at once from its file. omp starts later, on first use. The window calls this while it draws.
    pub fn open_session(&self, d: &mut Desk, path: Option<&str>, cwd: &str, tab: Option<&str>) {
        if let Some(v) = d.views.iter().find(|v| (tab.is_some() && v.tab.as_deref() == tab) || (path.is_some() && v.path.as_deref() == path)) {
            d.current = v.id.clone();
            return;
        }
        let tab = tab.map(String::from).or_else(|| d.tabs.iter().find(|t| t.path.is_some() && t.path.as_deref() == path).map(|t| t.id.clone()));
        let id = blank(d, cwd, path, tab.clone());
        let h = self.clone();
        self.run(async move {
            h.look(&id, Look::Git);
            if tab.is_some() { h.sync(&id).await } else { h.load_entries(&id).await }
        });
    }
    pub fn new_session(&self, d: &mut Desk, cwd: &str) -> String {
        let id = blank(d, cwd, None, None);
        let (h, made) = (self.clone(), id.clone());
        self.run(async move {
            h.look(&made, Look::Git);
            h.ensure(&made).await
        });
        id
    }
    pub async fn load_entries(&self, id: &str) -> Result<(), String> {
        let (path, tab) = self.get(id, |v| (v.path.clone(), v.tab.is_some()))?;
        let Some(path) = path else { return Ok(()) };
        self.set(id, |v| v.loading = true);
        let read = async {
            let mut r = self.ask("read", json!({ "path": path, "limit": PAGE })).await?;
            // omp may stand on another branch than the newest entry in the file.
            if tab && r["leaf"].is_string() {
                let at = self.rpc(id, "get_entries", json!({ "since": r["leaf"] })).await?["leafId"].take();
                if at.is_string() && at != r["leaf"] {
                    r = self.ask("read", json!({ "path": path, "leaf": at, "limit": PAGE })).await?;
                }
            }
            Ok::<_, String>(r)
        };
        let got = read.await;
        self.set(id, |v| v.loading = false);
        match got {
            Ok(r) => self.set(id, |v| {
                v.convo.renew(Convo::from_entries(&r["entries"]));
                (v.more, v.leaf) = (r["more"] == true, r["leaf"].as_str().map(String::from));
            }),
            // A new session has no file until its first message.
            Err(e) if !tab => return Err(e),
            Err(_) => {}
        }
        Ok(())
    }
    pub async fn load_older(&self, id: &str) -> Result<(), String> {
        let ask = self.with(|d| {
            let v = d.view_mut(id)?;
            let first = v.convo.items.iter().find_map(|i| i.entry.clone())?;
            if !v.more || v.loading {
                return None;
            }
            v.loading = true;
            Some(json!({ "path": v.path, "leaf": v.leaf, "before": first, "limit": PAGE }))
        });
        let Some(ask) = ask else { return Ok(()) };
        let r = self.ask("read", ask).await;
        self.set(id, |v| v.loading = false);
        let r = r?;
        self.set(id, |v| {
            let older = Convo::from_entries(&r["entries"]);
            v.convo.items.splice(0..0, older.items);
            for (k, t) in older.tools {
                v.convo.tools.entry(k).or_insert(t);
            }
            v.more = r["more"] == true && r["entries"].as_array().is_some_and(|l| !l.is_empty());
        });
        Ok(())
    }

    /// Brings a view level with a running omp process.
    async fn sync(&self, id: &str) -> Result<(), String> {
        let wait = self.with(|d| {
            let tab = d.view(id)?.tab.clone()?;
            // omp's list may come a moment after the answer that opened it.
            let ready = d.tab(&tab).is_some_and(|t| t.ready);
            let (ok, wait) = oneshot::channel();
            if ready { drop(ok.send(Ok(()))) } else { d.waiting.entry(tab).or_default().push(ok) }
            Some(wait)
        });
        let Some(wait) = wait else { return self.load_entries(id).await };
        wait.await.unwrap_or_else(|_| Err("omp stopped".into()))?;
        self.with(|d| {
            let Some(t) = d.view(id).and_then(|v| v.tab.as_ref()).and_then(|t| d.tab(t)).cloned() else { return };
            if let Some(v) = d.view_mut(id) {
                if t.path.is_some() {
                    v.path = t.path;
                }
                v.asks.retain(|a| a["method"] == "open_url");
                v.asks.extend(t.asks);
            }
            t.chrome.iter().for_each(|f| d.on_ui(id, f));
        });
        let (_, _, commands, agents, btw) = tokio::try_join!(
            self.load_entries(id),
            self.load_state(id),
            self.rpc(id, "get_available_commands", json!({})),
            self.rpc(id, "get_subagents", json!({})),
            self.rpc(id, "get_btw_history", json!({})),
        )?;
        self.set(id, |v| {
            v.commands = list(&commands["commands"]);
            v.agents = list(&agents["subagents"]).into_iter().map(|a| (s(&a["id"]), a)).collect();
            v.btw = list(&btw["records"]);
        });
        Ok(())
    }
    /// Starts omp for a view if it is not running yet.
    pub async fn ensure(&self, id: &str) -> Result<(), String> {
        let gate = self.get(id, |v| v.gate.clone())?;
        let _one = gate.lock().await;
        let (cwd, path, running) = self.get(id, |v| (v.cwd.clone(), v.path.clone(), v.tab.is_some()))?;
        if running {
            return Ok(());
        }
        self.set(id, |v| v.starting = true);
        let start = async {
            let tab = self.ask("open", json!({ "cwd": cwd, "path": path, "service": id == SERVICE })).await?;
            self.set(id, |v| v.tab = tab.as_str().map(String::from));
            self.sync(id).await
        };
        let r = start.await;
        self.set(id, |v| v.starting = false);
        r
    }
    pub async fn service(&self) -> Result<(), String> {
        self.with(|d| {
            if d.view(SERVICE).is_none() {
                d.views.push(View { id: SERVICE.into(), cwd: d.home.clone(), st: json!({}), ..View::default() });
            }
        });
        self.ensure(SERVICE).await
    }
    /// Starts omp if needed, sends one command, and refreshes what it may have changed.
    pub async fn command(&self, id: &str, kind: &str, args: Value) -> Reply {
        self.ensure(id).await?;
        let r = self.rpc(id, kind, args).await?;
        self.look(id, Look::State);
        Ok(r)
    }
    /// Runs a command from its own dialog. Whether omp's model was needed for it comes back.
    pub async fn run_command(&self, id: &str, line: &str) -> Result<bool, String> {
        self.with(|d| d.capture = Some(Capture { view: id.into(), lines: vec![], running: true }));
        let work = async {
            self.ensure(id).await?;
            let path = self.get(id, |v| v.path.clone())?;
            let r = self.rpc(id, "prompt", json!({ "message": line })).await?;
            self.load_state(id).await?;
            if self.get(id, |v| v.path.clone())? != path {
                self.reload(id).await?;
            }
            Ok(r["agentInvoked"] != false)
        };
        let r = work.await;
        self.with(|d| {
            if let Some(c) = &mut d.capture {
                c.running = false;
            }
        });
        r
    }
    /// Runs a command whose effect shows by itself, without an entry in the conversation.
    pub async fn quietly(&self, id: &str, line: &str) -> Result<bool, String> {
        let r = self.run_command(id, line).await;
        self.with(|d| d.capture = None);
        r
    }

    /// `how` says what a message does while omp works: `steer` joins in, `followUp` waits for the end.
    pub async fn prompt(&self, id: &str, message: &str, images: Vec<Image>, how: Option<&str>) -> Result<(), String> {
        let running = self.with(|d| {
            // A picture is not kept, so neither is its mark.
            let words = crate::pics::strip(message, 0);
            d.prefs.history.retain(|h| *h != words);
            d.prefs.history.insert(0, words);
            d.prefs.history.truncate(200);
            let v = d.view_mut(id)?;
            let running = v.st["isStreaming"] == true;
            if !running {
                v.sending.push(message.into());
            }
            Some(running)
        });
        let running = running.ok_or("This session is closed")?;
        let r = self.deliver(id, message, images, how, running).await;
        if r.is_err() {
            self.set(id, |v| v.sending.retain(|x| x != message));
        }
        r
    }
    async fn deliver(&self, id: &str, message: &str, images: Vec<Image>, how: Option<&str>, running: bool) -> Result<(), String> {
        // Messages reach omp in the order they were sent, also those that waited for it to start.
        let turn = self.get(id, |v| v.turn.clone())?.lock_owned().await;
        self.ensure(id).await?;
        // omp may have been given an earlier message while this one waited for it to start.
        let joining = running || self.get(id, |v| v.st["isStreaming"] == true || v.sending.first().is_none_or(|x| x != message))?;
        if let Some(cmd) = message.strip_prefix('!').filter(|c| !c.trim_start_matches('!').trim().is_empty()) {
            let hidden = cmd.starts_with('!');
            let cmd = cmd.strip_prefix('!').unwrap_or(cmd).trim();
            self.set(id, |v| v.act(format!("Running {cmd}")));
            let r = self.rpc_in_turn(id, "bash", json!({ "command": cmd, "excludeFromContext": hidden }), turn).await;
            self.set(id, |v| v.act(""));
            let r = r?;
            self.set(id, |v| {
                v.convo.push("s", Kind::Shell { command: cmd.into(), output: s(&r["output"]), code: r["exitCode"].as_i64() });
                v.sending.clear();
            });
            return Ok(());
        }
        let mut frame = json!({ "message": message });
        if !images.is_empty() {
            frame["images"] = images.iter().map(|i| json!({ "type": "image", "data": i.data, "mimeType": i.mime })).collect();
        }
        if let Some(how) = how.or(joining.then_some("steer")) {
            frame["streamingBehavior"] = how.into();
        }
        let before = self.get(id, |v| v.path.clone())?;
        let r = self.rpc_in_turn(id, "prompt", frame, turn).await?;
        if r["agentInvoked"] == false {
            self.set(id, |v| v.sending.clear());
        }
        if let Some(rest) = message.strip_prefix('/') {
            // Commands such as /clear, /new or /tree can replace the whole transcript.
            self.load_state(id).await?;
            let word = rest.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or_default();
            if self.get(id, |v| v.path.clone())? != before || matches!(word, "new" | "clear" | "drop" | "delete" | "tree" | "resume" | "branch" | "fork") {
                self.reload(id).await?;
            }
        }
        Ok(())
    }
    /// Redraws from the file, after omp moved to another branch or session.
    pub async fn reload(&self, id: &str) -> Result<(), String> {
        self.load_state(id).await?;
        self.set(id, |v| v.convo = Convo::default());
        self.load_entries(id).await
    }
    pub async fn close_view(&self, id: &str) -> Result<(), String> {
        if let Some(tab) = self.get(id, |v| v.tab.clone())? {
            self.ask("close", json!({ "tab": tab })).await?;
        }
        self.with(|d| d.drop_view(id));
        Ok(())
    }
    /// Closes a session's omp and starts it again on the same conversation, so it reads plugins and settings anew.
    pub async fn restart(&self, id: &str) -> Result<(), String> {
        let (path, cwd) = self.get(id, |v| (v.path.clone(), v.cwd.clone()))?;
        self.close_view(id).await?;
        let now = self.with(|d| (self.open_session(d, path.as_deref(), &cwd, None), d.current.clone()).1);
        self.ensure(&now).await
    }
    /// Moves a session to omp's own terminal window, with a command waiting in its box.
    pub async fn hand_over(&self, id: &str, line: &str) -> Result<(), String> {
        let (path, cwd) = self.get(id, |v| (v.path.clone(), v.cwd.clone()))?;
        let saved = self.desk.lock().unwrap().sessions.iter().any(|x| Some(&x.path) == path.as_ref());
        self.close_view(id).await?;
        self.ask("terminal", json!({ "cwd": cwd, "path": path.filter(|_| saved), "type": line })).await?;
        let text = if line.is_empty() { "The session goes on in omp’s terminal.".into() } else { format!("omp’s terminal has {line} ready. Press Enter there.") };
        self.with(|d| d.toast(text, Level::Info));
        Ok(())
    }
    /// Answers a question of omp's. The window calls this while it draws.
    pub fn answer(&self, d: &mut Desk, id: &str, ask: &Value, mut reply: Value) {
        let Some(v) = d.view_mut(id) else { return };
        v.asks.retain(|a| a["id"] != ask["id"]);
        if ask["method"] == "open_url" {
            return;
        }
        (reply["type"], reply["id"]) = ("extension_ui_response".into(), ask["id"].clone());
        let (h, tab) = (self.clone(), v.tab.clone());
        self.run(async move { h.ask("send", json!({ "tab": tab, "frame": reply })).await });
    }
}

fn blank(d: &mut Desk, cwd: &str, path: Option<&str>, tab: Option<String>) -> String {
    d.count += 1;
    let id = format!("v{}", d.count);
    d.views.push(View { id: id.clone(), cwd: cwd.into(), path: path.map(String::from), tab, st: json!({}), ..View::default() });
    d.current = id.clone();
    id
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk() -> Desk {
        let mut d = Desk::default();
        blank(&mut d, "C:\\a", None, Some("t1".into()));
        d
    }
    #[test]
    fn a_turn_starts_and_ends() {
        let mut d = desk();
        d.views[0].sending = vec!["hi".into()];
        d.on_frame("t1", &json!({ "type": "agent_start" }));
        d.on_frame("t1", &json!({ "type": "message_start", "messageId": "u", "message": { "role": "user", "content": "hi" } }));
        assert!(d.views[0].busy() && d.views[0].sending.is_empty() && d.views[0].activity == "Thinking");
        let (_, looks) = d.on_frame("t1", &json!({ "type": "agent_end" }));
        assert!(!d.views[0].busy() && looks == [Look::State, Look::Git]);
    }
    #[test]
    fn a_question_goes_when_its_session_does() {
        let mut d = desk();
        d.on_frame("t1", &json!({ "type": "extension_ui_request", "method": "confirm", "id": "a" }));
        d.on_frame("t1", &json!({ "type": "extension_ui_request", "method": "confirm", "id": "a" }));
        assert_eq!(d.views[0].asks.len(), 1);
        // A tab the list does not know yet is still on its way.
        d.on_tabs(&json!([]));
        assert_eq!((d.views[0].asks.len(), d.views[0].tab.as_deref()), (1, Some("t1")));
        d.on_tabs(&json!([{ "id": "t1", "cwd": "C:\\a", "path": null, "ready": true, "busy": false, "title": null, "asks": [{ "method": "confirm", "id": "a" }], "chrome": [] }]));
        d.on_tabs(&json!([]));
        assert!(d.views[0].asks.is_empty() && d.views[0].tab.is_none());
    }
    #[test]
    fn leaving_vibe_mode_ends_only_its_workers() {
        let mut d = desk();
        for (id, about) in [("a", "vibe fast session"), ("b", "looks things up")] {
            d.on_frame("t1", &json!({ "type": "subagent_lifecycle", "payload": { "id": id, "description": about, "status": "running" } }));
        }
        let set = |t: &str| json!({ "type": "extension_ui_request", "method": "setStatus", "statusKey": VIBE, "statusText": t });
        d.on_frame("t1", &set("on"));
        assert!(d.views[0].vibe());
        d.on_frame("t1", &set(""));
        assert!(!d.views[0].vibe() && d.views[0].agents.keys().eq(["b"]));
    }
    #[test]
    fn names_and_folders() {
        assert_eq!(name_of("C:\\a\\b\\"), "b");
        assert_eq!(same("C:\\A\\b\\"), same("c:/a/B"));
        assert_eq!(readable("\u{e0b0} Fix it"), "Fix it");
    }
}
