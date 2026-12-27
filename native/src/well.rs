//! What opens in the message box: the model, how hard omp thinks, what the plan has left, and the session.
use crate::{
    art,
    composer::{level_name, rank, used, write_in},
    convo::Level,
    desk::{DESK, Desk, VIBE, View, name_of},
    form, pen::*,
    providers::{limits, spent},
    theme::Look,
};
use eframe::egui::{emath::GuiRounding, *};
use serde_json::{Value, json};
use std::{f32::consts::PI, sync::{Arc, Mutex}};

const FITS: [(&str, &str); 9] = [
    ("off", "Answers straight away"), ("minimal", "A glance before it answers"), ("low", "Quick edits and questions"), ("medium", "Everyday changes"), ("high", "Bugs with a few moving parts"),
    ("xhigh", "Hard problems across files"), ("max", "The hardest work. Slow and thorough"), ("persistent", "Keeps at it the longest"), ("auto", "omp picks the effort for each message"),
];
const ROLES: [[&str; 2]; 9] = [["", "This session"], ["default", "Default"], ["smol", "Fast work"], ["slow", "Deep thinking"], ["plan", "Planning"], ["task", "Subagents"], ["advisor", "Advisor"], ["vision", "Images"], ["commit", "Commits"]];

/// A value on a spring: where it is, how fast it goes.
fn spring(x: &mut f32, v: &mut f32, to: f32, stiff: f32, damp: f32, dt: f32, moving: bool) {
    if !moving {
        (*x, *v) = (to, 0.0);
        return;
    }
    // Small steps, so that a long frame does not throw it off.
    for _ in 0..4 {
        *v += ((to - *x) * stiff - *v * damp) * dt / 4.0;
        *x += *v * dt / 4.0;
    }
}

// ---- how hard omp thinks ----

#[derive(Default)]
struct Half {
    at: f64,
    shown: Option<f32>,
    phase: f32,
    free: f32,
    spot: f32,
    speed: f32,
    goal: f32,
    next: f64,
    landed: f32,
    heat: Vec<f32>,
}
pub struct Shades {
    pub value: f32,
    pub auto: bool,
    pub stops: usize,
    pub cell: f32,
    pub live: bool,
}
/// Dots that swell with effort, then stretch into lines and join. With `auto` they gather into a round
/// that goes from level to level weighing each one, and leaves a trail. The twin of `Halftone` in `parts.tsx`.
pub fn halftone(ui: &Ui, kit: &mut Kit, id: Id, r: Rect, s: Shades) {
    let look = kit.look;
    let half = ui.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Half>>>(id).clone());
    let mut h = half.lock().unwrap();
    let dt = ((kit.now - h.at) as f32).clamp(0.0, 0.05);
    h.at = kit.now;
    let auto = if s.auto { 1.0 } else { 0.0 };
    let was = h.shown.unwrap_or(s.value);
    let shown = if kit.moving { was + (s.value - was) * (1.0 - (-dt * 13.0).exp()) } else { s.value };
    h.free = if kit.moving && h.shown.is_some() { h.free + (auto - h.free) * (1.0 - (-dt * 7.0).exp()) } else { auto };
    h.shown = Some(shown);
    if kit.moving && (s.live || (s.value - shown).abs() > 0.002 || (auto - h.free).abs() > 0.01) {
        kit.beat();
        h.phase += dt * (0.7 + shown * 2.6);
    }
    let (cols, rows) = ((r.width() / s.cell).ceil() as usize, (r.height() / s.cell).ceil() as usize);
    if h.heat.len() != cols * rows {
        h.heat = vec![0.0; cols * rows];
    }
    if s.auto && kit.moving {
        // It keeps coming back to the level omp settled on.
        if kit.now > h.next {
            let luck = |n: f64| ((kit.now * n).sin() * 43758.5453).fract().abs() as f32;
            let home = (h.goal - s.value).abs() > 0.01 && luck(12.9898) < 0.5;
            let steps = s.stops.max(2) - 1;
            h.goal = if home { s.value } else { 0.06 + 0.88 * (luck(78.233) * (steps + 1) as f32).floor() / steps as f32 };
            h.next = kit.now + if home { 2.4 } else { 0.9 + luck(39.425) as f64 * 0.9 };
            h.landed = 0.0;
        }
        h.speed += ((h.goal - h.spot) * 62.0 - h.speed * 9.5) * dt;
        h.spot += h.speed * dt;
        h.landed += dt;
    } else {
        (h.spot, h.speed, h.goal, h.landed) = (s.value, 0.0, s.value, 9.0);
    }
    let (w, tall, edge, phase, free) = (r.width(), r.height(), shown * cols as f32, h.phase, h.free);
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    for i in 0..cols {
        let u = i as f32 / cols as f32;
        let inside = ((edge - i as f32) / 3.0 + 0.5).clamp(0.0, 1.0);
        for j in 0..rows {
            let jf = j as f32;
            let v = (jf + 0.5) / rows as f32 - 0.5;
            let wave = (i as f32 * 0.34 - phase * 2.1 + (jf * 0.75 + phase * 0.8).sin() * 1.5).sin() * 0.5 + 0.5;
            let shape = (1.0 - (v.abs() * 2.0).powi(2) * (1.18 - u * 0.75)).max(0.0);
            let mut force = inside * shape * (0.34 + 0.66 * u) * (0.45 + 0.55 * wave);
            let mut x = i as f32 * s.cell + s.cell / 2.0;
            let mut y = jf * s.cell + s.cell / 2.0 + (wave - 0.5) * u * inside * 3.4 * (1.0 - free);
            let mut lit = inside;
            let mut bright = wave * u > 0.52;
            if free > 0.01 {
                let (dx, dy) = (x - (0.04 + h.spot * 0.92) * w, jf * s.cell + s.cell / 2.0 - tall / 2.0);
                // Quick moves draw the round out along its way.
                let far = (dx / (1.0 + (h.speed.abs() * 0.7).min(1.4))).hypot(dy) / (tall * 0.46);
                let round = (1.0 - far.powf(2.4)).max(0.0);
                let k = i * rows + j;
                h.heat[k] = (h.heat[k] * (-dt * 2.3).exp()).max(round * (0.8 + 0.2 * (phase * 1.7 - far * 4.0).sin()));
                // A ring runs off every time it lands.
                let ring = (-((dx.hypot(dy) / tall - h.landed * 1.5 - 0.2) / 0.16).powi(2)).exp() * (1.0 - h.landed * 1.1).max(0.0) * 0.62;
                let roam = h.heat[k].max(0.0).powf(1.15).max(ring);
                force += (roam - force) * free;
                lit += (if roam > 0.05 { 1.0 } else { 0.0 } - lit) * free;
                if free > 0.5 {
                    bright = round > 0.42;
                }
                // The dots lean towards it.
                let pull = free * (-(far / 2.1).powi(2)).exp() * 0.16;
                x -= dx * pull * (1.0 - round);
                y -= dy * pull * (1.0 - round);
            }
            // Past the middle the dots reach for their neighbour.
            let reach = (u - 0.42).max(0.0) * 1.55 * inside * s.cell * (0.35 + 0.65 * wave) * shape * (1.0 - free);
            let lit = lit > 0.02;
            let c = if lit { if bright { look.peak } else { look.accent }.gamma_multiply((0.22 + 0.78 * force.max(0.0).powf(0.7)).min(1.0)) } else { look.fg.gamma_multiply(0.16) };
            let line = (0.6 + force * s.cell * 0.42) * 2.0;
            p.rect_filled(Rect::from_center_size(r.min + vec2(x, y), vec2(reach + line, line)), line / 2.0, c);
        }
    }
}

