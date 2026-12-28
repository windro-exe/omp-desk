//! The dialogs: what finds commands and sessions, a folder, the limits, the phone, the modes, and any command of omp.
use crate::{
    art, beside,
    composer::{command, level_name, pill, quietly, rank},
    convo::Level,
    desk::{Desk, Hand, View, name_of, session_title},
    form::*,
    pen::*,
    settings::{self, val},
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// The open dialog, and what is typed and chosen in it.
#[derive(Default)]
pub struct Sheets {
    of: &'static str,
    /// Its first drawing: what is to be typed into gets the keys.
    pub fresh: bool,
    pub text: String,
    pub args: String,
    pub at: usize,
    pub tests: bool,
    sub: String,
    sure: bool,
    ran: String,
    path: String,
    /// The folder that is listed, which is not yet the one asked for while that loads.
    listed: Arc<Value>,
    /// The name of a new folder while it is typed, and where it came to be.
    naming: Option<String>,
    made: Arc<Mutex<Option<String>>>,
    address: Option<String>,
    /// The code to get the app with is shown.
    get: bool,
    found: Arc<Mutex<Option<&'static str>>>,
    pub over: Arc<Mutex<bool>>,
    /// A rule was asked for, is there, and is to be asked for anew.
    pub sent: bool,
    pub had: bool,
    pub again: bool,
    shown: crate::views::State,
    /// Every setting, to be found from the command menu.
    known: Vec<Arc<settings::Entry>>,
}

const GROUPS: [(&str, &str, &[&str]); 7] = [
    ("Modes", "sliders-horizontal", &["agent", "plan", "vibe", "precise", "goal", "guided-goal", "loop", "pause", "fast", "ultrafast", "slow", "advisor", "prewalk", "computer", "browser", "skillful", "extended-context", "ratchet"]),
    ("Model", "cpu", &["model", "switch", "modelpreset", "effort", "sampling", "force"]),
    ("Context", "layers", &["context", "compact", "shake", "handoff", "fresh", "reload", "memory", "todo"]),
    ("Beside the chat", "git-fork", &["tan", "schedule", "omfg", "cleanse", "plan-review"]),
    ("Session", "hard-drive", &["session", "rename", "move", "wt", "dirs", "add-dir", "remove-dir", "pin", "unpin", "export", "dump", "share", "retry", "commit", "jobs", "trace"]),
    ("Connections", "plug", &["mcp", "ssh", "plugins", "marketplace", "tools", "security", "forget-approvals"]),
    ("About", "info", &["usage", "stats", "perf", "changelog"]),
];
fn group(name: &str) -> Option<usize> {
    GROUPS.iter().position(|g| g.2.contains(&name))
}
/// Whether a line removes something omp cannot bring back, or gives the session away.
fn destructive(line: &str) -> bool {
    static BAD: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| {
        regex_lite::Regex::new(r"^(share|session delete|session drop|memory (clear|reset)|memory mm delete|mcp remove|ssh remove|marketplace (remove|uninstall)|modelpreset (clear|delete)|jobs kill|todo (rm|drop)|forget-approvals)\b").unwrap()
    });
    BAD.is_match(&line.trim_start_matches('/').split_whitespace().collect::<Vec<_>>().join(" "))
}
fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

/// Commands with a screen of their own go there; the rest get the general form.
fn open_command(h: &Hand, d: &mut Desk, k: &mut Kept, id: &str, c: &Value) {
    let name = s(c, "name");
    k.sheet = None;
    match name {
        "model" | "switch" => k.tab = Some("model"),
        "effort" => k.tab = Some("effort"),
        "compact" => k.sheet = Some("compact"),
        "usage" => k.sheet = Some("usage"),
        "goal" | "context" => k.panel = Some("info"),
        "todo" => k.panel = Some("todos"),
        "add-dir" | "remove-dir" => (k.chosen, k.sheet) = (Some(json!({ "name": "dirs" })), Some("command")),
        "advisor" | "agent" | "plan" | "vibe" | "loop" | "fast" | "slow" | "precise" => k.sheet = Some("modes"),
        "plugins" | "marketplace" => k.act = Some("plugins"),
        "pause" | "plan-review" => quietly(h, id, &format!("/{name}")),
        "schedule" => k.sheet = Some("schedule"),
        "omfg" => (k.chosen, k.sheet) = (Some(c.clone()), Some("omfg")),
        _ if beside::GIVE.iter().any(|g| g.name == name) => k.sheet = beside::GIVE.iter().find(|g| g.name == name).map(|g| g.name),
        _ if s(c, "source") != "builtin" => d.editor = Some((id.into(), format!("/{name} "), crate::desk::Join::Before)),
        _ => {
            k.chosen = Some(c.clone());
            k.sheet = Some("command");
        }
    }
}

/// Shows the view of a command that was typed only to look at it. False when omp has to get the line.
pub fn open_typed(kit: &mut Kit, id: &str, line: &str) -> bool {
    let Some((name, text)) = crate::views::opens(line) else { return false };
    let (c, id) = (json!({ "name": name, "source": "builtin", "text": text }), id.to_string());
    kit.later(move |h, d, k| open_command(h, d, k, &id, &c));
    true
}

