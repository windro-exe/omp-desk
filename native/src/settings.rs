//! The settings: categories, the settings of one, and a live sample beside them that shows what each one does.
//! Names, texts and order come from the web app through `settings.mjs`.
use crate::{
    art,
    composer::{self, pill, rank},
    convo::Level,
    desk::{Desk, Hand},
    form::*,
    pen::*,
    prefs::Prefs,
    providers, sample,
    theme::{self, Look},
};
use eframe::egui::*;
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
};

static T: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/settings.json")).expect("our own file"));
fn list_of(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

// ---- omp's settings ----

pub fn val<'a>(d: &'a Desk, id: &str) -> &'a Value {
    &d.settings[id]["value"]
}
pub fn yes(d: &Desk, id: &str) -> bool {
    val(d, id) == true || val(d, id) == "on"
}
pub fn names(d: &Desk, id: &str) -> Vec<String> {
    list_of(val(d, id)).filter_map(|v| v.as_str().map(String::from)).collect()
}
pub fn save(h: &Hand, key: &str, value: Value) {
    let (me, key) = (h.clone(), key.to_string());
    h.run(async move {
        let text = value.as_str().map_or_else(|| value.to_string(), String::from);
        me.ask("set", json!({ "key": key, "value": text })).await?;
        me.with(|d| {
            d.settings[&key]["value"] = value;
            d.settings[&key]["mine"] = true.into();
        });
        Ok(())
    });
}
/// One entry of a setting that holds a table; an empty value takes it out.
pub fn save_in(h: &Hand, d: &Desk, key: &str, name: &str, to: Value) {
    let mut m: Map<String, Value> = val(d, key).as_object().cloned().unwrap_or_default();
    m.insert(name.into(), to);
    m.retain(|_, v| *v != "" && *v != 0);
    save(h, key, m.into());
}
/// Puts a name into a setting that is a list, or takes it out.
pub fn save_name(h: &Hand, d: &Desk, key: &str, name: &str, on: bool) {
    let mut l = names(d, key);
    l.retain(|x| x != name);
    if on {
        l.push(name.into());
    }
    save(h, key, json!(l));
}
pub fn big(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
pub fn human(k: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in k.chars() {
        if c.is_ascii_uppercase() && before.is_ascii_lowercase() {
            out.push(' ');
        }
        out.extend(if matches!(c, '.' | '_' | '-') { ' ' } else { c }.to_lowercase());
        before = c;
    }
    big(&out)
}

pub struct Opt {
    pub v: Value,
    pub name: String,
    pub more: String,
}
/// Nothing means there is no list to choose from.
pub fn options(d: &Desk, id: &str) -> Vec<Opt> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    if id == "theme.dark" || id == "theme.light" {
        return theme::all(&d.themes).skip(1).map(|t| Opt { v: t["name"].clone(), name: human(&text(&t["name"])), more: String::new() }).collect();
    }
    if let Some(o) = T["own"][id].as_array() {
        return o.iter().map(|o| Opt { v: o[0].clone(), name: text(&o[1]), more: text(&o[2]) }).collect();
    }
    let number = d.settings[id]["type"] == "number";
    list_of(&T["meta"][id]["options"]).map(|o| {
        let v = if !number { o[0].clone() } else if o[0] == "default" { json!(-1) } else { o[0].as_str().and_then(|t| serde_json::from_str(t).ok()).unwrap_or(o[0].clone()) };
        Opt { v, name: big(&text(&o[1])), more: text(&o[2]) }
    }).collect()
}
/// Short lists lie open; the others say what the chosen one means.
fn brief(o: &[Opt]) -> bool {
    o.len() < 4 && o.iter().map(|o| o.name.chars().count()).sum::<usize>() < 27
}
pub fn raw(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}
pub fn chosen(d: &Desk, id: &str) -> String {
    let v = val(d, id);
    options(d, id).into_iter().find(|o| o.v == *v).map_or_else(|| if v.is_null() || v == "" { "Not set".into() } else { raw(v) }, |o| o.name)
}

// ---- every setting once ----

pub struct Entry {
    pub id: String,
    pub name: String,
    pub text: String,
    cat: String,
    group: String,
}
/// The app's own: id, category, name and text. The rest of what they are is in `control`.
const APP: [[&str; 4]; 19] = [
    ["theme", "appearance", "Theme", "Colours of the whole app."],
    ["accent", "appearance", "Accent colour", "The first one belongs to the theme."],
    ["size", "appearance", "Text size", "Everything grows with it."],
    ["density", "appearance", "Spacing", "Space between things."],
    ["width", "appearance", "Chat width", "How wide a conversation may get."],
    ["motion", "appearance", "Motion", "Animations in the app."],
    ["sans", "appearance", "Reading font", "Any font on this device."],
    ["mono", "appearance", "Code font", "Any font on this device."],
    ["thinking", "chat", "Show thinking", "omp’s thoughts above its answers."],
    ["tools", "chat", "Show steps", "How omp’s work stands under its words."],
    ["enter", "chat", "Enter sends the message", "Off: Enter starts a new line and Ctrl Enter sends."],
    ["predict", "chat", "Suggest the next words", "Press Tab to accept."],
    ["usage", "providers", "Usage bar", "How much of your plan is used, shown on the message box."],
    ["segments", "chat", "In the message box", "What the box shows, and in which order."],
    ["phone", "general", "Your phone", "See the same sessions on your phone."],
    ["reset", "general", "Reset this app", "Look, chat and shortcuts go back to how they came. omp’s settings stay."],
    ["agents", "agents", "Your agents", "Switch one off, or give it a model of its own."],
    ["instructions", "instructions", "Files with instructions", "AGENTS.md, APPEND_SYSTEM.md, RULES.md and others."],
    ["secrets", "permissions", "Saved secrets", "omp can use them by name, and never sees more than the name."],
];
/// Settings that matter to one provider only: its name, what its ids start with, and what the settings start with.
const OWNERS: [(&str, &[&str], &[&str]); 9] = [
    ("Anthropic", &["anthropic"], &["providers.anthropic.", "claudeResets."]),
    ("OpenAI Codex", &["openai-codex"], &["codexResets.", "providers.openai-codex.", "providers.openaiWebsockets", "providers.openaiLiveSteering", "providers.openai."]),
    ("OpenAI", &["=openai"], &["providers.openaiResponses", "providers.openaiExternal"]),
    ("Google", &["google", "antigravity"], &["providers.gemini", "providers.antigravity"]),
    ("OpenRouter", &["=openrouter"], &["providers.openrouter"]),
    ("Fireworks", &["fire"], &["providers.fireworks"]),
    ("Kimi", &["kimi", "moonshot"], &["providers.kimi"]),
    ("Muse Code", &["=muse-code"], &["providers.muse"]),
    ("Ollama Cloud", &["=ollama-cloud"], &["providers.ollama"]),
];
fn owner(id: &str) -> Option<&'static (&'static str, &'static [&'static str], &'static [&'static str])> {
    OWNERS.iter().find(|o| o.2.iter().any(|s| id.starts_with(s)))
}
/// Whether this setting is about that provider alone.
pub fn belongs(id: &str, provider: &str) -> bool {
    owner(id).is_some_and(|o| o.1.iter().any(|p| p.strip_prefix('=').map_or(provider.starts_with(p), |p| p == provider)))
}
fn place(id: &str) -> (String, String) {
    let m = &T["meta"][id];
    let s = |v: &Value, or: &str| v.as_str().unwrap_or(or).to_string();
    let topic = [("live.", "input", "Live voice"), ("tts.", "input", "Reading aloud"), ("speech.", "input", "Reading aloud"), ("exa.", "tools", "Web search"), ("searxng.", "tools", "Web search"), ("images.urls.", "providers", "Image links")];
    let web = id.contains("webSearch") || id == "providers.fetch";
    if let Some(t) = topic.iter().find(|t| id.starts_with(t.0)).or(web.then_some(&topic[3])) {
        return (t.1.into(), t.2.into());
    }
    if let Some(o) = owner(id) {
        return ("providers".into(), o.0.into());
    }
    let group = s(&m["group"], "Other");
    if m["tab"] == "interaction" {
        return (s(&T["group"][&group], "system"), group);
    }
    if group == "Privacy" {
        return ("permissions".into(), group);
    }
    if let Some(t) = m["tab"].as_str().and_then(|t| T["tab"][t].as_str()) {
        return (t.into(), group);
    }
    let p = id.split('.').next().unwrap_or(id);
    let by = T["prefix"].as_object().into_iter().flatten().find(|(_, all)| all.as_str().unwrap_or_default().split(' ').any(|x| x == p));
    match (by, p) {
        (Some(b), _) => (b.0.clone(), "Fine tuning".into()),
        (_, "gc") => ("advanced".into(), "Cleaning up old files".into()),
        (_, "dev") => ("advanced".into(), "For people who build omp".into()),
        (_, "setupVersion") => ("advanced".into(), "First run".into()),
        _ => ("advanced".into(), human(p)),
    }
}
pub fn gather(d: &Desk) -> Vec<Arc<Entry>> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let own = APP.iter().map(|a| Entry { id: format!("app.{}", a[0]), cat: a[1].into(), name: a[2].into(), text: a[3].into(), group: "This app".into() });
    let roles = list_of(&T["roles"]).filter(|r| r[0] != "").map(|r| {
        let say = &T["roleSay"][r[0].as_str().unwrap_or_default()];
        Entry { id: format!("role.{}", s(&r[0])), name: say[0].as_str().map_or_else(|| s(&r[1]), String::from), text: s(&say[1]), cat: "model".into(), group: "Models for other jobs".into() }
    });
    let keys = list_of(&T["actions"]).filter(|a| a["id"] != "hosts").map(|a| Entry { id: format!("key.{}", s(&a["id"])), name: s(&a["label"]), text: String::new(), cat: "keys".into(), group: "Shortcuts".into() });
    let omp = d.settings.as_object().into_iter().flatten().map(|(id, v)| {
        let (cat, group) = place(id);
        let say = &T["say"][id];
        let name = say[0].as_str().or(T["meta"][id]["label"].as_str()).map_or_else(|| human(id), String::from);
        let text = say[1].as_str().map_or_else(|| {
            let t = v["description"].as_str().unwrap_or_default().replace('`', "");
            t.find(". ").map_or(t.clone(), |i| t[..=i].to_string())
        }, String::from);
        Entry { id: id.clone(), name, text, cat, group }
    });
    own.chain(roles).chain(keys).chain(omp).map(Arc::new).collect()
}
/// What the app's own setting is called in the file.
fn pref_of(id: &str) -> Option<&str> {
    match id.strip_prefix("app.")? {
        "enter" => Some("enterSends"),
        "phone" | "reset" | "agents" | "secrets" | "instructions" => None,
        k => Some(k),
    }
}
pub struct Mine {
    now: Value,
    usual: Value,
}
impl Mine {
    fn new(d: &Desk) -> Self {
        let small = Prefs { drafts: Default::default(), history: vec![], recent: vec![], ..d.prefs.clone() };
        Self { now: json!(small), usual: json!(Prefs::default()) }
    }
    fn is(&self, d: &Desk, e: &Entry) -> bool {
        if let Some(r) = e.id.strip_prefix("role.") {
            return val(d, "modelRoles")[r].as_str().is_some_and(|m| !m.is_empty());
        }
        if let Some(k) = e.id.strip_prefix("key.") {
            return self.now["keys"][k].as_str().is_some_and(|x| x != usual_key(k));
        }
        if e.id.starts_with("app.") {
            return pref_of(&e.id).is_some_and(|k| self.now[k] != self.usual[k]);
        }
        d.settings[&e.id]["mine"] == true
    }
}
fn undo(kit: &mut Kit, d: &Desk, id: &str) {
    if let Some(r) = id.strip_prefix("role.") {
        return save_in(kit.hand, d, "modelRoles", r, json!(""));
    }
    let id = id.to_string();
    kit.later(move |h, d, _| {
        if let Some(k) = id.strip_prefix("key.") {
            d.prefs.keys.remove(k);
        } else if let Some(k) = pref_of(&id) {
            let mut now = json!(d.prefs);
            now[k] = json!(Prefs::default())[k].clone();
            if let Ok(p) = serde_json::from_value(now) { d.prefs = p }
        } else {
            let me = h.clone();
            h.run(async move {
                me.ask("reset", json!({ "key": id })).await?;
                let all = me.ask("settings", json!({})).await?;
                me.with(|d| d.settings = all);
                Ok(())
            });
        }
    });
}