#[derive(Default)]
pub struct Dial {
    word: String,
    since: f64,
    x: Option<f32>,
    v: f32,
    held: Option<usize>,
}
/// Drag, click or arrow keys; the level that was chosen comes back once the finger lets go.
pub fn dial(ui: &mut Ui, kit: &mut Kit, s: &mut Dial, all: &[String], set: &str, now: &str, w: f32) -> Option<String> {
    let look = kit.look;
    let steps: Vec<&String> = all.iter().filter(|l| *l != "auto").collect();
    let auto = set == "auto";
    let last = steps.len().saturating_sub(1);
    let spot = |i: usize| i as f32 / last.max(1) as f32;
    let own = steps.iter().position(|l| auto && *l == now);
    let base = steps.iter().position(|l| *l == set).unwrap_or(own.unwrap_or(0));
    let mut pick = None;

    let (_, head) = ui.allocate_space(vec2(w, 68.0));
    let (id, track) = {
        ui.add_space(14.0);
        ui.allocate_space(vec2(w, 68.0))
    };
    let hit = ui.interact(track, id, Sense::click_and_drag());
    let along = |q: Pos2| ((q.x - track.min.x - 22.0) / (w - 44.0)).clamp(0.0, 1.0);
    let near = |k: f32| (k * last as f32).round() as usize;
    let finger = hit.is_pointer_button_down_on().then(|| hit.interact_pointer_pos()).flatten().map(along);
    if let Some(k) = finger {
        s.held = Some(near(k));
    } else if let Some(i) = s.held.take() {
        pick = Some(steps[i].clone()).filter(|l| l.as_str() != set);
    }
    if hit.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() }));
        let went = ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            if key(Key::ArrowRight) || key(Key::ArrowUp) { Some((base + 1).min(last)) } else if key(Key::ArrowLeft) || key(Key::ArrowDown) { Some(base.saturating_sub(1)) } else if key(Key::Home) { Some(0) } else if key(Key::End) { Some(last) } else { None }
        });
        pick = went.filter(|i| auto || *i != base).map(|i| steps[i].clone()).or(pick);
        ui.painter().rect_stroke(track.expand(2.0), 12.0, Stroke::new(2.0, look.accent.gamma_multiply(0.6)), StrokeKind::Outside);
    }
    hit.widget_info(|| WidgetInfo::slider(true, base as f64 + 1.0, "Effort"));
    // The level stands where it was sent until omp has said it back.
    let sent = id.with("sent");
    if let Some(l) = &pick {
        ui.data_mut(|d| d.insert_temp(sent, (l.clone(), kit.now + 1.5)));
    }
    let coming = ui.data(|d| d.get_temp::<(String, f64)>(sent)).filter(|c| c.1 > kit.now && c.0 != set);
    let auto = coming.as_ref().map_or(auto, |c| c.0 == "auto") && s.held.is_none();
    let at = s.held.or_else(|| coming.as_ref().and_then(|c| steps.iter().position(|l| **l == c.0))).unwrap_or(base);

    // its name, written out, and what it is good for
    let name = if auto { "auto" } else { steps[at].as_str() };
    if s.word != name {
        s.since = if s.word.is_empty() || !kit.moving { -9.0 } else { kit.now };
        s.word = name.into();
    }
    let age = (kit.now - s.since) as f32;
    if age < 2.0 {
        kit.beat();
    }
    art::lettering(ui.painter(), head.min + vec2(0.0, -2.0), &level_name(name).to_lowercase(), 38.0, look.fg, age);
    let fits = match own.filter(|_| auto) {
        Some(i) => format!("omp picks for each message. Last time: {}", level_name(steps[i]).to_lowercase()),
        None => FITS.iter().find(|f| f.0 == name).map_or("", |f| f.1).to_string(),
    };
    cut(ui.painter(), pos2(head.min.x, head.max.y - 10.0), &fits, sans(14.0), look.ink2, w - 90.0);
    if all.iter().any(|l| l == "auto") {
        let r = Rect::from_min_size(pos2(head.max.x - 64.0, head.min.y), vec2(64.0, 32.0));
        let hit = press(ui, r, "auto", "Auto");
        ui.painter().rect_filled(r, 16.0, if auto { look.accent } else if hit.hovered() { look.glow } else { look.lift2 });
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "Auto", mid(14.0), if auto { look.on_accent } else if hit.hovered() { look.fg } else { look.ink2 });
        if hit.clicked() {
            let to = if auto { steps[own.unwrap_or(at)].clone() } else { "auto".to_string() };
            ui.data_mut(|d| d.insert_temp(sent, (to.clone(), kit.now + 1.5)));
            pick = Some(to);
        }
    }

    // the dots, and the handle on its spring
    let goal = finger.unwrap_or(spot(at));
    let mut x = s.x.unwrap_or(goal);
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    spring(&mut x, &mut s.v, goal, 420.0, 30.0, dt, kit.moving);
    if (x - goal).abs() > 0.001 {
        kit.beat();
    }
    s.x = Some(x);
    let width = if auto { own.map_or(0.5, spot) } else { x };
    halftone(ui, kit, id.with("dots"), track, Shades { value: if auto { width } else { 0.06 + width * 0.94 }, auto, stops: steps.len(), cell: 7.0, live: true });
    if !auto {
        let inset = ui.ctx().animate_value_with_time(id.with("held"), if s.held.is_some() { 7.0 } else { 12.0 }, if kit.moving { 0.2 } else { 0.0 });
        let r = Rect::from_center_size(pos2(track.min.x + 22.0 + width * (w - 44.0), track.center().y), vec2(6.0, 68.0 - 2.0 * inset));
        ui.painter().rect_filled(r.expand(5.0), 8.0, look.lift);
        ui.painter().rect_filled(r, 3.0, look.fg);
    }
    if hit.hovered() {
        ui.ctx().set_cursor_icon(if s.held.is_some() { CursorIcon::Grabbing } else { CursorIcon::Grab });
    }

    ui.add_space(10.0);
    let (_, foot) = ui.allocate_space(vec2(w, 46.0));
    for (i, l) in steps.iter().enumerate() {
        let c = pos2(foot.min.x + 22.0 + spot(i) * (w - 44.0), foot.min.y + 12.0);
        let hit = press(ui, Rect::from_center_size(c, Vec2::splat(24.0)), ("stop", i), level_name(l));
        let full = !auto && i <= at || auto && own == Some(i);
        ui.painter().circle_filled(c, if !auto && i <= at { 3.9 } else { 3.0 }, if full { look.accent } else if hit.hovered() { look.ink2 } else { look.ink3.gamma_multiply(0.5) });
        if hit.clicked() && **l != set {
            pick = Some(l.to_string());
            ui.data_mut(|d| d.insert_temp(sent, (l.to_string(), kit.now + 1.5)));
        }
    }
    ui.painter().text(pos2(foot.min.x, foot.min.y + 36.0), Align2::LEFT_CENTER, "Faster", sans(14.0), look.ink3);
    ui.painter().text(pos2(foot.max.x, foot.min.y + 36.0), Align2::RIGHT_CENTER, "Smarter", sans(14.0), look.ink3);
    pick
}