#[derive(Clone)]
enum What {
    Act(&'static str),
    Command(Value),
    /// Its file and its folder.
    Session(String, String),
    Project(String),
    /// A part of the settings, or what to look for in them.
    Setting(String, String),
}
impl What {
    /// What the menu remembers it by, if it does.
    fn id(&self) -> String {
        match self {
            What::Act(a) => a.to_string(),
            What::Command(c) => format!("/{}", s(c, "name")),
            _ => String::new(),
        }
    }
}
#[derive(Clone)]
struct Item<T> {
    /// Its name stands over the first entry of each group; empty for none.
    group: String,
    /// Found by these words too.
    also: String,
    icon: String,
    label: String,
    hint: String,
    tag: String,
    key: bool,
    of: T,
}

impl<T> Item<T> {
    fn new(group: impl Into<String>, icon: impl Into<String>, label: impl Into<String>, hint: impl Into<String>, of: T) -> Self {
        Self { group: group.into(), also: String::new(), icon: icon.into(), label: label.into(), hint: hint.into(), tag: String::new(), key: false, of }
    }
}
/// Puts what was found under its groups, the group with the best find first, and takes `most` of each.
fn by_group<T: Clone>(list: Vec<Item<T>>, most: usize) -> Vec<Item<T>> {
    let mut names: Vec<&str> = vec![];
    for x in &list {
        if !names.contains(&x.group.as_str()) {
            names.push(&x.group);
        }
    }
    names.iter().flat_map(|g| list.iter().filter(move |x| x.group == *g).take(most)).cloned().collect()
}

/// Puts a new answer in the place of the old one, once `work` is done.
pub fn put(kit: &Kit, key: &'static str, work: impl Future<Output = Result<Value, String>> + Send + 'static) {
    let (h, known) = (kit.hand.clone(), kit.kept.known.clone());
    kit.hand.run(async move {
        let v = work.await?;
        known.lock().unwrap().entry(key.into()).or_default().value = Some(Ok(Arc::new(v)));
        h.with(|_| ());
        Ok(())
    });
}

/// Asks before a reload that would interrupt or lose something.
fn reload(ui: &mut Ui, kit: &mut Kit, w: f32) {
    let look = kit.look;
    head(ui, kit, "Reload the app?", "", w);
    let text = kit.kept.losing.clone();
    words(ui, kit, say(&text, sans(14.0), 21.0, look.ink2, w), 0.0);
    ui.add_space(20.0);
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    let yes = pill(ui, kit, r.min, "Reload", true, false);
    if yes.clicked() {
        (kit.kept.act, kit.kept.sheet) = (Some("reload now"), None);
    }
    if pill(ui, kit, pos2(yes.rect.max.x + 8.0, r.min.y), "Not now", false, false).clicked() {
        kit.kept.sheet = None;
    }
}

/// A code to scan, black on white whatever the look.
pub fn qr(p: &Painter, r: Rect, l: &Value) {
    p.rect_filled(r, 14.0, Color32::WHITE);
    let cell = r.width() / (l["size"].as_f64().unwrap_or(1.0) as f32 + 6.0);
    let mut m = epaint::Mesh::default();
    for q in s(l, "qr").split('M').filter_map(|q| q.split_once('h')?.0.split_once(' ')).filter_map(|(x, y)| Some(vec2(x.parse().ok()?, y.parse().ok()?))) {
        m.add_colored_rect(Rect::from_min_size(r.min + (q + Vec2::splat(3.0)) * cell, Vec2::splat(cell)), Color32::BLACK);
    }
    p.add(m);
}

impl Sheets {
    /// `home` is the start screen: a folder is only named there, the session begins with the first message.
    pub fn show(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, home: bool) {
        let Some(now) = kit.kept.sheet else {
            if self.of == "command" {
                kit.kept.chosen = None;
                kit.later(|_, d, _| d.capture = None);
            }
            self.of = "";
            return;
        };
        if self.of != now {
            *self = Self { of: now, fresh: true, ..Self::default() };
        }
        let v = d.now();
        let shut = match (now, v) {
            ("palette", _) => self.palette(ui, kit, d),
            ("reload", _) => sheet(ui, kit, now, 460.0, reload),
            ("sessions", _) => self.sessions(ui, kit, d),
            ("folder", _) => sheet(ui, kit, now, 760.0, |ui, kit, w| self.folder(ui, kit, d, w, home)),
            ("usage", _) => sheet(ui, kit, now, 600.0, |ui, kit, w| usage(ui, kit, w)),
            ("phone", _) => sheet(ui, kit, now, 420.0, |ui, kit, w| self.phone(ui, kit, w)),
            ("agent", _) => {
                let over = self.over.clone();
                let out = sheet(ui, kit, now, 680.0, |ui, kit, w| crate::role::page(ui, kit, d, &over, w));
                let saved = std::mem::take(&mut *self.over.lock().unwrap());
                if out || saved || kit.kept.role.is_none() {
                    crate::role::shut(kit, saved);
                }
                false
            }
            ("modes", Some(v)) => sheet(ui, kit, now, 660.0, |ui, kit, w| self.modes(ui, kit, d, v, w)),
            ("compact", Some(v)) => sheet(ui, kit, now, 600.0, |ui, kit, w| self.compact(ui, kit, v, w)),
            ("schedule", Some(v)) => sheet(ui, kit, now, 600.0, |ui, kit, w| beside::later(ui, kit, v, self, w)),
            ("command", Some(v)) => match kit.kept.chosen.clone() {
                Some(c) if crate::views::of(s(&c, "name")).is_some() => {
                    let (view, fresh, mut over) = (crate::views::of(s(&c, "name")).expect("asked"), self.fresh, false);
                    sheet(ui, kit, now, 600.0, |ui, kit, w| over = crate::views::page(ui, kit, d, v, view, &mut self.shown, fresh, w)) || over
                }
                Some(c) => sheet(ui, kit, now, 600.0, |ui, kit, w| self.command(ui, kit, d, v, &c, w)) || std::mem::take(&mut *self.over.lock().unwrap()),
                None => true,
            },
            ("omfg", Some(v)) => sheet(ui, kit, now, 600.0, |ui, kit, w| beside::rule(ui, kit, v, self, w)),
            (name, Some(v)) => match beside::GIVE.iter().find(|g| g.name == name) {
                Some(g) => sheet(ui, kit, now, 600.0, |ui, kit, w| beside::giving(ui, kit, v, g, self, w)),
                None => true,
            },
            _ => true,
        };
        self.fresh = false;
        if shut && kit.kept.sheet == Some(now) {
            kit.kept.sheet = None;
            ui.ctx().request_repaint();
        }
    }