/// What a model can be used for besides the main one: its id and its name.
pub fn roles() -> Vec<(&'static str, &'static str)> {
    list_of(&T["roles"]).filter_map(|r| Some((r[0].as_str().filter(|r| !r.is_empty())?, r[1].as_str()?))).collect()
}

// ---- shortcuts ----

pub fn usual_key(id: &str) -> &'static str {
    list_of(&T["actions"]).find(|a| a["id"] == id).and_then(|a| a["key"].as_str()).unwrap_or_default()
}
/// Every action the app has: its id, its name, its icon.
/// In the command menu, by group; the rest are about this session.
pub fn group(action: &str) -> &'static str {
    let of = |k: &str| list_of(&T[k]).any(|a| a == action);
    if of("places") { "Go to" } else if of("app") { "App" } else { "This session" }
}
/// Words people type that the names do not hold.
pub fn also(id: &str) -> &'static str {
    T["also"][id].as_str().unwrap_or_default()
}
pub fn actions() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    let s = |v: &'static Value| v.as_str().unwrap_or_default();
    list_of(&T["actions"]).filter(|a| a["id"] != "hosts").map(move |a| (s(&a["id"]), s(&a["label"]), s(&a["icon"])))
}
pub fn key_of(p: &Prefs, id: &str) -> String {
    p.keys.get(id).cloned().unwrap_or_else(|| usual_key(id).into())
}
/// As shown on screen: a space for every plus between two keys.
pub fn key_text(p: &Prefs, id: &str) -> String {
    let k = key_of(p, id);
    k.strip_suffix("++").map_or_else(|| k.replace('+', " "), |k| format!("{} +", k.replace('+', " ")))
}
/// The keys as the web app writes them, so both read the same file.
pub fn describe(key: Key, m: Modifiers) -> String {
    let name = match key {
        Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => format!("{key:?}"),
        Key::Minus => "-".into(),
        Key::Equals => "=".into(),
        Key::Plus => "+".into(),
        Key::Comma => ",".into(),
        Key::Period => ".".into(),
        Key::Slash => "/".into(),
        Key::Backslash => "\\".into(),
        Key::Semicolon => ";".into(),
        k => k.name().into(),
    };
    [(m.ctrl || m.command).then_some("Ctrl"), m.alt.then_some("Alt"), m.shift.then_some("Shift"), Some(name.as_str())].into_iter().flatten().collect::<Vec<_>>().join("+")
}

// ---- the page ----

#[derive(Default)]
pub struct Settings {
    /// The category, or `providers/` and one of them.
    pub place: String,
    was: String,
    query: String,
    only_mine: bool,
    /// What was changed when you opened that list, so a row does not vanish while you undo it.
    kept: Vec<Arc<Entry>>,
    all: Vec<Arc<Entry>>,
    of: usize,
    pub hot: String,
    about: String,
    /// The sample shows something of the setting you point at.
    pub pointing: bool,
    pub edits: HashMap<String, String>,
    pub faces: HashMap<String, Look>,
    recording: String,
    leaving: String,
    pick: Option<(String, String)>,
    pub providers: providers::Providers,
    pub guide: crate::guide::Guide,
}
impl Settings {
    pub fn entry(&self, id: &str) -> Option<Arc<Entry>> {
        self.all.iter().find(|e| e.id == id).cloned()
    }
    fn look(&mut self, d: &Desk, name: &str) -> &Look {
        let real = if name == "omp" { val(d, "theme.dark").as_str().unwrap_or_default() } else { name };
        self.faces.entry(name.into()).or_insert_with(|| theme::look(real, "", &d.themes))
    }
    /// omp would not start for a key that is being chosen.
    pub fn listens(&self) -> bool {
        !self.recording.is_empty()
    }
    /// The settings that are about this provider alone.
    pub fn special(&self, provider: &str) -> Vec<Arc<Entry>> {
        self.all.iter().filter(|e| belongs(&e.id, provider)).cloned().collect()
    }
    fn common(&self, cat: &Value) -> Vec<Arc<Entry>> {
        list_of(&cat["common"]).filter_map(|id| self.entry(id.as_str()?)).collect()
    }
    fn rest(&self, cat: &Value) -> Vec<(String, Vec<Arc<Entry>>)> {
        let mut out: Vec<(String, Vec<Arc<Entry>>)> = vec![];
        for e in self.all.iter().filter(|e| cat["id"] == e.cat.as_str() && !list_of(&cat["common"]).any(|c| *c == e.id.as_str())) {
            match out.iter_mut().find(|g| g.0 == e.group) {
                Some(g) => g.1.push(e.clone()),
                None => out.push((e.group.clone(), vec![e.clone()])),
            }
        }
        out.sort_by_key(|g| g.0 == "Fine tuning");
        out
    }
    /// Every word must be there. The name counts most, then the ones people change often.
    fn find(&self, d: &Desk) -> Vec<Arc<Entry>> {
        let q = self.query.to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let often = |id: &str| cats().any(|c| list_of(&c["common"]).any(|x| x == id));
        let starts = |t: &str, w: &str| format!(" {t}").contains(&format!(" {w}"));
        let mut hits: Vec<(f64, &Arc<Entry>)> = self.all.iter().filter_map(|e| {
            let name = e.name.to_lowercase();
            let also = T["also"][&e.id].as_str().unwrap_or_default();
            let cat = cats().find(|c| c["id"] == e.cat.as_str()).and_then(|c| c["name"].as_str()).unwrap_or_default();
            let more = format!("{also} {} {} {cat} {} {}", e.id, T["meta"][&e.id]["label"].as_str().unwrap_or_default(), e.text, d.settings[&e.id]["description"].as_str().unwrap_or_default()).to_lowercase();
            words.iter().all(|w| name.contains(w) || more.contains(w)).then(|| {
                let n: i32 = words.iter().map(|w| if starts(&name, w) { 6 } else if name.contains(w) { 2 } else if starts(also, w) { 6 } else { 0 }).sum();
                (n as f64 + if often(&e.id) { 5.0 } else { 0.0 } - name.len() as f64 / 100.0, e)
            })
        }).collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        if hits.is_empty() { rank(&self.all, &q, |e| format!("{} {}", e.name, e.id)) } else { hits.into_iter().map(|h| h.1.clone()).collect() }
    }

