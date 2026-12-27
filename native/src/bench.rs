//! The panel beside the conversation: todos, agents, changes, files, history, side questions, the session itself, and what plugins add.
use crate::{
    art,
    card::{self, Call, note_ink, running},
    chat,
    composer::{command, pill, rank, write_in},
    convo::{Block, Convo, Kind, Level},
    desk::{Desk, Hand, Join, View, name_of, tier},
    form::{pick, pick_width},
    md,
    pen::*,
    plugs,
    side::ago,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    path::MAIN_SEPARATOR,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const PANELS: [(&str, &str, &str); 7] = [("todos", "list-todo", "Todos"), ("agents", "bot", "Agents"), ("changes", "file-diff", "Changes"), ("files", "files", "Files"), ("tree", "list-tree", "History"), ("aside", "message-circle-question-mark", "Side question"), ("info", "gauge", "Session")];

/// What a subagent has said so far, read on from where the last look ended.
#[derive(Default)]
struct Log {
    of: String,
    from: Value,
    entries: Vec<Value>,
    convo: Convo,
    busy: bool,
    asked: Option<Instant>,
}
/// The Git step that is being taken, and the message omp wrote.
#[derive(Default)]
struct Doing {
    what: &'static str,
    said: Option<String>,
}
#[derive(Default)]
pub struct Bench {
    of: (String, &'static str),
    since: f64,
    /// The workers of Vibe, under the panel.
    pub stage: crate::chat::Stage,
    /// Stays drawn while the panel slides away.
    pub last: &'static str,
    text: String,
    message: String,
    doing: Arc<Mutex<Doing>>,
    git: Value,
    root: String,
    dir: String,
    file: String,
    line: usize,
    /// The line or the file is brought into view once.
    jump: Option<String>,
    find: String,
    source: Option<(Arc<Value>, String, text::LayoutJob)>,
    log: Arc<Mutex<Log>>,
    tree: Option<Said>,
    all: bool,
    follow: String,
}
fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn join(a: &str, b: &str) -> String {
    format!("{}{MAIN_SEPARATOR}{b}", a.trim_end_matches(['/', '\\']))
}
fn plain(p: &str) -> String {
    p.replace('\\', "/").trim_end_matches('/').to_string()
}
/// A path from the project's folder on; nothing when it lies elsewhere.
pub fn within(cwd: &str, path: &str) -> Option<String> {
    let (cwd, path) = (plain(cwd), plain(path));
    (path.len() > cwd.len() && path.is_char_boundary(cwd.len()) && path[..cwd.len()].eq_ignore_ascii_case(&cwd) && path.as_bytes()[cwd.len()] == b'/').then(|| path[cwd.len() + 1..].to_string())
}
/// A changed file as `git status --porcelain` names it.
#[derive(Clone, Debug, PartialEq)]
struct Change {
    path: String,
    staged: bool,
    fresh: bool,
    kind: &'static str,
}
fn changes(git: &Value) -> Vec<Change> {
    s(git, "status").lines().filter(|l| l.len() > 3 && l.is_char_boundary(3)).map(|l| {
        let (code, path) = (&l[..2], &l[3..]);
        let path = path.rsplit(" -> ").next().unwrap_or(path).trim_matches('"').to_string();
        let kind = if code == "??" || code.starts_with('A') { "new" } else if code.contains('D') { "deleted" } else if code.contains('R') { "renamed" } else { "changed" };
        Change { path, staged: !code.starts_with([' ', '?']), fresh: code == "??", kind }
    }).collect()
}
pub fn changed(git: &Value, path: &str) -> bool {
    let path = plain(path);
    changes(git).iter().any(|c| path.ends_with(&format!("/{}", c.path)))
}
/// omp's page of the session, and where it landed.
pub fn export(h: &Hand, id: &str) {
    let (me, id) = (h.clone(), id.to_string());
    h.run(async move {
        let r = me.command(&id, "export_html", json!({})).await?;
        let path = s(&r, "path").to_string();
        me.with(|d| d.toast(format!("Exported to {path}"), Level::Info));
        me.ask("reveal", json!({ "path": path })).await
    });
}
/// The edge between two parts of the window: drag it, or use the arrow keys.
pub fn grip(ui: &Ui, kit: &mut Kit, x: f32, tall: Rangef, left: bool, now: f32, range: Rangef) {
    let r = Rect::from_x_y_ranges(x - 4.0..=x + 5.0, tall);
    let hit = ui.interact(r, Id::unique(("grip", left)), Sense::click_and_drag());
    hit.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Resize"));
    if hit.hovered() || hit.dragged() || hit.has_focus() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        ui.painter().vline(x, tall, Stroke::new(2.0, if hit.dragged() { kit.look.accent } else { kit.look.hair }));
    }
    let side = if left { 1.0 } else { -1.0 };
    let mut to = now;
    if hit.dragged() && let Some(q) = hit.interact_pointer_pos() {
        to += (q.x - x) * side;
    }
    if hit.has_focus() {
        ui.input(|i| to += (i.num_presses(Key::ArrowRight) as f32 - i.num_presses(Key::ArrowLeft) as f32) * 16.0 * side);
    }
    let to = to.clamp(range.min, range.max).round();
    if to != now.round() {
        kit.later(move |_, d, _| if left { d.prefs.sidebar_width = to } else { d.prefs.drawer_width = to });
    }
}

/// A panel with nothing in it says what will be there.
fn nothing(ui: &mut Ui, kit: &Kit, icon: &str, title: &str, text: &str, act: Option<&str>, w: f32, tall: f32) -> bool {
    let look = kit.look;
    let from = ui.cursor().min;
    let mid_x = from.x + w / 2.0;
    let mut y = from.y + tall * 0.16;
    art::icon(ui.painter(), icon, pos2(mid_x, y + 11.0), 22.0, look.ink3);
    ui.painter().text(pos2(mid_x, y + 44.0), Align2::CENTER_CENTER, title, bold(14.0), look.fg);
    let mut job = say(text, sans(14.0), 21.0, look.ink3, (w - 48.0).min(330.0));
    job.halign = Align::Center;
    let g = ui.painter().layout_job(job);
    y += 61.0;
    let h = g.size().y;
    ui.painter().galley(pos2(mid_x, y), g, look.ink3);
    ui.allocate_space(vec2(w, y + h + 20.0 - from.y));
    act.is_some_and(|t| {
        let bw = wide(ui.painter(), t, mid(14.0)) + 32.0;
        let hit = pill(ui, kit, pos2(mid_x - bw / 2.0, y + h + 18.0), t, false, false).clicked();
        ui.allocate_space(vec2(w, 40.0));
        hit
    })
}
/// One line to write in with its round button. True once there is something to send.
#[allow(clippy::too_many_arguments)]
fn mini(ui: &mut Ui, kit: &mut Kit, r: Rect, id: &str, text: &mut String, hint: &str, icon: &str, label: &str) -> bool {
    let look = kit.look;
    ui.painter().rect_filled(r, 20.0, look.lift);
    let id = Id::unique(("mini", id));
    let f = Rect::from_min_max(pos2(r.min.x + 16.0, r.center().y - 10.0), pos2(r.max.x - 50.0, r.max.y));
    let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(f));
    c.set_clip_rect(f.intersect(ui.clip_rect()));
    let res = write_in(&mut c, kit, id, text, hint, 14.0, f.width(), false).response.response;
    res.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, hint));
    let enter = res.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    if res.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        res.surrender_focus();
    }
    let ready = !text.trim().is_empty();
    let b = Rect::from_center_size(pos2(r.max.x - 23.0, r.center().y), Vec2::splat(36.0));
    let hit = press(ui, b, (id, "send"), label);
    if ready {
        ui.painter().circle_filled(b.center(), 18.0, look.accent);
    }
    art::icon(ui.painter(), icon, b.center(), 16.0, if ready { look.on_accent } else { look.ink3 });
    ready && (enter || hit.on_hover_text(label).clicked())
}
/// Lines that scroll above something that stays at the foot of the panel.
fn above(ui: &mut Ui, kit: &mut Kit, id: &str, area: Rect, foot: f32, stick: bool, draw: impl FnOnce(&mut Ui, &mut Kit)) -> Rect {
    let r = area.with_max_y(area.max.y - foot);
    let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    ScrollArea::vertical().id_salt(id).auto_shrink(false).stick_to_bottom(stick).show(&mut c, |ui| draw(ui, kit));
    area.with_min_y(area.max.y - foot + 10.0)
}
/// A row of a list: its plate, its picture, and what a click on it does.
fn row(ui: &mut Ui, kit: &mut Kit, w: f32, path: &str, icon: &str, name: &str, more: &str, place: Where) -> bool {
    let look = kit.look;
    let (_, r) = ui.allocate_space(vec2(w, 34.0));
    if !ui.is_rect_visible(r) {
        return false;
    }
    let hit = press(ui, r.expand2(vec2(10.0, 0.0)), ("row", path), name);
    if hit.hovered() {
        ui.painter().rect_filled(r.expand2(vec2(10.0, 0.0)), 10.0, look.wash);
    }
    art::icon(ui.painter(), icon, r.left_center() + vec2(7.0, 0.0), 14.0, look.ink3);
    let x = cut(ui.painter(), r.left_center() + vec2(24.0, 0.0), name, if more.is_empty() { sans(14.0) } else { mid(14.0) }, look.fg, w - 24.0).max.x + 8.0;
    if !more.is_empty() && x < r.max.x - 20.0 {
        cut(ui.painter(), pos2(x, r.center().y), more, sans(12.25), look.ink3, r.max.x - x);
    }
    if let Some(at) = kit.asked(ui, r) {
        let list = offers(place, crate::spot::Spot::Path { name: path.into(), line: None });
        kit.menu(at, list);
    }
    hit.clicked()
}
fn small(ui: &mut Ui, kit: &mut Kit, x: &mut f32, y: f32, text: &str, bad: bool) -> bool {
    let hit = pill(ui, kit, pos2(*x, y), text, false, bad);
    *x = hit.rect.max.x + 6.0;
    hit.clicked()
}
fn title(ui: &mut Ui, kit: &Kit, t: &str, w: f32) {
    let (_, r) = ui.allocate_space(vec2(w, 31.0));
    ui.painter().text(r.min + vec2(0.0, 10.5), Align2::LEFT_CENTER, t, sans(14.0), kit.look.ink3);
}
fn pair(ui: &mut Ui, kit: &Kit, name: &str, value: &str, more: &str, w: f32) {
    let look = kit.look;
    let (_, r) = ui.allocate_space(vec2(w, 27.0));
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, name, sans(14.0), look.ink2);
    let mut x = r.max.x;
    if !more.is_empty() {
        x = ui.painter().text(pos2(x, r.center().y), Align2::RIGHT_CENTER, more, sans(12.25), look.ink3).min.x - 5.0;
    }
    ui.painter().text(pos2(x, r.center().y), Align2::RIGHT_CENTER, value, sans(14.0), look.fg);
}