// ---- which model ----

#[derive(Default)]
pub struct Picker {
    role: &'static str,
    shelf: String,
    at: usize,
    of: String,
    arms: [(f32, f32); 3],
    burst: f32,
    shut: Option<f64>,
}
fn key(m: &Value) -> String {
    format!("{}/{}", m["provider"].as_str().unwrap_or_default(), m["id"].as_str().unwrap_or_default())
}
fn deepest(m: &Value) -> Option<&str> {
    m["thinking"].as_array()?.iter().filter_map(Value::as_str).rfind(|l| *l != "auto" && *l != "off")
}
/// How much of each quality a model has, from 0 to 1: memory, thinking, low price.
fn traits(m: &Value, room: f64, price: &Value) -> [f32; 3] {
    let steps = ["minimal", "low", "medium", "high", "xhigh", "max", "persistent"];
    let sum = price["input"].as_f64().unwrap_or(0.0) + price["output"].as_f64().unwrap_or(0.0);
    [
        ((room.max(8000.0) / 8000.0).log2() / 7.0).clamp(0.1, 1.0) as f32,
        deepest(m).map_or(0.08, |l| 0.3 + 0.7 * steps.iter().position(|s| *s == l).unwrap_or(0) as f32 / 5.0),
        if price.is_null() { 0.08 } else { (1.0 - (1.0 + sum).log2() / 7.0).clamp(0.08, 1.0) as f32 },
    ]
}
fn cost(price: &Value) -> String {
    let usd = |n: f64| format!("${}", if n < 1.0 { (n * 100.0).round() / 100.0 } else { (n * 10.0).round() / 10.0 });
    match (price["input"].as_f64(), price["output"].as_f64()) {
        (Some(a), Some(b)) if a + b > 0.0 => format!("{} in, {} out", usd(a), usd(b)),
        (None, None) => "Not known".into(),
        _ => "No price per token".into(),
    }
}
fn print(ui: &Ui, kit: &mut Kit, s: &mut Picker, r: Rect, to: [f32; 3], ink: Color32) {
    let dt = ui.input(|i| i.stable_dt).min(0.05);
    let t = kit.beat();
    for (a, to) in s.arms.iter_mut().zip(to) {
        spring(&mut a.0, &mut a.1, to, 190.0, 17.0, dt, kit.moving);
    }
    s.burst *= (-dt * 4.4).exp();
    let full = r.width().min(r.height()) / 2.0;
    let cell = full / 9.5;
    for j in -9..=9 {
        for i in -9..=9 {
            let at = vec2(i as f32, j as f32) * cell;
            let d = at.length() / full;
            if d > 0.98 {
                continue;
            }
            let a = at.y.atan2(at.x);
            let arm = |k: usize| (a - (-PI / 2.0 + k as f32 * 2.0 * PI / 3.0)).cos().max(0.0).powf(2.6);
            let share = [arm(0), arm(1), arm(2)];
            let reach = 0.2 + (0..3).map(|k| share[k] * s.arms[k].0 * 0.76).sum::<f32>() + s.burst * 0.5;
            let most = 0.2 + share.into_iter().fold(0.0, f32::max) * 0.76;
            let wave = if kit.moving && reach > d { 0.07 * (t * 2.1 - d * 7.0).sin() } else { 0.0 };
            let fill = ((reach - d) * 3.4 + wave).clamp(0.0, 1.0);
            if fill > 0.0 || d <= most {
                ui.painter().circle_filled(r.center() + at, cell * if fill > 0.0 { 0.14 + 0.32 * fill } else { 0.09 }, ink.gamma_multiply(if fill > 0.0 { 0.4 + 0.6 * fill } else { 0.2 }));
            }
        }
    }
}
/// A rail of providers, their models, and a print of dots that shows what the one you look at is like. `true` once it is chosen.
pub fn models(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, s: &mut Picker, find: &mut String, w: f32) -> bool {
    let look = kit.look;
    if s.shut.is_some_and(|t| kit.now >= t) {
        s.shut = None;
        return true;
    }
    let (h, id) = (kit.hand.clone(), v.id.clone());
    let got = kit.fetch(format!("picker {}", v.id), 30, async move {
        h.ensure(&id).await?;
        let rows = h.rpc(&id, "get_model_picker", json!({ "limit": 1000 })).await?;
        let all = h.rpc(&id, "get_available_models", json!({})).await.unwrap_or_default();
        Ok(json!({ "rows": rows["rows"], "recent": rows["recent"], "more": all["models"] }))
    });
    let (said, trouble) = match got {
        Some(Ok(x)) => (x, None),
        Some(Err(e)) => (Arc::default(), Some(e)),
        None => (Arc::default(), None),
    };
    let all: Vec<&Value> = said["rows"].as_array().into_iter().flatten().collect();
    let recent: Vec<&Value> = all.iter().take(said["recent"].as_u64().unwrap_or(0).min(8) as usize).copied().collect();
    let is = |m: &Value| m["provider"] == v.st["model"]["provider"] && m["id"] == v.st["model"]["id"];
    let mut makers: Vec<(&str, usize)> = vec![];
    for m in &all {
        let p = m["provider"].as_str().unwrap_or_default();
        match makers.iter_mut().find(|x| x.0 == p) {
            Some(x) => x.1 += 1,
            None => makers.push((p, 1)),
        }
    }
    makers.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let mut shelves = vec![];
    shelves.extend((recent.len() > 1).then_some(("recent", 0)));
    shelves.extend((makers.len() > 1).then_some(("all", all.len())));
    shelves.extend(makers.iter().copied());
    let here = shelves.iter().map(|x| x.0).find(|x| *x == s.shelf).or(shelves.first().map(|x| x.0)).unwrap_or_default().to_string();

    // find, and what the model is for
    let (_, top) = ui.allocate_space(vec2(w, 36.0));
    let role = ROLES.iter().find(|r| r[0] == s.role).unwrap()[1];
    let cw = wide(ui.painter(), "For", mid(14.0)) + wide(ui.painter(), role, mid(14.0)) + 24.0 + 8.0 + 8.0 + 13.0;
    let chip = Rect::from_min_size(pos2(top.max.x - cw, top.min.y + 1.0), vec2(cw, 34.0));
    let hit = press(ui, chip, "role", &format!("Use the model for: {role}"));
    if hit.hovered() {
        ui.painter().rect_filled(chip, 10.0, look.wash);
    }
    let end = ui.painter().text(chip.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, "For", mid(14.0), look.ink3).max.x;
    ui.painter().text(pos2(end + 8.0, chip.center().y), Align2::LEFT_CENTER, role, mid(14.0), if hit.hovered() { look.fg } else { look.ink2 });
    art::icon(ui.painter(), "chevron-down", pos2(chip.max.x - 18.0, chip.center().y), 13.0, look.ink2);
    let chosen_role = Id::unique("model for");
    if let Some(r) = ui.data_mut(|d| d.remove_temp::<&'static str>(chosen_role)) {
        s.role = r;
    }
    if hit.clicked() {
        let ctx = ui.ctx().clone();
        let list = ROLES.iter().map(|r| { let ctx = ctx.clone(); choice(if r[0] == s.role { "check" } else { "" }, r[1], move |_, _, _| { ctx.data_mut(|d| d.insert_temp(chosen_role, r[0])); }) }).collect();
        kit.menu(chip.left_bottom() + vec2(0.0, 4.0), list);
    }
    let field = Rect::from_min_max(top.min, pos2(chip.min.x - 8.0, top.max.y));
    ui.painter().rect_filled(field, 12.0, look.wash);
    art::icon(ui.painter(), "search", pos2(field.min.x + 18.0, field.center().y), 15.0, look.ink3);

    // the keys, before the field could keep them
    let q = find.trim().to_string();
    let mut turn = 0i32;
    let mut take = false;
    let mut step = 0i32;
    if kit.kept.menu.is_none() {
        ui.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            step = key(Key::ArrowDown) as i32 - key(Key::ArrowUp) as i32 + 6 * (key(Key::PageDown) as i32 - key(Key::PageUp) as i32);
            take = key(Key::Enter);
            if q.is_empty() {
                turn = key(Key::ArrowRight) as i32 - key(Key::ArrowLeft) as i32;
            }
        });
    }
    let mut c = ui.new_child(UiBuilder::new().id_salt("find").max_rect(Rect::from_min_max(field.min + vec2(36.0, 8.0), field.max)));
    let hint = if all.is_empty() { "Search models".to_string() } else { format!("Search {} models", all.len()) };
    let out = write_in(&mut c, kit, Id::unique(("find model", &v.id)), find, &hint, 14.0, field.width() - 48.0, false);
    if s.of.is_empty() || ui.memory(|m| m.focused().is_none()) {
        out.response.request_focus();
    }
    ui.add_space(10.0);

    let q = find.trim().to_string();
    let list: Vec<&Value> = if !q.is_empty() {
        rank(&all, &q, |m| format!("{} {}", m["name"].as_str().unwrap_or_default(), key(m)))
    } else {
        match here.as_str() {
            "all" => makers.iter().flat_map(|p| all.iter().filter(move |m| m["provider"] == p.0)).copied().collect(),
            "recent" => recent,
            p => all.iter().filter(|m| m["provider"] == p).copied().collect(),
        }
    };
    let of = format!("{here} {q} {}", all.len());
    let mut show = false;
    if s.of != of {
        s.at = if q.is_empty() { list.iter().position(|m| is(m)).unwrap_or(0) } else { 0 };
        (s.of, show) = (of, true);
    }
    if step != 0 && !list.is_empty() {
        let (n, at) = (list.len() as i32, s.at as i32);
        s.at = if step.abs() == 1 { (at + step).rem_euclid(n) } else { (at + step).clamp(0, n - 1) } as usize;
        show = true;
    }
    s.at = s.at.min(list.len().saturating_sub(1));
    if turn != 0 && !shelves.is_empty() {
        let at = shelves.iter().position(|x| x.0 == here).unwrap_or(0) as i32;
        s.shelf = shelves[(at + turn).rem_euclid(shelves.len() as i32) as usize].0.into();
    }

    let screen = ui.ctx().content_rect().height();
    let tall = (screen * 0.46).min(396.0).round_ui();
    let slim = w < 600.0;
    let (_, body) = ui.allocate_space(vec2(w, if slim { (screen * 0.52).min(430.0) } else { tall }));

    // the rail of providers; on a narrow box it lies down
    let rail = if slim { Rect::from_min_size(body.min, vec2(w, 34.0)) } else { Rect::from_min_size(body.min - vec2(12.0, 0.0), vec2(164.0, tall)) };
    let mut c = ui.new_child(UiBuilder::new().id_salt("shelves").max_rect(rail));
    c.set_clip_rect(rail.intersect(ui.clip_rect()));
    c.spacing_mut().item_spacing = Vec2::splat(if slim { 2.0 } else { 1.0 });
    if !q.is_empty() {
        c.multiply_opacity(0.45);
    }
    let area = if slim { ScrollArea::horizontal() } else { ScrollArea::vertical() }.id_salt("shelves").scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink(false);
    area.show(&mut c, |ui| ui.with_layout(if slim { Layout::left_to_right(Align::Min) } else { Layout::top_down(Align::Min) }, |ui| {
        for (name, n) in &shelves {
            let maker = !["recent", "all"].contains(name);
            let word = match *name { "recent" => "Recent", "all" => "All", n => n };
            let lead = if maker { 42.0 } else { 12.0 };
            let count = if *n > 0 { n.to_string() } else { String::new() };
            let wide_of = if slim { lead + wide(ui.painter(), word, mid(14.0)).min(130.0) + if count.is_empty() { 10.0 } else { wide(ui.painter(), &count, sans(12.25)) + 18.0 } } else { 164.0 };
            let (_, r) = ui.allocate_space(vec2(wide_of, if maker || slim { 34.0 } else { 32.0 }));
            let on = q.is_empty() && *name == here;
            let hit = press(ui, r, ("shelf", name), word);
            if on {
                ui.painter().rect_filled(r, 10.0, look.lift2);
                if turn != 0 {
                    hit.scroll_to_me(None);
                }
            }
            let ink = if on || hit.hovered() { look.fg } else { look.ink2 };
            if maker {
                form::logo(ui, kit, name, pos2(r.min.x + 23.0, r.center().y), 22.0, ink);
            }
            let cw = if count.is_empty() { 0.0 } else { wide(ui.painter(), &count, sans(12.25)) + 8.0 };
            cut(ui.painter(), pos2(r.min.x + lead, r.center().y), word, mid(14.0), ink, r.width() - lead - cw - 10.0);
            ui.painter().text(pos2(r.max.x - 10.0, r.center().y), Align2::RIGHT_CENTER, count, sans(12.25), look.ink3);
            if hit.clicked() {
                find.clear();
                s.shelf = name.to_string();
            }
        }
        let (_, r) = ui.allocate_space(vec2(if slim { 150.0 } else { 164.0 }, 32.0));
        let hit = press(ui, r, "add", "Add a provider");
        let ink = if hit.hovered() { look.fg } else { look.ink3 };
        art::icon(ui.painter(), "plus", pos2(r.min.x + 19.0, r.center().y), 15.0, ink);
        ui.painter().text(pos2(r.min.x + 35.0, r.center().y), Align2::LEFT_CENTER, "Add a provider", sans(14.0), ink);
        if hit.clicked() {
            kit.later(|_, _, k| k.act = Some("providers"));
        }
    }));

    let right = if slim { Rect::from_min_max(pos2(body.min.x, rail.max.y + 10.0), body.max) } else { Rect::from_min_max(pos2(body.min.x + 172.0, body.min.y), body.max) };
    let Some(m) = list.get(s.at).copied() else {
        let text = trouble.unwrap_or_else(|| if all.is_empty() && said.is_null() { "Loading models…".into() } else if !q.is_empty() { format!("No model matches “{q}”.") } else { "Sign in to a provider to get models.".into() });
        let job = say(&text, sans(14.0), 21.0, look.ink3, right.width() - 24.0);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(right.center() - g.size() / 2.0, g, look.ink3);
        return false;
    };
    let more = |m: &Value| said["more"].as_array().and_then(|l| l.iter().find(|x| x["provider"] == m["provider"] && x["id"] == m["id"])).cloned().unwrap_or_default();
    let mut picked: Option<&Value> = take.then_some(m);

    // the models
    let rows = if slim { Rect::from_min_max(right.min + vec2(0.0, 104.0), right.max) } else { Rect::from_min_max(right.min, pos2(right.max.x - 212.0, right.max.y)) }.expand2(vec2(12.0, 0.0));
    let mut c = ui.new_child(UiBuilder::new().id_salt("rows").max_rect(rows));
    c.set_clip_rect(rows.intersect(ui.clip_rect()));
    c.spacing_mut().item_spacing = Vec2::ZERO;
    let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
    ScrollArea::vertical().id_salt(("models", &here, q.is_empty())).scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink(false).show(&mut c, |ui| {
        let w = rows.width();
        for (i, m) in list.iter().enumerate() {
            let maker = m["provider"].as_str().unwrap_or_default();
            if here == "all" && q.is_empty() && (i == 0 || list[i - 1]["provider"] != maker) {
                let (_, r) = ui.allocate_space(vec2(w, if i == 0 { 26.0 } else { 38.0 }));
                ui.painter().text(pos2(r.min.x + 12.0, r.max.y - 14.0), Align2::LEFT_CENTER, maker, sans(14.0), look.ink3);
            }
            let (_, r) = ui.allocate_space(vec2(w, 40.0));
            if i == s.at && show {
                ui.scroll_to_rect(r, None);
            }
            if !ui.is_rect_visible(r) {
                continue;
            }
            let name = m["name"].as_str().unwrap_or_default();
            let hit = press(ui, r, ("model", i), name);
            if hit.hovered() && moved {
                s.at = i;
            }
            if i == s.at {
                ui.painter().rect_filled(r, 12.0, look.wash);
            }
            let y = r.center().y;
            let mut to = r.max.x - 12.0;
            if is(m) {
                art::icon(ui.painter(), "check", pos2(to - 8.0, y), 15.0, look.accent_text);
                to -= 24.0;
            } else if let Some(n) = more(m)["contextWindow"].as_f64() {
                ui.painter().text(pos2(to, y), Align2::RIGHT_CENTER, compact(n).replace(".0", ""), sans(12.25), look.ink3);
                to -= 46.0;
            }
            if m["overContext"] == true {
                to = ui.painter().text(pos2(to, y), Align2::RIGHT_CENTER, "Too small for this session", sans(12.25), look.warn).min.x - 10.0;
            } else {
                for l in m["roles"].as_array().into_iter().flatten().filter(|l| l["auto"] != true).take(2) {
                    to = ui.painter().text(pos2(to, y), Align2::RIGHT_CENTER, l["label"].as_str().unwrap_or_default().to_lowercase(), sans(12.25), look.ink2).min.x - 10.0;
                }
            }
            let room = to - r.min.x - 12.0;
            let mut end = cut(ui.painter(), pos2(r.min.x + 12.0, y), name, mid(14.0), if is(m) { look.accent_text } else { look.fg }, room).max.x + 10.0;
            // Two of one name are told apart by their ids.
            if all.iter().filter(|x| x["name"] == m["name"] && x["provider"] == m["provider"]).count() > 1 && to - end > 40.0 {
                end = cut(ui.painter(), pos2(end, y), m["id"].as_str().unwrap_or_default(), sans(12.25), look.ink3, to - end).max.x + 10.0;
            }
            if (!q.is_empty() || here == "recent") && to - end > 40.0 {
                cut(ui.painter(), pos2(end, y), maker, sans(12.25), look.ink3, to - end);
            }
            if hit.clicked() {
                (s.at, picked) = (i, Some(*m));
            }
        }
    });

    // what the one you look at is like
    let x = more(m);
    let size = if slim { 92.0 } else { 168.0 };
    let side = if slim { right.min } else { pos2(right.max.x - 188.0, right.min.y) };
    let room = x["contextWindow"].as_f64().unwrap_or(0.0);
    print(ui, kit, s, Rect::from_min_size(side + vec2(if slim { 0.0 } else { 10.0 }, 0.0), Vec2::splat(size)), traits(m, room, &x["cost"]), if is(m) { look.accent } else { look.fg });
    let at = if slim { side + vec2(108.0, 2.0) } else { side + vec2(0.0, size + 16.0) };
    let sees = x["input"].as_array().is_some_and(|l| l.iter().any(|i| i == "image"));
    let facts = [
        ("Memory", if room > 0.0 { format!("{} tokens", compact(room).replace(".0", "")) } else { "Not known".into() }),
        ("Thinking", deepest(m).map_or("None".into(), |l| format!("Up to {}", level_name(l).to_lowercase()))),
        ("Price", cost(&x["cost"])),
        ("Images", if sees { "Can see them" } else { "Text only" }.into()),
    ];
    for (i, (k, t)) in facts.iter().enumerate() {
        let y = at.y + 10.0 + i as f32 * 24.0;
        ui.painter().text(pos2(at.x, y), Align2::LEFT_CENTER, k, sans(13.0), look.ink3);
        cut(ui.painter(), pos2(at.x + 70.0, y), t, sans(13.0), look.fg, if slim { 220.0 } else { 118.0 });
    }

    if let Some(m) = picked.filter(|_| s.shut.is_none()) {
        s.burst = 1.0;
        s.shut = Some(kit.now + if kit.moving { 0.32 } else { 0.0 });
        ui.ctx().request_repaint();
        if s.role.is_empty() {
            crate::composer::command(kit.hand, &v.id, "set_model", json!({ "provider": m["provider"], "modelId": m["id"] }));
        } else {
            // Gives a job its model. The session itself stays on the one it has.
            let (h, id, role, sel) = (kit.hand.clone(), v.id.clone(), s.role, key(m));
            let told = format!("{} is now the {} model", m["name"].as_str().unwrap_or_default(), ROLES.iter().find(|r| r[0] == role).unwrap()[1].to_lowercase());
            kit.forget("picker");
            kit.hand.run(async move {
                h.quietly(&id, &format!("/desk-role {role} {sel}")).await?;
                h.with(|d| {
                    if let Some(all) = d.settings.get_mut("modelRoles") {
                        all["value"][role] = json!(sel);
                        all["mine"] = json!(true);
                    }
                    d.toast(told, Level::Info);
                });
                Ok(())
            });
        }
    }
    let _ = d;
    false
}

