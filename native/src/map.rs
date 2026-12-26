//! The map: every project an island, every session a mountain on it. Flat like a chart, or leaned back to fly over.
//! The twin of `src/Map.tsx`.
use crate::{
    art,
    composer::rank,
    desk::{Desk, View as Chat, name_of, same, session_title},
    form::chips,
    land::*,
    pen::*,
    side::{ago, tab_title},
};
use eframe::egui::*;
use std::{
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

/// Room taken by the bar above the map, which floats over it.
const TOP: f64 = 44.0;
const LEAN: (f64, f64) = (0.24, 0.88);

/// A session as the map shows it.
struct Peak {
    seed: Seed,
    title: String,
    does: String,
    path: Option<String>,
    cwd: String,
    tab: Option<String>,
}
fn peaks(d: &Desk, done: &HashSet<String>) -> Vec<Peak> {
    let mut folders: HashMap<String, String> = HashMap::new();
    let saved: HashMap<&str, &crate::desk::Session> = d.sessions.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut out = vec![];
    let mut add = |id: &str, cwd: &str, bytes: f64, title: String, at: f64, mood: Mood, does: String, tab: Option<String>, path: Option<String>| {
        let title = title.lines().next().unwrap_or_default().to_string();
        let topic = title.split_once(": ").map(|t| t.0).filter(|t| (2..=12).contains(&t.len()) && t.starts_with(|c: char| c.is_ascii_uppercase()) && t.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')).unwrap_or_default().to_string();
        let project = folders.entry(same(cwd)).or_insert_with(|| cwd.into()).clone();
        let size = (((bytes + 1.0).log10() - 4.0) / 3.0).clamp(0.1, 1.0);
        out.push(Peak { seed: Seed { id: id.into(), project, topic, size, at, mood }, title, does, path, cwd: cwd.into(), tab });
    };
    let mut open = HashSet::new();
    for t in d.tabs.iter().filter(|t| !t.service) {
        let id = t.path.as_deref().unwrap_or(&t.id);
        if !open.insert(id) {
            continue;
        }
        let v = d.views.iter().find(|v| v.tab.as_ref() == Some(&t.id));
        let s = saved.get(id);
        let at = s.map_or_else(crate::convo::now_ms, |s| s.modified);
        let (mood, does) = if let Some(a) = t.asks.first() {
            (Mood::Ask, strip(a["title"].as_str().unwrap_or("Needs your answer")).lines().next().unwrap_or_default().to_string())
        } else if t.busy || v.is_some_and(Chat::busy) {
            (Mood::Busy, v.map(|v| v.activity.clone()).filter(|a| !a.is_empty()).unwrap_or_else(|| "Working".into()))
        } else if done.contains(&t.id) {
            (Mood::Done, "Finished".into())
        } else {
            (Mood::Idle, ago(at))
        };
        add(id, &t.cwd, s.map_or(0.0, |s| s.size), tab_title(d, t), at, mood, does, Some(t.id.clone()), t.path.clone());
    }
    // shortcut: the newest 400 sessions, raise it once laying out more takes less than a blink.
    let mut rest: Vec<_> = d.sessions.iter().filter(|s| s.fork.is_none() && !open.contains(s.path.as_str())).collect();
    rest.sort_by(|a, b| b.modified.total_cmp(&a.modified));
    for s in rest.into_iter().take(400) {
        add(&s.path, &s.cwd, s.size, session_title(s), s.modified, Mood::Idle, ago(s.modified), None, Some(s.path.clone()));
    }
    // By file name, which starts with the date: a new session adds a peak and the others stay where they are.
    out.sort_by(|a, b| a.seed.id.cmp(&b.seed.id));
    out
}

/// The land that is made in the background, and what it was asked for.
#[derive(Default)]
struct Job {
    asked: u64,
    running: bool,
    made: u64,
    land: Option<Arc<Land>>,
}
struct Trip {
    from: Cam,
    to: Cam,
    start: f64,
    time: f64,
    dip: f64,
}
/// A name on the map: the side it stands on, how much of it shows, and where.
#[derive(Default)]
struct Name {
    on: Option<usize>,
    k: f32,
    at: Pos2,
    size: Vec2,
    foot: Option<Pos2>,
}
pub struct Map {
    job: Arc<Mutex<Job>>,
    /// Read together with `land`, which is what the window works with.
    seen: u64,
    dots: Arc<Mutex<Option<Dots>>>,
    cam: Cam,
    placed: bool,
    size: Vec2,
    deep: Option<bool>,
    trip: Option<Trip>,
    glide: Vec2,
    grown: f32,
    wave: f32,
    spot: [f32; 3],
    until: f64,
    last: f64,
    held: Option<(f64, f64)>,
    chosen: Option<String>,
    hot: Option<String>,
    names: HashMap<String, Name>,
    /// What the names keep away from, as it was drawn last: the card, the tools, the way back.
    keep: Vec<Rect>,
    mask: Vec<f32>,
    small: Option<(u64, TextureHandle)>,
    card: (f64, f32),
}
impl Default for Map {
    fn default() -> Self {
        Self {
            job: Default::default(), seen: 0, dots: Default::default(), cam: Cam { x: 0.0, y: 0.0, z: 0.6, yaw: 0.0, tilt: 0.0 }, placed: false, size: Vec2::ZERO, deep: None, trip: None, glide: Vec2::ZERO,
            grown: 0.0, wave: 0.0, spot: [0.0; 3], until: 0.0, last: 0.0, held: None, chosen: None, hot: None, names: HashMap::new(), keep: vec![], mask: vec![], small: None, card: (0.0, 0.0),
        }
    }
}

/// The whole land in the window.
fn whole(l: &Land, w: f64, h: f64, deep: bool) -> Cam {
    let narrow = w < 620.0;
    let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for i in &l.islands {
        (x0, x1, y0, y1) = (x0.min(i.x - i.size), x1.max(i.x + i.size), y0.min(i.y - i.size), y1.max(i.y + i.size));
    }
    let z = ((w - 24.0) / (x1 - x0)).min((h - TOP - if narrow { 110.0 } else { 60.0 }) / (y1 - y0) / if deep { 0.82 } else { 1.0 }).clamp(0.02, 1.6);
    let (yaw, tilt) = if deep { LEAN } else { (0.0, 0.0) };
    Cam { x: (x0 + x1) / 2.0, y: (y0 + y1) / 2.0 + if deep { 0.0 } else if narrow { 14.0 / z } else { -10.0 / z }, z, yaw, tilt }
}
/// The words of a session's name: two lines at most, about equally long.
fn title(p: &Painter, text: &str, strong: bool, color: Color32) -> Arc<Galley> {
    let set = |w: f32| {
        let mut job = say(text, if strong { bold(14.0) } else { mid(14.0) }, 17.9, color, w);
        job.wrap.max_rows = 2;
        job.halign = Align::Center;
        p.layout_job(job)
    };
    let one = set(170.0);
    if one.rows.len() < 2 || one.elided {
        return one;
    }
    let even = set((one.rows.iter().map(|r| r.rect().width()).sum::<f32>() / 2.0 * 1.15).min(170.0));
    if even.elided { one } else { even }
}
/// Can omp's own lettering write it?
fn plain(name: &str) -> bool {
    (1..=16).contains(&name.chars().count()) && name.chars().all(|c| c.is_ascii_alphanumeric() || "_ .-".contains(c))
}

impl Map {
    fn fly(&mut self, to: Cam, ms: f64, kit: &Kit) {
        let from = self.cam;
        let to = Cam { yaw: turn_to(from.yaw, to.yaw), ..to };
        self.glide = Vec2::ZERO;
        self.trip = None;
        // Far away places are reached by rising first.
        let way = (to.x - from.x).hypot(to.y - from.y) * from.z.min(to.z);
        if kit.moving {
            self.trip = Some(Trip { from, to, start: kit.now, time: ms / 1000.0, dip: (way / 2600.0).min(0.55) });
        } else {
            self.cam = to;
        }
        self.until = kit.now + ms / 1000.0 + 0.4;
    }
    fn visit(&mut self, l: &Land, i: usize, kit: &Kit) {
        let p = &l.places[i];
        if self.chosen.as_ref() != Some(&p.s.id) {
            self.card = (kit.now, 0.0);
        }
        self.chosen = Some(p.s.id.clone());
        self.hot = None;
        let narrow = self.size.x < 620.0;
        let z = self.cam.z.max(if narrow { 1.2 } else { 1.45 });
        // The card takes a side of the window: the place goes to the middle of the rest.
        let (ox, oy) = if narrow { (0.0, 130.0 / z) } else { (150.0 / z, 0.0) };
        let (s, c) = self.cam.yaw.sin_cos();
        self.fly(Cam { x: p.x + ox * c - oy * s, y: p.y + ox * s + oy * c, z, ..self.cam }, 900.0, kit);
    }
    /// Keeps a place of the land under a point of the window.
    fn keep_at(&mut self, l: &Land, g: (f64, f64), p: Pos2, field: Rect) {
        let n = self.view().land((p.x - field.min.x) as f64, (p.y - field.min.y) as f64);
        let [x, y, w, h] = l.bounds;
        self.cam.x = (self.cam.x + g.0 - n.0).clamp(x, x + w);
        self.cam.y = (self.cam.y + g.1 - n.1).clamp(y, y + h);
    }
    fn view(&self) -> View {
        View { cam: self.cam, w: self.size.x as f64, h: self.size.y as f64 }
    }
    fn zoom(&mut self, l: &Land, p: Pos2, z: f64, least: f64, field: Rect, now: f64) {
        let g = self.view().land((p.x - field.min.x) as f64, (p.y - field.min.y) as f64);
        self.trip = None;
        self.cam.z = z.clamp(least, 4.0);
        self.keep_at(l, g, p, field);
        self.until = now + 0.5;
    }

    /// Returns true once a session was opened. `pointed` is the session under the pointer in the sidebar, `find` what is typed there.
    #[allow(clippy::too_many_arguments)]
    pub fn page(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, field: Rect, keys: bool, done: &HashSet<String>, pointed: &str, find: &str) -> bool {
        let look = kit.look;
        let all = peaks(d, done);
        if all.is_empty() {
            if d.sessions_loaded {
                ui.painter().text(field.center(), Align2::CENTER_CENTER, "Sessions show up here once you have some.", sans(14.0), look.ink3);
            }
            return false;
        }
        let of: HashMap<&str, &Peak> = all.iter().map(|p| (p.seed.id.as_str(), p)).collect();
        let tall = field.width() < field.height() * 0.8;
        // Until the new land is there the old one stays.
        let land = self.land(ui.ctx(), &all, tall);
        let Some(l) = land else {
            let t = kit.beat();
            for i in 0..5 {
                ui.painter().circle_filled(field.center() + vec2((i as f32 - 2.0) * 14.0, 0.0), 3.0 + 1.6 * (t * 5.0 - i as f32 * 0.8).sin(), look.ink3);
            }
            return false;
        };
        let deep = d.prefs.map3d;
        let (w, h) = (field.width() as f64, field.height() as f64);
        let all_of_it = whole(&l, w, h, deep);
        let least = all_of_it.z * 0.7;
        if !self.placed || (self.size.x != field.width() && self.chosen.is_none() && self.trip.is_none()) {
            self.cam = all_of_it;
            self.placed = true;
        }
        self.size = field.size();
        if self.deep.replace(deep).is_some_and(|was| was != deep) {
            let to = if self.chosen.is_some() { Cam { yaw: all_of_it.yaw, tilt: all_of_it.tilt, ..self.cam } } else { all_of_it };
            self.fly(to, 1300.0, kit);
        }
        if self.chosen.as_ref().is_some_and(|c| !l.index.contains_key(c)) {
            self.chosen = None;
        }

        // ---- hands on the map ----
        // The strip at the very top still moves the window.
        let hands = ui.interact(field.with_min_y(field.min.y + TOP as f32), Id::unique("map field"), Sense::click_and_drag());
        let (pointer, now) = (ui.input(|i| i.pointer.latest_pos()), kit.now);
        let free = pointer.filter(|p| hands.contains_pointer() && !self.keep.iter().any(|r| r.contains(*p)));
        let v = self.view();
        let inside = |p: Pos2| ((p.x - field.min.x) as f64, (p.y - field.min.y) as f64);
        let turning = deep && (ui.input(|i| i.pointer.secondary_down()) || ui.input(|i| i.modifiers.shift));
        let dt = if self.last == 0.0 { 0.016 } else { (now - self.last).min(0.05) } as f32;
        self.last = now;
        if hands.drag_started() && let Some(p) = ui.input(|i| i.pointer.press_origin()) {
            self.trip = None;
            self.glide = Vec2::ZERO;
            self.held = Some(v.land(inside(p).0, inside(p).1));
        }
        if hands.dragged() && let (Some(p), Some(at)) = (pointer, self.held) {
            if turning {
                let by = hands.drag_delta();
                self.cam.yaw += by.x as f64 * 0.006;
                self.cam.tilt = (self.cam.tilt - by.y as f64 * 0.004).clamp(0.35, 1.22);
                self.held = Some(self.view().land(inside(p).0, inside(p).1));
                self.glide = Vec2::ZERO;
            } else {
                let was = self.cam;
                self.keep_at(&l, at, p, field);
                self.glide = self.glide * 0.6 + vec2((self.cam.x - was.x) as f32, (self.cam.y - was.y) as f32) / dt.max(0.001) * 0.4;
            }
            self.until = now + 0.5;
        } else if self.held.take().is_some() && !kit.moving {
            self.glide = Vec2::ZERO;
        }
        if let Some(p) = free {
            let (roll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            if roll != 0.0 || pinch != 1.0 {
                self.zoom(&l, p, self.cam.z * (roll as f64 * 0.0014).exp() * pinch as f64, least, field, now);
            }
        }
        if keys && ui.memory(|m| m.focused().is_none()) {
            let mid = field.center();
            let hit = |k: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
            if self.chosen.is_some() && hit(Key::Escape) {
                self.chosen = None;
            }
            if hit(Key::Plus) || hit(Key::Equals) {
                self.zoom(&l, mid, self.cam.z * 1.25, least, field, now);
            }
            if hit(Key::Minus) {
                self.zoom(&l, mid, self.cam.z / 1.25, least, field, now);
            }
            if hit(Key::Num0) {
                self.fly(all_of_it, 900.0, kit);
            }
            for (k, x, y) in [(Key::ArrowLeft, -160.0, 0.0), (Key::ArrowRight, 160.0, 0.0), (Key::ArrowUp, 0.0, -130.0), (Key::ArrowDown, 0.0, 130.0)] {
                if hit(k) {
                    let (g, c) = (v.land(w / 2.0 + x, h / 2.0 + y), v.land(w / 2.0, h / 2.0));
                    self.fly(Cam { x: self.cam.x + g.0 - c.0, y: self.cam.y + g.1 - c.1, ..self.cam }, 350.0, kit);
                }
            }
        }

        // ---- the camera's journeys ----
        if let Some(t) = &self.trip {
            let u = ((now - t.start) / t.time).clamp(0.0, 1.0);
            let e = if u < 0.5 { 4.0 * u.powi(3) } else { 1.0 - (2.0 - 2.0 * u).powi(3) / 2.0 };
            let to = |a: f64, b: f64| a + (b - a) * e;
            let (a, b) = (t.from, t.to);
            self.cam = Cam { x: to(a.x, b.x), y: to(a.y, b.y), yaw: to(a.yaw, b.yaw), tilt: to(a.tilt, b.tilt), z: to(a.z.ln(), b.z.ln()).exp() * (1.0 - t.dip * (std::f64::consts::PI * e).sin()) };
            if u >= 1.0 {
                self.trip = None;
            }
        } else if self.held.is_none() && self.glide != Vec2::ZERO {
            self.cam.x += (self.glide.x * dt) as f64;
            self.cam.y += (self.glide.y * dt) as f64;
            self.glide *= (-dt * 4.2).exp();
            if self.glide.length() < 0.5 {
                self.glide = Vec2::ZERO;
            }
        }
        let v = self.view();
        if kit.moving {
            self.wave += dt;
        }
        self.grown = if kit.moving { (self.grown + dt * 0.8).min(1.0) } else { 1.0 };

        // ---- what is looked at ----
        if self.held.is_none() {
            self.hot = free.and_then(|p| {
                let label = self.names.iter().find(|(k, n)| n.on.is_some() && l.index.contains_key(*k) && Rect::from_min_size(n.at, n.size).contains(p));
                label.map(|(k, _)| k.clone()).or_else(|| under(&l, &v, inside(p), deep).map(|i| l.places[i].s.id.clone()))
            });
        }
        let over = |m: &Self, key: &str| free.is_some_and(|p| m.names.get(key).is_some_and(|n| n.on.is_some() && Rect::from_min_size(n.at, n.size).contains(p)));
        let isle = l.islands.iter().position(|i| over(self, &format!("/{}", i.name)));
        if free.is_some() {
            ui.ctx().set_cursor_icon(if self.held.is_some() { CursorIcon::Grabbing } else if self.hot.is_some() || isle.is_some() { CursorIcon::PointingHand } else { CursorIcon::Grab });
        }
        let mut open: Option<usize> = None;
        if hands.clicked() && free.is_some() {
            self.trip = None;
            if let Some(i) = isle {
                self.visit_isle(&l, i, deep, kit);
            } else {
                match self.hot.as_ref().and_then(|h| l.index.get(h)).copied() {
                    None => self.chosen = None,
                    Some(i) if self.chosen.as_ref() == Some(&l.places[i].s.id) => open = Some(i),
                    Some(i) => self.visit(&l, i, kit),
                }
            }
        }
        let focus = [self.hot.as_deref(), Some(pointed), self.chosen.as_deref()].into_iter().flatten().find_map(|s| l.index.get(s)).copied();
        let kin: HashSet<usize> = focus.map(|f| [f].into_iter().chain(l.near(f)).collect()).unwrap_or_default();
        let found: HashSet<usize> = if find.trim().is_empty() {
            HashSet::new()
        } else {
            let list: Vec<&Peak> = all.iter().collect();
            rank(&list, find, |p| format!("{} {}", p.title, name_of(&p.seed.project))).into_iter().take(24).filter_map(|p| l.index.get(&p.seed.id)).copied().collect()
        };
        if let Some(f) = focus {
            (self.spot[0], self.spot[1]) = (l.places[f].x as f32, l.places[f].y as f32);
        }
        let lit = focus.is_some() as u8 as f32;
        self.spot[2] += (lit - self.spot[2]) * if kit.moving { (dt * 12.0).min(1.0) } else { 1.0 };

        // ---- the drawing: dots, ways, names ----
        let ground = ui.painter().add(Shape::Noop);
        let ways = ui.painter().add(Shape::Noop);
        let words = self.write(ui, kit, &l, &of, &v, field, dt, focus, &kin, &found, all_of_it.z);
        let mut dots = vec![];
        if let Some(f) = focus {
            for k in kin.iter().filter(|k| **k != f) {
                let (a, b) = (&l.places[f], &l.places[*k]);
                let bow = if a.s.project == b.s.project { 0.0 } else { 0.16 };
                let (mx, my) = ((a.x + b.x) / 2.0 - (b.y - a.y) * bow, (a.y + b.y) / 2.0 + (b.x - a.x) * bow);
                let n = ((a.x - b.x).hypot(a.y - b.y) * v.cam.z / 9.0).round().clamp(6.0, 400.0) as usize;
                for i in 0..n {
                    let t = (i as f64 + (self.wave as f64 * 1.6) % 1.0) / n as f64;
                    let mix = |a: f64, m: f64, b: f64| (1.0 - t).powi(2) * a + 2.0 * t * (1.0 - t) * m + t * t * b;
                    let (x, y) = (mix(a.x, mx, b.x), mix(a.y, my, b.y));
                    let h = l.height(x, y) * HIGH + 3.0;
                    if v.hidden(&l, x, y, h) {
                        continue;
                    }
                    let s = v.screen(x, y, h);
                    let at = field.min + vec2(s.x as f32, s.y as f32);
                    if field.contains(at) && !words.iter().any(|r| r.contains(at)) {
                        dots.push(Shape::circle_filled(at, 1.9 * (s.k / v.cam.z).min(1.2) as f32, look.accent));
                    }
                }
            }
        }
        ui.painter().set(ways, Shape::Vec(dots));
        // Lines end where words begin, and the dots part.
        let (mw, mh) = ((field.width() / CELL).ceil() as usize, (field.height() / CELL).ceil() as usize);
        if self.mask.len() != mw * mh {
            self.mask = vec![0.0; mw * mh];
        }
        let mut want = vec![0.0f32; mw * mh];
        for r in &words {
            let r = r.translate(-field.min.to_vec2());
            let (i0, i1) = (((r.min.x + 1.0) / CELL).floor().max(0.0) as usize, (((r.max.x - 1.0) / CELL).ceil().max(0.0) as usize).min(mw));
            for j in ((r.min.y + 1.0) / CELL).floor().max(0.0) as usize..(((r.max.y - 1.0) / CELL).ceil().max(0.0) as usize).min(mh) {
                if i0 < i1 {
                    want[j * mw + i0..j * mw + i1].fill(1.0);
                }
            }
        }
        let ease = if kit.moving { (dt * 16.0).min(1.0) } else { 1.0 };
        let mut parting = false;
        for (m, w) in self.mask.iter_mut().zip(&want) {
            *m += (w - *m) * ease;
            parting |= (w - *m).abs() > 0.02;
        }
        let rgb = |c: Color32| [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0);
        let shot = Shot {
            land: l.clone(), made: self.seen, view: v, wave: self.wave, grow: 1.0 - (1.0 - self.grown).powi(3), spot: self.spot, mask: (mw as i32, mh as i32, self.mask.iter().map(|m| (m * 255.0) as u8).collect()),
            colours: [look.bg, look.fg, look.accent, look.warn].map(rgb), dpr: ui.ctx().pixels_per_point(),
        };
        let gpu = self.dots.clone();
        ui.painter().set(ground, PaintCallback { rect: field, callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_, painter| {
            gpu.lock().unwrap().get_or_insert_with(|| Dots::new(painter.gl())).paint(painter.gl(), &shot);
        })) });

        self.keep.clear();
        let away = self.cam.z > all_of_it.z * 1.25 || (self.cam.x - all_of_it.x).hypot(self.cam.y - all_of_it.y) * self.cam.z > 160.0;
        self.here(ui, kit, &l, &v, field, all_of_it);
        self.tools(ui, kit, &l, &v, field, all_of_it, away);
        if let Some(i) = self.card(ui, kit, &l, &of, field) {
            open = Some(i);
        }

        // It is only drawn again while something moves.
        let live = l.places.iter().any(|p| matches!(p.s.mood, Mood::Ask | Mood::Busy));
        if self.trip.is_some() || self.glide != Vec2::ZERO || now < self.until || kit.moving && (self.grown < 1.0 || parting || (self.spot[2] - lit).abs() > 0.02) {
            ui.ctx().request_repaint();
        } else if live || kin.len() > 1 {
            kit.beat();
        }
        if let Some(p) = open.and_then(|i| of.get(l.places[i].s.id.as_str())) {
            let (path, cwd, tab) = (p.path.clone(), p.cwd.clone(), p.tab.clone());
            kit.later(move |h, d, _| h.open_session(d, path.as_deref(), &cwd, tab.as_deref()));
            return true;
        }
        false
    }

    /// Asks for the land these sessions make, away from the window, and returns the newest there is.
    fn land(&mut self, ctx: &Context, all: &[Peak], tall: bool) -> Option<Arc<Land>> {
        let mut key = DefaultHasher::new();
        tall.hash(&mut key);
        all.iter().for_each(|p| (&p.seed.id, &p.seed.topic, p.seed.mood).hash(&mut key));
        let key = key.finish();
        let mut j = self.job.lock().unwrap();
        if j.asked != key && !j.running {
            (j.asked, j.running) = (key, true);
            let (old, job, ctx, seeds) = (j.land.clone(), self.job.clone(), ctx.clone(), all.iter().map(|p| p.seed.clone()).collect::<Vec<_>>());
            std::thread::spawn(move || {
                let now = crate::convo::now_ms();
                let stays = old.filter(|l| l.tall == tall && l.places.len() == seeds.len() && l.places.iter().zip(&seeds).all(|(p, s)| p.s.id == s.id && p.s.topic == s.topic));
                let land = match stays {
                    Some(l) => {
                        let mut l = Land::clone(&l);
                        l.renew(&seeds.iter().map(|s| s.mood).collect::<Vec<_>>(), now);
                        l
                    }
                    None => Land::new(seeds, tall, now),
                };
                let mut j = job.lock().unwrap();
                (j.land, j.running) = (Some(Arc::new(land)), false);
                j.made += 1;
                ctx.request_repaint();
            });
        }
        if j.made != self.seen {
            self.seen = j.made;
            self.until = self.last + 1.0;
        }
        j.land.clone()
    }
    fn visit_isle(&mut self, l: &Land, i: usize, deep: bool, kit: &Kit) {
        self.chosen = None;
        let (i, w, h) = (&l.islands[i], self.size.x as f64, self.size.y as f64);
        let z = (w.min((h - TOP - 60.0) * if deep { 1.2 } else { 1.0 }) / 2.0 / i.size).min(1.9);
        self.fly(Cam { x: i.x, y: i.y, z, ..self.cam }, 900.0, kit);
    }

    /// Gives every name a place of its own, or none. Returns where words stand.
    #[allow(clippy::too_many_arguments)]
    fn write(&mut self, ui: &Ui, kit: &Kit, l: &Land, of: &HashMap<&str, &Peak>, v: &View, field: Rect, dt: f32, focus: Option<usize>, kin: &HashSet<usize>, found: &HashSet<usize>, far: f64) -> Vec<Rect> {
        let look = kit.look;
        let p = ui.painter().with_clip_rect(field);
        let lean = v.cam.tilt > 0.1;
        let place = |s: On| field.min + vec2(s.x as f32, s.y as f32);
        let edges = Rect::from_min_max(field.min + vec2(6.0, TOP as f32 + 2.0), field.max - vec2(6.0, 6.0));
        let mut taken = self.keep.clone();
        let live: Vec<(usize, Rect)> = l.places.iter().enumerate().filter(|(_, p)| p.s.mood != Mood::Idle).map(|(i, p)| (i, Rect::from_center_size(place(v.screen(p.x, p.y, p.high * HIGH * 0.8)), Vec2::splat(22.0)))).collect();
        let now = crate::convo::now_ms();
        let narrow = field.width() < 620.0;
        let mut budget = (2.0 + 12.0 * (v.cam.z / far - 0.9).max(0.0).powf(1.4) + if narrow { 0.0 } else { 2.0 }).round() as i32;
        // Projects first in number: `Err` is an island, `Ok` a session.
        let mut order: Vec<(f64, Result<usize, usize>)> = (0..l.islands.len()).map(|i| (8.0, Err(i))).collect();
        order.extend(l.places.iter().enumerate().filter(|(_, p)| of.contains_key(p.s.id.as_str())).map(|(i, p)| {
            let k = if Some(i) == focus { 9.0 } else if kin.contains(&i) { 7.0 } else if found.contains(&i) { 6.0 } else if p.s.mood != Mood::Idle { 5.0 } else { fresh(p.s.mood, p.s.at, now) + p.s.size * 0.35 };
            (k + if self.names.get(&p.s.id).is_some_and(|n| n.on.is_some()) { 0.12 } else { 0.0 }, Ok(i))
        }));
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut words = vec![];
        let mut stay: HashSet<String> = HashSet::new();
        for (first, n) in order {
            let key = match n { Err(i) => format!("/{}", l.islands[i].name), Ok(i) => l.places[i].s.id.clone() };
            let was = self.names.get(&key).and_then(|n| n.on);
            let size;
            let mut foot = None;
            let mut spots: Vec<Pos2> = vec![];
            match n {
                Err(i) => {
                    let i = &l.islands[i];
                    let name = name_of(&i.name);
                    let count = format!("{} {}", i.count, if i.count == 1 { "session" } else { "sessions" });
                    let wide_ = if plain(name) { art::lettering_width(&name.replace('_', "-"), 30.0) } else { wide(&p, name, bold(24.0)).min(280.0) };
                    size = vec2(wide_.max(wide(&p, &count, sans(12.25))) + 16.0, 50.0);
                    let (dx, dy) = (-v.cam.yaw.sin(), v.cam.yaw.cos());
                    let (lo, up) = (i.reach(dx, dy), i.reach(-dx, -dy));
                    let (a, b) = (place(v.screen(i.x + dx * lo, i.y + dy * lo, 0.0)), place(v.screen(i.x - dx * up, i.y - dy * up, 0.0)));
                    let within = |x: f32| x.min(field.max.x - size.x - 8.0).max(field.min.x + 8.0);
                    spots.extend([pos2(within(a.x - size.x / 2.0), a.y + 2.0), pos2(a.x - size.x * 0.9, a.y - 4.0), pos2(a.x - size.x * 0.1, a.y - 4.0), pos2(within(b.x - size.x / 2.0), b.y - size.y - 4.0)]);
                }
                Ok(i) => {
                    let s = &l.places[i];
                    let wanted = Some(i) == focus || kin.contains(&i) || found.contains(&i) || s.s.mood != Mood::Idle || (focus.is_none() && found.is_empty() && budget > 0);
                    if !wanted {
                        continue;
                    }
                    let h = l.height(s.x, s.y) * HIGH;
                    if Some(i) != focus && v.hidden(l, s.x, s.y, h) {
                        continue;
                    }
                    let on = v.screen(s.x, s.y, h);
                    let at = place(on);
                    if !field.expand(120.0).contains(at) {
                        continue;
                    }
                    let peak = of[s.s.id.as_str()];
                    let g = title(&p, &peak.title, Some(i) == focus || s.s.mood != Mood::Idle, look.fg);
                    let more = if s.s.mood == Mood::Idle { 0.0 } else { 15.7 };
                    size = vec2(g.size().x.max(if more > 0.0 { wide(&p, &peak.does, sans(12.25)).min(170.0) } else { 0.0 }) + 8.0, g.size().y + more + 2.0);
                    if lean {
                        foot = Some(at);
                        for up in [24.0, 44.0, 66.0, 90.0] {
                            let y = at.y - up - size.y;
                            spots.extend([pos2(at.x - size.x / 2.0, y), pos2(at.x - 10.0, y), pos2(at.x - size.x + 10.0, y)]);
                        }
                    } else {
                        let r = 8.0 + (s.r * 0.22 * on.k) as f32;
                        spots.extend([pos2(at.x - size.x / 2.0, at.y + r), pos2(at.x - size.x / 2.0, at.y - r - size.y), pos2(at.x + r + 2.0, at.y - size.y / 2.0), pos2(at.x - r - 2.0 - size.x, at.y - size.y / 2.0)]);
                    }
                }
            }
            let own = n.ok();
            let pad = if own.is_some_and(|i| !kin.contains(&i)) { 5.0 } else { 3.0 };
            let free = |b: Rect| edges.contains_rect(b) && !taken.iter().any(|t| t.intersects(b)) && !live.iter().any(|(i, t)| Some(*i) != own && t.intersects(b));
            let boxed = |at: Pos2| Rect::from_min_size(at, size).expand2(vec2(pad, 2.0));
            let pole = |at: Pos2, f: Pos2| Rect::from_min_size(pos2(f.x - 2.0, at.y + size.y), vec2(4.0, (f.y - at.y - size.y - 12.0).max(1.0)));
            let fits = |i: usize| free(boxed(spots[i])) && foot.is_none_or(|f| free(pole(spots[i], f)));
            // It keeps the side it is on as long as that is free.
            let Some(pick) = was.filter(|i| *i < spots.len() && fits(*i)).or_else(|| (0..spots.len()).find(|i| fits(*i))) else { continue };
            let at = spots[pick];
            let (b, q) = (boxed(at), foot.map(|f| pole(at, f)));
            taken.push(b);
            taken.extend(q);
            words.push(Rect::from_min_size(at, size));
            if first < 5.0 {
                budget -= 1;
            }
            let name = self.names.entry(key.clone()).or_default();
            (name.on, name.at, name.size, name.foot) = (Some(pick), at, size, foot);
            stay.insert(key);
        }
        for (key, n) in &mut self.names {
            let on = stay.contains(key);
            if !on {
                n.on = None;
            }
            n.k = if kit.moving { (n.k + if on { dt } else { -dt } / 0.22).clamp(0.0, 1.0) } else { on as u8 as f32 };
            if n.k > 0.0 && n.k < 1.0 {
                ui.ctx().request_repaint();
            }
        }
        self.names.retain(|_, n| n.k > 0.0);
        for (key, n) in &self.names {
            let mid_ = n.at.x + n.size.x / 2.0;
            if let Some(name) = key.strip_prefix('/') {
                let Some(i) = l.islands.iter().find(|i| i.name == name) else { continue };
                let short = name_of(name);
                let hot = ui.input(|i| i.pointer.hover_pos()).is_some_and(|q| Rect::from_min_size(n.at, n.size).contains(q));
                let color = if hot { look.accent_text } else { look.fg }.gamma_multiply(n.k);
                if plain(short) {
                    let short = &short.replace('_', "-");
                    art::lettering(&p, pos2(mid_ - art::lettering_width(short, 30.0) / 2.0, n.at.y + 2.0), short, 30.0, color, 9.0);
                } else {
                    let w = wide(&p, short, bold(24.0)).min(280.0);
                    cut(&p, pos2(mid_ - w / 2.0, n.at.y + 17.0), short, bold(24.0), color, w + 1.0);
                }
                p.text(pos2(mid_, n.at.y + 41.0), Align2::CENTER_CENTER, format!("{} {}", i.count, if i.count == 1 { "session" } else { "sessions" }), sans(12.25), look.ink3.gamma_multiply(n.k));
                continue;
            }
            let (Some(i), Some(peak)) = (l.index.get(key), of.get(key.as_str())) else { continue };
            let (lit, mood) = (Some(*i) == focus, l.places[*i].s.mood);
            if let Some(f) = n.foot {
                p.line_segment([f - vec2(0.0, 3.0), pos2(f.x, n.at.y + n.size.y + 1.0)], Stroke::new(1.2, if lit { look.accent } else { look.fg.gamma_multiply(0.5) }.gamma_multiply(n.k)));
            }
            let color = if !lit { look.fg } else if mood == Mood::Ask { look.warn } else { look.accent_text };
            let g = title(&p, &peak.title, lit || mood != Mood::Idle, look.fg);
            let high = g.size().y;
            p.galley_with_override_text_color(pos2(mid_, n.at.y + 1.0), g, color.gamma_multiply(n.k));
            if mood != Mood::Idle {
                let w = wide(&p, &peak.does, sans(12.25)).min(170.0);
                cut(&p, pos2(mid_ - w / 2.0, n.at.y + 1.0 + high + 7.8), &peak.does, sans(12.25), if mood == Mood::Ask { look.warn } else { look.accent_text }.gamma_multiply(n.k), w + 1.0);
            }
        }
        words
    }

    /// Which project you look at from close by, and the way back.
    fn here(&mut self, ui: &mut Ui, kit: &mut Kit, l: &Land, v: &View, field: Rect, all: Cam) {
        if v.cam.z <= all.z * 1.5 || l.islands.len() < 2 {
            return;
        }
        let look = kit.look;
        let c = v.land(v.w / 2.0, v.h / 2.0);
        let near = |i: &&Isle| (i.x - c.0).hypot(i.y - c.1) - i.size;
        let name = name_of(&l.islands.iter().min_by(|a, b| near(a).total_cmp(&near(b))).expect("two or more").name);
        let p = ui.painter().clone();
        let back = wide(&p, "All projects", sans(14.0));
        let w = (back + 44.0 + wide(&p, name, mid(14.0)) + 6.0).min(field.width() - 40.0);
        let r = Rect::from_min_size(field.min + vec2(20.0, 52.0), vec2(w, 36.0));
        p.rect_filled(r, 18.0, look.lift);
        let hit = press(ui, Rect::from_min_size(r.min, vec2(back + 18.0, 36.0)), "all projects", "All projects");
        p.text(pos2(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, "All projects", sans(14.0), if hit.hovered() { look.fg } else { look.ink2 });
        art::icon(&p, "chevron-right", pos2(r.min.x + 12.0 + back + 13.0, r.center().y), 14.0, look.ink3);
        cut(&p, pos2(r.min.x + 12.0 + back + 26.0, r.center().y), name, mid(14.0), look.fg, w - back - 48.0);
        if hit.clicked() {
            self.chosen = None;
            self.fly(all, 900.0, kit);
        }
        self.keep.push(r);
    }
    #[allow(clippy::too_many_arguments)]
    fn tools(&mut self, ui: &mut Ui, kit: &mut Kit, l: &Land, v: &View, field: Rect, all: Cam, away: bool) {
        let look = kit.look;
        let deep = self.deep == Some(true);
        let p = ui.painter().clone();
        let views = wide(&p, "Flat", sans(13.0)) + wide(&p, "3D", sans(13.0)) + 50.0;
        let icons: &[(&str, &str)] = if deep { &[("rotate-ccw", "Turn the land"), ("minus", "Zoom out"), ("plus", "Zoom in"), ("maximize-2", "Show everything")] } else { &[("minus", "Zoom out"), ("plus", "Zoom in"), ("maximize-2", "Show everything")] };
        let r = Rect::from_min_max(field.max - vec2(16.0 + 8.0 + views + 4.0 + 34.0 * icons.len() as f32, 16.0 + 42.0), field.max - vec2(16.0, 16.0));
        // A click between two buttons is not one on the land.
        ui.interact(r, Id::unique("map tools"), Sense::click_and_drag());
        p.rect_filled(r, 14.0, look.lift);
        let mut c = ui.new_child(UiBuilder::new().id_salt("map view").max_rect(Rect::from_min_size(r.min + vec2(4.0, 5.0), vec2(views + 2.0, 32.0))));
        if let Some(i) = chips(&mut c, kit, &["Flat", "3D"], Some(deep as usize), views + 2.0, false) {
            kit.later(move |_, d, _| d.prefs.map3d = i == 1);
        }
        for (i, (icon, label)) in icons.iter().enumerate() {
            let at = pos2(r.min.x + 4.0 + views + 4.0 + 34.0 * (i as f32 + 0.5), r.center().y);
            if !button(ui, kit, at, 34.0, icon, label).clicked() {
                continue;
            }
            match i + 4 - icons.len() {
                0 => self.fly(Cam { yaw: self.cam.yaw + 0.6, ..self.cam }, 700.0, kit),
                1 => self.fly(Cam { z: (self.cam.z / 1.5).max(all.z * 0.7), ..self.cam }, 350.0, kit),
                2 => self.fly(Cam { z: (self.cam.z * 1.5).min(4.0), ..self.cam }, 350.0, kit),
                _ => {
                    self.chosen = None;
                    self.fly(all, 900.0, kit);
                }
            }
        }
        self.keep.push(r);
        let k = ui.ctx().animate_bool_with_time(Id::unique("map mini"), away && field.width() >= 620.0, if kit.moving { 0.2 } else { 0.0 });
        if k <= 0.0 {
            return;
        }
        let [bx, by, bw, bh] = l.bounds;
        let size = if bw > bh * 1.2 { vec2(132.0, 132.0 * (bh / bw) as f32) } else { vec2(100.0 * (bw / bh) as f32, 100.0) };
        if self.small.as_ref().is_none_or(|s| s.0 != self.seen) {
            // Drawn once, twice as fine as it is shown.
            let (w, h) = ((size.x * 2.0) as usize, (size.y * 2.0) as usize);
            let mut pic = ColorImage::filled([w, h], Color32::TRANSPARENT);
            for y in 0..h {
                for x in 0..w {
                    let (i, j) = (x / 4 * 4, y / 4 * 4);
                    let at = |a: usize, n: usize, g: usize| (a as f64 / n as f64 * g as f64) as usize;
                    let v = l.relief[(at(j, h, l.grid.1) * l.grid.0 + at(i, w, l.grid.0)) * 4];
                    let far = (x as f32 + 0.5 - i as f32 - 2.0).hypot(y as f32 + 0.5 - j as f32 - 2.0);
                    if v > 0.0 {
                        pic[(x, y)] = Color32::WHITE.gamma_multiply((0.25 + v * 0.6).min(1.0) * (2.1 - far).clamp(0.0, 1.0));
                    }
                }
            }
            self.small = Some((self.seen, ui.ctx().load_texture("map mini", pic, TextureOptions::LINEAR)));
        }
        let plate = Rect::from_min_max(pos2(r.max.x - size.x - 16.0, r.min.y - 8.0 - size.y - 16.0), pos2(r.max.x, r.min.y - 8.0));
        let pic = plate.shrink(8.0);
        p.rect_filled(plate, 14.0, look.lift.gamma_multiply(k));
        let small = self.small.as_ref().expect("made above").1.id();
        p.image(small, pic, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), look.fg.gamma_multiply(k));
        // The part you see.
        let top = if deep { v.h * 0.2 } else { 0.0 };
        let on = |x: f64, y: f64| pic.min + vec2(((x - bx) / bw) as f32 * pic.width(), ((y - by) / bh) as f32 * pic.height());
        let frame: Vec<Pos2> = [(0.0, top), (v.w, top), (v.w, v.h), (0.0, v.h)].iter().map(|(a, b)| v.land(*a, *b)).map(|(x, y)| on(x, y)).collect();
        p.with_clip_rect(pic).add(Shape::closed_line(frame, Stroke::new(1.25, look.accent.gamma_multiply(k))));
        let hit = press(ui, plate, "mini", "Go to a place on the map");
        if hit.clicked() && let Some(q) = hit.interact_pointer_pos() {
            let to = ((q.x - pic.min.x) / pic.width(), (q.y - pic.min.y) / pic.height());
            self.fly(Cam { x: bx + to.0.clamp(0.0, 1.0) as f64 * bw, y: by + to.1.clamp(0.0, 1.0) as f64 * bh, ..self.cam }, 700.0, kit);
        }
        self.keep.push(plate);
    }
    /// What you chose, told beside the map. Returns the session to open.
    fn card(&mut self, ui: &mut Ui, kit: &mut Kit, l: &Land, of: &HashMap<&str, &Peak>, field: Rect) -> Option<usize> {
        let i = *l.index.get(self.chosen.as_ref()?)?;
        let s = &l.places[i];
        let peak = of.get(s.s.id.as_str())?;
        let look = kit.look;
        let w = 288.0f32.min(field.width() - 32.0);
        let inner = w - 32.0;
        let k = if kit.moving { ((kit.now - self.card.0) / 0.35).clamp(0.0, 1.0) as f32 } else { 1.0 };
        if k < 1.0 {
            ui.ctx().request_repaint();
        }
        let ease = 1.0 - (1.0 - k).powi(4);
        let most = (field.height() - 250.0).max(180.0);
        let r = Rect::from_min_size(pos2(field.max.x - 16.0 - w, field.min.y + 52.0 + 20.0 * (1.0 - ease)), vec2(w, self.card.1.min(most)));
        ui.interact(r, Id::unique("map card"), Sense::click_and_drag());
        let mut c = ui.new_child(UiBuilder::new().id_salt("map card").max_rect(r));
        // Its height is known once it was drawn.
        c.set_opacity(if self.card.1 == 0.0 { 0.0 } else { ease });
        c.painter().add(Shadow { offset: [0, 10], blur: 30, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(r, 20.0));
        c.painter().rect_filled(r, 20.0, look.lift);
        c.set_clip_rect(r);
        let (mut open, mut close, mut to, mut hot) = (None, false, None, None);
        let out = ScrollArea::vertical().id_salt(("map card", i)).max_height(most).auto_shrink([false, true]).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (_, top) = ui.allocate_space(vec2(w, 72.0));
            let mood = |m: Mood| match m { Mood::Ask => look.warn, Mood::Idle => look.ink2, _ => look.accent };
            let beat = matches!(s.s.mood, Mood::Ask | Mood::Busy).then(|| kit.beat());
            art::island(ui.painter(), top.min + vec2(38.0, 38.0), 44.0, &s.s.id, mood(s.s.mood), beat);
            close = button(ui, kit, pos2(top.max.x - 33.0, top.min.y + 33.0), 34.0, "x", "Close").clicked();
            let g = pretty(ui.painter(), &peak.title, bold(15.4), 20.0, look.fg, inner);
            let (_, t) = ui.allocate_space(vec2(w, g.size().y + 4.0));
            ui.painter().galley(t.min + vec2(16.0, 0.0), g, look.fg);
            let name = name_of(&s.s.project);
            let (_, line) = ui.allocate_space(vec2(w, 21.0));
            let does = wide(ui.painter(), &peak.does, sans(14.0)).min(inner);
            let color = match s.s.mood { Mood::Idle => look.ink2, Mood::Ask => look.warn, _ => look.accent_text };
            cut(ui.painter(), pos2(line.min.x + 16.0, line.center().y), &peak.does, sans(14.0), color, does + 1.0);
            // The project goes to a line of its own when the first is full.
            let (x, y) = if does + 12.0 + wide(ui.painter(), name, sans(14.0)) > inner { (16.0, ui.allocate_space(vec2(w, 21.0)).1.center().y) } else { (28.0 + does, line.center().y) };
            cut(ui.painter(), pos2(line.min.x + x, y), name, sans(14.0), look.ink2, w - 16.0 - x);
            ui.add_space(16.0);
            let (_, b) = ui.allocate_space(vec2(w, 36.0));
            let b = b.shrink2(vec2(16.0, 0.0));
            let go = press(ui, b, "open", "Open");
            ui.painter().rect_filled(b, 12.0, if go.hovered() { crate::theme::blend(look.accent, look.fg, 0.12) } else { look.accent });
            ui.painter().text(b.center(), Align2::CENTER_CENTER, "Open", mid(14.0), look.on_accent);
            if go.clicked() {
                open = Some(i);
            }
            let near = l.near(i);
            if !near.is_empty() {
                let (_, t) = ui.allocate_space(vec2(w, 45.0));
                ui.painter().text(pos2(t.min.x + 16.0, t.min.y + 30.5), Align2::LEFT_CENTER, "On the same path", mid(14.0), look.ink2);
            }
            for n in near {
                let Some(q) = of.get(l.places[n].s.id.as_str()) else { continue };
                let (_, row) = ui.allocate_space(vec2(w, 36.0));
                let row = row.shrink2(vec2(8.0, 0.0));
                let hit = press(ui, row, ("near", n), &q.title);
                if hit.hovered() {
                    ui.painter().rect_filled(row, 10.0, look.wash);
                    hot = Some(q.seed.id.clone());
                }
                let small = wide(ui.painter(), &q.does, sans(12.25)).min(90.0);
                cut(ui.painter(), pos2(row.min.x + 8.0, row.center().y), &q.title, sans(14.0), look.fg, row.width() - small - 28.0);
                cut(ui.painter(), pos2(row.max.x - 8.0 - small, row.center().y), &q.does, sans(12.25), look.ink3, small + 1.0);
                if hit.clicked() {
                    to = Some(n);
                }
            }
            ui.add_space(16.0);
        });
        if self.card.1 != out.content_size.y {
            self.card.1 = out.content_size.y;
            ui.ctx().request_repaint();
        }
        self.keep.push(r);
        if hot.is_some() {
            self.hot = hot;
        }
        if close {
            self.chosen = None;
        }
        if let Some(n) = to {
            self.visit(l, n, kit);
        }
        open
    }
}
/// The session under a point of the field.
fn under(l: &Land, v: &View, p: (f64, f64), deep: bool) -> Option<usize> {
    let mut best = (1.0, None);
    for (i, s) in l.places.iter().enumerate() {
        let h = l.height(s.x, s.y) * HIGH;
        let at = v.screen(s.x, s.y, h * 0.7);
        let d = (at.x - p.0).hypot(at.y - p.1) / (s.r * 0.8 * at.k).max(10.0);
        if d < best.0 && !(deep && v.hidden(l, s.x, s.y, h)) {
            best = (d, Some(i));
        }
    }
    best.1
}