impl Bench {
    /// Draws the open panel into `r`, which starts at the top of the window.
    pub fn show(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, panel: &'static str, r: Rect) {
        let look = kit.look;
        let extra = plugs::added(kit);
        let mut tabs: Vec<(&'static str, String, String)> = PANELS.iter().map(|p| (p.0, p.1.into(), p.2.into())).collect();
        tabs.extend(extra.panels.iter().map(|p| (p.id, p.icon.clone(), p.label.clone())));
        // A plugin's panel goes when the plugin does.
        let panel = if tabs.iter().any(|t| t.0 == panel) { panel } else { "info" };
        if self.of.0 != v.id {
            *self = Self { of: (v.id.clone(), panel), since: kit.now, last: self.last, stage: Default::default(), root: v.cwd.clone(), dir: v.cwd.clone(), ..Self::default() };
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.refresh_git(&id).await; Ok(()) });
        } else if self.of.1 != panel {
            (self.of.1, self.since) = (panel, kit.now);
            self.text.clear();
        }
        if self.git != v.git {
            self.git = v.git.clone();
            kit.forget("diff ");
        }
        if let Some((path, dir, line)) = kit.kept.seen.take() {
            self.see(v, panel, path, dir, line);
        }

        let label = tabs.iter().find(|t| t.0 == panel).map(|t| t.2.to_lowercase()).unwrap_or_default();
        let age = if kit.moving { (kit.now - self.since) as f32 } else { 9.0 };
        kit.alive |= age < 1.5;
        art::lettering(ui.painter(), pos2(r.min.x + 20.0, r.min.y + 43.0), &label, 28.0, look.fg, age);
        if button(ui, kit, pos2(r.max.x - 29.0, r.min.y + 57.0), 34.0, "x", "Close panel").clicked() {
            kit.kept.panel = None;
        }
        let step = ((r.width() - 24.0) / tabs.len() as f32).min(38.0);
        for (i, (id, icon, label)) in tabs.iter().enumerate() {
            let q = Rect::from_min_size(pos2(r.min.x + 11.0 + i as f32 * step, r.min.y + 80.0), vec2(step, 34.0));
            let hit = press(ui, q, ("bench", *id), label);
            let on = *id == panel;
            hit.widget_info(|| WidgetInfo::selected(Role::Tab, true, on, label));
            if on || hit.hovered() {
                ui.painter().rect_filled(q, 10.0, if on { look.glow } else { look.wash });
            }
            art::icon(ui.painter(), icon, q.center(), 16.0, if on || hit.hovered() { look.fg } else { look.ink3 });
            let n = match *id {
                "agents" => v.agents.values().filter(|a| running(a)).count(),
                "changes" => s(&v.git, "status").lines().count(),
                "todos" => v.todos.iter().flat_map(|p| list(&p["tasks"])).filter(|t| matches!(s(t, "status"), "pending" | "in_progress")).count(),
                _ => 0,
            };
            if n > 0 {
                let t = n.to_string();
                let w = (wide(ui.painter(), &t, mid(10.0)) + 6.0).max(15.0);
                let b = Rect::from_min_size(pos2(q.max.x - 1.0 - w, q.min.y + 1.0), vec2(w, 15.0));
                ui.painter().rect_filled(b, 7.5, look.lift2);
                ui.painter().text(b.center(), Align2::CENTER_CENTER, t, mid(10.0), look.fg);
            }
            if hit.on_hover_text(label).clicked() {
                kit.kept.panel = Some(id);
                kit.kept.agent.clear();
            }
        }