// ---- what the plan has left ----

/// `5h`, `7d`: what fits beside a bar.
pub fn span(l: &Value) -> String {
    match l["window"]["durationMs"].as_f64().filter(|m| *m > 0.0) {
        Some(m) if m < 864e5 => format!("{}h", (m / 36e5).round()),
        Some(m) => format!("{}d", (m / 864e5).round()),
        None => l["scope"]["windowId"].as_str().or(l["label"].as_str()).unwrap_or_default().into(),
    }
}
/// The limits that count for this model: its own ones before the shared ones, as omp's status line picks them.
/// shortcut: omp does not say which of several accounts it is using, so this takes the one with the most room, until its state names the account.
pub fn plan_for(reports: &[Value], provider: &str, model: &str) -> Option<(Value, Vec<Value>)> {
    let worst = |l: &[Value]| l.iter().filter_map(spent).fold(0.0, f64::max);
    reports.iter().filter(|r| r["provider"] == provider).filter_map(|r| {
        let all: Vec<&Value> = r["limits"].as_array()?.iter().filter(|l| spent(l).is_some()).collect();
        let of = |l: &Value| l["scope"]["modelId"].as_str().filter(|m| !m.is_empty()).map(str::to_lowercase);
        let mine: Vec<Value> = all.iter().filter(|l| of(l).is_some_and(|m| m == model.to_lowercase())).map(|l| (*l).clone()).collect();
        let shared: Vec<Value> = all.iter().filter(|l| of(l).is_none()).map(|l| (*l).clone()).collect();
        let plain: Vec<Value> = shared.iter().filter(|l| l["scope"]["tier"].as_str().is_none_or(str::is_empty)).cloned().collect();
        Some((r.clone(), [mine, plain, shared].into_iter().find(|l| !l.is_empty())?))
    }).min_by(|a, b| worst(&a.1).total_cmp(&worst(&b.1)))
}
/// Seconds between two looks at the limits, by omp's own setting; `None` when it is not to look.
fn every(d: &Desk) -> Option<u64> {
    match d.settings["usage.refreshInterval"]["value"].as_str() {
        Some("30s") => Some(30),
        Some("1m") => Some(60),
        Some("off") => None,
        _ => Some(300),
    }
}
/// The plan behind the model of this session, when its provider reports one.
pub fn plan_of(kit: &mut Kit, d: &Desk, v: &View) -> Option<(Value, Vec<Value>)> {
    let said = kit.get("usage", json!({}), every(d)?)?.ok()?;
    let old = v.convo.items.iter().rev().find_map(|i| match &i.kind {
        crate::convo::Kind::Assistant { model, provider, .. } if !model.is_empty() => Some((provider.clone(), model.clone())),
        _ => None,
    }).unwrap_or_default();
    let now = |k: &str, or: String| v.st["model"][k].as_str().map_or(or, String::from);
    plan_for(said["reports"].as_array()?, &now("provider", old.0), &now("id", old.1))
}
/// The bars on the edge of the box, tightest first.
pub fn bars(kit: &mut Kit, d: &Desk, v: &View) -> Vec<Value> {
    if d.prefs.usage == "off" {
        return vec![];
    }
    let mut all = plan_of(kit, d, v).map(|p| p.1).unwrap_or_default();
    all.sort_by(|a, b| spent(b).partial_cmp(&spent(a)).unwrap_or(std::cmp::Ordering::Equal));
    all.truncate(if d.prefs.usage == "first" { 1 } else { 3 });
    all
}
pub fn bar_width(p: &Painter, l: &Value) -> f32 {
    wide(p, &span(l), sans(12.25)) + 64.0 + wide(p, &percent(l), sans(12.25))
}
fn percent(l: &Value) -> String {
    format!("{}%", (spent(l).unwrap_or(0.0) * 100.0).round())
}
pub fn bar(p: &Painter, look: &Look, at: Pos2, l: &Value) {
    let k = spent(l).unwrap_or(0.0) as f32;
    let ink = if (k * 100.0).round() > 80.0 { look.warn } else { look.ink2 };
    let end = p.text(at, Align2::LEFT_CENTER, span(l), sans(12.25), ink).max.x;
    dots(p, pos2(end + 8.0, at.y), 48.0, k.min(1.0), if (k * 100.0).round() > 80.0 { look.warn } else { look.accent }, look.hair);
    p.text(pos2(end + 64.0, at.y), Align2::LEFT_CENTER, percent(l), sans(12.25), ink);
}