    pub fn page(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, r: Rect) {
        let look = kit.look;
        if let Some((place, query)) = kit.kept.wanted.take() {
            if !place.is_empty() {
                self.place = place;
            }
            self.query = query;
            self.only_mine = false;
        }
        if let Some(cwd) = kit.kept.guide.take() {
            self.place = "instructions".into();
            self.query.clear();
            self.only_mine = false;
            self.guide.of(cwd);
        }
        let n = d.settings.as_object().map_or(0, Map::len);
        if self.of != n + 1 {
            self.of = n + 1;
            self.all = gather(d);
        }
        if self.place.is_empty() {
            self.place = "general".into();
        }
        let mine = Mine::new(d);
        let pad = (r.width() * 0.045).clamp(18.0, 64.0);
        let whole = (r.width() - pad * 2.0).min(1180.0);
        let area = Rect::from_min_max(pos2(r.center().x - whole / 2.0, r.min.y + 56.0), pos2(r.center().x + whole / 2.0, r.max.y));
        let nav = Rect::from_min_size(area.min, vec2(210.0, area.height()));
        self.nav(ui, kit, d, nav, &mine);
        let body = Rect::from_min_max(pos2(nav.max.x + (r.width() * 0.04).clamp(28.0, 56.0), area.min.y), pos2(area.max.x + 14.0, area.max.y));
        if n == 0 && !matches!(&*self.place, "updates" | "logs") {
            ui.painter().text(body.min + vec2(0.0, 30.0), Align2::LEFT_CENTER, "Reading omp’s settings…", sans(14.0), look.ink3);
            return;
        }
        let at = self.place.split('/').next().unwrap_or_default().to_string();
        let busy = !self.query.is_empty() || self.only_mine;
        // What is new needs no sample beside it.
        let updates = at == "updates" && !busy;
        // Nor do files that are written here.
        let guide = at == "instructions" && !busy;
        let logs = at == "logs" && !busy;
        let aside = r.width() >= 1040.0 && !updates && !guide && !logs;
        let w = body.width() - 14.0 - if aside { 360.0 } else { 0.0 };
        let inside = self.place.contains('/');
        let cat = cats().find(|c| c["id"] == at.as_str()).unwrap_or(&Value::Null);
        let key = if busy { "found".into() } else { self.place.clone() };
        let fresh = self.was != key;
        self.was = key.clone();
        let mut hot = String::new();
        let mut c = ui.new_child(UiBuilder::new().id_salt("settings").max_rect(body));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let mut scroll = ScrollArea::vertical().id_salt("settings").auto_shrink(false);
        if fresh {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(&mut c, |ui| {
            ui.add_space(4.0);
            let title = if self.only_mine { Some("Changed by you") } else if busy { Some("Search") } else { None };
            if let Some(t) = title {
                let (_, h) = ui.allocate_space(vec2(w, 56.0));
                ui.painter().text(h.min + vec2(0.0, 18.0), Align2::LEFT_CENTER, t, bold(24.5), look.fg);
            } else if inside {
                let (_, h) = ui.allocate_space(vec2(w, 54.0));
                let name = cat["name"].as_str().unwrap_or_default();
                let b = Rect::from_min_size(h.min - vec2(6.0, 0.0), vec2(wide(ui.painter(), name, mid(14.0)) + 40.0, 40.0));
                let hit = press(ui, b, "back", name);
                if hit.hovered() {
                    ui.painter().rect_filled(b, 11.0, look.wash);
                }
                art::turned(ui.painter(), "chevron-right", b.left_center() + vec2(14.0, 0.0), 18.0, look.ink2, std::f32::consts::PI);
                ui.painter().text(b.left_center() + vec2(28.0, 0.0), Align2::LEFT_CENTER, name, mid(14.0), if hit.hovered() { look.fg } else { look.ink2 });
                if hit.clicked() {
                    self.place = at.clone();
                }
            } else if !updates {
                let (_, h) = ui.allocate_space(vec2(w, 82.0));
                dot_icon(ui, kit, cat["icon"].as_str().unwrap_or("settings"), h.min + vec2(30.0, 30.0), 60.0, look.fg);
                ui.painter().text(h.min + vec2(80.0, 17.0), Align2::LEFT_CENTER, cat["name"].as_str().unwrap_or_default(), bold(24.5), look.fg);
                cut(ui.painter(), h.min + vec2(80.0, 45.0), cat["text"].as_str().unwrap_or_default(), sans(14.0), look.ink3, w - 80.0);
            }
            let top = ui.cursor().min.y;
            if !aside && !busy && !updates && !guide && !logs {
                let sw = w.min(420.0);
                self.sample(ui, kit, d, &at, sw);
                ui.add_space(22.0);
            }
            if busy {
                let list = if self.only_mine { self.kept.clone() } else { self.find(d) };
                let t = match (self.only_mine, list.len()) {
                    (true, 0) => "You have not changed anything yet.".into(),
                    (true, _) => "Everything here differs from how omp came. Undo puts one back.".into(),
                    (_, 0) => format!("Nothing matches “{}”.", self.query),
                    (_, n) => format!("{n} found"),
                };
                words(ui, kit, say(&t, sans(14.0), 21.0, look.ink3, w), 0.0);
                ui.add_space(8.0);
                for e in list.iter().take(40) {
                    self.row(ui, kit, d, e, w, true, &mine, &mut hot);
                }
            } else if updates {
                crate::update::page(ui, kit, d, w);
            } else if logs {
                crate::logs::page(ui, kit, w);
            } else if guide {
                let mut at = std::mem::take(&mut self.place);
                self.guide.page(ui, kit, d, &mut at, w, (body.height() - 250.0).max(220.0));
                self.place = at;
            } else if at == "providers" {
                providers::page(ui, kit, d, self, w, &mine, &mut hot);
                if !inside {
                    title3(ui, look, "For all providers", w);
                    self.rows(ui, kit, d, cat, w, &mine, &mut hot);
                }
            } else {
                self.rows(ui, kit, d, cat, w, &mine, &mut hot);
            }
            ui.add_space(if guide && inside { 10.0 } else { 120.0 });
            if aside {
                // It stays in sight while the settings scroll past.
                let clip = ui.clip_rect();
                let at_y = top.max(clip.min.y + 4.0);
                let col = Rect::from_min_size(pos2(body.max.x - 14.0 - 320.0, at_y), vec2(320.0, 4000.0));
                let mut c = ui.new_child(UiBuilder::new().id_salt("aside").max_rect(col));
                c.spacing_mut().item_spacing = Vec2::ZERO;
                if !busy {
                    self.sample(&mut c, kit, d, &at, 320.0);
                    c.add_space(18.0);
                }
                self.explain(&mut c, kit, d, 320.0);
            }
        });
        if hot != self.hot {
            ui.ctx().request_repaint();
            if !hot.is_empty() {
                self.about = hot.clone();
            }
            self.hot = hot;
        }
        self.picking(ui, kit, d);
    }

    fn nav(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, r: Rect, mine: &Mine) {
        let look = kit.look;
        let q = self.query.clone();
        search(ui, kit, Rect::from_min_size(r.min, vec2(210.0, 42.0)), Id::unique("search settings"), &mut self.query, "Search settings");
        if q != self.query {
            self.only_mine = false;
        }
        let b = Rect::from_min_size(r.min + vec2(0.0, 48.0), vec2(210.0, 40.0));
        let changed: Vec<Arc<Entry>> = self.all.iter().filter(|e| mine.is(d, e)).cloned().collect();
        let hit = press(ui, b, "mine", "Changed by you");
        if hit.hovered() || self.only_mine {
            ui.painter().rect_filled(b, 12.0, look.wash);
        }
        let grown = ui.ctx().animate_bool_with_time(hit.id.with("dot"), hit.hovered() || self.only_mine, if kit.moving { 0.2 } else { 0.0 });
        ui.painter().circle_filled(b.left_center() + vec2(22.0, 0.0), 4.0 + 1.6 * grown, look.accent);
        ui.painter().text(b.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, "Changed by you", sans(14.0), if hit.hovered() || self.only_mine { look.fg } else { look.ink2 });
        ui.painter().text(b.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, changed.len().to_string(), sans(12.25), look.ink3);
        if hit.clicked() {
            self.query.clear();
            self.only_mine = !self.only_mine;
            self.kept = changed;
        }
        let mut c = ui.new_child(UiBuilder::new().id_salt("categories").max_rect(Rect::from_min_max(r.min + vec2(0.0, 94.0), r.max)));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let at = self.place.split('/').next().unwrap_or_default().to_string();
        let busy = !self.query.is_empty() || self.only_mine;
        ScrollArea::vertical().id_salt("categories").auto_shrink(false).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut c, |ui| {
            for shelf in list_of(&T["shelves"]) {
                let (_, h) = ui.allocate_space(vec2(210.0, 40.0));
                ui.painter().text(pos2(h.min.x + 14.0, h.max.y - 16.0), Align2::LEFT_CENTER, shelf[0].as_str().unwrap_or_default(), mid(12.6), look.ink3);
                for cat in list_of(&shelf[1]) {
                    let (id, name) = (cat["id"].as_str().unwrap_or_default(), cat["name"].as_str().unwrap_or_default());
                    let (_, b) = ui.allocate_space(vec2(210.0, 36.0));
                    let hit = press(ui, b, ("category", id), name);
                    let on = !busy && at == id;
                    if on || hit.hovered() {
                        ui.painter().rect_filled(b, 11.0, look.wash);
                    }
                    art::icon(ui.painter(), cat["icon"].as_str().unwrap_or_default(), b.left_center() + vec2(22.5, 0.0), 17.0, if on { look.accent_text } else { look.ink3 });
                    ui.painter().text(b.left_center() + vec2(43.0, 0.0), Align2::LEFT_CENTER, name, if on { mid(14.0) } else { sans(14.0) }, if on || hit.hovered() { look.fg } else { look.ink2 });
                    if hit.clicked() {
                        self.place = id.into();
                        self.query.clear();
                        self.only_mine = false;
                    }
                }
            }
            ui.add_space(24.0);
        });
    }