        let area = Rect::from_min_max(pos2(r.min.x + 20.0, r.min.y + 128.0), pos2(r.max.x - 6.0, r.max.y - 16.0));
        let w = area.width() - 10.0;
        let mut c = ui.new_child(UiBuilder::new().id_salt(("bench", panel)).max_rect(area));
        c.set_clip_rect(area.expand2(vec2(12.0, 0.0)).with_max_y(r.max.y).intersect(ui.clip_rect()));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let ui = &mut c;
        let place = Where { cwd: &v.cwd, view: &v.id, explorer: &d.explorer, git: &v.git };
        match panel {
            "aside" => self.aside(ui, kit, v, area, w, place),
            "files" if !self.file.is_empty() => self.file(ui, kit, d, v, area, w, place),
            "agents" if v.agents.contains_key(&kit.kept.agent) => {
                let a = &v.agents[&kit.kept.agent];
                self.agent(ui, kit, d, v, a, area, w, place)
            }
            _ => drop(ScrollArea::vertical().id_salt(("bench", panel)).auto_shrink(false).show(ui, |ui| {
                match panel {
                    "todos" => todos(ui, kit, v, w, area.height()),
                    "agents" => agents(ui, kit, v, w, area.height()),
                    "changes" => self.changes(ui, kit, d, v, w, area.height(), place),
                    "files" => self.files(ui, kit, v, w, place),
                    "tree" => self.tree(ui, kit, v, w, area.height()),
                    "info" => self.info(ui, kit, d, v, w, area.height()),
                    _ => if let Some(p) = extra.panels.iter().find(|p| p.id == panel) { plugs::pane(ui, kit, v, p, w, place) },
                }
                ui.add_space(24.0);
            })),
        }
    }
    fn see(&mut self, v: &View, panel: &str, path: String, dir: bool, line: usize) {
        if panel == "changes" {
            let at = plain(&path);
            self.jump = changes(&v.git).into_iter().map(|c| c.path).find(|p| at.ends_with(&format!("/{p}")));
        } else if dir {
            self.file.clear();
            self.find.clear();
            self.root = if within(&v.cwd, &path).is_some() { v.cwd.clone() } else { path.clone() };
            self.dir = path;
        } else {
            self.jump = (line > 0).then(String::new);
            (self.file, self.line) = (path, line);
        }
    }

    // ---- agents ----

    #[allow(clippy::too_many_arguments)]
    fn agent(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, a: &Value, area: Rect, w: f32, place: Where) {
        let look = kit.look;
        let id = s(a, "id").to_string();
        let live = running(a);
        {
            let mut g = self.log.lock().unwrap();
            if g.of != id {
                *g = Log { of: id.clone(), from: json!(0), ..Log::default() };
            }
            let due = g.asked.is_none_or(|t| live && t.elapsed() > Duration::from_millis(1200));
            if due && !g.busy && v.tab.is_some() {
                (g.busy, g.asked) = (true, Some(Instant::now()));
                let (h, log, view, id, from) = (kit.hand.clone(), self.log.clone(), v.id.clone(), id.clone(), g.from.clone());
                kit.hand.run(async move {
                    let r = h.rpc(&view, "get_subagent_messages", json!({ "subagentId": id, "fromByte": from })).await;
                    let mut g = log.lock().unwrap();
                    if g.of != id {
                        return Ok(());
                    }
                    g.busy = false;
                    // It is asked again soon; one failure is nothing to report.
                    let Ok(r) = r else { return Ok(()) };
                    if r["reset"] == true {
                        g.entries.clear();
                    }
                    g.from = r["nextByte"].clone();
                    let more: Vec<Value> = list(&r["entries"]).cloned().collect();
                    if !more.is_empty() || r["reset"] == true {
                        g.entries.extend(more);
                        g.convo = Convo::from_entries(&Value::Array(g.entries.clone()));
                        drop(g);
                        h.with(|_| ());
                    }
                    Ok(())
                });
            }
            if live {
                ui.ctx().request_repaint_after(Duration::from_millis(1250));
            }
        }
        let y = area.min.y + 17.0;
        if button(ui, kit, pos2(area.min.x + 9.0, y), 34.0, "undo-2", "All agents").clicked() {
            kit.kept.agent.clear();
        }
        let name = if tier(a).is_some() { &id } else { a["description"].as_str().filter(|t| !t.is_empty()).unwrap_or(&id) };
        cut(ui.painter(), pos2(area.min.x + 32.0, y), name, mid(14.0), look.fg, w - 32.0 - if live { 84.0 } else { 0.0 });
        if live && pill(ui, kit, pos2(area.min.x + w - wide(ui.painter(), "Stop", mid(14.0)) - 32.0, y - 18.0), "Stop", false, true).clicked() {
            let (h, view, id) = (kit.hand.clone(), v.id.clone(), id.clone());
            kit.hand.run(async move { h.rpc(&view, "cancel_subagent", json!({ "subagentId": id })).await });
        }
        let log = self.log.clone();
        let foot = above(ui, kit, "agent", area.with_min_y(area.min.y + 44.0), if live { 56.0 } else { 0.0 }, live, |ui, kit| {
            if let Some(t) = a["assignment"].as_str().or(a["task"].as_str()).filter(|t| !t.is_empty()) {
                let key = format!("assignment {id}");
                let open = kit.is_open(&key, false);
                let (_, r) = ui.allocate_space(vec2(w, 36.0));
                let hit = press(ui, r, &key, "Assignment");
                arrow(ui, r.left_center() + vec2(12.0, 0.0), open, hit.id, look.ink3);
                ui.painter().text(r.left_center() + vec2(27.0, 0.0), Align2::LEFT_CENTER, "Assignment", sans(14.0), if hit.hovered() { look.fg } else { look.ink3 });
                if hit.clicked() {
                    kit.turn(&key, !open);
                }
                if open {
                    reply(ui, kit, t, 27.0, w - 27.0, note_ink(look), place);
                    ui.add_space(12.0);
                }
            }
            let g = log.lock().unwrap();
            for item in &g.convo.items {
                let Kind::Assistant { blocks, .. } = &item.kind else { continue };
                for b in blocks {
                    if let Block::Text(t) = b {
                        ui.add_space(8.0);
                        reply(ui, kit, t, 0.0, w, md::Ink { text: look.fg, ..note_ink(look) }, place);
                        ui.add_space(8.0);
                    } else if let Some(c) = Call::of(b, &g.convo.tools, &v.agents, live) {
                        card::tool(ui, kit, c, &d.prefs.tools, card::Row::Among, w, place);
                    }
                }
            }
        });
        if live && mini(ui, kit, foot, "steer", &mut self.text, "Steer this agent…", "arrow-up", "Send") {
            let (h, view, said) = (kit.hand.clone(), v.id.clone(), std::mem::take(&mut self.text));
            kit.hand.run(async move {
                h.rpc(&view, "steer_subagent", json!({ "subagentId": id, "message": said.trim() })).await?;
                h.with(|d| d.toast("Sent to the agent", Level::Info));
                Ok(())
            });
        }
    }

    // ---- changes ----

    /// One Git step at a time; the list is read anew after each.
    fn step(&self, kit: &Kit, v: &View, what: &'static str, work: impl Future<Output = Result<Option<String>, String>> + Send + 'static) {
        {
            let mut g = self.doing.lock().unwrap();
            if !g.what.is_empty() {
                return;
            }
            g.what = what;
        }
        let (h, doing, id) = (kit.hand.clone(), self.doing.clone(), v.id.clone());
        kit.hand.run(async move {
            let r = work.await;
            h.refresh_git(&id).await;
            let mut g = doing.lock().unwrap();
            g.what = "";
            if let Ok(Some(t)) = &r {
                g.said = Some(t.clone());
            }
            drop(g);
            h.with(|_| ());
            r
        });
    }
    #[allow(clippy::too_many_arguments)]
    fn changes(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, w: f32, tall: f32, place: Where) {
        let look = kit.look;
        if v.git.is_null() {
            nothing(ui, kit, "git-branch", "Not a Git repository", &format!("{} has no Git history to compare against.", d.short(&v.cwd)), None, w, tall);
            return;
        }
        let files = changes(&v.git);
        let doing = {
            let mut g = self.doing.lock().unwrap();
            if let Some(t) = g.said.take() {
                self.message = t;
            }
            g.what
        };
        let (_, r) = ui.allocate_space(vec2(w, 42.0));
        let y = r.min.y + 17.0;
        art::icon(ui.painter(), "git-branch", pos2(r.min.x + 7.0, y), 13.0, look.ink2);
        cut(ui.painter(), pos2(r.min.x + 19.0, y), Some(s(&v.git, "branch")).filter(|b| !b.is_empty()).unwrap_or("detached"), sans(14.0), look.ink2, w - 130.0);
        if button(ui, kit, pos2(r.max.x - 14.0, y), 34.0, "rotate-ccw", "Refresh").clicked() {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.refresh_git(&id).await; Ok(()) });
        }
        ui.painter().text(pos2(r.max.x - 42.0, y), Align2::RIGHT_CENTER, format!("{} {}", files.len(), if files.len() == 1 { "file" } else { "files" }), sans(14.0), look.ink2);
        if files.is_empty() {
            nothing(ui, kit, "check", "No changes", "Everything matches the last commit.", None, w, tall);
            return;
        }
        let stat: HashMap<&str, (&str, &str)> = s(&v.git, "stat").lines().filter_map(|l| { let mut p = l.split('\t'); let (a, b, f) = (p.next()?, p.next()?, p.next()?); Some((f, (a, b))) }).collect();
        let cwd = v.cwd.clone();
        let stage = |h: Hand, cwd: String, on: bool, files: Vec<String>| async move { h.ask("stage", json!({ "cwd": cwd, "on": on, "files": files })).await };
        for f in &files {
            let key = format!("change {} {}", v.id, f.path);
            if self.jump.as_ref() == Some(&f.path) {
                self.jump = None;
                kit.turn(&key, true);
                ui.scroll_to_rect(Rect::from_min_size(ui.cursor().min, vec2(w, tall)), Some(Align::TOP));
            }
            let open = kit.is_open(&key, false);
            let (_, r) = ui.allocate_space(vec2(w, 34.0));
            let y = r.center().y;
            let q = Rect::from_center_size(pos2(r.min.x + 8.0, y), Vec2::splat(16.0));
            let tick = press(ui, q.expand(6.0), ("stage", &f.path), &format!("Commit {}", f.path));
            tick.widget_info(|| WidgetInfo::selected(Role::CheckBox, doing.is_empty(), f.staged, format!("Commit {}", f.path)));
            if f.staged {
                ui.painter().rect_filled(q, 5.0, look.accent);
                art::icon(ui.painter(), "check", q.center(), 11.0, look.on_accent);
            } else {
                ui.painter().rect_stroke(q, 5.0, Stroke::new(1.5, if tick.hovered() { look.fg } else { look.ink3 }), StrokeKind::Inside);
            }
            if tick.clicked() {
                let work = stage(kit.hand.clone(), cwd.clone(), !f.staged, vec![f.path.clone()]);
                self.step(kit, v, "stage", async move { work.await.map(|_| None) });
            }
            let b = r.with_min_x(r.min.x + 20.0).with_max_x(r.max.x + 6.0);
            let hit = press(ui, b, &key, &f.path);
            if hit.hovered() {
                ui.painter().rect_filled(b, 10.0, look.wash);
            }
            arrow(ui, pos2(b.min.x + 16.0, y), open, hit.id, look.ink3);
            let color = match f.kind { "new" => look.token("toolDiffAdded"), "deleted" => look.token("toolDiffRemoved"), _ => look.warn };
            ui.painter().text(pos2(b.min.x + 38.0, y), Align2::CENTER_CENTER, f.kind[..1].to_uppercase(), mono(12.25), color);
            let mut right = r.max.x - 2.0;
            if let Some((plus, minus)) = stat.get(f.path.as_str()) {
                right = ui.painter().text(pos2(right, y), Align2::RIGHT_CENTER, format!("−{minus}"), sans(12.25), look.token("toolDiffRemoved")).min.x - 5.0;
                right = ui.painter().text(pos2(right, y), Align2::RIGHT_CENTER, format!("+{plus}"), sans(12.25), look.token("toolDiffAdded")).min.x - 8.0;
            }
            let x = b.min.x + 54.0;
            let e = cut(ui.painter(), pos2(x, y), name_of(&f.path), mid(14.0), look.fg, right - x).max.x + 6.0;
            if let Some((dir, _)) = f.path.rsplit_once('/') && e < right - 20.0 {
                cut(ui.painter(), pos2(e, y), dir, sans(12.25), look.ink3, right - e);
            }
            if hit.clicked() {
                kit.turn(&key, !open);
            } else if let Some(at) = kit.asked(ui, hit.rect) {
                let list = offers(place, crate::spot::Spot::Path { name: f.path.clone(), line: None });
                kit.menu(at, list);
            }
            if open {
                ui.add_space(4.0);
                match kit.get("diff", json!({ "cwd": v.cwd, "file": f.path, "untracked": f.fresh }), 20) {
                    None => {}
                    Some(Err(e)) => drop(words(ui, kit, say(&e, sans(14.0), 21.0, look.ink3, w), 0.0)),
                    Some(Ok(t)) => card::diff(ui, kit, &key, t.as_str().unwrap_or_default(), f.path.rsplit('.').next().unwrap_or_default(), 0.0, w, place),
                }
                ui.add_space(12.0);
            }
        }
        ui.add_space(16.0);
        let (_, r) = ui.allocate_space(vec2(w, 84.0));
        crate::form::typed(ui, kit, r, Id::unique("commit message"), &mut self.message, "What changed, and why", false, true);
        ui.add_space(8.0);
        let staged = files.iter().filter(|f| f.staged).count();
        // With nothing picked, a commit is about everything.
        let all: Vec<String> = if staged == 0 { files.iter().map(|f| f.path.clone()).collect() } else { vec![] };
        let t = if doing == "commit" { "Committing…".into() } else if staged > 0 { format!("Commit {staged} of {}", files.len()) } else { "Commit all".into() };
        let ready = !self.message.trim().is_empty() && doing.is_empty();
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let a = ui.scope(|ui| { if !ready { ui.multiply_opacity(0.45) } pill(ui, kit, r.min, &t, true, false) }).inner;
        if a.clicked() && ready {
            let (h, cwd, said, all) = (kit.hand.clone(), cwd.clone(), self.message.clone(), all.clone());
            self.step(kit, v, "commit", async move {
                if !all.is_empty() {
                    stage(h.clone(), cwd.clone(), true, all).await?;
                }
                h.ask("commit", json!({ "cwd": cwd, "message": said })).await?;
                h.with(|d| d.toast("Committed", Level::Info));
                Ok(Some(String::new()))
            });
        }
        let t = if doing == "message" { "Reading the changes…" } else { "Let omp write it" };
        let next = a.rect.max.x + 8.0;
        let under = next + wide(ui.painter(), t, mid(14.0)) + 32.0 > r.max.x;
        if under {
            ui.allocate_space(vec2(w, 44.0));
        }
        if pill(ui, kit, if under { r.min + vec2(0.0, 44.0) } else { pos2(next, r.min.y) }, t, false, false).clicked() && doing.is_empty() {
            let (h, id, cwd) = (kit.hand.clone(), v.id.clone(), cwd.clone());
            self.step(kit, v, "message", async move {
                if !all.is_empty() {
                    stage(h.clone(), cwd.clone(), true, all).await?;
                }
                // The session's own model steps in when omp knows no small one for this.
                h.ensure(&id).await?;
                let m = h.with(|d| d.view(&id).map(|v| v.st["model"].clone()).unwrap_or_default());
                let model = m["id"].as_str().map(|i| format!("{}/{i}", s(&m, "provider")));
                h.ask("commit-message", json!({ "cwd": cwd, "model": model })).await.map(|t| t.as_str().map(String::from))
            });
        }
        ui.add_space(16.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        if pill(ui, kit, r.min, "Ask for a review", false, false).clicked() {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.prompt(&id, "Review the uncommitted changes in this repository for bugs. Do not edit anything.", vec![], None).await });
        }
    }

    // ---- files ----

    fn files(&mut self, ui: &mut Ui, kit: &mut Kit, v: &View, w: f32, place: Where) {
        let look = kit.look;
        let (_, r) = ui.allocate_space(vec2(w, 46.0));
        let q = Rect::from_min_size(r.min + vec2(-2.0, 0.0), vec2(w + 4.0, 38.0));
        let id = Id::unique("find a file");
        let has = ui.memory(|m| m.has_focus(id));
        art::icon(ui.painter(), "search", pos2(q.min.x + 9.0, q.center().y), 14.0, if has { look.accent_text } else { look.ink3 });
        ui.painter().hline(q.x_range(), q.max.y, Stroke::new(if has { 1.5 } else { 1.0 }, if has { look.accent } else { look.hair }));
        let f = Rect::from_min_max(pos2(q.min.x + 24.0, q.center().y - 10.0), q.max);
        let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(f));
        write_in(&mut c, kit, id, &mut self.find, "Find a file", 14.0, f.width(), false);
        if has && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if self.find.is_empty() { ui.memory_mut(|m| m.surrender_focus(id)) } else { self.find.clear() }
        }
        if !self.find.is_empty() {
            let all = kit.get("files", json!({ "cwd": v.cwd }), 30).and_then(Result::ok).unwrap_or_default();
            let all: Vec<&str> = list(&all).filter_map(Value::as_str).collect();
            for f in rank(&all, &self.find, |f| f.to_string()).into_iter().take(100) {
                let full = join(&v.cwd, &f.replace('/', std::path::MAIN_SEPARATOR_STR));
                if row(ui, kit, w, &full, "file", name_of(f), f, place) {
                    (self.file, self.line) = (full, 0);
                }
            }
            return;
        }
        // Plans and notes omp keeps for this session alone; it calls them `local://`.
        let kept = kept(kit, v);
        if let Some(kept) = &kept {
            let (_, r) = ui.allocate_space(vec2(w, 44.0));
            let names = ["Project", "Kept by omp"];
            if let Some(i) = pick(ui, kit, pos2(r.min.x + pick_width(ui.painter(), &names), r.min.y + 18.0), "Whose files", &names, Some(usize::from(self.root == *kept))) {
                self.root = if i == 0 { v.cwd.clone() } else { kept.clone() };
                self.dir = self.root.clone();
            }
        }
        let listing = kit.get("ls", json!({ "path": self.dir }), 8);
        let (_, r) = ui.allocate_space(vec2(w, 34.0));
        let mut x = r.min.x;
        if self.dir.len() > self.root.len() {
            if button(ui, kit, pos2(x + 9.0, r.center().y), 34.0, "undo-2", "Up one folder").clicked() {
                let up = std::path::Path::new(&self.dir).parent().map(|p| p.display().to_string());
                self.dir = up.filter(|p| p.len() >= self.root.len()).unwrap_or_else(|| self.root.clone());
            }
            x += 30.0;
        }
        let top = if kept.as_ref() == Some(&self.root) { "For this session" } else { name_of(&self.root) };
        let at = format!("{top}{}", self.dir.get(self.root.len()..).unwrap_or_default().replace('\\', "/"));
        cut(ui.painter(), pos2(x, r.center().y), &at, mono(12.6), look.ink3, r.max.x - x);
        match listing {
            None => {}
            Some(Err(e)) => drop(words(ui, kit, say(&e, sans(14.0), 21.0, look.ink3, w), 0.0)),
            Some(Ok(l)) => for e in list(&l["entries"]) {
                let (name, dir) = (s(e, "name"), e["dir"] == true);
                let full = join(&self.dir, name);
                if row(ui, kit, w, &full, if dir { "folder" } else { "file" }, name, "", place) {
                    if dir { self.dir = full } else { (self.file, self.line) = (full, 0) }
                }
            },
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn file(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, area: Rect, w: f32, place: Where) {
        let look = kit.look;
        let path = self.file.clone();
        let y = area.min.y + 17.0;
        let body = kit.get("file", json!({ "path": path }), 5);
        let text = body.as_ref().and_then(|b| b.as_ref().ok()).and_then(|b| b["text"].as_str());
        let mut x = area.min.x + w - 14.0;
        if let Some(t) = text {
            let id = Id::unique("copy file");
            let done = kit.kept.copied.is_some_and(|c| c.0 == id && kit.now - c.1 < 1.6);
            if button(ui, kit, pos2(x, y), 34.0, if done { "check" } else { "copy" }, "Copy contents").clicked() {
                kit.copy(ui, t.into(), id);
            }
            x -= 40.0;
        }
        if button(ui, kit, pos2(x, y), 34.0, "folder-open", &format!("Open in {}", d.explorer)).clicked() {
            ask(kit.hand, "reveal", json!({ "path": path }));
        }
        x -= 40.0;
        if button(ui, kit, pos2(x, y), 34.0, "at-sign", "Mention in message").clicked() {
            let own = kept(kit, v).and_then(|k| within(&k, &path)).map(|f| format!("local://{f} "));
            let said = own.unwrap_or_else(|| mention(&within(&v.cwd, &path).unwrap_or(path.clone())));
            let id = v.id.clone();
            kit.later(move |_, d, _| d.editor = Some((id, said, Join::After)));
        }
        cut(ui.painter(), pos2(area.min.x + 32.0, y), name_of(&path), mid(14.0), look.fg, x - 24.0 - area.min.x - 32.0);
        if button(ui, kit, pos2(area.min.x + 9.0, y), 34.0, "undo-2", "Back to files").clicked() {
            (self.file, self.line, self.jump) = (String::new(), 0, None);
            return;
        }
        let mut c = ui.new_child(UiBuilder::new().id_salt(("file", &path)).max_rect(area.with_min_y(area.min.y + 42.0)));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let kind = path.rsplit('.').next().unwrap_or_default().to_lowercase();
        let picture = matches!(kind.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico");
        let page = matches!(kind.as_str(), "md" | "mdx");
        ScrollArea::new([!page, true]).id_salt(("file", &path)).auto_shrink(false).show(&mut c, |ui| {
            let empty = |ui: &mut Ui, kit: &Kit, t: &str| drop(words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0));
            match &body {
                None => {}
                Some(Err(e)) => empty(ui, kit, e),
                Some(Ok(b)) => match (b["base64"].as_str(), b["text"].as_str()) {
                    (Some(data), _) if picture => chat::picture(ui, kit, data, "", 0.0, w),
                    (_, Some(t)) if page => reply(ui, kit, t, 0.0, w, md::Ink { text: look.fg, ..note_ink(look) }, place),
                    (_, Some(t)) => {
                        // Colouring is the slow part, so it is done once for what the file holds now.
                        let same = self.source.as_ref().is_some_and(|(of, name, _)| (Arc::ptr_eq(of, b) || of["text"] == b["text"]) && *name == look.name);
                        if !same {
                            self.source = Some((b.clone(), look.name.clone(), md::colour(t, &kind, look, 12.6, 20.8, look.fg)));
                        }
                        let job = self.source.as_ref().map(|s| s.2.clone()).unwrap_or_default();
                        if self.line > 0 {
                            let at = Rect::from_min_size(ui.cursor().min + vec2(-8.0, (self.line - 1) as f32 * 20.8), vec2(ui.available_width().max(w) + 8.0, 20.8));
                            ui.painter().rect_filled(at, 4.0, look.glow);
                            if self.jump.take().is_some() {
                                ui.scroll_to_rect(at.with_max_x(at.min.x + 10.0), Some(Align::Center));
                            }
                        }
                        let set = words(ui, kit, job, 0.0);
                        ui.set_min_width(set.galley.size().x);
                        names(ui, kit, &set, place);
                    }
                    _ => empty(ui, kit, "This is a binary file."),
                },
            }
            ui.add_space(24.0);
        });
    }

    // ---- history ----

    fn tree(&mut self, ui: &mut Ui, kit: &mut Kit, v: &View, w: f32, tall: f32) {
        let look = kit.look;
        if let Some(path) = v.path.clone() {
            let (h, id, live, of) = (kit.hand.clone(), v.id.clone(), v.tab.is_some(), path.clone());
            let new = kit.fetch(format!("outline {path} {}", v.convo.items.len()), 60, async move {
                let l = h.ask("outline", json!({ "path": of })).await?;
                let last = l.as_array().and_then(|l| l.last()).map(|e| e["id"].clone()).unwrap_or_default();
                // omp may stand on another branch than the newest entry in the file.
                let leaf = if live && !last.is_null() { h.rpc(&id, "get_entries", json!({ "since": last })).await.ok().map(|r| r["leafId"].clone()).filter(Value::is_string) } else { None };
                Ok(json!({ "list": l, "leaf": leaf.unwrap_or(last) }))
            });
            if new.is_some() {
                self.tree = new;
            }
        }
        let none = Arc::default();
        let data = match &self.tree { Some(Ok(t)) => t.clone(), _ => none };
        let leaf = s(&data, "leaf");
        let rows = history(&data["list"], leaf, self.all);
        if rows.is_empty() {
            nothing(ui, kit, "list-tree", "No history yet", "Every prompt appears here. Go back to one to try another way; nothing is lost.", None, w, tall);
            return;
        }
        let n = rows.iter().filter(|r| s(r.0, "who") == "user").count();
        let (_, r) = ui.allocate_space(vec2(w, 32.0));
        let y = r.min.y + 11.0;
        ui.painter().text(pos2(r.min.x, y), Align2::LEFT_CENTER, format!("{n} {}", if n == 1 { "prompt" } else { "prompts" }), sans(14.0), look.ink2);
        let t = if self.all { "Prompts only" } else { "Show replies" };
        if link(ui, kit, pos2(r.max.x - wide(ui.painter(), t, sans(14.0)), y), t, look.ink2).clicked() {
            self.all = !self.all;
        }
        for (e, depth, on) in rows {
            let (id, who, label) = (s(e, "id").to_string(), s(e, "who"), s(e, "label").to_string());
            let (_, r) = ui.allocate_space(vec2(w, 35.0));
            if !ui.is_rect_visible(r) {
                continue;
            }
            let (x, y) = (r.min.x + depth.min(3) as f32 * 16.0, r.center().y);
            ui.painter().vline(x + 3.5, r.y_range(), Stroke::new(1.0, look.hair));
            ui.painter().circle_filled(pos2(x + 3.5, y), 7.5, look.bg);
            ui.painter().circle_filled(pos2(x + 3.5, y), if who == "user" { 3.5 } else { 2.1 }, if on { look.accent } else { look.ink3 });
            let hit = ui.interact(r, ui.scope_id().with(("point", &id)), Sense::click());
            let mut at = x + 24.0;
            if !label.is_empty() {
                at = cut(ui.painter(), pos2(at, y), &label, mid(14.0), look.accent_text, w * 0.5).max.x + 8.0;
            }
            let text = Some(s(e, "text").split_whitespace().collect::<Vec<_>>().join(" ")).filter(|t| !t.is_empty()).unwrap_or("Image".into());
            cut(ui.painter(), pos2(at, y), &text, sans(14.0), if on && who == "user" { look.fg } else { look.ink3 }, r.max.x - 34.0 - at);
            let b = pos2(r.max.x - 14.0, y);
            // Its place is known even where it is not drawn, so a keyboard can reach it.
            let dots = press(ui, Rect::from_center_size(b, Vec2::splat(28.0)), ("history menu", &id), "History actions");
            if hit.hovered() || dots.hovered() || dots.has_focus() {
                if dots.hovered() {
                    ui.painter().rect_filled(dots.rect, 9.0, look.wash);
                }
                art::icon(ui.painter(), "ellipsis", b, 14.0, look.ink2);
            }
            let asked = kit.asked(ui, hit.rect);
            if dots.clicked() || asked.is_some() {
                let go = |sum: bool| {
                    let (view, id) = (v.id.clone(), id.clone());
                    move |h: &Hand, _: &mut Desk, k: &mut Kept| {
                        let (me, known) = (h.clone(), k.known.clone());
                        h.run(async move {
                            let r = me.command(&view, "navigate_tree", json!({ "entryId": id, "summarize": sum })).await?;
                            if r["cancelled"] == true {
                                return Ok(());
                            }
                            me.reload(&view).await?;
                            known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with("outline")).for_each(|k| k.1.stale());
                            if let Some(t) = r["editorText"].as_str().filter(|t| !t.is_empty()) {
                                me.with(|d| d.editor = Some((view, t.into(), Join::Replace)));
                            }
                            Ok(())
                        });
                    }
                };
                let (a, b, c, e) = (v.id.clone(), id.clone(), v.id.clone(), id.clone());
                kit.menu(asked.unwrap_or(dots.rect.left_bottom() + vec2(-160.0, 4.0)), vec![
                    choice("undo-2", "Go back to here", go(false)),
                    choice("archive", "Go back, summarise what I leave", go(true)),
                    choice("git-fork", "Fork the session here", move |h, _, _| {
                        let me = h.clone();
                        h.run(async move { me.command(&a, "fork", json!({ "entryId": b })).await?; me.reload(&a).await });
                    }),
                    choice("tag", if label.is_empty() { "Add label" } else { "Change label" }, move |_, _, k| (k.label, k.naming) = (Some(e), Some((c, label)))),
                ]);
            }
        }
    }

    // ---- side questions ----

    fn aside(&mut self, ui: &mut Ui, kit: &mut Kit, v: &View, area: Rect, w: f32, place: Where) {
        let look = kit.look;
        let foot = above(ui, kit, "aside", area, 56.0, false, |ui, kit| {
            if v.btw.is_empty() {
                nothing(ui, kit, "message-circle-question-mark", "Ask on the side", "Questions here see the conversation but never enter it, so the main run is not disturbed.", None, w, area.height());
            }
            for r in &v.btw {
                for (i, turn) in std::iter::once(r).chain(list(&r["followUps"])).enumerate() {
                    if i > 0 {
                        ui.add_space(16.0);
                    }
                    words(ui, kit, say(s(turn, "question"), mid(14.0), 21.0, look.fg, w), 0.0);
                    ui.add_space(6.0);
                    reply(ui, kit, s(turn, "answer"), 0.0, w, md::Ink { text: look.fg, ..note_ink(look) }, place);
                }
                if let Some(e) = r["error"].as_str() {
                    ui.add_space(6.0);
                    words(ui, kit, say(e, sans(14.0), 21.0, look.bad, w), 0.0);
                }
                let id = s(r, "id").to_string();
                let (_, q) = ui.allocate_space(vec2(w, 32.0));
                let y = q.center().y + 2.0;
                let c = Id::unique(("copy", &id));
                let done = kit.kept.copied.is_some_and(|x| x.0 == c && kit.now - x.1 < 1.6);
                if ui.push_id(&id, |ui| button(ui, kit, pos2(q.min.x + 8.0, y), 28.0, if done { "check" } else { "copy" }, "Copy")).inner.clicked() {
                    kit.copy(ui, s(r, "answer").into(), c);
                }
                let on = self.follow == id;
                let f = ui.push_id(&id, |ui| link(ui, kit, pos2(q.min.x + 30.0, y), if on { "Following up" } else { "Follow up" }, if on { look.accent_text } else { look.ink2 })).inner;
                ui.painter().text(pos2(f.rect.max.x + 10.0, y), Align2::LEFT_CENTER, ago(r["createdAt"].as_f64().unwrap_or_else(|| crate::side::when(s(r, "createdAt")))), sans(12.25), look.ink3);
                if f.clicked() {
                    self.follow = if on { String::new() } else { id };
                }
                ui.add_space(20.0);
            }
        });
        let foot = foot.with_max_x(foot.min.x + w);
        if mini(ui, kit, foot, "aside", &mut self.text, if self.follow.is_empty() { "Ask without interrupting…" } else { "Follow up…" }, "arrow-up", "Ask") {
            let (h, id, q) = (kit.hand.clone(), v.id.clone(), std::mem::take(&mut self.text));
            let mut args = json!({ "question": q.trim() });
            if !self.follow.is_empty() {
                args["recordId"] = self.follow.clone().into();
            }
            kit.hand.run(async move { h.ensure(&id).await?; h.rpc(&id, "btw", args).await });
        }
    }

    // ---- the session ----

    fn info(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, w: f32, tall: f32) {
        let look = kit.look;
        let reload = |kit: &Kit, kind: &'static str| {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.command(&id, kind, json!({})).await?; h.reload(&id).await });
        };
        if v.tab.is_none() {
            if nothing(ui, kit, "gauge", "omp is not running here", "You are reading the saved file. Typing a message starts omp.", Some(if v.starting { "Starting…" } else { "Start omp" }), w, tall * 0.5) && !v.starting {
                let (h, id) = (kit.hand.clone(), v.id.clone());
                kit.hand.run(async move { h.ensure(&id).await });
            }
            ui.add_space(20.0);
        } else {
            let c = &v.st["contextUsage"];
            if let Some(k) = c["percent"].as_f64() {
                title(ui, kit, "Context", w);
                let (_, r) = ui.allocate_space(vec2(w, 16.0));
                dots(ui.painter(), r.min + vec2(0.0, 3.0), w, (k / 100.0).min(1.0) as f32, if k > 80.0 { look.warn } else { look.accent }, look.hair);
                let (_, r) = ui.allocate_space(vec2(w, 31.0));
                let y = r.min.y + 10.5;
                let x = ui.painter().text(pos2(r.min.x, y), Align2::LEFT_CENTER, compact(c["tokens"].as_f64().unwrap_or(0.0)), bold(14.0), look.fg).max.x;
                ui.painter().text(pos2(x + 5.0, y), Align2::LEFT_CENTER, format!("of {} tokens", compact(c["contextWindow"].as_f64().unwrap_or(0.0))), sans(14.0), look.ink2);
                ui.painter().text(pos2(r.max.x, y), Align2::RIGHT_CENTER, format!("{}%", k.round()), sans(14.0), look.ink2);
                let (_, r) = ui.allocate_space(vec2(w, 36.0));
                let mut x = r.min.x;
                if small(ui, kit, &mut x, r.min.y, "Compact…", false) {
                    kit.kept.sheet = Some("compact");
                }
                if small(ui, kit, &mut x, r.min.y, "Clear", false) {
                    reload(kit, "clear_context");
                }
                ui.add_space(32.0);
            }
            let t = &v.stats["tokens"];
            if t.is_object() {
                let n = |k: &str| t[k].as_f64().unwrap_or(0.0);
                title(ui, kit, "Usage", w);
                let put = n("input") + n("cacheRead") + n("cacheWrite");
                let cached = if put > 0.0 { format!("{}%", (n("cacheRead") / put * 100.0).round()) } else { "0%".into() };
                pair(ui, kit, "Cost", &money(v.stats["cost"].as_f64().unwrap_or(0.0)), "", w);
                pair(ui, kit, "Input", &compact(n("input")), "", w);
                pair(ui, kit, "Output", &compact(n("output")), "", w);
                pair(ui, kit, "Read from cache", &compact(n("cacheRead")), &cached, w);
                pair(ui, kit, "Messages", &v.stats["totalMessages"].as_u64().unwrap_or(0).to_string(), "", w);
                pair(ui, kit, "Tool calls", &v.stats["toolCalls"].as_u64().unwrap_or(0).to_string(), "", w);
                ui.add_space(26.0);
            }
            title(ui, kit, "Goal", w);
            let goal = &v.st["goal"]["goal"];
            let op = |kit: &Kit, args: Value| command(kit.hand, &v.id, "goal", args);
            if goal.is_object() {
                words(ui, kit, say(s(goal, "objective"), sans(14.0), 21.0, look.fg, w), 0.0);
                ui.add_space(10.0);
                let (_, r) = ui.allocate_space(vec2(w, 31.0));
                let y = r.min.y + 10.5;
                let status = s(goal, "status");
                let x = ui.painter().text(pos2(r.min.x, y), Align2::LEFT_CENTER, status, bold(14.0), look.fg).max.x;
                ui.painter().text(pos2(x + 6.0, y), Align2::LEFT_CENTER, format!("{} tokens · {}", compact(goal["tokensUsed"].as_f64().unwrap_or(0.0)), duration(goal["timeUsedSeconds"].as_f64().unwrap_or(0.0) * 1000.0)), sans(14.0), look.ink2);
                let (_, r) = ui.allocate_space(vec2(w, 36.0));
                let (mut x, paused) = (r.min.x, status == "paused");
                if small(ui, kit, &mut x, r.min.y, if paused { "Resume" } else { "Pause" }, false) {
                    op(kit, json!({ "op": if paused { "resume" } else { "pause" } }));
                }
                if small(ui, kit, &mut x, r.min.y, "Drop", true) {
                    op(kit, json!({ "op": "drop" }));
                }
            } else {
                let (_, r) = ui.allocate_space(vec2(w, 46.0));
                if mini(ui, kit, r, "goal", &mut self.text, "Keep working until…", "target", "Set goal") {
                    op(kit, json!({ "op": "create", "objective": std::mem::take(&mut self.text).trim() }));
                }
            }
            ui.add_space(32.0);
        }
        title(ui, kit, "Session", w);
        let long = |ui: &mut Ui, kit: &Kit, name: &str, t: &str| {
            let mut job = say(t, mono(12.6), 20.2, look.fg, w - 90.0);
            job.wrap.break_anywhere = false; // it then breaks after a sign, never inside a word
            job.halign = Align::RIGHT;
            let g = ui.painter().layout_job(job);
            let (_, r) = ui.allocate_space(vec2(w, g.size().y + 7.0));
            ui.painter().text(r.min + vec2(0.0, 11.0), Align2::LEFT_CENTER, name, sans(14.0), look.ink2);
            ui.painter().galley(pos2(r.max.x, r.min.y + 1.0), g, look.fg);
            let _ = kit;
        };
        long(ui, kit, "Folder", &d.short(&v.cwd));
        if let Some(p) = &v.path {
            long(ui, kit, "File", name_of(p));
        }
        pair(ui, kit, "State", if v.busy() { "Working" } else if v.tab.is_some() { "Ready" } else { "Saved" }, "", w);
        ui.add_space(10.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let mut x = r.min.x;
        if small(ui, kit, &mut x, r.min.y, "Export HTML", false) {
            export(kit.hand, &v.id);
        }
        let t = "Hand off to a new session";
        let mut y = r.min.y;
        if x + wide(ui.painter(), t, mid(14.0)) + 32.0 > r.max.x {
            ui.allocate_space(vec2(w, 42.0));
            (x, y) = (r.min.x, y + 42.0);
        }
        if small(ui, kit, &mut x, y, t, false) {
            reload(kit, "handoff");
        }
    }
}
/// The folder of plans and notes omp keeps for this session, once there is something in it.
fn kept(kit: &mut Kit, v: &View) -> Option<String> {
    let path = format!("{}{MAIN_SEPARATOR}local", v.path.as_ref()?.trim_end_matches(".jsonl"));
    let l = kit.get("ls", json!({ "path": path }), 10)?.ok()?;
    list(&l["entries"]).next().map(|_| path)
}
fn todos(ui: &mut Ui, kit: &mut Kit, v: &View, w: f32, tall: f32) {
    let look = kit.look;
    let all: Vec<&Value> = v.todos.iter().flat_map(|p| list(&p["tasks"])).collect();
    if all.is_empty() {
        nothing(ui, kit, "list-todo", "No todos", "omp lists its steps here when a task has several.", None, w, tall);
        return;
    }
    let done = all.iter().filter(|t| t["status"] == "completed").count();
    let (_, r) = ui.allocate_space(vec2(w, 45.0));
    let y = r.min.y + 14.5;
    let x = ui.painter().text(pos2(r.max.x, y), Align2::RIGHT_CENTER, format!("{done} of {}", all.len()), sans(14.0), look.ink2).min.x;
    dots(ui.painter(), pos2(r.min.x, y), x - 12.0 - r.min.x, done as f32 / all.len() as f32, look.good, look.hair);
    card::todos(ui, look, &v.todos, 0.0, w);
}
fn agents(ui: &mut Ui, kit: &mut Kit, v: &View, w: f32, tall: f32) {
    let look = kit.look;
    if v.agents.is_empty() {
        nothing(ui, kit, "bot", "No subagents", "When omp splits work between agents, each one shows its progress here.", None, w, tall);
        return;
    }
    let mut all: Vec<&Value> = v.agents.values().collect();
    all.sort_by_key(|a| a["index"].as_i64());
    for a in all {
        let (id, g, live, status) = (s(a, "id"), &a["progress"], running(a), s(a, "status"));
        let does = if live { ["currentToolIntent", "lastIntent", "currentTool"].iter().map(|k| s(g, k)).find(|t| !t.is_empty()).unwrap_or_default() } else { "" };
        let h = 20.0 + 24.0 + if does.is_empty() { 0.0 } else { 21.0 } + 19.0;
        let (_, r) = ui.allocate_space(vec2(w, h + 4.0));
        let q = Rect::from_min_max(r.min - vec2(10.0, 0.0), pos2(r.max.x + 6.0, r.min.y + h));
        let name = if tier(a).is_some() { id } else { a["description"].as_str().filter(|t| !t.is_empty()).unwrap_or(id) };
        let hit = press(ui, q, ("agent", id), name);
        if hit.hovered() {
            ui.painter().rect_filled(q, 14.0, look.wash);
        }
        let t = live.then(|| kit.beat());
        let bad = status.contains("fail") || status.contains("abort");
        art::island(ui.painter(), r.min + vec2(12.0, 22.0), 24.0, id, if live { look.accent } else if bad { look.bad } else { look.good }, t);
        let (x, mut y) = (r.min.x + 34.0, r.min.y + 22.0);
        let e = ui.painter().text(pos2(r.max.x, y), Align2::RIGHT_CENTER, if live { "working" } else { status }, sans(12.25), look.ink3).min.x;
        cut(ui.painter(), pos2(x, y), name, mid(14.0), look.fg, e - x - 10.0);
        if !does.is_empty() {
            y += 21.0;
            cut(ui.painter(), pos2(x, y), does, sans(14.0), look.ink2, r.max.x - x);
        }
        let n = |k: &str| g[k].as_f64().unwrap_or(0.0);
        let mut foot = format!("{} · {} tools · {} tokens", s(a, "agent"), n("toolCount"), compact(n("tokens")));
        if n("cost") > 0.0 {
            foot += &format!(" · {}", money(n("cost")));
        }
        if n("durationMs") > 0.0 {
            foot += &format!(" · {}", duration(n("durationMs")));
        }
        cut(ui.painter(), pos2(x, y + 20.0), &foot, sans(12.25), look.ink3, r.max.x - x);
        if hit.clicked() {
            kit.kept.agent = id.into();
        }
    }
}