    /// A box to type in over a list to choose from. Gives back whether it shuts, and what was chosen.
    fn picker<T>(&mut self, ui: &Ui, kit: &mut Kit, name: &str, hint: &str, items: &[Item<T>]) -> (bool, Option<usize>) {
        let look = kit.look;
        let window = ui.ctx().content_rect();
        let list = 420.0f32.min(window.height() * 0.6);
        let size = vec2(600.0f32.min(window.width() - 32.0), 58.0 + list + 6.0);
        let id = Id::unique(("picker", name));
        let k = ui.ctx().animate_bool_with_time(id.with("come"), !self.fresh, if kit.moving && !self.fresh { 0.2 } else { 0.0 });
        let r = Rect::from_min_size(pos2(window.center().x - size.x / 2.0, window.height() * 0.11 + (1.0 - k) * 14.0), size);
        let (mut shut, mut done) = (false, None);
        Area::new(id).order(Order::Middle).fixed_pos(window.min).show(ui.ctx(), |ui| {
            ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
            ui.set_opacity(k);
            let back = ui.allocate_rect(window, Sense::click());
            ui.painter().rect_filled(window, 0.0, look.bg.gamma_multiply(0.62));
            ui.interact(r, id.with("plate"), Sense::click());
            ui.painter().add(epaint::Shadow { offset: [0, 14], blur: 44, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(r, 20.0));
            ui.painter().rect_filled(r, 20.0, look.lift);
            let field = id.with("field");
            if self.fresh || !ui.memory(|m| m.has_focus(field)) {
                ui.memory_mut(|m| m.request_focus(field));
            }
            let (step, enter, esc) = ui.input_mut(|i| {
                let mut key = |k| i.consume_key(Modifiers::NONE, k);
                let page = 9 * (key(Key::PageDown) as i64 - key(Key::PageUp) as i64);
                (key(Key::ArrowDown) as i64 - key(Key::ArrowUp) as i64 + page, key(Key::Enter), key(Key::Escape))
            });
            shut = esc || back.clicked();
            art::icon(ui.painter(), "search", pos2(r.min.x + 30.0, r.min.y + 29.0), 16.0, look.accent_text);
            let f = Rect::from_min_max(r.min + vec2(54.0, 0.0), pos2(r.max.x - 22.0, r.min.y + 58.0));
            let mut c = ui.new_child(UiBuilder::new().id_salt("typed").max_rect(f).layout(Layout::left_to_right(Align::Center)));
            c.set_clip_rect(f);
            let was = self.text.clone();
            let res = c.add(TextEdit::singleline(&mut self.text).id(field).hint_text(RichText::new(hint).font(sans(15.4)).color(look.ink3)).font(sans(15.4)).text_color(look.fg).frame(Frame::NONE).margin(Margin::ZERO).desired_width(f.width()));
            in_field(&c, kit, &res, false);
            res.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
            if self.text != was {
                self.at = 0;
                ui.ctx().request_repaint();
            }
            let n = items.len() as i64;
            if n > 0 {
                self.at = if step.abs() == 1 { (self.at as i64 + step).rem_euclid(n) } else { (self.at as i64 + step).clamp(0, n - 1) } as usize;
            }
            let area = Rect::from_min_max(pos2(r.min.x + 6.0, r.min.y + 58.0), r.max - vec2(6.0, 6.0));
            if n == 0 {
                ui.painter().text(area.center_top() + vec2(0.0, 40.0), Align2::CENTER_CENTER, "Nothing matches.", sans(14.0), look.ink3);
            }
            let mut c = ui.new_child(UiBuilder::new().id_salt("rows").max_rect(area));
            c.spacing_mut().item_spacing = Vec2::ZERO;
            let mut scroll = ScrollArea::vertical().id_salt("rows").auto_shrink(false).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden);
            if self.fresh || self.text != was {
                scroll = scroll.vertical_scroll_offset(0.0);
            }
            // Where each row begins; the first of a group leaves room for its name.
            let mut end = 0.0;
            let heads: Vec<bool> = items.iter().enumerate().map(|(i, x)| !x.group.is_empty() && (i == 0 || items[i - 1].group != x.group)).collect();
            let tops: Vec<f32> = heads.iter().map(|h| { let top = end + if *h { 34.0 } else { 0.0 }; end = top + 42.0; top }).collect();
            scroll.show_viewport(&mut c, |ui, seen| {
                let (_, all) = ui.allocate_space(vec2(area.width(), end));
                if step != 0 && n > 0 {
                    let up = if heads[self.at] { 34.0 } else { 0.0 };
                    ui.scroll_to_rect(Rect::from_min_size(all.min + vec2(0.0, tops[self.at] - up), vec2(10.0, 42.0 + up)), None);
                }
                let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
                for i in (0..items.len()).filter(|i| tops[*i] + 42.0 > seen.min.y && tops[*i] - 34.0 < seen.max.y) {
                    let x = &items[i];
                    let q = Rect::from_min_size(all.min + vec2(0.0, tops[i]), vec2(area.width(), 42.0));
                    if heads[i] {
                        ui.painter().text(q.left_top() + vec2(16.0, -13.0), Align2::LEFT_CENTER, &x.group, mid(12.6), look.ink3);
                    }
                    let hit = ui.interact(q, id.with(("row", i)), Sense::click());
                    hit.widget_info(|| WidgetInfo::selected(Role::Button, true, i == self.at, &x.label));
                    if hit.hovered() && moved {
                        self.at = i;
                    }
                    if i == self.at {
                        ui.painter().rect_filled(q, 14.0, look.glow);
                    }
                    let y = q.center().y;
                    let mut left = q.min.x + 16.0;
                    if !x.icon.is_empty() {
                        art::icon(ui.painter(), &x.icon, pos2(left + 8.0, y), 16.0, if i == self.at { look.accent_text } else { look.ink3 });
                        left += 28.0;
                    }
                    let right = ui.painter().text(pos2(q.max.x - 16.0, y), Align2::RIGHT_CENTER, &x.tag, if x.key { mono(12.25) } else { sans(12.25) }, look.ink3).min.x - 12.0;
                    if x.hint.is_empty() {
                        cut(ui.painter(), pos2(left, y), &x.label, mid(14.0), look.fg, right - left);
                    } else {
                        let e = cut(ui.painter(), pos2(left, y), &x.label, mid(14.0), look.fg, right - left).max.x + 12.0;
                        cut(ui.painter(), pos2(e, y), &x.hint, sans(14.0), look.ink3, right - e);
                    }
                    if hit.clicked() {
                        done = Some(i);
                    }
                }
            });
            if enter && n > 0 {
                done = Some(self.at);
            }
        });
        (shut || done.is_some(), done)
    }
    fn palette(&mut self, ui: &Ui, kit: &mut Kit, d: &Desk) -> bool {
        let v = d.now();
        if self.fresh && let Some(v) = v.filter(|v| v.tab.is_none()) {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.ensure(&id).await });
        }
        if self.fresh {
            self.known = settings::gather(d);
        }
        let mut all: Vec<Item<What>> = settings::actions().filter(|a| !matches!(a.0, "palette" | "hosts") && can(d, a.0))
            .map(|(id, label, icon)| Item { tag: settings::key_text(&d.prefs, id), key: true, ..Item::new(settings::group(id), icon, label, "", What::Act(id)) }).collect();
        all.sort_by_key(|x| ["This session", "Go to", "App"].iter().position(|g| *g == x.group));
        let mut more: Vec<(usize, Item<What>)> = v.map_or(vec![], |v| v.commands.iter().map(|c| {
            let (name, from) = (s(c, "name"), s(c, "source"));
            let (at, of, icon) = match (from, group(name)) {
                ("builtin", Some(g)) => (g + 1, format!("Commands: {}", GROUPS[g].0), GROUPS[g].1),
                ("builtin", None) => (0, "Commands".into(), "command"),
                ("skill", _) => (GROUPS.len() + 2, "Skills".into(), "book-open"),
                _ => (GROUPS.len() + 1, "Commands from plugins".into(), "puzzle"),
            };
            (at, Item::new(of, icon, format!("/{name}"), s(c, "description"), What::Command(c.clone())))
        }).collect());
        more.sort_by_key(|x| x.0);
        all.extend(more.into_iter().map(|x| x.1));
        let q = self.text.trim().to_string();
        let items = if q.is_empty() {
            let last: Vec<Item<What>> = d.prefs.recent.iter().filter_map(|id| all.iter().find(|x| x.of.id() == *id).cloned()).take(4).collect();
            all.retain(|x| !last.iter().any(|l| l.of.id() == x.of.id()));
            last.into_iter().map(|x| Item { group: "Last used".into(), ..x }).chain(all).collect()
        } else {
            // Only for what is typed: these are too many to read through.
            all.extend(d.sessions.iter().filter(|x| !x.hidden).map(|x| Item { also: x.first.clone(), ..Item::new("Sessions", "message-square", session_title(x), name_of(&x.cwd), What::Session(x.path.clone(), x.cwd.clone())) }));
            all.extend(d.recent_folders().into_iter().map(|c| Item::new("Projects", "folder-open", name_of(&c).to_string(), d.short(&c), What::Project(c.clone()))));
            all.extend(settings::cats().map(|c| Item::new("Settings", s(c, "icon"), s(c, "name"), s(c, "text"), What::Setting(s(c, "id").into(), String::new()))));
            all.extend(self.known.iter().map(|e| Item { also: settings::also(&e.id).into(), ..Item::new("Settings", "settings", e.name.clone(), e.text.clone(), What::Setting(String::new(), e.name.clone())) }));
            by_group(rank(&all, &q, |e| format!("{} {} {}", e.label, e.hint, e.also)), 6)
        };
        let (shut, done) = self.picker(ui, kit, "Commands", "Search everything", &items);
        if let Some(i) = done {
            let id = items[i].of.id();
            if !id.is_empty() {
                kit.later(move |_, d, _| {
                    d.prefs.recent.retain(|x| *x != id);
                    d.prefs.recent.insert(0, id);
                    d.prefs.recent.truncate(8);
                });
            }
        }
        if let Some(i) = done {
            kit.kept.sheet = None;
            match (&items[i].of, v) {
                (What::Act(a), _) => kit.kept.act = Some(a),
                (What::Command(c), Some(v)) => {
                    let (id, c) = (v.id.clone(), c.clone());
                    kit.later(move |h, d, k| open_command(h, d, k, &id, &c));
                }
                (What::Session(path, cwd), _) => {
                    let (path, cwd) = (path.clone(), cwd.clone());
                    kit.later(move |h, d, k| {
                        h.open_session(d, Some(&path), &cwd, None);
                        k.go = Some("");
                    });
                }
                (What::Project(cwd), _) => (kit.kept.folder, kit.kept.act) = (Some(cwd.clone()), Some("home")),
                (What::Setting(place, name), _) => (kit.kept.wanted, kit.kept.go) = (Some((place.clone(), name.clone())), Some("settings")),
                _ => {}
            }
        }
        shut
    }
    fn sessions(&mut self, ui: &Ui, kit: &mut Kit, d: &Desk) -> bool {
        let all: Vec<Item<usize>> = d.sessions.iter().enumerate().filter(|(_, x)| !x.hidden).map(|(i, x)| {
            Item { tag: format!("{}   {}", name_of(&x.cwd), crate::side::ago(x.modified)), ..Item::new("", "", session_title(x), "", i) }
        }).collect();
        let mut items = rank(&all, &self.text, |i| { let x = &d.sessions[i.of]; format!("{} {} {}", x.title.as_deref().unwrap_or_default(), x.first, name_of(&x.cwd)) });
        items.truncate(200);
        let (shut, done) = self.picker(ui, kit, "Switch session", "Search sessions by name, first message or folder", &items);
        if let Some(i) = done {
            let x = d.sessions[items[i].of].clone();
            kit.later(move |h, d, k| {
                h.open_session(d, Some(&x.path), &x.cwd, None);
                (k.go, k.sheet) = (Some(""), None);
            });
        }
        shut
    }

    fn folder(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, w: f32, home: bool) {
        let look = kit.look;
        let recent: Vec<String> = d.recent_folders().into_iter().take(8).collect();
        if self.fresh {
            self.path = d.now().map(|v| v.cwd.clone()).or(recent.first().cloned()).unwrap_or_else(|| d.home.clone());
            self.args = self.path.clone();
        }
        let start = |kit: &mut Kit, cwd: String| {
            kit.kept.sheet = None;
            if home {
                kit.kept.folder = Some(cwd);
            } else {
                kit.later(move |h, d, k| {
                    h.new_session(d, &cwd);
                    k.go = Some("");
                });
            }
        };
        head(ui, kit, "New session", "Pick the folder omp should work in.", w);
        let narrow = w < 560.0;
        let (a, b) = if narrow { (0.0, w) } else { ((w - 32.0) / 2.15, (w - 32.0) * 1.15 / 2.15) };
        let (_, r) = ui.allocate_space(vec2(w, 392.0));
        if !narrow {
            ui.painter().text(r.min + vec2(0.0, 10.0), Align2::LEFT_CENTER, "Recent", sans(14.0), look.ink3);
            if recent.is_empty() {
                ui.painter().text(r.min + vec2(0.0, 48.0), Align2::LEFT_CENTER, "Folders you use appear here.", sans(14.0), look.ink3);
            }
            for (i, cwd) in recent.iter().enumerate() {
                let q = Rect::from_min_size(r.min + vec2(-10.0, 28.0 + i as f32 * 46.0), vec2(a + 10.0, 46.0)).intersect(r.expand2(vec2(10.0, 0.0)));
                let hit = press(ui, q, ("recent", i), name_of(cwd));
                if hit.hovered() {
                    ui.painter().rect_filled(q, 11.0, look.wash);
                }
                art::icon(ui.painter(), "folder", pos2(q.min.x + 18.0, q.center().y), 15.0, look.ink3);
                cut(ui.painter(), pos2(q.min.x + 36.0, q.center().y - 9.0), name_of(cwd), mid(14.0), look.fg, a - 40.0);
                cut(ui.painter(), pos2(q.min.x + 36.0, q.center().y + 9.0), &d.short(cwd), sans(12.25), look.ink3, a - 40.0);
                if hit.clicked() {
                    start(kit, cwd.clone());
                }
            }
        }
        let x = r.max.x - b;
        ui.painter().text(pos2(x, r.min.y + 10.0), Align2::LEFT_CENTER, "Browse", sans(14.0), look.ink3);
        let answer = kit.get("ls", json!({ "path": self.path }), 5);
        if let Some(Ok(l)) = &answer {
            self.listed = l.clone();
        }
        let wrong = answer.as_ref().and_then(|a| a.as_ref().err()).cloned();
        if button(ui, kit, pos2(x + 16.0, r.min.y + 46.0), 36.0, "arrow-up", "Up one folder").clicked() {
            self.path = s(&self.listed, "parent").into();
            self.args = self.path.clone();
        }
        let f = Rect::from_min_max(pos2(x + 38.0, r.min.y + 27.0), pos2(r.max.x - 42.0, r.min.y + 65.0));
        let res = typed(ui, kit, f, Id::unique("path"), &mut self.args, "Computer", true, false);
        if res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.path = self.args.trim().into();
        }
        if let Some(p) = self.made.lock().unwrap().take() {
            (self.args, self.path, self.naming) = (p.clone(), p, None);
        }
        let can = !self.path.is_empty() && wrong.is_none();
        if button(ui, kit, pos2(r.max.x - 18.0, r.min.y + 46.0), 36.0, "folder-plus", "New folder here").clicked() && can {
            self.naming = if self.naming.is_some() { None } else { Some(String::new()) };
        }
        let mut top = r.min.y + 73.0;
        if let Some(name) = &mut self.naming {
            let bw = wide(ui.painter(), "Create", mid(14.0)) + 32.0;
            let id = Id::unique("new folder");
            if name.is_empty() && !ui.memory(|m| m.has_focus(id)) {
                ui.memory_mut(|m| m.request_focus(id));
            }
            let res = typed(ui, kit, Rect::from_min_max(pos2(x, top), pos2(r.max.x - bw - 8.0, top + 38.0)), id, name, "Name of the new folder", false, false);
            let enter = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if (pill(ui, kit, pos2(r.max.x - bw, top + 1.0), "Create", false, false).clicked() || enter) && !name.trim().is_empty() {
                let dir = Some(s(&self.listed, "path")).filter(|p| !p.is_empty()).unwrap_or(&self.path);
                let (h, made, args) = (kit.hand.clone(), self.made.clone(), json!({ "path": dir, "name": name.trim() }));
                kit.hand.run(async move {
                    let p = h.ask("new-folder", args).await?;
                    *made.lock().unwrap() = p.as_str().map(String::from);
                    h.with(|_| ());
                    Ok(())
                });
            }
            top += 46.0;
        }
        let area = Rect::from_min_max(pos2(x - 6.0, top), r.max);
        let folders: Vec<&str> = if wrong.is_some() { vec![] } else { self.listed["entries"].as_array().into_iter().flatten().filter(|e| e["dir"] == true).filter_map(|e| e["name"].as_str()).collect() };
        if folders.is_empty() {
            let t = wrong.clone().unwrap_or_else(|| if answer.is_none() { "Loading…".into() } else { "No folders inside.".into() });
            let g = ui.painter().layout_job(say(&t, sans(14.0), 21.0, look.ink3, b - 12.0));
            ui.painter().galley(area.min + vec2(12.0, 10.0), g, look.ink3);
        }
        let mut into = None;
        let mut c = ui.new_child(UiBuilder::new().id_salt("folders").max_rect(area));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical().id_salt(("folders", s(&self.listed, "path"))).auto_shrink(false).show_rows(&mut c, 34.0, folders.len(), |ui, range| for i in range {
            let (_, q) = ui.allocate_space(vec2(area.width() - 8.0, 34.0));
            let hit = press(ui, q, ("folder", folders[i]), folders[i]);
            if hit.hovered() {
                ui.painter().rect_filled(q, 10.0, look.wash);
            }
            art::icon(ui.painter(), "folder", pos2(q.min.x + 18.0, q.center().y), 15.0, look.ink3);
            cut(ui.painter(), pos2(q.min.x + 36.0, q.center().y), folders[i], sans(14.0), look.fg, q.width() - 64.0);
            art::icon(ui.painter(), "chevron-right", pos2(q.max.x - 14.0, q.center().y), 13.0, look.ink3);
            if hit.clicked() {
                into = Some(folders[i].to_string());
            }
        });
        if let Some(name) = into {
            let dir = Some(s(&self.listed, "path")).filter(|p| !p.is_empty()).unwrap_or(&self.path).trim_end_matches(['/', '\\']).to_string();
            self.path = if dir.is_empty() { name } else { format!("{dir}{}{name}", d.sep) };
            self.args = self.path.clone();
        }
        ui.add_space(20.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let bw = wide(ui.painter(), "Start here", mid(14.0)) + 32.0;
        let here = d.short(&self.path);
        cut(ui.painter(), r.left_center(), if here.is_empty() { "Computer" } else { &here }, mono(12.6), look.ink2, w - bw - 16.0);
        ui.scope(|ui| {
            if !can {
                ui.set_opacity(0.5);
            }
            if pill(ui, kit, pos2(r.max.x - bw, r.min.y), "Start here", true, false).clicked() && can {
                start(kit, self.path.clone());
            }
        });
    }

    fn phone(&mut self, ui: &mut Ui, kit: &mut Kit, w: f32) {
        let look = kit.look;
        let small = |ui: &mut Ui, kit: &Kit, t: &str| drop(words(ui, kit, say(t, sans(12.25), 17.8, look.ink3, w), 0.0));
        head(ui, kit, "Phone", "The same app on your phone, connected to this computer.", w);
        // A phone may come or go while you look.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        let info = match kit.get("remote", json!({}), 2) {
            None => return small(ui, kit, "Checking…"),
            Some(Err(e)) => return small(ui, kit, &e),
            Some(Ok(v)) => v,
        };
        let key = "remote {}";
        let on = info["on"] == true;
        let (_, r) = ui.allocate_space(vec2(w, 48.0));
        ui.painter().text(r.left_center() - vec2(0.0, 9.0), Align2::LEFT_CENTER, "Allow phone access", sans(14.0), look.fg);
        ui.painter().text(r.left_center() + vec2(0.0, 11.0), Align2::LEFT_CENTER, "Off means nothing listens on your network.", sans(12.25), look.ink3);
        if toggle(ui, kit, r.right_center(), "Allow phone access", on) {
            let h = kit.hand.clone();
            put(kit, key, async move { h.ask("remote", json!({ "on": !on })).await });
        }
        if !on {
            return;
        }
        ui.add_space(16.0);
        words(ui, kit, say("Your phones", sans(14.0), 21.0, look.fg, w), 0.0);
        let phones: Vec<&Value> = info["phones"].as_array().into_iter().flatten().collect();
        if phones.is_empty() {
            small(ui, kit, "None yet. Scan the code below in the omp app.");
        }
        for p in phones {
            let (_, r) = ui.allocate_space(vec2(w, 46.0));
            let here = p["on"] == true || p["watch"] == true;
            let fw = wide(ui.painter(), "Forget", mid(14.0)) + 32.0;
            let room = w - 38.0 - fw;
            crate::art::icon(ui.painter(), "smartphone", pos2(r.min.x + 9.0, r.center().y), 18.0, if here { look.accent_text } else { look.ink3 });
            cut(ui.painter(), pos2(r.min.x + 30.0, r.center().y - 9.0), s(p, "name"), sans(14.0), if here { look.fg } else { look.ink2 }, room);
            let kind = if p["app"] == true { "omp app" } else { "Browser" };
            let since = p["since"].as_f64().unwrap_or(0.0);
            let how = if p["on"] == true { format!("{kind}, open since {}", beside::clock(since)) } else if p["watch"] == true { format!("{kind}, connected for notifications") } else { format!("{kind}, last here {}", match crate::side::ago(since) { t if t == "now" => "just now".into(), t => format!("{t} ago") }) };
            cut(ui.painter(), pos2(r.min.x + 30.0, r.center().y + 10.0), &how, sans(12.25), look.ink3, room);
            let hit = ui.push_id(s(p, "id"), |ui| pill(ui, kit, pos2(r.max.x - fw, r.min.y + 5.0), "Forget", false, true)).inner;
            if hit.on_hover_text("It has to scan a new code to come back").clicked() {
                let (h, id, name) = (kit.hand.clone(), p["id"].clone(), s(p, "name").to_string());
                put(kit, key, async move {
                    let v = h.ask("forget", json!({ "phone": id })).await?;
                    h.with(|d| d.toast(format!("{name} can no longer connect. The pairing code is a new one."), Level::Info));
                    Ok(v)
                });
            }
        }
        ui.add_space(16.0);
        let address = s(&info, "address").to_string();
        words(ui, kit, say("Your own address", sans(14.0), 21.0, look.fg, w), 0.0);
        small(ui, kit, "To connect from anywhere, through a Cloudflare tunnel or any other.");
        ui.add_space(8.0);
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        let bw = wide(ui.painter(), "Save", mid(14.0)) + 32.0;
        let text = self.address.get_or_insert_with(|| address.clone());
        let res = typed(ui, kit, r.with_max_x(r.max.x - bw - 8.0), Id::unique("address"), text, "https://desk.example.com", false, false);
        let enter = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if pill(ui, kit, pos2(r.max.x - bw, r.min.y + 1.0), "Save", false, false).clicked() || enter {
            let (h, to, found) = (kit.hand.clone(), text.trim().to_string(), self.found.clone());
            self.at = 0;
            put(kit, key, async move {
                let v = h.ask("remote", json!({ "address": to })).await?;
                look_there(&h, s(&v, "address"), found);
                Ok(v)
            });
        }
        ui.add_space(8.0);
        let port = info["port"].as_u64().unwrap_or(0);
        if address.is_empty() {
            small(ui, kit, "No tunnel yet? Run this in a terminal and paste the address it prints:");
            let line = format!("cloudflared tunnel --url http://localhost:{port}");
            let (_, r) = ui.allocate_space(vec2(w, 26.0));
            let hit = press(ui, r, "tunnel", &line);
            cut(ui.painter(), r.left_center(), &line, mono(12.25), if hit.hovered() { look.fg } else { look.accent_text }, w);
            if hit.on_hover_text("Copy").clicked() {
                kit.kept.clip = Some(line);
                kit.later(|_, d, _| d.toast("Copied", Level::Info));
            }
        } else {
            let found = *self.found.lock().unwrap();
            if found.is_none() {
                look_there(kit.hand, &address, self.found.clone());
            }
            let text = match found {
                Some("yes") => "It works: this address reaches your computer.".into(),
                Some("no") => format!("Nothing answers there. Is the tunnel running, and does it lead to localhost:{port}?"),
                Some(_) => "Trying it…".into(),
                None => String::new(),
            };
            if !text.is_empty() {
                small(ui, kit, &text);
            }
            if matches!(found, Some("yes" | "no")) {
                let (_, r) = ui.allocate_space(vec2(w, 28.0));
                if link(ui, kit, r.left_center(), "Try again", look.accent_text).clicked() {
                    look_there(kit.hand, &address, self.found.clone());
                }
            }
        }
        ui.add_space(12.0);
        let links: Vec<&Value> = info["links"].as_array().into_iter().flatten().collect();
        let Some(l) = links.get(self.at).or(links.first()) else { return };
        if links.len() > 1 {
            let names: Vec<&str> = links.iter().map(|l| s(l, "name")).collect();
            let (_, r) = ui.allocate_space(vec2(w, 36.0));
            let pw = pick_width(ui.painter(), &names);
            if let Some(i) = pick(ui, kit, pos2(r.center().x + pw / 2.0, r.center().y), "Network", &names, Some(self.at.min(links.len() - 1))) {
                self.at = i;
            }
            ui.add_space(16.0);
        }
        // A phone that scans a dead address only ever says that it lost the connection.
        if s(l, "name") == "Your address" && *self.found.lock().unwrap() == Some("no") {
            words(ui, kit, say("Your address does not answer, so there is no code for it. Save one that works above, or start its tunnel and try again.", sans(14.0), 21.0, look.warn, w), 0.0);
            return;
        }
        let (_, r) = ui.allocate_space(vec2(w, 216.0));
        let r = Rect::from_center_size(r.center(), Vec2::splat(216.0));
        qr(ui.painter(), r, l);
        ui.add_space(16.0);
        let g = pretty(ui.painter(), "Scan it in the omp app. Your phone's own camera opens it in the browser instead.", sans(14.0), 21.0, look.fg, w - 20.0);
        let (_, r) = ui.allocate_space(vec2(w, g.size().y));
        ui.painter().galley(pos2(r.center().x - g.size().x / 2.0, r.min.y), g, look.fg);
        ui.add_space(14.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let both = wide(ui.painter(), "Copy link", mid(14.0)) + wide(ui.painter(), "Unpair all", mid(14.0)) + 70.0;
        let a = pill(ui, kit, pos2(r.center().x - both / 2.0, r.min.y), "Copy link", false, false);
        if a.clicked() {
            kit.kept.clip = Some(s(l, "url").into());
            kit.later(|_, d, _| d.toast("Copied", Level::Info));
        }
        if pill(ui, kit, pos2(a.rect.max.x + 6.0, r.min.y), "Unpair all", false, true).clicked() {
            let h = kit.hand.clone();
            put(kit, key, async move {
                let v = h.ask("unpair", json!({})).await?;
                h.with(|d| d.toast("Every paired phone was disconnected. The old code no longer works.", Level::Info));
                Ok(v)
            });
        }
        ui.add_space(14.0);
        let safe = if s(l, "url").starts_with("https:") { "In a browser the page comes through your tunnel, so use one you trust; the app brings its own." } else { "In a browser the page itself is not, so open it only on a network you trust." };
        let t = format!("Anyone with this code can run commands on this computer. Messages are always sealed. {safe}");
        words(ui, kit, say(&t, sans(14.0), 21.0, look.ink3, w), 0.0);
        ui.add_space(22.0);
        words(ui, kit, say("The app for Android", sans(14.0), 21.0, look.fg, w), 0.0);
        small(ui, kit, "Always the newest version, from the project's page on GitHub.");
        ui.add_space(8.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        // The pairing code above has a "Copy link" too.
        ui.push_id("app", |ui| {
            let a = pill(ui, kit, r.min, if self.get { "Hide code" } else { "Show as code" }, false, false);
            let b = pill(ui, kit, pos2(a.rect.max.x + 6.0, r.min.y), "Copy link", false, false);
            if b.clicked() {
                kit.kept.clip = Some(crate::setup::APK.into());
                kit.later(|_, d, _| d.toast("Copied", Level::Info));
            }
            if pill(ui, kit, pos2(b.rect.max.x + 6.0, r.min.y), "Download", false, false).clicked() {
                let h = kit.hand.clone();
                kit.hand.run(async move { h.ask("browse", json!({ "url": crate::setup::APK })).await });
            }
            if a.clicked() {
                self.get = !self.get;
            }
            if self.get {
                static CODE: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| crate::host::code(crate::setup::APK));
                ui.add_space(16.0);
                let (_, r) = ui.allocate_space(vec2(w, 216.0));
                qr(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(216.0)), &CODE);
                ui.add_space(14.0);
                words(ui, kit, say("Scan it with your phone's camera and install the app. Then scan the pairing code above in it.", sans(14.0), 21.0, look.ink3, w), 0.0);
                if a.clicked() {
                    ui.scroll_to_cursor(Some(Align::BOTTOM));
                }
            }
        });
    }

    fn modes(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, w: f32) {
        let look = kit.look;
        head(ui, kit, "Modes", "How omp works in this session.", w);
        if self.fresh && v.tab.is_none() {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.ensure(&id).await });
        }
        let st = &v.st;
        if !st["sessionId"].is_string() {
            words(ui, kit, say("Starting omp…", sans(14.0), 21.0, look.ink3, w), 0.0);
            return;
        }
        let title = |ui: &mut Ui, t: &str| {
            let (_, r) = ui.allocate_space(vec2(w, 30.0));
            ui.painter().text(r.min + vec2(0.0, 10.0), Align2::LEFT_CENTER, t, sans(14.0), look.ink3);
        };
        let hint = |ui: &mut Ui, kit: &Kit, t: &str| { ui.add_space(8.0); words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0); };
        title(ui, "Agent");
        crate::role::of_session(ui, kit, v, w, 224.0, Some("modes"));
        hint(ui, kit, "Who omp is in this session. Your agents are there in every project, and in the terminal with /agent.");
        ui.add_space(20.0);

        title(ui, "Approvals");
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        const ASKS: [[&str; 2]; 4] = [["always-ask", "Always ask"], ["always-ask-cached", "Ask and remember"], ["write", "Ask for commands"], ["yolo", "Never ask"]];
        let names = ASKS.map(|a| a[1]);
        if let Some(i) = pick(ui, kit, r.left_center() + vec2(pick_width(ui.painter(), &names), 0.0), "Tool approvals", &names, ASKS.iter().position(|a| val(d, "tools.approvalMode") == a[0])) {
            settings::save(kit.hand, "tools.approvalMode", json!(ASKS[i][0]));
        }
        hint(ui, kit, "Applies to every session, in the terminal too.");
        ui.add_space(20.0);
        let levels: Vec<&str> = st["thinkingLevels"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        if !levels.is_empty() {
            title(ui, "Thinking");
            let (_, r) = ui.allocate_space(vec2(w, 36.0));
            let names: Vec<&str> = levels.iter().map(|l| level_name(l)).collect();
            let now = st["configuredThinkingLevel"].as_str().or(st["thinkingLevel"].as_str());
            if let Some(i) = pick(ui, kit, r.left_center() + vec2(pick_width(ui.painter(), &names), 0.0), "Thinking level", &names, levels.iter().position(|l| Some(*l) == now)) {
                command(kit.hand, &v.id, "set_thinking_level", json!({ "level": levels[i] }));
            }
            ui.add_space(12.0);
        }

        let on = |k: &str| st[k] == true;
        let told = v.told();
        let (vibe, precise) = (v.vibe(), told["precise"] == true);
        // Plan, vibe, precise and a goal shut each other out, as in omp's terminal.
        let taken = |own: &str| if on("planModeEnabled") { Some("Leave plan mode first") } else if st["goal"]["enabled"] == true || st["goal"]["goal"]["status"] == "paused" { Some("Drop the goal first") } else if own != "vibe" && vibe { Some("Leave vibe mode first") } else if own != "precise" && precise { Some("Leave precise mode first") } else { None };
        let line = |name: &str, on: bool| format!("/{name} {}", if on { "off" } else { "on" });
        enum Do { Say(String), Tell(&'static str), Browser }
        let rows: Vec<(&str, &str, &str, bool, Option<&str>, Do)> = vec![
            ("clipboard-list", "Plan", "Read only. omp writes a plan and waits for your approval before it edits.", on("planModeEnabled"), if vibe { Some("Not while Vibe is on.") } else if precise { Some("Not while Precise is on.") } else { None }, Do::Say(line("plan", on("planModeEnabled")))),
            ("bot", "Vibe", "You give directions. omp hands the work to its own workers, checks it and never edits itself.", vibe, if vibe { None } else { taken("vibe") }, Do::Say("/vibe".into())),
            ("crosshair", "Precise", "After each answer omp checks its own work for cut corners, and goes on when it finds some.", precise, if precise { None } else { taken("precise") }, Do::Say("/precise".into())),
            ("eye", "Advisor", "A second model reviews each turn and passes notes to the main one.", on("advisorEnabled"), None, Do::Say(line("advisor", on("advisorEnabled")))),
            ("zap", "Fast", "Priority service. Quicker replies at a higher price.", on("fastModeEnabled"), if on("fastModeSupported") || on("fastModeEnabled") { None } else { Some("This model has no fast service.") }, Do::Tell("set_fast_mode")),
            ("turtle", "Slow", "Low priority. Cheaper, and easier on usage limits.", on("slowModeEnabled"), if on("slowModeSupported") { None } else { Some("This model has no low-priority service.") }, Do::Tell("set_slow_mode")),
            ("maximize-2", "Extended context", "Use the model's larger context window.", on("extendedContextEnabled"), None, Do::Say(line("extended-context", on("extendedContextEnabled")))),
            ("monitor", "Computer use", "Let omp see the screen and use the mouse and keyboard.", on("computerActive"), None, Do::Say("/computer".into())),
            ("globe", "Show the browser", "When omp uses a browser, let it open a window you can watch.", val(d, "browser.headless") == false, None, Do::Browser),
            ("pause", "Pause", "Hold every agent at its next step, until you switch this off.", !told["paused"].is_null(), None, Do::Say("/pause".into())),
            ("archive", "Auto-compact", "Summarise older messages when the context fills up.", on("autoCompactionEnabled"), None, Do::Tell("set_auto_compaction")),
        ];
        for (icon, name, text, now, off, does) in rows {
            if !mode_row(ui, kit, icon, name, off.unwrap_or(text), now, off.is_some(), w) {
                continue;
            }
            match does {
                Do::Say(l) => quietly(kit.hand, &v.id, &l),
                Do::Tell(k) => command(kit.hand, &v.id, k, json!({ "enabled": !now })),
                Do::Browser => {
                    let (h, id) = (kit.hand.clone(), v.id.clone());
                    kit.hand.run(async move {
                        h.quietly(&id, if now { "/browser headless" } else { "/browser visible" }).await?;
                        h.with(|d| d.settings["browser.headless"]["value"] = json!(now));
                        Ok(())
                    });
                }
            }
        }
        for f in &crate::plugs::added(kit).switches {
            let now = v.status.get(&f.status).is_some_and(|s| !s.is_empty());
            let text = if f.say.is_empty() { format!("From {}", f.from) } else { f.say.clone() };
            if mode_row(ui, kit, &f.icon, &f.name, &text, now, false, w) {
                quietly(kit.hand, &v.id, if now { &f.off } else { &f.on });
            }
        }
        ui.add_space(20.0);

        title(ui, "Goal and loop");
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        let g = pill(ui, kit, r.min + vec2(0.0, 1.0), if st["goal"]["goal"].is_object() { "View goal" } else { "Set a goal" }, false, false);
        if g.clicked() {
            (kit.kept.sheet, kit.kept.panel) = (None, Some("info"));
        }
        let x = g.rect.max.x + 6.0;
        if st["loop"].is_object() {
            if pill(ui, kit, pos2(x, r.min.y + 1.0), "Stop loop", false, true).clicked() {
                quietly(kit.hand, &v.id, "/loop off");
            }
        } else {
            let f = Rect::from_min_size(pos2(x, r.min.y), vec2(200.0, 38.0));
            typed(ui, kit, f, Id::unique("loop"), &mut self.args, "Loop limit: 5, or 30m", false, false);
            if pill(ui, kit, pos2(f.max.x + 6.0, r.min.y + 1.0), "Start loop", false, false).clicked() {
                quietly(kit.hand, &v.id, format!("/loop {}", self.args.trim()).trim());
            }
        }
        hint(ui, kit, "A loop sends your next prompt again after each reply, until the limit.");
        ui.add_space(20.0);

        title(ui, "Beside the conversation");
        let mut list = vec![("audio-lines", if v.live.is_some() { "End the talk" } else { "Talk to omp" }, "With the computer’s microphone and speakers", "talk"), ("clock", "Send later", "At a time, or when your limit resets", "schedule")];
        list.extend(beside::GIVE.iter().map(|g| (g.icon, g.title, g.text.split(". ").next().unwrap_or_default().trim_end_matches('.'), g.name)));
        if let Some(i) = go_list(ui, kit, &list.iter().map(|x| (x.0, x.1, x.2)).collect::<Vec<_>>(), true, w) {
            let what = list[i].3;
            kit.kept.sheet = None;
            if what == "talk" { kit.kept.act = Some("talk") } else { kit.kept.sheet = Some(what) }
        }
        ui.add_space(20.0);

        title(ui, "In omp’s own terminal");
        let list = [("square-terminal", "Go on there", "Closes the session here and opens it there"), ("radio", "Share it live", "Others can watch or join by a link"), ("video", "Record it", "Films the terminal as you work")];
        if let Some(i) = go_list(ui, kit, &list, !v.busy(), w) {
            let (h, id, line) = (kit.hand.clone(), v.id.clone(), ["", "/collab", "/record"][i]);
            kit.kept.sheet = None;
            kit.hand.run(async move { h.hand_over(&id, line).await });
        }
        hint(ui, kit, "omp can share and record only from its terminal. The command waits there until you press Enter. Sharing sends the session through a relay server.");
        ui.add_space(20.0);

        title(ui, "Messages sent while omp works");
        const BY: [[&str; 2]; 2] = [["one-at-a-time", "One by one"], ["all", "Together"]];
        for (text, key, kind, all) in [("Interrupt the current step", "interruptMode", "set_interrupt_mode", [["immediate", "At once"], ["wait", "After the step"]]), ("Deliver steering messages", "steeringMode", "set_steering_mode", BY), ("Deliver follow-ups", "followUpMode", "set_follow_up_mode", BY)] {
            let (_, r) = ui.allocate_space(vec2(w, 48.0));
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, text, sans(14.0), look.fg);
            if let Some(i) = pick(ui, kit, r.right_center(), text, &all.map(|a| a[1]), all.iter().position(|a| st[key] == a[0])) {
                command(kit.hand, &v.id, kind, json!({ "mode": all[i][0] }));
            }
        }
    }

    fn compact(&mut self, ui: &mut Ui, kit: &mut Kit, v: &View, w: f32) {
        const HOW: [[&str; 3]; 7] = [
            ["", "Standard", "omp's configured method."],
            ["soft", "Summary", "A model writes a summary of the older messages."],
            ["handoff", "Handoff", "A document written for a fresh start."],
            ["shake", "Shake", "Drops heavy tool output. No model call."],
            ["remote", "Provider", "The provider's own compaction, where it has one."],
            ["smolscan", "Smolscan", "A small model picks what to keep."],
            ["snapcompact", "Snapshot", "Packs old turns into images."],
        ];
        let look = kit.look;
        head(ui, kit, "Compact context", "Older messages stay in the file; omp stops sending them.", w);
        for (i, [_, name, text]) in HOW.iter().enumerate() {
            let (_, r) = ui.allocate_space(vec2(w, 58.0));
            let r = r.with_max_y(r.max.y - 2.0);
            let hit = press(ui, r, ("how", i), name);
            hit.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, self.at == i, *name));
            if self.at == i || hit.hovered() {
                ui.painter().rect_filled(r, 12.0, if self.at == i { look.glow } else { look.wash });
            }
            let c = r.min + vec2(20.0, 19.0);
            ui.painter().circle_stroke(c, if self.at == i { 5.5 } else { 7.25 }, if self.at == i { Stroke::new(5.0, look.accent) } else { Stroke::new(1.5, look.ink3) });
            ui.painter().text(r.min + vec2(40.0, 19.0), Align2::LEFT_CENTER, *name, sans(14.0), look.fg);
            ui.painter().text(r.min + vec2(40.0, 38.0), Align2::LEFT_CENTER, *text, sans(12.25), look.ink3);
            if hit.clicked() {
                self.at = i;
            }
        }
        ui.add_space(14.0);
        let (_, r) = ui.allocate_space(vec2(w, 40.0));
        let res = typed(ui, kit, r, Id::unique("focus"), &mut self.text, "What must be kept? (optional)", false, false);
        let enter = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        ui.add_space(16.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let bw = wide(ui.painter(), "Compact", mid(14.0)) + 32.0;
        if pill(ui, kit, pos2(r.max.x - bw, r.min.y), "Compact", true, false).clicked() || enter {
            let (h, id, how, focus) = (kit.hand.clone(), v.id.clone(), HOW[self.at][0], self.text.trim().to_string());
            kit.kept.sheet = None;
            if how.is_empty() {
                command(kit.hand, &v.id, "compact", if focus.is_empty() { json!({}) } else { json!({ "customInstructions": focus }) });
            } else {
                kit.hand.run(async move { h.prompt(&id, format!("/compact {how} {focus}").trim(), vec![], None).await });
            }
        }
    }

    /// Any command of omp, with its parts, its words and what it printed.
    fn command(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, c: &Value, w: f32) {
        let look = kit.look;
        let name = s(c, "name");
        head(ui, kit, &format!("/{name}"), s(c, "description"), w);
        let subs: Vec<&Value> = c["subcommands"].as_array().into_iter().flatten().collect();
        let line = ["/".to_string() + name, self.sub.clone(), self.args.trim().into()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        let out = d.capture.as_ref().filter(|c| c.view == v.id);
        let running = out.is_some_and(|c| c.running);
        let mut go = false;
        if !subs.is_empty() {
            let names: Vec<&str> = subs.iter().map(|x| s(x, "name")).collect();
            if let Some(i) = chips(ui, kit, &names, names.iter().position(|n| *n == self.sub), w, true) {
                self.sub = if self.sub == names[i] { String::new() } else { names[i].into() };
                self.sure = false;
            }
            ui.add_space(12.0);
        }
        let now = subs.iter().find(|x| s(x, "name") == self.sub);
        if let Some(t) = now.map(|x| s(x, "description")).filter(|t| !t.is_empty()) {
            words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0);
            ui.add_space(12.0);
        }
        let wants = s(&c["input"], "hint");
        if !subs.is_empty() || !wants.is_empty() {
            let hint = now.map(|x| s(x, "usage")).filter(|t| !t.is_empty()).or(Some(wants).filter(|t| self.sub.is_empty() && !t.is_empty())).unwrap_or("Arguments (optional)");
            let (_, r) = ui.allocate_space(vec2(w, 40.0));
            let id = Id::unique("args");
            if self.fresh {
                ui.memory_mut(|m| m.request_focus(id));
            }
            let was = self.args.clone();
            let res = typed(ui, kit, r, id, &mut self.args, hint, false, false);
            go |= res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            self.sure &= was == self.args;
            ui.add_space(16.0);
        }
        if self.sure {
            let (_, r) = ui.allocate_space(vec2(w, 34.0));
            art::icon(ui.painter(), "triangle-alert", r.left_center() + vec2(7.0, -5.0), 14.0, look.warn);
            ui.painter().text(r.left_center() + vec2(24.0, -5.0), Align2::LEFT_CENTER, "This cannot be undone. Run it again to confirm.", sans(14.0), look.warn);
        }
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let t = if running { "Running…" } else if self.sure { "Yes, run it" } else { "Run" };
        let bw = wide(ui.painter(), t, mid(14.0)) + 32.0;
        cut(ui.painter(), r.left_center(), &line, mono(12.6), look.ink2, w - bw - 16.0);
        go |= pill(ui, kit, pos2(r.max.x - bw, r.min.y), t, true, false).clicked();
        if go && !running {
            if destructive(&line) && !self.sure {
                self.sure = true;
            } else {
                (self.sure, self.ran) = (false, line.clone());
                let (h, id, over) = (kit.hand.clone(), v.id.clone(), self.over.clone());
                // Commands that hand work to the model belong in the conversation.
                kit.hand.run(async move {
                    if h.run_command(&id, &line).await? {
                        *over.lock().unwrap() = true;
                        h.with(|_| ());
                    }
                    Ok(())
                });
            }
        }
        if self.ran.is_empty() {
            return;
        }
        ui.add_space(20.0);
        let text = strip(&out.map_or(String::new(), |c| c.lines.join("\n\n")));
        if text.trim().is_empty() {
            words(ui, kit, say(if running { "Running…" } else { "Done. omp printed nothing." }, sans(14.0), 21.0, look.ink3, w), 0.0);
            return;
        }
        let marked = text.lines().any(|l| l.trim_start().starts_with(['|', '#', '*', '-']));
        let text = if marked { text } else { format!("```\n{text}\n```") };
        reply(ui, kit, &text, 0.0, w, crate::card::note_ink(look), Where { cwd: &v.cwd, view: &v.id, explorer: &d.explorer, git: &v.git });
    }
}

