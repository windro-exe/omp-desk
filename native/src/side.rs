//! The sessions: what waits for you on top, then every project with its open and its saved ones. The twin of `src/Sidebar.tsx`.
use crate::{
    art,
    composer::{once, rank, write_in},
    desk::{Desk, Hand, Session, Tab, View, name_of, same, session_title},
    pen::*,
    theme::{blend, over},
};
use eframe::egui::*;
use serde_json::json;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Side {
    pub find: String,
    limit: HashMap<String, usize>,
    /// The hidden sessions are listed too.
    away: bool,
    /// Sessions that finished while you were looking at something else.
    pub done: HashSet<String>,
    /// The session under the pointer, by its file: the map shows where it lies.
    pub pointed: String,
    /// A session on its way out of the list, to be opened beside the one in front.
    pub carry: Option<Carry>,
    busy: HashSet<String>,
}
#[derive(Clone)]
pub struct Carry {
    pub path: Option<String>,
    pub cwd: String,
    pub tab: Option<String>,
    pub name: String,
}
/// What the sidebar asks the window to do.
#[derive(PartialEq, Default)]
pub enum Go {
    #[default]
    Stay,
    Home,
    Chat,
    /// One of the pages at its foot, or the map.
    Page(&'static str),
}

fn view_of<'a>(d: &'a Desk, t: &Tab) -> Option<&'a View> {
    d.views.iter().find(|v| v.tab.as_ref() == Some(&t.id))
}
fn session_of<'a>(d: &'a Desk, t: &Tab) -> Option<&'a Session> {
    d.sessions.iter().find(|s| Some(&s.path) == t.path.as_ref())
}
pub fn tab_title(d: &Desk, t: &Tab) -> String {
    match view_of(d, t).filter(|v| !v.convo.items.is_empty() || !v.sending.is_empty()) {
        Some(v) => d.title(v).lines().next().unwrap_or_default().into(),
        None => session_of(d, t).map(session_title).unwrap_or_else(|| format!("New in {}", name_of(&t.cwd))),
    }
}
struct Group<'a> {
    cwd: &'a str,
    tabs: Vec<&'a Tab>,
    saved: Vec<&'a Session>,
}
/// A project keeps its place by its newest session, open or not; one that was never saved is the newest.
fn groups<'a>(d: &'a Desk) -> Vec<Group<'a>> {
    let mut out: Vec<Group> = vec![];
    fn at<'a, 'b>(out: &'b mut Vec<Group<'a>>, cwd: &'a str) -> &'b mut Group<'a> {
        let i = out.iter().position(|g| same(g.cwd) == same(cwd)).unwrap_or_else(|| { out.push(Group { cwd, tabs: vec![], saved: vec![] }); out.len() - 1 });
        &mut out[i]
    }
    let open: Vec<&Tab> = d.tabs.iter().filter(|t| !t.service).collect();
    for t in &open {
        if session_of(d, t).is_none() {
            at(&mut out, &t.cwd);
        }
    }
    for s in d.sessions.iter().filter(|s| !s.hidden) {
        match open.iter().find(|t| t.path.as_ref() == Some(&s.path)) {
            Some(t) => drop(at(&mut out, &t.cwd)),
            None if s.among(&d.prefs.pins) || s.among(&d.prefs.put_away) => {}
            None => at(&mut out, &s.cwd).saved.push(s),
        }
    }
    for t in open.iter().filter(|t| t.asks.is_empty()) {
        at(&mut out, &t.cwd).tabs.push(t);
    }
    out.retain(|g| !g.tabs.is_empty() || !g.saved.is_empty());
    out
}
pub use crate::sessions::when;
pub fn ago(ms: f64) -> String {
    let s = (crate::convo::now_ms() - ms) / 1000.0;
    match s {
        s if s < 60.0 => "now".into(),
        s if s < 3600.0 => format!("{}m", (s / 60.0) as u32),
        s if s < 86400.0 => format!("{}h", (s / 3600.0) as u32),
        s if s < 86400.0 * 30.0 => format!("{}d", (s / 86400.0) as u32),
        s => { let days = s / 86400.0; if days < 365.0 { format!("{}mo", (days / 30.4) as u32) } else { format!("{}y", (days / 365.0) as u32) } }
    }
}
/// The window: which session is in front, if any, and which page over it.
pub struct Seen<'a> {
    pub home: bool,
    pub page: &'a str,
}
pub fn side(ui: &mut Ui, kit: &mut Kit, d: &Desk, s: &mut Side, r: Rect, seen: &Seen) -> Go {
    let look = kit.look;
    let rail = r.width() < 100.0;
    let mut go = Go::Stay;
    let front = d.now().filter(|_| !seen.home && seen.page.is_empty());
    // Who came to an end while you looked elsewhere.
    let busy: HashSet<String> = d.tabs.iter().filter(|t| t.busy).map(|t| t.id.clone()).collect();
    let here = front.and_then(|v| v.tab.clone());
    for id in s.busy.difference(&busy) {
        if here.as_ref() != Some(id) && d.tab(id).is_some() {
            s.done.insert(id.clone());
        }
    }
    s.done.retain(|id| here.as_ref() != Some(id) && !busy.contains(id) && d.tab(id).is_some());
    s.busy = busy;

    let p = ui.painter().clone();
    let brand = Rect::from_min_size(pos2(if rail { r.center().x - 28.0 } else { 8.0 }, 8.0), vec2(56.0, 42.0));
    if press(ui, brand, "brand", "Home").on_hover_text("Home").clicked() {
        go = Go::Home;
    }
    art::lettering(&p, pos2(brand.min.x + 16.3, 9.8), "π", 41.0, look.fg, 9.0);
    let (a, b) = if rail { (pos2(r.center().x, 72.0), pos2(r.center().x, 112.0)) } else { (pos2(r.max.x - 57.0, 30.0), pos2(r.max.x - 21.0, 30.0)) };
    if button(ui, kit, a, 34.0, "map", "Map").clicked() {
        go = Go::Page("map");
    }
    if button(ui, kit, b, 34.0, "panel-left", if rail { "Widen" } else { "Narrow" }).clicked() {
        kit.later(|_, d, _| d.prefs.sidebar = !d.prefs.sidebar);
    }
    let (x, w) = if rail { (12.0, r.width() - 24.0) } else { (8.0, r.width() - 12.0) };
    let mut y = if rail { 138.0 } else { 58.0 };
    let new = Rect::from_min_size(pos2(x, y), vec2(w, 38.0));
    let hit = press(ui, new, "new", "New session");
    p.with_clip_rect(new).rect_filled(new, 14.0, if hit.hovered() { blend(look.bg, look.accent, 0.3) } else { over(look.bg, look.glow) });
    let turn = ui.ctx().animate_bool_with_time(hit.id.with("turn"), hit.hovered(), if kit.moving { 0.35 } else { 0.0 });
    art::turned(&p, "plus", pos2(if rail { new.center().x } else { 28.0 }, new.center().y), 17.0, look.accent_text, turn * std::f32::consts::FRAC_PI_2);
    if !rail {
        p.text(pos2(44.0, new.center().y), Align2::LEFT_CENTER, "New session", mid(14.0), look.fg);
        p.text(pos2(new.max.x - 12.0, new.center().y), Align2::RIGHT_CENTER, "Ctrl H", mono(12.0), look.ink2);
    }
    if hit.clicked() {
        go = Go::Home;
    }
    y += 42.0;
    let find = Rect::from_min_size(pos2(x, y - 3.5), vec2(w, 38.0));
    art::icon(&p, "search", pos2(if rail { find.center().x } else { 27.5 }, find.center().y), 15.0, look.ink3);
    if rail {
        if press(ui, find, "find", "Find").clicked() {
            kit.later(|_, d, _| d.prefs.sidebar = true);
        }
    } else {
        let mut c = ui.new_child(UiBuilder::new().id_salt("find").max_rect(Rect::from_min_max(pos2(43.0, find.min.y + 9.0), find.max)));
        write_in(&mut c, kit, Id::unique("find session"), &mut s.find, "Find", 14.0, w - 74.0, false);
        if !s.find.is_empty() && button(ui, kit, pos2(find.max.x - 16.0, find.center().y), 26.0, "x", "Clear").clicked() {
            s.find.clear();
        }
    }
    y += 33.5;

    // the pages at the foot: icons that rise to meet the pointer
    let items = [("settings", "Settings", "settings"), ("palette", "Themes", "themes"), ("puzzle", "Plugins", "plugins"), ("key-round", "Providers", "providers"), ("gauge", "Usage limits", "usage"), ("smartphone", "Phone", "phone"), ("refresh-cw", "Reload the app", "reload")];
    let foot = if rail { items.len() as f32 * 38.0 + 16.0 } else { 58.0 };
    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|_| kit.moving);
    for (i, (icon, label, to)) in items.into_iter().enumerate() {
        let at = if rail { pos2(r.center().x, r.max.y - foot + 27.0 + i as f32 * 38.0) } else { pos2(10.0 + (w - 12.0) * (i as f32 + 0.5) / items.len() as f32, r.max.y - 33.0) };
        let near = pointer.map_or(0.0, |q| if q.x < r.max.x && q.y > r.max.y - foot { (1.0 - if rail { q.y - at.y } else { q.x - at.x }.abs() / 74.0).max(0.0) } else { 0.0 });
        let near = ui.ctx().animate_value_with_time(Id::unique(("rise", i)), near, 0.12);
        let b = Rect::from_center_size(at, vec2(if rail { 40.0 } else { ((w - 12.0) / items.len() as f32).min(40.0) }, 38.0));
        let hit = press(ui, b, to, label);
        if hit.hovered() || seen.page == to {
            p.rect_filled(b.translate(vec2(0.0, near * -5.0)), 10.0, if seen.page == to { look.glow } else { look.wash });
        }
        art::icon(&p, icon, at - vec2(0.0, near * 5.0), 18.0 * (1.0 + near * 0.2), if hit.hovered() || seen.page == to { look.fg } else { look.ink3 });
        if hit.on_hover_text(label).clicked() {
            go = Go::Page(to);
        }
    }

    let news = crate::update::UP.lock().unwrap().offered().map(|v| format!("{v} is here")).filter(|_| seen.page != "settings");
    if let Some(t) = &news {
        let b = Rect::from_min_size(pos2(x, r.max.y - foot - 40.0), vec2(w, 38.0));
        let hit = press(ui, b, "updates", t);
        p.rect_filled(b, 12.0, if hit.hovered() { look.glow } else { look.wash });
        art::icon(&p, "download", pos2(if rail { b.center().x } else { 28.0 }, b.center().y), 16.0, look.accent_text);
        if !rail {
            p.text(pos2(44.0, b.center().y), Align2::LEFT_CENTER, t, mid(14.0), look.fg);
            art::icon(&p, "chevron-right", pos2(b.max.x - 16.0, b.center().y), 14.0, look.ink3);
        }
        if hit.on_hover_text(t).clicked() {
            go = Go::Page("updates");
        }
    }

    let area = Rect::from_min_max(pos2(x, y), pos2(r.max.x - 4.0, r.max.y - foot - if news.is_some() { 44.0 } else { 0.0 }));
    let mut list = ui.new_child(UiBuilder::new().id_salt("sessions").max_rect(area));
    let hover = p.add(Shape::Noop);
    let mut plates = Row { over: None, rail, chosen: None, pointed: String::new(), carry: None };
    ScrollArea::vertical().id_salt(("sessions", s.find.is_empty())).auto_shrink(false).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut list, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        ui.add_space(4.0);
        let open: Vec<&Tab> = d.tabs.iter().filter(|t| !t.service).collect();
        if !s.find.trim().is_empty() {
            let all: Vec<&Session> = d.sessions.iter().filter(|s| !s.hidden).collect();
            let found = rank(&all, &s.find, |x| format!("{} {} {}", x.title.as_deref().unwrap_or_default(), x.first, name_of(&x.cwd)));
            if found.is_empty() {
                let (_, r) = ui.allocate_space(vec2(w, 40.0));
                cut(ui.painter(), pos2(r.min.x + 12.0, r.center().y), &format!("Nothing matches “{}”.", s.find.trim()), sans(14.0), look.ink3, w - 20.0);
            }
            found.into_iter().take(80).for_each(|x| plates.saved(ui, kit, d, x, front, w));
            return;
        }
        open.iter().filter(|t| !t.asks.is_empty()).for_each(|t| plates.live(ui, kit, d, t, front, s.done.contains(&t.id), w));
        let pinned: Vec<&Session> = d.sessions.iter().filter(|x| x.among(&d.prefs.pins) && !x.among(&d.prefs.put_away) && !x.hidden && !open.iter().any(|t| t.path.as_ref() == Some(&x.path))).collect();
        if !pinned.is_empty() {
            let (_, r) = ui.allocate_space(vec2(w, 18.0 + 32.0));
            if !rail {
                ui.painter().text(pos2(r.min.x + 12.0, r.max.y - 16.0), Align2::LEFT_CENTER, "Pinned", mid(14.0), look.ink2);
            }
            pinned.into_iter().for_each(|x| plates.saved(ui, kit, d, x, front, w));
        }
        if !d.sessions_loaded {
            for k in [0.7, 0.9, 0.55, 0.8, 0.62, 0.88] {
                let (_, r) = ui.allocate_space(vec2(w, 24.0));
                let t = kit.beat();
                dots(ui.painter(), pos2(r.min.x + 12.0, r.center().y), (w - 24.0) * k, 1.0, look.ink3.gamma_multiply(0.5 + 0.3 * (t * 4.0).sin()), look.ink3);
            }
        }
        for g in groups(d) {
            let closed = d.prefs.closed_groups.iter().any(|c| same(c) == same(g.cwd));
            let name = if !d.home.is_empty() && same(g.cwd) == same(&d.home) { "No project" } else { name_of(g.cwd) };
            if !rail {
                ui.add_space(18.0);
                let (_, r) = ui.allocate_space(vec2(w, 32.0));
                let inside = ui.rect_contains_pointer(r);
                let hit = press(ui, r.with_max_x(r.max.x - 34.0), ("group", g.cwd), name);
                art::icon(ui.painter(), if closed { "folder" } else { "folder-open" }, pos2(r.min.x + 26.0, r.center().y), 16.0, if hit.hovered() { look.fg } else { look.ink3 });
                let end = cut(ui.painter(), pos2(r.min.x + 52.0, r.center().y), name, mid(14.0), if hit.hovered() { look.fg } else { look.ink2 }, w - 120.0).max.x;
                if inside || closed {
                    arrow(ui, pos2(end + 18.0, r.center().y), !closed, hit.id, look.ink3);
                }
                if inside && ui.push_id(g.cwd, |ui| button(ui, kit, pos2(r.max.x - 18.0, r.center().y), 28.0, "plus", &format!("New session in {name}"))).inner.clicked() {
                    let cwd = g.cwd.to_string();
                    plates.chosen = Some(());
                    kit.later(move |h, d, _| begin(h, d, &cwd));
                }
                let cwd = g.cwd.to_string();
                let fold = move |_: &Hand, d: &mut Desk, _: &mut Kept| {
                    let l = &mut d.prefs.closed_groups;
                    if closed { l.retain(|c| same(c) != same(&cwd)) } else { l.push(cwd) }
                };
                if let Some(at) = kit.asked(ui, r) {
                    let cwd = || g.cwd.to_string();
                    let (a, b, c, e) = (cwd(), cwd(), cwd(), cwd());
                    let mut list = vec![choice("plus", "New session here", move |h, d, _| begin(h, d, &a))];
                    if name != "No project" {
                        list.push(choice("book-open", "Project instructions", move |_, _, k| (k.guide, k.go) = (Some(b), Some("settings"))));
                    }
                    list.extend([
                        choice("folder-open", format!("Open in {}", d.explorer), move |h, _, _| ask(h, "reveal", json!({ "path": c }))).apart(),
                        choice("terminal", "Open terminal here", move |h, _, _| ask(h, "console", json!({ "cwd": e }))),
                        copying("Copy path", cwd()),
                        choice(if closed { "chevron-down" } else { "chevron-right" }, if closed { "Show sessions" } else { "Hide sessions" }, fold.clone()).apart(),
                    ]);
                    kit.menu(at, list);
                }
                if hit.on_hover_text(g.cwd).clicked() {
                    kit.later(fold);
                }
            } else {
                ui.add_space(8.0);
                let (_, r) = ui.allocate_space(vec2(w, 8.0));
                ui.painter().hline(r.x_range(), r.min.y, Stroke::new(1.0, look.hair));
            }
            // Without its name there is nothing to open a project with, so what runs in it stays.
            if !closed || rail {
                g.tabs.iter().for_each(|t| plates.live(ui, kit, d, t, front, s.done.contains(&t.id), w));
            }
            if closed {
                continue;
            }
            let max = *s.limit.get(g.cwd).unwrap_or(&if rail { 3 } else { 5 });
            g.saved.iter().take(max).for_each(|x| plates.saved(ui, kit, d, x, front, w));
            if g.saved.len() > max && !rail {
                let (_, r) = ui.allocate_space(vec2(w, 30.0));
                let hit = press(ui, r, ("older", g.cwd), "older");
                ui.painter().text(pos2(r.min.x + 52.0, r.center().y), Align2::LEFT_CENTER, format!("{} older", g.saved.len() - max), sans(14.0), if hit.hovered() { look.fg } else { look.ink3 });
                if hit.clicked() {
                    s.limit.insert(g.cwd.into(), max + 20);
                }
            }
        }
        let away: Vec<&Session> = d.sessions.iter().filter(|x| !x.hidden && x.among(&d.prefs.put_away) && !open.iter().any(|t| t.path.as_ref() == Some(&x.path))).collect();
        if !away.is_empty() && !rail {
            ui.add_space(18.0);
            let (_, r) = ui.allocate_space(vec2(w, 32.0));
            let hit = press(ui, r, "away", "Hidden sessions");
            let ink = if hit.hovered() { look.fg } else { look.ink3 };
            art::icon(ui.painter(), "archive", pos2(r.min.x + 26.0, r.center().y), 16.0, ink);
            let end = ui.painter().text(pos2(r.min.x + 52.0, r.center().y), Align2::LEFT_CENTER, format!("{} hidden", away.len()), sans(14.0), ink).max.x;
            arrow(ui, pos2(end + 18.0, r.center().y), s.away, hit.id, look.ink3);
            if hit.clicked() {
                s.away = !s.away;
            }
            if s.away {
                away.into_iter().for_each(|x| plates.saved(ui, kit, d, x, front, w));
            }
        }
        if d.sessions_loaded && d.sessions.iter().all(|s| s.hidden) && open.is_empty() && !rail {
            ui.add_space(12.0);
            words(ui, kit, say("No saved sessions yet. Start one in any folder.", sans(14.0), 21.0, look.ink3, w - 24.0), 12.0);
        }
        ui.add_space(20.0);
    });
    s.pointed = std::mem::take(&mut plates.pointed);
    if plates.carry.is_some() {
        s.carry = plates.carry.take();
    }
    // One plate runs after the pointer from row to row.
    let ctx = ui.ctx();
    let on = ctx.animate_bool_with_time(Id::unique("hover on"), plates.over.is_some(), 0.16);
    let last = Id::unique("hover last");
    let to = plates.over.or(ctx.data(|d| d.get_temp::<Rect>(last)));
    if let Some(to) = to.filter(|_| on > 0.0) {
        ctx.data_mut(|d| d.insert_temp(last, to));
        let time = if on < 0.3 || !kit.moving { 0.0 } else { 0.13 };
        let (a, b) = (ctx.animate_value_with_time(Id::unique("hover y"), to.min.y, time), ctx.animate_value_with_time(Id::unique("hover h"), to.height(), time));
        let r = Rect::from_min_size(pos2(to.min.x, a), vec2(to.width(), b));
        p.with_clip_rect(area.intersect(r)).set(hover, Shape::rect_filled(r, 14.0, look.wash.gamma_multiply(on)));
    }
    crate::chat::fade(&p, Rect::from_min_max(pos2(area.min.x, area.max.y - 26.0), area.max), if seen.home { Color32::TRANSPARENT } else { look.bg }, true);
    if plates.chosen.is_some() {
        go = Go::Chat;
    }
    go
}
/// Out of the list, and closed. While omp works in it, it stays in sight until you close it.
fn put_away(h: &Hand, d: &mut Desk, id: String, path: &str) {
    d.prefs.put_away.push(id);
    let view = d.views.iter().find(|v| v.path.as_deref() == Some(path));
    let tab = d.tabs.iter().find(|t| t.path.as_deref() == Some(path));
    if view.is_some_and(View::busy) || tab.is_some_and(|t| t.busy || !t.asks.is_empty()) {
        return d.toast("omp is still working in it. It leaves the list once you close it.", crate::Level::Info);
    }
    let (me, view, tab) = (h.clone(), view.map(|v| v.id.clone()), tab.map(|t| t.id.clone()));
    match (view, tab) {
        (Some(id), _) => h.run(async move { me.close_view(&id).await }),
        (None, Some(id)) => h.run(async move { me.ask("close", json!({ "tab": id })).await.map(drop) }),
        _ => {}
    }
}
/// A new session, in a project that then stands open: it would be out of sight otherwise.
fn begin(h: &Hand, d: &mut Desk, cwd: &str) {
    d.prefs.closed_groups.retain(|c| same(c) != same(cwd));
    h.new_session(d, cwd);
}
struct Row {
    over: Option<Rect>,
    rail: bool,
    chosen: Option<()>,
    pointed: String,
    carry: Option<Carry>,
}
impl Row {
    /// Whether this row was taken hold of and moved.
    fn taken(ui: &Ui, r: Rect) -> bool {
        let r = r.intersect(ui.clip_rect());
        ui.input(|i| i.pointer.primary_down() && i.pointer.press_origin().is_some_and(|o| r.contains(o) && i.pointer.latest_pos().is_some_and(|q| q.distance(o) > 7.0)))
    }
    fn open(&mut self, kit: &mut Kit, path: Option<String>, cwd: String, tab: Option<String>) {
        self.chosen = Some(());
        kit.later(move |h, d, _| h.open_session(d, path.as_deref(), &cwd, tab.as_deref()));
    }
    fn menu(&self, ui: &Ui, kit: &mut Kit, d: &Desk, s: &Session, at: Pos2) {
        let (pinned, away) = (s.among(&d.prefs.pins), s.among(&d.prefs.put_away));
        let id = s.id.clone();
        let ids: Vec<String> = std::iter::once(&s.id).chain(s.versions.iter().map(|v| &v.id)).cloned().collect();
        let all = ids.clone();
        let mut list = vec![choice(if pinned { "pin-off" } else { "pin" }, if pinned { "Unpin" } else { "Pin" }, move |_, d, _| if pinned { d.prefs.pins.retain(|p| !ids.contains(p)) } else { d.prefs.pins.push(id) })];
        let v = d.views.iter().find(|v| v.path.as_ref() == Some(&s.path));
        if let Some(v) = v {
            let (id, name) = (v.id.clone(), session_title(s));
            list.push(choice("pencil", "Rename", move |_, _, k| k.naming = Some((id, name))));
        }
        let (id, path) = (s.id.clone(), s.path.clone());
        list.push(if away {
            choice("eye", "Show in the list again", move |_, d, _| d.prefs.put_away.retain(|p| !all.contains(p)))
        } else {
            choice("archive", "Hide", move |h, d, _| put_away(h, d, id, &path))
        });
        let from = list.len();
        // Two conversations need the room for both.
        if let Some(f) = d.now().filter(|f| f.path.as_ref() != Some(&s.path) && ui.ctx().content_rect().width() > 1120.0) {
            let (was, path, cwd) = (f.id.clone(), s.path.clone(), s.cwd.clone());
            list.push(choice("columns-2", "Open beside", move |h, d, k| {
                h.open_session(d, Some(&path), &cwd, None);
                if d.current != was {
                    k.beside = vec![was.clone(), d.current.clone()];
                    k.split = Some(Some([was, d.current.clone()]));
                    k.go = Some("");
                }
            }));
        }
        if let Some(v) = v {
            let id = v.id.clone();
            list.push(choice("download", "Export as HTML", move |h, _, _| crate::bench::export(h, &id)));
        }
        if !s.versions.is_empty() {
            let (older, cwd) = (s.versions.clone(), s.cwd.clone());
            list.push(choice("history", "Earlier versions", move |_, _, k| {
                let one = |v: crate::desk::Version| {
                    let (path, cwd) = (v.path, cwd.clone());
                    let name = if v.said.is_empty() { "Without a message".into() } else if v.said.chars().count() > 40 { format!("{}…", v.said.chars().take(40).collect::<String>().trim_end()) } else { v.said };
                    choice("history", name, move |h, d, _| h.open_session(d, Some(&path), &cwd, None)).hint(ago(v.last))
                };
                k.menu = Some(crate::pen::Menu::new(at, older.into_iter().map(one).collect()));
            }).hint(s.versions.len().to_string()));
        }
        list.push(copying("Copy file path", s.path.clone()));
        if let Some(v) = v.filter(|v| v.tab.is_some() && !v.busy()) {
            let id = v.id.clone();
            list.push(choice("refresh-cw", "Reload this session", move |h, _, _| {
                let me = h.clone();
                h.run(async move { me.restart(&id).await });
            }));
        }
        list[from].apart = true;
        if let Some(v) = v {
            let id = v.id.clone();
            list.push(choice("x", if v.tab.is_some() { "Close and stop omp" } else { "Close" }, move |h, _, _| {
                let me = h.clone();
                h.run(async move { me.close_view(&id).await });
            }).apart());
        }
        let gone = (s.path.clone(), session_title(s));
        list.push(Choice { bad: true, apart: v.is_none(), ..choice("trash-2", "Delete", move |_, _, k| k.doomed = Some(gone)) });
        kit.menu(at, list);
    }
    fn saved(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, s: &Session, front: Option<&View>, w: f32) {
        let look = kit.look;
        let (_, r) = ui.allocate_space(vec2(w, 34.0));
        if !ui.is_rect_visible(r) {
            return;
        }
        let name = session_title(s);
        let here = front.is_some_and(|v| v.path.as_ref() == Some(&s.path));
        if here {
            ui.painter().with_clip_rect(ui.clip_rect().intersect(r)).rect_filled(r, 14.0, look.lift2);
        }
        let inside = ui.rect_contains_pointer(r);
        let hit = press(ui, if self.rail { r } else { r.with_max_x(r.max.x - 34.0) }, &s.path, &name);
        if inside {
            self.over = Some(r);
            self.pointed = s.path.clone();
        }
        let y = r.center().y;
        if self.rail {
            art::island(ui.painter(), r.center(), 24.0, &s.path, if here { look.accent } else { look.ink2 }, None);
            hit.clone().on_hover_text(&name);
        } else {
            // How lately it was used: a dot that shrinks with the days.
            let hours = ((crate::convo::now_ms() - s.modified) / 3.6e6).max(0.0);
            let k = (1.0 - hours.ln_1p() / 1440f64.ln()).max(0.0) as f32;
            ui.painter().circle_filled(pos2(r.min.x + 26.0, y), (1.5 + 3.5 * k) * if inside || here { 1.35 } else { 1.0 }, if inside || here { look.accent } else { look.ink2.gamma_multiply(0.45 + 0.55 * k) });
            let time = if inside { ago(s.modified) } else { String::new() };
            let tw = wide(ui.painter(), &time, sans(12.25));
            cut(ui.painter(), pos2(r.min.x + 52.0 + if inside { 2.0 } else { 0.0 }, y), &name, sans(14.0), if inside || here { look.fg } else { look.ink2 }, w - 64.0 - if inside { tw + 34.0 } else { 0.0 });
            if inside {
                ui.painter().text(pos2(r.max.x - 38.0, y), Align2::RIGHT_CENTER, time, sans(12.25), look.ink3);
                let m = ui.push_id(&s.path, |ui| button(ui, kit, pos2(r.max.x - 20.0, y), 28.0, "ellipsis", "Session actions")).inner;
                if m.clicked() {
                    self.menu(ui, kit, d, s, m.rect.left_bottom() + vec2(0.0, 4.0));
                }
            }
        }
        if let Some(at) = kit.asked(ui, r) {
            self.menu(ui, kit, d, s, at);
        }
        if Self::taken(ui, hit.rect) {
            self.carry = Some(Carry { path: Some(s.path.clone()), cwd: s.cwd.clone(), tab: None, name: name.clone() });
        } else if hit.clicked() {
            self.open(kit, Some(s.path.clone()), s.cwd.clone(), None);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn live(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, t: &Tab, front: Option<&View>, done: bool, w: f32) {
        let look = kit.look;
        let v = view_of(d, t);
        let here = v.is_some_and(|v| front.is_some_and(|f| f.id == v.id));
        let a = t.asks.first();
        let yes = a.filter(|_| !here && !self.rail).and_then(once);
        let what = a.map(|a| {
            let title = strip(a["title"].as_str().unwrap_or("Needs your answer"));
            let (head, rest) = title.split_once('\n').unwrap_or((&title, ""));
            (head.to_string(), if rest.trim().is_empty() { title.clone() } else { rest.trim().to_string() })
        });
        // Only this one call, and only with what would run in plain sight.
        let detail = yes.map(|_| ui.painter().layout_job(text::LayoutJob { wrap: text::TextWrapping { max_width: w - 64.0, max_rows: 6, break_anywhere: true, overflow_character: Some('…') }, ..say(&what.as_ref().expect("asked").1, mono(12.25), 18.4, look.ink2, w - 64.0) }));
        let more = detail.as_ref().map_or(0.0, |g| g.size().y + 54.0);
        let (_, all) = ui.allocate_space(vec2(w, 52.0 + more));
        if !ui.is_rect_visible(all) {
            return;
        }
        let r = all.with_max_y(all.min.y + 50.0);
        let name = tab_title(d, t);
        let seed = t.path.as_deref().or(v.map(|v| v.id.as_str())).unwrap_or(&t.id);
        let busy = t.busy || v.is_some_and(View::busy);
        let color = if a.is_some() { look.warn } else if busy || done || here { look.accent } else { look.ink2 };
        if here {
            ui.painter().with_clip_rect(ui.clip_rect().intersect(r)).rect_filled(r, 14.0, look.lift2);
        }
        let inside = ui.rect_contains_pointer(r);
        if inside {
            self.over = Some(r);
            self.pointed = t.path.clone().unwrap_or_else(|| t.id.clone());
        }
        let hit = press(ui, if self.rail { r } else { r.with_max_x(r.max.x - 34.0) }, ("live", &t.id), &name);
        let y = r.center().y;
        let beat = (busy || a.is_some()).then(|| kit.beat());
        if self.rail {
            art::island(ui.painter(), r.center(), 28.0, seed, color, beat);
            hit.clone().on_hover_text(&name);
        } else {
            art::island(ui.painter(), pos2(r.min.x + 26.0, y), 28.0, seed, color, beat);
            let room = w - 64.0 - if inside { 30.0 } else { 0.0 };
            cut(ui.painter(), pos2(r.min.x + 52.0, y - 9.5), &name, mid(14.0), look.fg, room);
            let does = match &what {
                Some(w) => w.0.clone(),
                None if busy => v.map(|v| v.activity.clone()).filter(|a| !a.is_empty()).unwrap_or_else(|| "Working".into()),
                None if done => "Finished".into(),
                None => "Ready".into(),
            };
            cut(ui.painter(), pos2(r.min.x + 52.0, y + 9.5), &does, sans(12.25), if a.is_some() { look.warn } else { look.ink3 }, room);
            if inside {
                let saved = session_of(d, t);
                let b = ui.push_id(&t.id, |ui| button(ui, kit, pos2(r.max.x - 20.0, y), 28.0, if saved.is_some() { "ellipsis" } else { "x" }, if saved.is_some() { "Session actions" } else { "Close" })).inner;
                if b.clicked() {
                    match (saved, v) {
                        (Some(s), _) => self.menu(ui, kit, d, s, b.rect.left_bottom() + vec2(0.0, 4.0)),
                        (None, Some(v)) => {
                            let (h, id) = (kit.hand.clone(), v.id.clone());
                            kit.hand.run(async move { h.close_view(&id).await });
                        }
                        _ => {
                            let (h, id) = (kit.hand.clone(), t.id.clone());
                            kit.hand.run(async move { h.ask("close", json!({ "tab": id })).await });
                        }
                    }
                }
            }
        }
        if let Some(s) = session_of(d, t) && let Some(at) = kit.asked(ui, hit.rect) {
            self.menu(ui, kit, d, s, at);
        }
        if Self::taken(ui, hit.rect) {
            self.carry = Some(Carry { path: t.path.clone(), cwd: t.cwd.clone(), tab: Some(t.id.clone()), name: name.clone() });
        } else if hit.clicked() {
            self.open(kit, t.path.clone(), t.cwd.clone(), Some(t.id.clone()));
        }
        if let (Some(yes), Some(g), Some(a)) = (yes, detail, a) {
            let at = pos2(r.min.x + 52.0, r.max.y);
            let high = g.size().y;
            ui.painter().galley(at, g, look.ink2);
            ui.push_id(&t.id, |ui| {
                let ok = crate::composer::pill(ui, kit, at + vec2(0.0, high + 8.0), yes, true, false);
                let no = crate::composer::pill(ui, kit, pos2(ok.rect.max.x + 6.0, ok.rect.min.y), "Deny", false, false);
                if ok.clicked() || no.clicked() {
                    let value = if ok.clicked() { yes } else { "Deny" };
                    match v {
                        Some(v) => {
                            let (id, a, value) = (v.id.clone(), a.clone(), json!({ "value": value }));
                            kit.later(move |h, d, _| h.answer(d, &id, &a, value));
                        }
                        None => {
                            let (h, args) = (kit.hand.clone(), json!({ "tab": t.id, "frame": { "type": "extension_ui_response", "id": a["id"], "value": value } }));
                            kit.hand.run(async move { h.ask("send", args).await });
                        }
                    }
                }
            });
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn session(path: &str, cwd: &str) -> Session {
        Session { path: path.into(), id: path.into(), cwd: cwd.into(), ..Session::default() }
    }
    fn tab(id: &str, cwd: &str, path: Option<&str>) -> Tab {
        serde_json::from_value(json!({ "id": id, "cwd": cwd, "path": path, "ready": true, "busy": false, "title": null, "asks": [], "chrome": [] })).unwrap()
    }
    #[test]
    fn open_sessions_stand_in_their_project() {
        let mut d = Desk::default();
        d.sessions = vec![session("1", "C:/b"), session("2", "C:/a"), session("3", "c:\\B")];
        d.tabs = vec![tab("t1", "C:/a", Some("2")), tab("t2", "C:/new", None)];
        d.sessions[2].hidden = true;
        let g = groups(&d);
        assert_eq!(g.iter().map(|g| (g.cwd, g.tabs.len(), g.saved.len())).collect::<Vec<_>>(), [("C:/new", 1, 0), ("C:/b", 0, 1), ("C:/a", 1, 0)]);
        // One that waits for you stands on top and nowhere else.
        d.tabs[0].asks = vec![json!({})];
        assert_eq!(groups(&d).len(), 2);
    }
    #[test]
    fn a_hidden_session_shows_only_while_it_is_open() {
        let mut d = Desk::default();
        d.sessions = vec![session("1", "C:/a"), session("2", "C:/a")];
        d.sessions[0].versions = vec![crate::desk::Version { id: "0".into(), ..Default::default() }];
        d.prefs.put_away = vec!["0".into(), "2".into()];
        assert!(groups(&d).is_empty());
        d.tabs = vec![tab("t", "C:/a", Some("2"))];
        assert_eq!(groups(&d).iter().map(|g| (g.tabs.len(), g.saved.len())).collect::<Vec<_>>(), [(1, 0)]);
    }
}