/// Words that lead on, in a row at the foot of a page. The one that was pressed comes back.
pub fn links(ui: &mut Ui, kit: &Kit, w: f32, words: &[&'static str]) -> Option<&'static str> {
    ui.add_space(10.0);
    let mut hit = None;
    let (_, mut r) = ui.allocate_space(vec2(w, 32.0));
    let mut x = r.min.x;
    for t in words {
        let tw = wide(ui.painter(), t, sans(14.0));
        if x + tw > r.max.x && x > r.min.x {
            r = ui.allocate_space(vec2(w, 32.0)).1;
            x = r.min.x;
        }
        if link(ui, kit, pos2(x, r.center().y), t, kit.look.accent_text).clicked() {
            hit = Some(*t);
        }
        x += tw + 20.0;
    }
    hit
}
/// `true` when the box is to close.
pub fn usage(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, w: f32) -> bool {
    let look = kit.look;
    let Some((report, own)) = plan_of(kit, d, v) else {
        let (_, r) = ui.allocate_space(vec2(w, 34.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "This provider reports no limits.", sans(14.0), look.ink3);
        return false;
    };
    let maker = report["provider"].as_str().unwrap_or_default();
    let (_, r) = ui.allocate_space(vec2(w, 30.0));
    let end = cut(ui.painter(), r.left_center(), report["metadata"]["email"].as_str().unwrap_or(maker), bold(15.0), look.fg, w - 120.0).max.x;
    if let Some(t) = report["metadata"]["planType"].as_str() {
        let c = Rect::from_min_size(pos2(end + 10.0, r.center().y - 11.0), vec2(wide(ui.painter(), t, sans(12.25)) + 16.0, 22.0));
        ui.painter().rect_filled(c, 8.0, look.wash);
        ui.painter().text(c.center(), Align2::CENTER_CENTER, t, sans(12.25), look.ink2);
    }
    let many = kit.get("usage", json!({}), 300).and_then(Result::ok).is_some_and(|s| s["reports"].as_array().is_some_and(|l| l.iter().filter(|r| r["provider"] == maker).count() > 1));
    if many {
        let (_, r) = ui.allocate_space(vec2(w, 20.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "The account with the most room.", sans(12.25), look.ink3);
    }
    ui.add_space(10.0);
    limits(ui, kit, &json!({ "limits": own }), w);
    match links(ui, kit, w, &["Look again", "All providers"]) {
        Some("Look again") => kit.forget("usage"),
        Some(_) => {
            kit.kept.sheet = Some("usage");
            return true;
        }
        None => {}
    }
    false
}

/// What this session has used so far. `true` when the box is to close.
pub fn session(ui: &mut Ui, kit: &mut Kit, v: &View, w: f32) -> bool {
    let look = kit.look;
    let u = &v.st["contextUsage"];
    let (_, r) = ui.allocate_space(vec2(w, 56.0));
    ui.painter().text(r.min + vec2(0.0, 11.0), Align2::LEFT_CENTER, format!("{}% of the context used", used(v).round()), mid(14.0), look.fg);
    if let Some(all) = u["contextWindow"].as_f64() {
        ui.painter().text(pos2(r.max.x, r.min.y + 11.0), Align2::RIGHT_CENTER, format!("{} of {} tokens", compact(u["tokens"].as_f64().unwrap_or(0.0)), compact(all)), sans(12.25), look.ink3);
    }
    dots(ui.painter(), pos2(r.min.x, r.min.y + 36.0), w, used(v) as f32 / 100.0, if used(v) > 80.0 { look.warn } else { look.accent }, look.ink3.gamma_multiply(0.45));
    ui.add_space(10.0);
    let known = crate::plugs::added(kit);
    let mut facts: Vec<(String, String, Option<&'static str>)> = vec![("Folder".into(), name_of(&v.cwd).into(), Some("files"))];
    facts.extend(v.git["branch"].as_str().map(|b| ("Branch".into(), b.into(), Some("changes"))));
    facts.extend(v.stats["cost"].as_f64().filter(|c| *c > 0.0).map(|c| ("Cost so far".into(), money(c), None)));
    facts.extend(v.st["tokensPerSecond"].as_f64().filter(|c| *c > 0.0).map(|c| ("Speed".into(), format!("{} tokens a second", c.round()), None)));
    let own: Vec<_> = v.status.iter().filter(|(k, _)| *k != VIBE && *k != DESK && *k != "main-agents" && !known.switches.iter().any(|s| s.status == **k)).filter_map(|(_, t)| {
        let t = strip(t);
        let t = t.trim();
        (!t.is_empty()).then(|| t.split_once(": ").filter(|x| x.0.chars().count() <= 24).map_or(("Extension".to_string(), t.to_string(), None), |x| (x.0.into(), x.1.into(), None)))
    }).collect();
    let mut shut = false;
    let cols = if w >= 572.0 { 2 } else { 1 };
    let cell = (w - 32.0 * (cols - 1) as f32) / cols as f32;
    for part in [facts, own].iter().filter(|p| !p.is_empty()) {
        for row in part.chunks(cols) {
            let (_, r) = ui.allocate_space(vec2(w, 28.0));
            for (i, (k, t, to)) in row.iter().enumerate() {
                let x = r.min.x + i as f32 * (cell + 32.0);
                let y = r.center().y;
                cut(ui.painter(), pos2(x, y), k, sans(14.0), look.ink3, 96.0);
                let tw = wide(ui.painter(), t, sans(14.0)).min(cell - 108.0);
                let area = Rect::from_min_size(pos2(x + 104.0, r.min.y), vec2(tw + 8.0, 28.0));
                let hit = to.map(|_| press(ui, area, ("fact", k), t));
                cut(ui.painter(), pos2(x + 108.0, y), t, sans(14.0), if hit.as_ref().is_some_and(|h| h.hovered()) { look.accent_text } else { look.fg }, cell - 108.0);
                if hit.is_some_and(|h| h.clicked()) {
                    kit.kept.panel = *to;
                    shut = true;
                }
            }
        }
        ui.add_space(8.0);
    }
    match links(ui, kit, w, &["Make room", "More about this session"]) {
        Some("Make room") => kit.kept.sheet = Some("compact"),
        Some(_) => kit.kept.panel = Some("info"),
        None => return shut,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picks_the_plan_with_most_room_and_the_limits_that_count() {
        let l = |used: f64, scope: Value| json!({ "amount": { "usedFraction": used }, "scope": scope, "window": { "durationMs": 18e6 } });
        let reports = [
            json!({ "provider": "a", "metadata": { "email": "full" }, "limits": [l(0.9, json!({}))] }),
            json!({ "provider": "a", "metadata": { "email": "free" }, "limits": [l(0.2, json!({})), l(0.99, json!({ "tier": "x" })), l(0.5, json!({ "modelId": "Big" }))] }),
            json!({ "provider": "b", "limits": [] }),
        ];
        let (r, own) = plan_for(&reports, "a", "small").unwrap();
        assert_eq!((r["metadata"]["email"].as_str(), own.len(), spent(&own[0])), (Some("free"), 1, Some(0.2)));
        assert_eq!(spent(&plan_for(&reports, "a", "big").unwrap().1[0]), Some(0.5));
        assert!(plan_for(&reports, "b", "x").is_none());
        assert_eq!(span(&own[0]), "5h");
    }
    #[test]
    fn says_what_a_model_costs() {
        assert_eq!(cost(&json!({ "input": 0.25, "output": 15 })), "$0.25 in, $15 out");
        assert_eq!(cost(&json!({ "input": 0, "output": 0 })), "No price per token");
        assert_eq!(cost(&Value::Null), "Not known");
    }
}