/// Whether an action has anything to act on now.
pub fn can(d: &Desk, id: &str) -> bool {
    match id {
        "model" | "modes" | "thinking" | "todos" | "agents" | "changes" | "files" | "tree" | "aside" | "info" | "close" | "compact" | "clear" | "retry" | "later" | "tan" | "talk" | "pause" => d.now().is_some(),
        "restart" | "terminal" => d.now().is_some_and(|v| !v.busy()),
        "copy-file" => d.now().is_some_and(|v| v.path.is_some()),
        _ => true,
    }
}

/// Asks the address for the page this computer gives phones. The key is not sent.
fn look_there(h: &Hand, address: &str, found: Arc<Mutex<Option<&'static str>>>) {
    if address.is_empty() {
        *found.lock().unwrap() = None;
        return;
    }
    *found.lock().unwrap() = Some("looking");
    let (me, address) = (h.clone(), address.to_string());
    h.run(async move {
        let mut c = tokio::process::Command::new("curl");
        c.args(["-sfL", "-m", "12", "--", &address]);
        #[cfg(windows)]
        c.creation_flags(0x0800_0000); // no console window
        let yes = c.output().await.is_ok_and(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).contains("<title>omp</title>"));
        *found.lock().unwrap() = Some(if yes { "yes" } else { "no" });
        me.with(|_| ());
        Ok(())
    });
}
fn usage(ui: &mut Ui, kit: &mut Kit, w: f32) {
    let look = kit.look;
    head(ui, kit, "Usage limits", "How much of each signed-in plan is used.", w);
    let empty = |ui: &mut Ui, kit: &Kit, t: &str| drop(words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0));
    match kit.get("usage", json!({}), 300) {
        None => empty(ui, kit, "Asking your providers…"),
        Some(Err(e)) => empty(ui, kit, &e),
        Some(Ok(u)) => {
            let all: Vec<&Value> = u["reports"].as_array().into_iter().flatten().collect();
            if all.is_empty() {
                empty(ui, kit, "None of your providers report limits.");
            }
            for r in all {
                let (_, q) = ui.allocate_space(vec2(w, 38.0));
                let y = q.min.y + 12.0;
                let e = ui.painter().text(pos2(q.min.x, y), Align2::LEFT_CENTER, s(r, "provider"), mid(14.0), look.fg).max.x;
                let plan = s(&r["metadata"], "planType");
                if !plan.is_empty() {
                    let t = Rect::from_min_size(pos2(e + 10.0, y - 11.0), vec2(wide(ui.painter(), plan, sans(12.25)) + 16.0, 22.0));
                    ui.painter().rect_filled(t, 7.0, look.wash);
                    ui.painter().text(t.center(), Align2::CENTER_CENTER, plan, sans(12.25), look.ink2);
                }
                ui.painter().text(pos2(q.max.x, y), Align2::RIGHT_CENTER, s(&r["metadata"], "email"), sans(12.25), look.ink3);
                crate::providers::limits(ui, kit, r, w);
                ui.add_space(24.0);
            }
        }
    }
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    let bw = wide(ui.painter(), "Refresh", mid(14.0)) + 32.0;
    if pill(ui, kit, pos2(r.max.x - bw, r.min.y), "Refresh", false, false).clicked() {
        kit.forget("usage");
    }
}
#[allow(clippy::too_many_arguments)]
fn mode_row(ui: &mut Ui, kit: &mut Kit, icon: &str, name: &str, text: &str, on: bool, off: bool, w: f32) -> bool {
    let look = kit.look;
    let g = ui.painter().layout_job(say(text, sans(14.0), 19.6, look.ink3, w - 34.0 - 52.0));
    let (_, r) = ui.allocate_space(vec2(w, (g.size().y + 37.0).max(60.0)));
    let y = r.center().y - (g.size().y + 21.0) / 2.0;
    art::icon(ui.painter(), icon, pos2(r.min.x + 8.0, r.center().y), 17.0, if on { look.accent_text } else { look.ink3 });
    ui.painter().text(pos2(r.min.x + 34.0, y + 10.5), Align2::LEFT_CENTER, name, mid(14.0), if off { look.ink3 } else { look.fg });
    ui.painter().galley(pos2(r.min.x + 34.0, y + 21.0), g, look.ink3);
    !off && toggle(ui, kit, r.right_center(), name, on)
}
fn go_list(ui: &mut Ui, kit: &Kit, list: &[(&str, &str, &str)], can: bool, w: f32) -> Option<usize> {
    let look = kit.look;
    let cols = if w > 540.0 { 2 } else { 1 };
    let cw = (w + 24.0 - (cols - 1) as f32 * 8.0) / cols as f32;
    let mut done = None;
    for (n, row) in list.chunks(cols).enumerate() {
        let small: Vec<_> = row.iter().map(|x| ui.painter().layout_job(say(x.2, sans(12.25), 17.2, look.ink3, cw - 52.0))).collect();
        let tall = small.iter().map(|g| g.size().y).fold(0.0, f32::max) + 39.0;
        let (_, r) = ui.allocate_space(vec2(w, tall + 2.0));
        for (i, (x, g)) in row.iter().zip(small).enumerate() {
            let c = Rect::from_min_size(r.min + vec2(-12.0 + i as f32 * (cw + 8.0), 0.0), vec2(cw, tall));
            let hit = press(ui, c, ("go", x.1), x.1);
            if hit.hovered() && can {
                ui.painter().rect_filled(c, 12.0, look.wash);
            }
            art::icon(ui.painter(), x.0, c.min + vec2(20.0, 19.5), 16.0, look.ink3);
            ui.painter().text(c.min + vec2(40.0, 19.5), Align2::LEFT_CENTER, x.1, sans(14.0), if can { look.fg } else { look.ink3 });
            ui.painter().galley(c.min + vec2(40.0, 30.0), g, look.ink3);
            if hit.clicked() && can {
                done = Some(n * cols + i);
            }
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asks_before_what_cannot_be_undone() {
        for l in ["/share", "/session delete x", "/session   delete", "/memory clear", "/jobs kill 3", "/forget-approvals"] {
            assert!(destructive(l), "{l}");
        }
        for l in ["/shared", "/session info", "/memory", "/jobs", "/todo add rm"] {
            assert!(!destructive(l), "{l}");
        }
    }
}