    fn sample(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, cat: &str, w: f32) {
        let look = kit.look;
        let top = ui.cursor().min;
        let back = ui.painter().add(Shape::Noop);
        let mut c = ui.new_child(UiBuilder::new().id_salt(("sample", cat)).max_rect(Rect::from_min_size(top + vec2(24.0, 24.0), vec2(w - 48.0, 4000.0))));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        title3(&mut c, look, "Live sample", w - 48.0);
        c.add_space(8.0);
        sample::draw(&mut c, kit, d, self, cat, w - 48.0);
        let r = Rect::from_min_size(top, vec2(w, c.min_rect().height() + 48.0));
        ui.painter().set(back, epaint::RectShape::filled(r, 20.0, look.lift));
        ui.allocate_space(r.size());
    }
    /// The setting you point at, in full. The last one stays, so there is time to read it.
    fn explain(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, w: f32) {
        let look = kit.look;
        let w = w - 48.0;
        let line = |ui: &mut Ui, kit: &Kit, t: &str, f: FontId, h: f32, c: Color32| drop(words(ui, kit, say(t, f, h, c, w), 24.0));
        let Some(e) = self.entry(&self.about) else { return line(ui, kit, "Point at a setting to read what it does.", sans(14.0), 21.7, look.ink2) };
        line(ui, kit, &e.name, bold(14.0), 21.0, look.fg);
        ui.add_space(10.0);
        let all = options(d, &e.id);
        let long: Vec<&Opt> = all.iter().filter(|o| !o.more.is_empty()).collect();
        if long.is_empty() {
            let more = d.settings[&e.id]["description"].as_str().unwrap_or_default().replace('`', "");
            line(ui, kit, if !more.is_empty() { &more } else if !e.text.is_empty() { &e.text } else { "omp has no description for this one." }, sans(14.0), 21.7, look.ink2);
        }
        for o in long.iter().take(12) {
            line(ui, kit, &o.name, mid(14.0), 21.7, if o.v == *val(d, &e.id) { look.accent_text } else { look.ink2 });
            line(ui, kit, &o.more.replace('`', ""), sans(14.0), 21.7, look.ink3);
            ui.add_space(8.0);
        }
        if d.settings[&e.id].is_object() {
            ui.add_space(10.0);
            line(ui, kit, &e.id, mono(11.9), 18.0, look.ink3);
        }
    }

    fn rows(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, cat: &Value, w: f32, mine: &Mine, hot: &mut String) {
        let look = kit.look;
        let common = self.common(cat);
        for (i, e) in common.iter().enumerate() {
            self.row(ui, kit, d, e, w, false, mine, hot);
            if i + 1 < common.len() {
                ui.painter().hline(ui.max_rect().min.x..=ui.max_rect().min.x + w, ui.cursor().min.y - 0.5, Stroke::new(1.0, look.hair));
            }
        }
        let rest = self.rest(cat);
        if rest.is_empty() {
            return;
        }
        if !common.is_empty() {
            ui.add_space(26.0);
            title3(ui, look, "More", w);
        }
        for (name, list) in rest {
            let (_, b) = ui.allocate_space(vec2(w, 51.0));
            ui.painter().hline(b.x_range(), b.min.y, Stroke::new(1.0, look.hair));
            let key = format!("settings {} {name}", cat["id"]);
            let open = kit.is_open(&key, false);
            let hit = press(ui, b, &key, &name);
            let ink = if open || hit.hovered() { look.fg } else { look.ink2 };
            let end = ui.painter().text(b.left_center(), Align2::LEFT_CENTER, &name, mid(14.0), ink).max.x;
            ui.painter().text(pos2(end + 10.0, b.center().y), Align2::LEFT_CENTER, list.len().to_string(), sans(12.25), look.ink3);
            arrow(ui, b.right_center() - vec2(8.0, 0.0), open, hit.id, look.ink3);
            if hit.clicked() {
                kit.turn(&key, !open);
            }
            if open {
                ui.horizontal_top(|ui| {
                    ui.add_space(18.0);
                    ui.vertical(|ui| list.iter().for_each(|e| self.row(ui, kit, d, e, w - 18.0, false, mine, hot)));
                });
                ui.add_space(14.0);
            }
        }
        let y = ui.cursor().min.y;
        ui.painter().hline(ui.max_rect().min.x..=ui.max_rect().min.x + w, y, Stroke::new(1.0, look.hair));
    }

    /// One setting on one line: what it is, and what it is set to.
    #[allow(clippy::too_many_arguments)]
    pub fn row(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, e: &Entry, w: f32, found: bool, mine: &Mine, hot: &mut String) {
        let look = kit.look;
        let top = ui.cursor().min;
        let room = match d.prefs.density.as_str() { "compact" => 0.72, "roomy" => 1.34, _ => 1.0 };
        let all = options(d, &e.id);
        let hint = if brief(&all) { None } else { all.iter().find(|o| o.v == *val(d, &e.id)).map(|o| o.more.replace('`', "")).filter(|t| !t.is_empty()) };
        let text = if found {
            let cat = cats().find(|c| c["id"] == e.cat.as_str()).and_then(|c| c["name"].as_str()).unwrap_or_default();
            if e.text.is_empty() { cat.into() } else { format!("{cat}. {}", e.text) }
        } else {
            hint.unwrap_or_else(|| e.text.clone())
        };
        let cw = self.control(ui, kit, d, e, &all, None);
        // Where both do not fit beside each other, what it is set to goes under its name.
        let under = cw > 0.0 && w - cw - 28.0 < 150.0;
        let tw = if under || cw == 0.0 { w } else { w - cw - 28.0 };
        let is = mine.is(d, e);
        let name = ui.painter().layout_job(say(&e.name, mid(14.0), 24.0, look.fg, tw - if is { 30.0 } else { 0.0 }));
        let more = (!text.is_empty()).then(|| pretty(ui.painter(), &text, sans(12.25), 17.8, look.ink3, tw.min(390.0)));
        let th = name.size().y + more.as_ref().map_or(0.0, |m| m.size().y + 2.0);
        let steps = cw == 200.0 && STEPS.contains(&e.id.as_str());
        let high = (th.max(if steps { 46.0 } else { 36.0 }) + 20.0 + if under { 46.0 } else { 0.0 }).max(66.0 * room);
        let (_, line) = ui.allocate_space(vec2(w, high));
        if ui.is_rect_visible(line) {
            let y = if under { line.min.y + 10.0 } else { line.center().y - th / 2.0 };
            let end = name.rows.last().map_or(0.0, |r| r.rect().max.x);
            let ny = y + name.size().y - 12.0;
            ui.painter().galley(pos2(line.min.x, y), name.clone(), look.fg);
            if let Some(m) = more {
                ui.painter().galley(pos2(line.min.x, y + name.size().y + 2.0), m, look.ink3);
            }
            if is {
                let at = pos2(line.min.x + end + 17.0, ny);
                let hit = press(ui, Rect::from_center_size(at, vec2(26.0, 24.0)), ("undo", &e.id), &format!("Undo your change to {}", e.name));
                art::icon(ui.painter(), "undo-2", at, 13.0, if hit.hovered() { look.fg } else { look.accent_text });
                if hit.on_hover_text("Undo your change").clicked() {
                    undo(kit, d, &e.id);
                }
            }
            self.control(ui, kit, d, e, &all, Some(if under { pos2(line.min.x + cw, line.max.y - 28.0) } else { pos2(line.max.x, line.center().y + if steps { 6.0 } else { 0.0 }) }));
        }
        self.below(ui, kit, d, e, w);
        let whole = Rect::from_min_max(top, pos2(top.x + w, ui.cursor().min.y));
        if ui.rect_contains_pointer(whole) {
            *hot = e.id.clone();
        }
    }