/// The points of a session as rows: each with how far in it stands and whether it lies on the line you are on.
/// That line (else the newest) stays straight; what you left sits one step in, before the line goes on.
fn history<'a>(all: &'a Value, leaf: &str, replies: bool) -> Vec<(&'a Value, usize, bool)> {
    let entries: Vec<&Value> = list(all).collect();
    let at: HashMap<&str, usize> = entries.iter().enumerate().map(|(i, e)| (s(e, "id"), i)).collect();
    let mut children = vec![vec![]; entries.len()];
    let mut roots = vec![];
    for (i, e) in entries.iter().enumerate() {
        match at.get(s(e, "parent")) { Some(p) if *p != i => children[*p].push(i), _ => roots.push(i) }
    }
    let mut path = HashSet::new();
    let mut next = at.get(leaf).copied();
    while let Some(i) = next.filter(|i| path.insert(*i)) {
        next = at.get(s(entries[i], "parent")).copied();
    }
    let mut stack: Vec<(usize, usize)> = vec![];
    let push = |stack: &mut Vec<(usize, usize)>, forks: &[usize], depth: usize| {
        let main = forks.iter().copied().find(|c| path.contains(c)).or(forks.last().copied());
        stack.extend(main.map(|m| (m, depth)));
        stack.extend(forks.iter().rev().filter(|c| Some(**c) != main).map(|c| (*c, depth + 1)));
    };
    push(&mut stack, &roots, 0);
    let mut out = vec![];
    while let Some((i, depth)) = stack.pop() {
        let (e, who) = (entries[i], s(entries[i], "who"));
        if !s(e, "label").is_empty() || who == "user" || replies && who == "assistant" && !s(e, "text").is_empty() {
            out.push((e, depth, path.contains(&i)));
        }
        // Labels and titles hang off the conversation without branching it.
        let forks: Vec<usize> = children[i].iter().copied().filter(|c| !matches!(s(entries[*c], "who"), "label" | "title_change" | "custom") || !children[*c].is_empty()).collect();
        push(&mut stack, &forks, depth);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_keeps_your_line_straight() {
        let e = |id: &str, parent: &str, who: &str| json!({ "id": id, "parent": parent, "who": who, "text": id });
        let all = json!([e("a", "", "user"), e("b", "a", "assistant"), e("c", "b", "user"), e("d", "b", "user"), e("e", "c", "user"), e("t", "e", "title_change")]);
        let rows = |leaf, replies| history(&all, leaf, replies).iter().map(|r| (s(r.0, "id").to_string(), r.1, r.2)).collect::<Vec<_>>();
        let r = |id: &str, depth, on| (id.to_string(), depth, on);
        assert_eq!(rows("e", false), [r("a", 0, true), r("d", 1, false), r("c", 0, true), r("e", 0, true)]);
        assert_eq!(rows("d", true), [r("a", 0, true), r("b", 0, true), r("c", 1, false), r("e", 1, false), r("d", 0, true)]);
    }
    #[test]
    fn reads_what_git_says() {
        let g = json!({ "status": "?? new file.txt\nM  src/a.rs\n M b.rs\nR  old.rs -> \"src/new.rs\"\n D gone" });
        let c = changes(&g);
        assert_eq!(c.iter().map(|c| (c.path.as_str(), c.staged, c.kind)).collect::<Vec<_>>(), [("new file.txt", false, "new"), ("src/a.rs", true, "changed"), ("b.rs", false, "changed"), ("src/new.rs", true, "renamed"), ("gone", false, "deleted")]);
        assert!(changed(&g, "C:\\p\\src\\a.rs") && !changed(&g, "C:\\p\\xa.rs"));
        assert_eq!(within("C:\\P", "c:/p/x/y").as_deref(), Some("x/y"));
        assert_eq!(within("C:\\P", "C:\\Pq"), None);
    }
}