    /// Draws what sets it, ending at `at`; without a place it only says how wide that would be.
    fn control(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, e: &Entry, all: &[Opt], at: Option<Pos2>) -> f32 {
        let p = &d.prefs;
        let set = |kit: &mut Kit, f: Box<dyn FnOnce(&mut Prefs)>| kit.later(move |_, d, _| f(&mut d.prefs));
        let id = e.id.as_str();
        // A few of the app's own are one of a handful of words.
        let words: Option<(&[&str], &[&str], &str)> = match id {
            "app.density" => Some((&["compact", "comfortable", "roomy"], &["Tight", "Normal", "Airy"], &p.density)),
            "app.motion" => Some((&["full", "auto", "none"], &["On", "Like the system", "Off"], &p.motion)),
            "app.thinking" => Some((&["open", "live", "closed"], &["Always", "While it thinks", "No"], &p.thinking)),
            "app.tools" => Some((&["preview", "open"], &["In one line", "One by one"], if p.tools == "open" { "open" } else { "preview" })),
            "app.usage" => Some((&["first", "all", "off"], &["Tightest limit", "All limits", "Off"], &p.usage)),
            _ => None,
        };
        if let Some((keys, names, now)) = words {
            if let Some(at) = at && let Some(i) = pick(ui, kit, at, &e.name, names, keys.iter().position(|k| *k == now)) {
                let (k, to) = (id.to_string(), keys[i].to_string());
                set(kit, Box::new(move |p| match k.as_str() {
                    "app.density" => p.density = to,
                    "app.motion" => p.motion = to,
                    "app.thinking" => p.thinking = to,
                    "app.tools" => p.tools = to,
                    _ => p.usage = to,
                }));
            }
            return pick_width(ui.painter(), names);
        }
        let drop_wide = |ui: &Ui, t: &str| (wide(ui.painter(), t, mid(14.0)) + 48.0).min(220.0);
        let act_wide = |ui: &Ui, t: &str| wide(ui.painter(), t, mid(14.0)) + 32.0;
        match id {
            "app.theme" => {
                let t = format!("All {}", theme::all(&d.themes).count() + 1);
                if let Some(at) = at && drop_down(ui, kit, at, id, &t, "chevron-right", 220.0).clicked() {
                    kit.kept.go = Some("themes");
                }
                return drop_wide(ui, &t);
            }
            "app.accent" => {
                if let Some(at) = at { accents(ui, kit, d, at) }
                return 9.0 * 30.0 - 8.0;
            }
            "app.size" => {
                const SIZES: [&str; 10] = ["11 px", "12 px", "13 px", "14 px", "15 px", "16 px", "17 px", "18 px", "19 px", "20 px"];
                // Not live: the page would move away under the pointer with every step.
                if let Some(at) = at && let Some(i) = steps(ui, kit, at + vec2(0.0, 6.0), &e.name, &SIZES, (p.size as usize).clamp(11, 20) - 11, false) {
                    set(kit, Box::new(move |p| p.size = i as f32 + 11.0));
                }
                return 200.0;
            }
            "app.width" => {
                if let Some(at) = at {
                    let hit = drop_down(ui, kit, at, id, &big(&p.width), "chevron-down", 220.0);
                    if hit.clicked() {
                        let l = ["narrow", "medium", "wide", "full"].map(|k| (big(k), p.width == k, Box::new(move |_: &Hand, d: &mut Desk, _: &mut Kept| d.prefs.width = k.into()) as Later));
                        list(kit, hit.rect, l.into());
                    }
                }
                return drop_wide(ui, &big(&p.width));
            }
            "app.sans" | "app.mono" => {
                let sans = id == "app.sans";
                if let Some(at) = at && let Some(t) = field(ui, kit, &mut self.edits, Rect::from_min_size(at - vec2(200.0, 18.0), vec2(200.0, 36.0)), id, if sans { &p.sans } else { &p.mono }, if sans { "Instrument Sans" } else { "JetBrains Mono" }, false, false) {
                    let t = t.trim().to_string();
                    if !t.is_empty() && crate::fonts::find(&t).is_none() {
                        kit.later(move |_, d, _| d.toast(format!("This computer has no font called “{t}”"), Level::Warning));
                    } else {
                        set(kit, Box::new(move |p| if sans { p.sans = t } else { p.mono = t }));
                    }
                }
                return 200.0;
            }
            "app.enter" | "app.predict" => {
                let enter = id == "app.enter";
                let on = if enter { p.enter_sends } else { p.predict };
                if let Some(at) = at && toggle(ui, kit, at, &e.name, on) {
                    set(kit, Box::new(move |p| if enter { p.enter_sends = !on } else { p.predict = !on }));
                }
                return 36.0;
            }
            "app.phone" | "app.reset" => {
                let t = if id == "app.phone" { "Connect a phone" } else { "Reset" };
                let w = act_wide(ui, t);
                if let Some(at) = at && pill(ui, kit, at - vec2(w, 18.0), t, false, false).clicked() {
                    if id == "app.phone" {
                        kit.kept.sheet = Some("phone");
                    } else {
                        kit.later(|_, d, _| { d.prefs.reset(); d.toast("The app is back to how it came", Level::Info) });
                    }
                }
                return w;
            }
            "app.instructions" => {
                let w = act_wide(ui, "Open");
                if let Some(at) = at && pill(ui, kit, at - vec2(w, 18.0), "Open", false, false).clicked() {
                    self.place = "instructions".into();
                    self.query.clear();
                    self.only_mine = false;
                }
                return w;
            }
            "app.segments" | "app.agents" | "app.secrets" => return 0.0,
            _ => {}
        }
        if let Some(role) = id.strip_prefix("role.") {
            let now = val(d, "modelRoles")[role].as_str().unwrap_or_default();
            return self.model_button(ui, kit, d, id, now, if role == "default" { "omp decides" } else { "Same as main" }, at);
        }
        if let Some(k) = id.strip_prefix("key.") {
            return self.key_button(ui, kit, d, k, at);
        }
        let s = &d.settings[id];
        let v = &s["value"];
        let kind = s["type"].as_str().unwrap_or_default();
        if kind == "array" || kind == "record" {
            let n = v.as_array().map(Vec::len).or(v.as_object().map(Map::len)).unwrap_or(0);
            let t = match n { 0 => "Empty".into(), 1 => "1 item".to_string(), n => format!("{n} items") };
            if let Some(at) = at && drop_down(ui, kit, at, id, &t, "chevron-down", 220.0).clicked() {
                let key = format!("setting {id}");
                let open = kit.is_open(&key, false);
                kit.turn(&key, !open);
            }
            return drop_wide(ui, &t);
        }
        let switchy = all.len() == 2 && all.iter().all(|o| o.v == "on" || o.v == "off");
        if kind == "boolean" || switchy {
            let on = *v == true || *v == "on";
            if let Some(at) = at && toggle(ui, kit, at, &e.name, on) {
                save(kit.hand, id, if switchy { json!(if on { "off" } else { "on" }) } else { json!(!on) });
            }
            return 36.0;
        }
        if !all.is_empty() {
            let names: Vec<&str> = all.iter().map(|o| o.name.as_str()).collect();
            let now = all.iter().position(|o| o.v == *v);
            if STEPS.contains(&id) {
                if let Some(at) = at && let Some(i) = steps(ui, kit, at, &e.name, &names, now.unwrap_or(0), false) {
                    save(kit.hand, id, all[i].v.clone());
                }
                return 200.0;
            }
            if brief(all) {
                if let Some(at) = at && let Some(i) = pick(ui, kit, at, &e.name, &names, now) {
                    save(kit.hand, id, all[i].v.clone());
                }
                return pick_width(ui.painter(), &names);
            }
            let t = chosen(d, id);
            if let Some(at) = at {
                let hit = drop_down(ui, kit, at, id, &t, "chevron-down", 220.0);
                if hit.clicked() {
                    let l = all.iter().map(|o| { let (k, v) = (id.to_string(), o.v.clone()); (o.name.clone(), Some(&o.v) == now.map(|n| &all[n].v), Box::new(move |h: &Hand, _: &mut Desk, _: &mut Kept| save(h, &k, v)) as Later) }).collect();
                    list(kit, hit.rect, l);
                }
            }
            return drop_wide(ui, &t);
        }
        let number = kind == "number";
        let w = if number { 104.0 } else { 200.0 };
        if let Some(at) = at {
            let hidden = s["redacted"] == true;
            let now = if hidden { String::new() } else { raw(v) };
            let r = Rect::from_min_size(at - vec2(w, 18.0), vec2(w, 36.0));
            if let Some(t) = field(ui, kit, &mut self.edits, r, id, &now, if hidden { "Saved, not shown" } else { "Not set" }, hidden || T["meta"][id]["secret"] == true, number) {
                let t = t.trim();
                match serde_json::from_str::<Value>(t).ok().filter(Value::is_number) {
                    Some(n) if number => save(kit.hand, id, n),
                    None if number => kit.later(|_, d, _| d.toast("Enter a number", Level::Warning)),
                    _ => save(kit.hand, id, json!(t)),
                }
            }
        }
        w
    }
    #[allow(clippy::too_many_arguments)]
    fn model_button(&mut self, ui: &Ui, kit: &mut Kit, d: &Desk, id: &str, now: &str, none: &str, at: Option<Pos2>) -> f32 {
        let t = if now.is_empty() { none.to_string() } else { model(d, now).map_or(now.into(), |m| m["name"].as_str().unwrap_or(now).to_string()) };
        if let Some(at) = at && drop_down(ui, kit, at, id, &t, "chevron-down", 220.0).clicked() {
            self.pick = Some((id.into(), String::new()));
        }
        (wide(ui.painter(), &t, mid(14.0)) + 48.0).min(220.0)
    }
    fn key_button(&mut self, ui: &Ui, kit: &mut Kit, d: &Desk, id: &str, at: Option<Pos2>) -> f32 {
        let look = kit.look;
        let on = self.recording == id;
        let text = key_text(&d.prefs, id);
        let caps: Vec<&str> = if on { vec!["Press keys…"] } else if text.is_empty() { vec!["None"] } else { text.split(' ').collect() };
        let f = if on { mid(14.0) } else { mono(12.6) };
        let sizes: Vec<f32> = caps.iter().map(|c| wide(ui.painter(), c, f.clone()) + if on { 12.0 } else { 16.0 }).collect();
        let w = sizes.iter().sum::<f32>() + (caps.len() - 1) as f32 * 4.0 + 16.0;
        let Some(at) = at else { return w };
        let r = Rect::from_min_size(at - vec2(w, 18.0), vec2(w, 36.0));
        let hit = press(ui, r, ("key", id), &format!("{text}, press to change it"));
        if hit.hovered() || on {
            ui.painter().rect_filled(r, 11.0, look.wash);
        }
        let mut x = r.min.x + 8.0;
        for (c, s) in caps.iter().zip(&sizes) {
            let k = Rect::from_center_size(pos2(x + s / 2.0, r.center().y), vec2(*s, 23.0));
            if !on {
                ui.painter().rect_filled(k, 7.0, look.wash);
            }
            ui.painter().text(k.center(), Align2::CENTER_CENTER, c, f.clone(), if on { look.accent_text } else { look.fg });
            x += s + 4.0;
        }
        if hit.clicked() {
            self.recording = if on { String::new() } else { id.into() };
        } else if on {
            let pressed = ui.input_mut(|i| {
                let mut found = None;
                i.events.retain(|e| match e {
                    Event::Key { key, pressed: true, modifiers, .. } if found.is_none() => {
                        found = Some((*key, *modifiers));
                        false
                    }
                    _ => true,
                });
                found
            });
            match pressed {
                Some((Key::Escape, _)) => self.recording.clear(),
                Some((k, m)) if !m.ctrl && !m.command && !m.alt && !(k >= Key::F1 && k <= Key::F35) => kit.later(|_, d, _| d.toast("Use Ctrl, Alt or a function key", Level::Warning)),
                Some((k, m)) => {
                    let to = describe(k, m);
                    let clash = actions().find(|a| a.0 != id && key_of(&d.prefs, a.0) == to);
                    let id = id.to_string();
                    kit.later(move |_, d, _| match clash {
                        Some(a) => d.toast(format!("{to} is already used by “{}”", a.1), Level::Warning),
                        None => drop(d.prefs.keys.insert(id, to)),
                    });
                    self.recording.clear();
                }
                None => {}
            }
        }
        w
    }

    /// What some settings open under their line.
    fn below(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, e: &Entry, w: f32) {
        let look = kit.look;
        match e.id.as_str() {
            "app.theme" => {
                let faces: Vec<&str> = ["grey", "omp", "dark-tokyo-night", "dark-catppuccin", "dark-gruvbox", "dark-nord", "light-solarized", "alabaster"].into_iter().filter(|n| *n == "omp" || theme::all(&d.themes).any(|t| t["name"] == *n)).collect();
                ui.add_space(4.0);
                let cw = (w - 6.0 - 30.0) / 4.0;
                for row in faces.chunks(4) {
                    let (_, r) = ui.allocate_space(vec2(w, cw / 1.5 + 46.0));
                    for (i, n) in row.iter().enumerate() {
                        let c = Rect::from_min_size(r.min + vec2(3.0 + i as f32 * (cw + 10.0), 0.0), vec2(cw, cw / 1.5));
                        self.face(ui, kit, d, n, c, true);
                    }
                }
                ui.add_space(6.0);
            }
            "app.segments" => {
                const ALL: [[&str; 2]; 7] = [["model", "Model"], ["thinking", "Thinking level"], ["path", "Folder"], ["git", "Git branch"], ["context", "Context used"], ["cost", "Cost"], ["speed", "Speed"]];
                let on = d.prefs.segments.clone();
                let rows = on.iter().filter_map(|id| ALL.iter().find(|a| a[0] == id)).chain(ALL.iter().filter(|a| !on.iter().any(|s| s == a[0])));
                for [id, name] in rows {
                    let (_, r) = ui.allocate_space(vec2(w, 42.0));
                    let is = on.iter().position(|s| s == id);
                    if toggle(ui, kit, r.left_center() + vec2(36.0, 0.0), name, is.is_some()) {
                        kit.later(move |_, d, _| if is.is_some() { d.prefs.segments.retain(|s| s != id) } else { d.prefs.segments.push(id.to_string()) });
                    }
                    ui.painter().text(r.left_center() + vec2(50.0, 0.0), Align2::LEFT_CENTER, name, sans(14.0), if is.is_some() { look.fg } else { look.ink3 });
                    let Some(i) = is else { continue };
                    for (dx, icon, to, can) in [(50.0, "arrow-up", i.wrapping_sub(1), i > 0), (16.0, "arrow-down", i + 1, i + 1 < on.len())] {
                        if button(ui, kit, r.right_center() - vec2(dx, 0.0), 32.0, icon, &format!("Move {name} {}", if dx > 20.0 { "up" } else { "down" })).clicked() && can {
                            kit.later(move |_, d, _| if i.max(to) < d.prefs.segments.len() { d.prefs.segments.swap(i, to) });
                        }
                    }
                }
                ui.add_space(12.0);
            }
            "app.agents" => {
                let mut crew: Vec<(String, String)> = [("task", "Does any job it is given"), ("scout", "Finds its way round a project fast"), ("sonic", "Small changes, quickly"), ("reviewer", "Reviews changes"), ("security-reviewer", "Looks for security holes")].map(|c| (c.0.into(), c.1.into())).into();
                let at = [d.home.as_str(), ".omp", "agent", "agents"].join(&d.sep);
                if let Some(Ok(l)) = kit.get("ls", json!({ "path": at }), 30) {
                    for n in list_of(&l["entries"]).filter_map(|e| e["name"].as_str()?.strip_suffix(".md")) {
                        if !crew.iter().any(|c| c.0 == n) {
                            crew.push((n.into(), "Your own".into()));
                        }
                    }
                }
                let off = names(d, "task.disabledAgents");
                for (id, text) in crew {
                    let (_, r) = ui.allocate_space(vec2(w, 54.0));
                    let on = !off.contains(&id);
                    if toggle(ui, kit, r.left_center() + vec2(36.0, 0.0), &format!("Use {id}"), on) {
                        save_name(kit.hand, d, "task.disabledAgents", &id, on);
                    }
                    ui.painter().text(r.left_center() + vec2(52.0, -10.0), Align2::LEFT_CENTER, human(&id), mid(14.0), if on { look.fg } else { look.ink3 });
                    ui.painter().text(r.left_center() + vec2(52.0, 9.0), Align2::LEFT_CENTER, &text, sans(12.25), look.ink3);
                    let now = val(d, "task.agentModelOverrides")[&id].as_str().unwrap_or_default();
                    self.model_button(ui, kit, d, &format!("agent.{id}"), now, "Its own choice", Some(r.right_center()));
                }
                ui.add_space(8.0);
            }
            "app.secrets" => self.secrets(ui, kit, w),
            id if kit.is_open(&format!("setting {id}"), false) => {
                let v = val(d, id);
                let flat = d.settings[id]["type"] == "array" && list_of(v).all(Value::is_string);
                let now = if flat { names(d, id).join("\n") } else { if v.is_null() { "{}".into() } else { serde_json::to_string_pretty(v).unwrap_or_default() } };
                let key = format!("list {id}");
                let mut text = self.edits.get(&key).cloned().unwrap_or(now.clone());
                let f = Id::unique(&key);
                let has = ui.memory(|m| m.has_focus(f));
                let (_, r) = ui.allocate_space(vec2(w, (text.split('\n').count() + 1).clamp(3, 12) as f32 * 20.6 + 22.0));
                ui.painter().rect_filled(r, 12.0, look.wash);
                if has {
                    ui.painter().rect_stroke(r, 12.0, Stroke::new(1.5, look.accent), StrokeKind::Inside);
                }
                let mut c = ui.new_child(UiBuilder::new().id_salt(&key).max_rect(r.shrink(11.0)));
                let res = ScrollArea::vertical().id_salt(&key).auto_shrink(false).show(&mut c, |ui| ui.add(TextEdit::multiline(&mut text).id(f).font(mono(12.9)).text_color(look.fg).frame(Frame::NONE).margin(Margin::ZERO).desired_width(r.width() - 22.0).desired_rows(2))).inner;
                in_field(ui, kit, &res, false);
                res.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &e.name));
                if res.lost_focus() {
                    self.edits.remove(&key);
                    if text != now {
                        let new = if flat { Ok(json!(text.lines().map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>())) } else { serde_json::from_str(&text) };
                        match new {
                            Ok(v) => save(kit.hand, id, v),
                            Err(_) => {
                                // What was typed stays, so the slip can be put right.
                                self.edits.insert(key, text);
                                let name = e.name.clone();
                                kit.later(move |_, d, _| d.toast(format!("{name}: this is not valid JSON, so it was not saved"), Level::Warning));
                            }
                        }
                    }
                } else if text != now {
                    self.edits.insert(key, text);
                }
                let (_, r) = ui.allocate_space(vec2(w, 38.0));
                ui.painter().text(r.left_center() - vec2(0.0, 6.0), Align2::LEFT_CENTER, if flat { "One per line." } else { "JSON." }, sans(12.25), look.ink3);
            }
            _ => {}
        }
    }
    fn secrets(&mut self, ui: &mut Ui, kit: &mut Kit, w: f32) {
        let look = kit.look;
        let saved = kit.get("secrets", json!({}), 20);
        let list: Vec<Value> = list_of(saved.as_ref().and_then(|r| r.as_deref().ok()).unwrap_or(&Value::Null)).cloned().collect();
        if list.is_empty() {
            let (_, r) = ui.allocate_space(vec2(w, 32.0));
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, if saved.is_none() { "Asking omp…" } else { "None saved." }, sans(12.25), look.ink3);
        }
        for s in list {
            let name = s["name"].as_str().unwrap_or_default().to_string();
            let (_, r) = ui.allocate_space(vec2(w, 40.0));
            art::icon(ui.painter(), "key-round", r.left_center() + vec2(8.0, 0.0), 15.0, look.ink3);
            cut(ui.painter(), r.left_center() + vec2(28.0, 0.0), &format!("@s:{name}"), mono(12.6), look.fg, w - 240.0);
            if self.leaving == name {
                let no = link(ui, kit, r.right_center() - vec2(38.0, 0.0), "Keep", look.ink2);
                let yes = link(ui, kit, r.right_center() - vec2(160.0, 0.0), "Delete for good", look.bad);
                if no.clicked() {
                    self.leaving.clear();
                } else if yes.clicked() {
                    self.leaving.clear();
                    after(kit, "secret-remove", json!({ "name": name }), "secrets", "Deleted");
                }
            } else if button(ui, kit, r.right_center() - vec2(16.0, 0.0), 32.0, "x", &format!("Delete {name}")).clicked() {
                self.leaving = name;
            }
        }
        // Both fields hold what is typed until it is saved; the secret itself is never drawn.
        let (_, r) = ui.allocate_space(vec2(w, 56.0));
        let bw = wide(ui.painter(), "Save", mid(14.0)) + 32.0;
        let fw = (w - bw - 16.0) / 2.0;
        for (i, (key, hint)) in [("secret name", "Name"), ("secret value", "Secret")].into_iter().enumerate() {
            let f = Rect::from_min_size(r.min + vec2(i as f32 * (fw + 8.0), 6.0), vec2(fw, 36.0));
            let now = self.edits.get(key).cloned().unwrap_or_default();
            if let Some(t) = field(ui, kit, &mut self.edits, f, key, "", hint, i == 1, false) {
                self.edits.insert(key.into(), t);
            } else if !self.edits.contains_key(key) && !now.is_empty() && !ui.input(|i| i.key_pressed(Key::Escape)) {
                self.edits.insert(key.into(), now);
            }
        }
        if pill(ui, kit, pos2(r.min.x + w - bw, r.min.y + 6.0), "Save", false, false).clicked() {
            let get = |k: &str| self.edits.get(k).cloned().unwrap_or_default();
            let (name, value) = (get("secret name").trim().to_string(), get("secret value"));
            let fits = !name.is_empty() && !name.starts_with('-') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            if !fits || value.is_empty() {
                kit.later(|_, d, _| d.toast("A name of letters, digits, _ and -, and the secret itself", Level::Warning));
            } else {
                self.edits.retain(|k, _| !k.starts_with("secret "));
                after(kit, "secret-add", json!({ "name": name, "value": value }), "secrets", "Saved. omp can now use it by its name.");
            }
        }
        ui.add_space(8.0);
    }

    /// A theme on a card: its colours, its name, and wearing it when pressed.
    pub fn face(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, name: &str, r: Rect, small: bool) {
        let look = kit.look;
        let on = if d.prefs.theme.is_empty() { name == "grey" } else { d.prefs.theme == name };
        let said = if name == "omp" { "Follow omp".into() } else { human(name) };
        let hit = press(ui, r.with_max_y(r.max.y + if small { 30.0 } else { 34.0 }), ("face", name), &said);
        hit.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &said));
        let up = ui.ctx().animate_bool_with_time(hit.id.with("up"), hit.hovered(), if kit.moving { 0.18 } else { 0.0 });
        let c = r.translate(vec2(0.0, up * if small { -3.0 } else { -4.0 }));
        let of = self.look(d, name).clone();
        swatch(ui.painter(), c, &of, if small { 14.0 } else { 20.0 }, on.then_some(look.accent), look.fg.gamma_multiply(0.12));
        let ink = if on || hit.hovered() { look.fg } else if small { look.ink3 } else { look.ink2 };
        if small {
            let g = ui.painter().layout_job({ let mut j = say(&said, sans(12.25), 15.9, ink, r.width()); j.halign = Align::Center; j });
            ui.painter().galley(pos2(r.center().x, r.max.y + 7.0), g, ink);
        } else {
            cut(ui.painter(), pos2(r.min.x + 4.0, c.max.y + 19.0), &said, if on { mid(14.0) } else { sans(14.0) }, ink, r.width() - 8.0);
        }
        if hit.clicked() {
            let to = if name == "grey" { String::new() } else { name.to_string() };
            kit.later(move |_, d, _| {
                d.prefs.theme = to;
                d.prefs.accent.clear();
            });
        }
    }
    fn picking(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk) {
        let Some((id, mut find)) = self.pick.take() else { return };
        let (key, name) = if let Some(r) = id.strip_prefix("role.") { ("modelRoles", r) } else { ("task.agentModelOverrides", id.trim_start_matches("agent.")) };
        let now = val(d, key)[name].as_str().unwrap_or_default().to_string();
        let title = self.entry(&id).map_or_else(|| format!("Model for {name}"), |e| e.name.clone());
        let mut done = None;
        let shut = sheet(ui, kit, "pick model", 560.0, |ui, kit, w| {
            head(ui, kit, &title, "", w);
            let none = if id == "role.default" { "omp decides" } else if id.starts_with("role.") { "Same as main" } else { "Its own choice" };
            let (_, r) = ui.allocate_space(vec2(w, 38.0));
            let hit = press(ui, r, "none", none);
            if hit.hovered() {
                ui.painter().rect_filled(r, 10.0, kit.look.wash);
            }
            ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, none, mid(14.0), if now.is_empty() { kit.look.accent_text } else { kit.look.fg });
            if hit.clicked() {
                done = Some(String::new());
            }
            let is = model(d, &now).map(|m| m["selector"].clone()).unwrap_or_default();
            if let Some(m) = composer::models(ui, kit, d, &mut find, w, 340.0, |m| m["selector"] == is && !now.is_empty()) {
                done = m["selector"].as_str().map(String::from);
            }
        });
        if let Some(to) = &done {
            save_in(kit.hand, d, key, name, json!(to));
        }
        if done.is_none() && !shut {
            self.pick = Some((id, find));
        }
    }
}
const STEPS: [&str; 3] = ["defaultThinkingLevel", "task.maxEffort", "app.size"];
pub fn cats() -> impl Iterator<Item = &'static Value> {
    list_of(&T["shelves"]).flat_map(|s| list_of(&s[1]))
}
/// Asks the host for a change, and has what depends on it read again.
pub fn after(kit: &Kit, op: &'static str, args: Value, stale: &'static str, said: &'static str) {
    let (h, known) = (kit.hand.clone(), kit.kept.known.clone());
    kit.hand.run(async move {
        h.ask(op, args).await?;
        known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with(stale)).for_each(|k| k.1.stale());
        h.with(|d| d.toast(said, Level::Info));
        Ok(())
    });
}
/// The model a setting names; a thinking level may stand behind it.
pub fn model<'a>(d: &'a Desk, selector: &str) -> Option<&'a Value> {
    let bare = selector.rsplit_once(':').map_or(selector, |x| x.0);
    d.models.iter().find(|m| m["selector"] == selector).or_else(|| d.models.iter().find(|m| m["selector"] == bare))
}
pub fn title3(ui: &mut Ui, look: &Look, text: &str, w: f32) {
    let (_, r) = ui.allocate_space(vec2(w, 25.0));
    ui.painter().text(r.min + vec2(0.0, 9.5), Align2::LEFT_CENTER, text, mid(12.6), look.ink3);
}
fn accents(ui: &mut Ui, kit: &mut Kit, d: &Desk, right: Pos2) {
    let look = kit.look;
    let all = ["", "#e8a33d", "#e5674f", "#d9659b", "#9d7bea", "#5b8def", "#3aa7b8", "#49a86b"];
    let colour = |c: &str| theme::hex(c).map_or(look.fg, |c| Color32::from_rgb(c[0], c[1], c[2]));
    for (i, c) in all.iter().enumerate() {
        let at = right + vec2(i as f32 * 30.0 - 8.0 * 30.0 - 11.0, 0.0);
        let label = if c.is_empty() { "The theme’s own" } else { c };
        let hit = press(ui, Rect::from_center_size(at, vec2(28.0, 34.0)), ("accent", i), label);
        if c.is_empty() {
            ui.painter().circle_stroke(at, 10.2, Stroke::new(1.5, look.hair));
            ui.painter().line_segment([at + vec2(-7.0, 7.0), at + vec2(7.0, -7.0)], Stroke::new(1.6, look.bad));
        } else {
            ui.painter().circle_filled(at, 11.0, colour(c));
        }
        if d.prefs.accent == *c {
            ui.painter().circle_stroke(at, 14.0, Stroke::new(2.0, look.fg));
        }
        if hit.on_hover_text(label).clicked() {
            let c = c.to_string();
            kit.later(move |_, d, _| d.prefs.accent = c);
        }
    }
    let at = right - vec2(11.0, 0.0);
    let hit = press(ui, Rect::from_center_size(at, vec2(28.0, 34.0)), "any accent", "Any colour");
    let round: Vec<Color32> = ["#e5674f", "#e8a33d", "#49a86b", "#3aa7b8", "#5b8def", "#9d7bea", "#e5674f"].iter().map(|c| colour(c)).collect();
    let mut m = Mesh::default();
    m.colored_vertex(at, round[3]);
    for i in 0..=48 {
        let k = i as f32 / 48.0;
        let (a, b) = ((k * 6.0) as usize, ((k * 6.0) as usize + 1).min(6));
        m.colored_vertex(at + Vec2::angled(k * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2) * 11.0, theme::blend(round[a.min(6)], round[b], (k * 6.0).fract()));
        if i > 0 { m.add_triangle(0, i, i + 1) }
    }
    ui.painter().add(m);
    if !d.prefs.accent.is_empty() && !all.contains(&d.prefs.accent.as_str()) {
        ui.painter().circle_stroke(at, 14.0, Stroke::new(2.0, look.fg));
    }
    Popup::menu(&hit).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let mut c = colour(if d.prefs.accent.is_empty() { "#888888" } else { &d.prefs.accent });
        ui.spacing_mut().slider_width = 180.0;
        if color_picker::color_picker_color32(ui, &mut c, color_picker::Alpha::Opaque) {
            kit.later(move |_, d, _| d.prefs.accent = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b()));
        }
    });
}

// ---- themes ----

/// Every theme on one page.
#[derive(Default)]
pub struct Themes {
    find: String,
    kind: usize,
}
impl Themes {
    pub fn page(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, s: &mut Settings, r: Rect) {
        let look = kit.look;
        let pad = (r.width() * 0.045).clamp(18.0, 64.0);
        let whole = (r.width() - pad * 2.0).min(1120.0);
        let x = r.center().x - whole / 2.0;
        let y = r.min.y + 88.0;
        art::lettering(ui.painter(), pos2(x, y - 21.0), "themes", 42.0, look.fg, 9.0);
        let names: Vec<String> = ["grey", "omp"].into_iter().map(String::from).chain(theme::all(&d.themes).skip(1).filter_map(|t| t["name"].as_str().map(String::from))).collect();
        let kw = pick_width(ui.painter(), &["All", "Dark", "Light"]);
        let left = x + art::lettering_width("themes", 42.0) + 36.0;
        if let Some(i) = pick(ui, kit, pos2(left + kw, y), "Kind", &["All", "Dark", "Light"], Some(self.kind)) {
            self.kind = i;
        }
        let f = Rect::from_min_max(pos2((left + kw + 28.0).max(x + whole - 420.0), y - 21.0), pos2(x + whole, y + 21.0));
        search(ui, kit, f, Id::unique("search themes"), &mut self.find, &format!("Search {} themes", names.len()));
        let kind = self.kind;
        let list: Vec<String> = names.into_iter().filter(|n| kind == 0 || s.look(d, n).light == (kind == 2)).collect();
        let list = rank(&list, &self.find, |n| if n == "omp" { "Follow omp".into() } else { human(n) });
        let area = Rect::from_min_max(pos2(x - 8.0, y + 44.0), pos2(x + whole + 14.0, r.max.y));
        let mut c = ui.new_child(UiBuilder::new().id_salt("themes").max_rect(area));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        if list.is_empty() {
            c.painter().text(area.center_top() + vec2(0.0, 60.0), Align2::CENTER_CENTER, format!("No theme matches “{}”.", self.find), sans(14.0), look.ink3);
        }
        let cols = (((whole + 16.0) / 194.0) as usize).max(1);
        let cw = (whole - (cols - 1) as f32 * 16.0) / cols as f32;
        let rh = cw / 1.42 + 32.0 + 24.0;
        ScrollArea::vertical().id_salt("themes").auto_shrink(false).show_rows(&mut c, rh, list.len().div_ceil(cols) + 1, |ui, range| {
            for i in range {
                let (_, b) = ui.allocate_space(vec2(whole, rh));
                for (n, name) in list.iter().skip(i * cols).take(cols).enumerate() {
                    s.face(ui, kit, d, name, Rect::from_min_size(b.min + vec2(8.0 + n as f32 * (cw + 16.0), 10.0), vec2(cw, cw / 1.42)), false);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_setting_has_a_place_and_common_ones_exist() {
        let mut d = Desk::default();
        // the values omp gives, reduced to what matters here
        d.settings = T["meta"].as_object().unwrap().iter().map(|(k, _)| (k.clone(), json!({ "type": "string", "value": "" }))).collect::<Map<_, _>>().into();
        let all = gather(&d);
        let known: Vec<&str> = cats().filter_map(|c| c["id"].as_str()).collect();
        assert!(all.len() > 600 && all.iter().all(|e| known.contains(&e.cat.as_str()) && !e.name.is_empty()));
        assert!(all.iter().filter(|e| e.cat == "advanced").count() < 90);
        let s = Settings { all, query: "dark mode".into(), ..Default::default() };
        assert_eq!(s.find(&d)[0].id, "app.theme");
        assert_eq!(place("providers.openaiWebsockets").1, "OpenAI Codex");
        assert!(belongs("providers.kimi.x", "moonshot-cn") && !belongs("providers.kimi.x", "openai"));
    }
    #[test]
    fn keys_are_written_as_the_web_app_writes_them() {
        assert_eq!(describe(Key::S, Modifiers::CTRL | Modifiers::SHIFT), "Ctrl+Shift+S");
        assert_eq!(describe(Key::Equals, Modifiers::CTRL), "Ctrl+=");
        let p = Prefs::default();
        assert_eq!((key_text(&p, "map").as_str(), key_text(&p, "next").as_str()), ("Ctrl Shift S", "Ctrl Tab"));
        assert_eq!((human("theme.darkMode"), human("dark-nord")), ("Theme dark mode".into(), "Dark nord".into()));
    }
}
