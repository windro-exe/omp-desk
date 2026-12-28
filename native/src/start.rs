//! The start screen: the lake, and the few things that decide how a session begins. The twin of `src/Start.tsx` and `src/setup.tsx`.
use crate::{
    art,
    composer::{level_name, models, with_extras, write_with},
    desk::{Desk, Extra, Image, name_of},
    pen::*,
    sky,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// Name, what it says about itself, and what it asks.
pub const MODES: [[&str; 4]; 5] = [
    ["build", "Build", "omp gets going right away and edits as it goes.", "what should we build?"],
    ["plan", "Plan", "omp writes a plan first and waits for your yes.", "what should we plan?"],
    ["vibe", "Vibe", "You give directions. omp hands the work to its own workers.", "where to next?"],
    ["precise", "Precise", "omp checks its own work for cut corners after each answer.", "what must be right?"],
    ["goal", "Goal", "omp keeps going until what you describe is true.", "what should be true?"],
];
const SWITCHES: [[&str; 3]; 5] = [
    ["advisor", "Advisor", "A second model reads along and passes notes to the first."],
    ["loop", "Loop", "Your message is sent again after each reply, five times."],
    ["fast", "Fast", "Quicker replies at a higher price, if the model offers it."],
    ["slow", "Slow", "Cheaper and takes its time, if the model offers it."],
    ["computer", "Computer", "omp sees the screen and uses the mouse and keyboard."],
];

#[derive(PartialEq, Clone, Copy)]
enum Pick {
    None,
    Model,
    Folder,
    Agent,
}
pub struct Start {
    pub sky: Arc<Mutex<sky::Sky>>,
    mode: usize,
    pub since: f64,
    /// The lake waits until then, and the box starts from here: a conversation is on its way out.
    pub hold: f64,
    pub from: Option<Rect>,
    switches: Vec<&'static str>,
    /// Empty until chosen here: then omp starts with its own default.
    level: String,
    model: String,
    /// Empty for omp itself.
    agent: String,
    pick: Pick,
    find: String,
    pub text: String,
    pub folder: String,
    pub images: Vec<Image>,
    pub extras: Vec<Extra>,
    desk: Rect,
}
/// What the attachments of a session that is not there yet are put into, once the drawing is done.
pub type Bag = Arc<Mutex<Vec<crate::attach::Take>>>;

impl Start {
    pub fn new(colours: [[f32; 3]; 3]) -> Self {
        Self { sky: Arc::new(Mutex::new(sky::Sky::new(colours))), mode: 0, since: -1.0, hold: 0.0, from: None, switches: vec![], level: String::new(), model: String::new(), agent: String::new(), pick: Pick::None, find: String::new(), text: String::new(), folder: String::new(), images: vec![], extras: vec![], desk: Rect::ZERO }
    }
    fn model<'a>(&self, d: &'a Desk) -> Option<&'a Value> {
        let usual = d.settings["modelRoles"]["value"]["default"].as_str().unwrap_or_default();
        let named = |s: &str| d.models.iter().find(|m| m["selector"] == s);
        named(&self.model).filter(|_| !self.model.is_empty()).or_else(|| named(usual)).or_else(|| d.models.iter().find(|m| m["selector"].as_str().is_some_and(|s| usual.starts_with(&format!("{s}:")))))
    }
    /// `auto` first, then what the model can do.
    fn levels(&self, d: &Desk) -> Vec<String> {
        let of = |l: &[&str]| l.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let Some(m) = self.model(d) else { return of(&["auto", "off", "low", "medium", "high", "xhigh"]) };
        let can: Vec<&str> = m["thinking"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|l| *l != "auto" && *l != "off").collect();
        if can.is_empty() { vec![] } else { of(&[&["auto", "off"], &can[..]].concat()) }
    }
    /// The wanted level, or the highest one the model has.
    fn effort(&self, d: &Desk) -> String {
        let want = if self.level.is_empty() { d.settings["defaultThinkingLevel"]["value"].as_str().unwrap_or("high") } else { &self.level };
        let all = self.levels(d);
        if all.iter().any(|l| l == want) { want.into() } else { all.last().cloned().unwrap_or_else(|| "off".into()) }
    }
    pub fn cwd(&self, d: &Desk) -> String {
        if !self.folder.is_empty() { self.folder.clone() } else { d.recent_folders().into_iter().next().unwrap_or_else(|| d.home.clone()) }
    }

    /// An agent's model and effort show here and can still be changed; those of the agent before go with it.
    fn take(&mut self, kit: &mut Kit, agent: String) {
        let old = crate::role::brings(kit, &self.agent);
        let new = crate::role::brings(kit, &agent);
        for (mine, (old, new)) in [&mut self.model, &mut self.level].into_iter().zip(old.into_iter().zip(new)) {
            if !new.is_empty() || *mine == old {
                *mine = new;
            }
        }
        self.agent = agent;
    }
    fn start(&mut self, kit: &mut Kit, d: &Desk) {
        let (said, images) = crate::pics::settle(self.text.trim(), &std::mem::take(&mut self.images));
        kit.kept.placed.remove("");
        let how = MODES[self.mode][0];
        let mut steps: Vec<(&'static str, Value)> = vec![];
        if let Some(m) = self.model(d).filter(|_| !self.model.is_empty()) {
            steps.push(("set_model", json!({ "provider": m["provider"], "modelId": m["id"] })));
        }
        if !self.level.is_empty() && !self.levels(d).is_empty() {
            steps.push(("set_thinking_level", json!({ "level": self.effort(d) })));
        }
        let line = match how { "vibe" => Some("/vibe"), "plan" => Some("/plan on"), "precise" => Some("/precise"), _ => None };
        let agent = self.agent.clone();
        self.take(kit, String::new());
        let (cwd, switches, images, extras) = (self.cwd(d), std::mem::take(&mut self.switches), images, std::mem::take(&mut self.extras));
        self.text.clear();
        (self.mode, self.pick) = (0, Pick::None);
        kit.later(move |h, d, _| {
            let id = h.new_session(d, &cwd);
            let me = h.clone();
            h.run(async move {
                let go = async {
                    me.ensure(&id).await?;
                    // First, so that a model or an effort chosen here goes before the agent's.
                    if !agent.is_empty() {
                        crate::role::switch(&me, &id, &agent).await?;
                    }
                    for (kind, args) in steps {
                        me.command(&id, kind, args).await?;
                    }
                    if let Some(l) = line {
                        me.quietly(&id, l).await?;
                    }
                    for s in switches {
                        let r = match s {
                            // One of a plugin's goes by the command that turns it on.
                            s if s.starts_with('/') => me.quietly(&id, s).await.map(drop),
                            "advisor" => me.quietly(&id, "/advisor on").await.map(drop),
                            "loop" => me.quietly(&id, "/loop 5").await.map(drop),
                            "fast" => me.command(&id, "set_fast_mode", json!({ "enabled": true })).await.map(drop),
                            "slow" => me.command(&id, "set_slow_mode", json!({ "enabled": true })).await.map(drop),
                            _ => me.quietly(&id, "/computer").await.map(drop),
                        };
                        // A switch the model does not offer is no reason to hold the message back.
                        if let Err(e) = r {
                            me.with(|d| d.toast(format!("{}: {e}", level_name(s)), crate::convo::Level::Error));
                        }
                    }
                    if how != "goal" && images.is_empty() && extras.is_empty() && crate::views::opens(&said).is_some() {
                        me.with(|d| d.typed = Some((id.clone(), said.clone())));
                        return Ok(());
                    }
                    let whole = if how == "goal" { with_extras(&format!("/goal {said}"), &extras) } else { with_extras(&said, &extras) };
                    me.prompt(&id, &whole, images.clone(), None).await
                };
                let r = go.await;
                if r.is_err() {
                    // Nothing typed is ever lost to a failed start.
                    me.with(|d| {
                        d.editor = Some((id.clone(), said.clone(), crate::desk::Join::Replace));
                        d.returned = images;
                        if let Some(v) = d.view_mut(&id) {
                            v.extras = extras;
                        }
                    });
                }
                r
            });
        });
    }

    /// Whether something happens on the lake, or it only drifts.
    pub fn stirred(&self) -> bool {
        self.sky.lock().unwrap().stirred()
    }
    /// The lake behind everything. It goes on for a moment after a session has opened.
    pub fn ground(&mut self, ui: &mut Ui, d: &Desk, window: Rect, side: f32, now: f64, moving: bool, home: bool) -> bool {
        let mut sky = self.sky.lock().unwrap();
        if sky.gone() {
            return false;
        }
        if home && moving && now < self.hold {
            return true;
        }
        let open = self.pick != Pick::None;
        let tall = (window.height() * 0.27).clamp(120.0, 250.0);
        // No room for all of it: the letter makes way for what is open.
        let room = (self.desk.min.y - 92.0 - 24.0).max(0.0);
        let tall = if open && self.desk != Rect::ZERO { tall.min(room.max(60.0)) } else { tall };
        let tall = ui.ctx().animate_value_with_time(Id::unique("letter"), tall, 0.3);
        let letter = Rect::from_center_size(pos2((side + window.width()) / 2.0, 92.0 + tall / 2.0), vec2(520.0, tall));
        let all = self.levels(d);
        let level = self.effort(d);
        let can: Vec<&String> = all.iter().filter(|l| *l != "auto").collect();
        let glow = match can.iter().position(|l| **l == level) {
            Some(i) => i as f32 / (can.len() - 1).max(1) as f32,
            None => 0.55 + 0.3 * (now / 0.9).sin() as f32,
        };
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let dt = if moving { ui.input(|i| i.unstable_dt).min(0.06) } else if sky.fresh() || !home { 1.0 } else { 0.0 };
        sky.step(dt, &sky::Scene { window, side, letter, desk: self.desk, mode: MODES[self.mode][0], switches: &self.switches, glow, pointer });
        if home && moving && let Some(p) = pointer && ui.input(|i| i.pointer.primary_pressed()) && p.x > side && !self.desk.contains(p) {
            sky.press(p);
        }
        drop(sky);
        sky::show(ui, &self.sky, window);
        true
    }

    pub fn screen(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, stage: Rect, front: bool, bag: &Bag) {
        for t in bag.lock().unwrap().drain(..) {
            crate::attach::toggle(&mut self.images, &mut self.extras, t);
        }
        let (ctx, look, now) = (ui.ctx().clone(), kit.look, kit.now);
        let id = Id::unique("first message");
        crate::pics::place(&ctx, id, kit.kept, "", &mut self.text, self.images.len());
        if self.since < 0.0 {
            self.since = now;
        }
        let w = (stage.width() - 48.0).min(600.0);
        let (x, right) = (stage.center().x - w / 2.0, stage.center().x + w / 2.0);
        let bottom = stage.max.y - 30.0;
        let line = Rect::from_min_max(pos2(x + 10.0, bottom - 38.0), pos2(right - 10.0, bottom));
        // The box takes the shape of what is in it.
        let job = crate::chat::said_with(kit, &self.text, 14.0, w - 44.0, Some((ui.painter(), self.images.len())));
        let lines = ui.painter().layout_job(job).size().y.clamp(21.0, stage.height() * 0.4);
        let bits = if self.extras.is_empty() { 0.0 } else { 48.0 };
        let page = kit.kept.tall.get("start page").map_or(300.0, |t| t.1);
        let to = bits + if self.pick == Pick::None { lines + 73.0 } else { page + 28.0 + 42.0 };
        let tall = ctx.animate_value_with_time(Id::unique("tall"), to, if kit.moving { 0.22 } else { 0.0 });
        let field = Rect::from_min_max(pos2(x, line.min.y - 10.0 - tall), pos2(right, line.min.y - 10.0));
        let modes_y = field.min.y - 14.0 - 38.0;
        let title_y = modes_y - 23.0 - 40.0;
        self.desk = Rect::from_min_max(pos2(x, title_y), pos2(right, bottom));
        // The box of the conversation travels here; the rest comes once it has arrived.
        let k = ((now - self.hold + crate::cross::LAKE) / 0.9).clamp(0.0, 1.0) as f32;
        let field = match self.from.filter(|_| kit.moving && k < 1.0) {
            Some(from) => from.lerp_towards(&field, 1.0 - (1.0 - k).powi(4)),
            None => field,
        };
        let come = if kit.moving { ((now - self.hold - crate::cross::DESK + crate::cross::LAKE) / 0.35).clamp(0.0, 1.0) as f32 } else { 1.0 };

        let p = ui.painter().clone();
        let ask = MODES[self.mode][3];
        let age = if kit.moving { (now - self.since) as f32 } else { 9.0 };
        kit.alive |= age < 3.0;
        art::lettering(&p, pos2(stage.center().x - art::lettering_width(ask, 40.0) / 2.0, title_y), ask, 40.0, look.fg, age);

        // ways of working: words, with a plate that slides to the chosen one
        let mut soft = p.clone();
        soft.multiply_opacity(come);
        let (whole, p) = (p, soft);
        let widths = MODES.map(|m| wide(&p, m[1], mid(14.0)) + 30.0);
        let from = stage.center().x - widths.iter().sum::<f32>() / 2.0;
        let place = |i: usize| Rect::from_min_size(pos2(from + widths[..i].iter().sum::<f32>(), modes_y), vec2(widths[i], 38.0));
        let to = place(self.mode);
        let time = if kit.moving { 0.25 } else { 0.0 };
        let off = ctx.animate_value_with_time(Id::unique("mx"), to.min.x - stage.center().x, time);
        p.rect_filled(Rect::from_min_size(pos2(stage.center().x + off, modes_y), vec2(ctx.animate_value_with_time(Id::unique("mw"), to.width(), time), 38.0)), 14.0, look.glow);
        let mut hint = MODES[self.mode][2];
        for (i, m) in MODES.iter().enumerate() {
            let res = press(ui, place(i), m[0], m[1]);
            if res.hovered() {
                hint = m[2];
            }
            p.text(place(i).center(), Align2::CENTER_CENTER, m[1], mid(14.0), if i == self.mode { look.accent_text } else if res.hovered() { look.fg } else { look.ink2 });
            if res.clicked() && i != self.mode {
                (self.mode, self.since) = (i, now);
            }
        }

        let (soft, p) = (p, whole);
        let (x, right) = (field.min.x, field.max.x);
        p.rect_filled(field, 24.0, look.lift);
        ui.interact(field, ui.scope_id().with("field"), Sense::click());
        let row_y = field.max.y - 9.0 - 19.0;
        let clip = button(ui, kit, pos2(x + 28.0, row_y), 36.0, "paperclip", "Attach");
        if clip.clicked() {
            let bag = bag.clone();
            crate::attach::offer(kit, clip.rect.left_top() + vec2(0.0, -88.0), self.cwd(d), move |_, t| bag.lock().unwrap().push(t));
        }
        let mut sx = x + 50.0;
        let added = crate::plugs::added(kit);
        let own: Vec<(&'static str, &str, String)> = added.switches.iter().map(|f| (crate::plugs::known(&f.on), f.name.as_str(), if f.say.is_empty() { format!("From {}.", f.from) } else { f.say.clone() })).collect();
        for s in SWITCHES.iter().map(|s| (s[0], s[1], s[2])).chain(own.iter().map(|s| (s.0, s.1, s.2.as_str()))) {
            let on = self.switches.contains(&s.0);
            let r = Rect::from_min_size(pos2(sx, row_y - 19.0), vec2(wide(&p, s.1, mid(14.0)) + 40.0, 38.0));
            if r.max.x > right - 50.0 {
                break;
            }
            sx = r.max.x;
            let res = press(ui, r, s.0, s.1);
            if res.hovered() {
                hint = s.2;
            }
            crate::form::lamp(ui, kit, r, &res, s.1, on);
            if res.clicked() {
                if on {
                    self.switches.retain(|x| *x != s.0);
                } else {
                    // Fast and slow leave no room for each other.
                    self.switches.retain(|x| !matches!((*x, s.0), ("fast", "slow") | ("slow", "fast")));
                    self.switches.push(s.0);
                }
            }
        }
        let ready = !self.text.trim().is_empty() || MODES[self.mode][0] != "goal" && bits > 0.0;
        let send = press(ui, Rect::from_center_size(pos2(right - 28.0, row_y), Vec2::splat(38.0)), "send", "Start");
        if ready {
            p.circle_filled(send.rect.center(), 17.0, look.accent);
        }
        art::icon(&p, "arrow-up", send.rect.center(), 17.0, if ready { look.on_accent } else { look.ink2 });

        let mut go = ready && send.clicked();
        if bits > 0.0 {
            self.bits(ui, kit, field.min + vec2(16.0, 12.0), w - 32.0);
        }
        let inner = Rect::from_min_max(field.min + vec2(0.0, bits), pos2(right, row_y - 19.0));
        if self.pick == Pick::None {
            let area = Rect::from_min_max(inner.min + vec2(22.0, 16.0), inner.max - vec2(22.0, 4.0));
            let mut child = ui.new_child(UiBuilder::new().id_salt("first").max_rect(area));
            child.set_clip_rect(area.expand2(vec2(4.0, 2.0)));
            // Enter sends before the field could take it for a new line.
            if ctx.memory(|m| m.has_focus(id)) && ui.input_mut(crate::composer::enter) {
                go |= ready;
            }
            let res = ScrollArea::vertical().id_salt("first").max_height(area.height().max(21.0)).show(&mut child, |ui| write_with(ui, kit, id, &mut self.text, hint, 14.0, w - 44.0, true, &self.images)).inner.response;
            if front && ctx.memory(|m| m.focused().is_none()) {
                res.request_focus();
            }
        } else {
            let mut c = ui.new_child(UiBuilder::new().id_salt(self.pick as u8).max_rect(Rect::from_min_size(inner.min + vec2(18.0, 14.0), vec2(w - 36.0, 2000.0))));
            c.set_clip_rect(inner);
            c.spacing_mut().item_spacing = Vec2::ZERO;
            let from = c.cursor().min.y;
            self.page(&mut c, kit, d, w - 36.0);
            kit.kept.tall.insert("start page".into(), (0, c.min_rect().max.y - from));
        }

        // project, model, effort: plain words under the box
        let cwd = self.cwd(d);
        let folder = name_of(&cwd).to_string();
        let word = |ui: &Ui, r: Rect, id: &str, text: &str, on: bool| {
            let res = press(ui, r, id, text);
            if res.hovered() || on {
                p.rect_filled(r, 12.0, look.wash);
            }
            (res.clicked(), if res.hovered() || on { look.fg } else { look.ink2 })
        };
        let p = soft;
        let full = ui.opacity();
        ui.multiply_opacity(come);
        let r = Rect::from_min_size(line.min, vec2(wide(&p, &folder, mid(14.0)).min(150.0) + 48.0, 38.0));
        let (hit, c) = word(ui, r, "folder", &folder, self.pick == Pick::Folder);
        art::icon(&p, "folder", pos2(r.min.x + 20.0, r.center().y), 16.0, c);
        cut(&p, pos2(r.min.x + 36.0, r.center().y), &folder, mid(14.0), c, 150.0);
        if hit {
            self.pick = if self.pick == Pick::Folder { Pick::None } else { Pick::Folder };
        }
        let model = self.model(d).and_then(|m| m["name"].as_str()).map_or("Default model", |n| n.trim_start_matches("Claude ")).to_string();
        // Agent and model stand together in the middle of what the folder and the effort leave.
        let agent = if self.agent.is_empty() { "omp".to_string() } else { self.agent.clone() };
        let free = Rangef::new(r.max.x + 4.0, line.max.x - 96.0 - self.levels(d).len() as f32 * 20.0);
        let aw = wide(&p, &agent, mid(14.0)).min(100.0) + 48.0;
        let mw = (wide(&p, &model, mid(14.0)) + 24.0).min(194.0).min(free.span() - aw);
        let r = Rect::from_min_size(pos2(free.center() - (aw + mw) / 2.0, line.min.y), vec2(aw, 38.0));
        let (hit, c) = word(ui, r, "agent", &format!("Agent: {agent}"), self.pick == Pick::Agent);
        art::icon(&p, "user-round", pos2(r.min.x + 20.0, r.center().y), 16.0, if self.agent.is_empty() { c } else { look.accent });
        cut(&p, pos2(r.min.x + 36.0, r.center().y), &agent, mid(14.0), c, 100.0);
        if hit {
            self.pick = if self.pick == Pick::Agent { Pick::None } else { Pick::Agent };
        }
        let r = Rect::from_min_size(pos2(r.max.x, line.min.y), vec2(mw, 38.0));
        let (hit, c) = word(ui, r, "model", &model, self.pick == Pick::Model);
        cut(&p, pos2(r.min.x + 12.0, r.center().y), &model, mid(14.0), c, mw - 24.0);
        if hit {
            self.pick = if self.pick == Pick::Model { Pick::None } else { Pick::Model };
            self.find.clear();
        }
        self.moons(ui, kit, d, line);
        ui.set_opacity(full);
        let out = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|q| self.desk.contains(q)));
        if self.pick != Pick::None && (out || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))) {
            self.pick = Pick::None;
        }
        if go {
            self.start(kit, d);
        }
    }

    fn bits(&mut self, ui: &mut Ui, kit: &mut Kit, at: Pos2, w: f32) {
        let look = kit.look;
        let mut x = at.x;
        let mut gone = None;
        for (i, e) in self.extras.iter().enumerate() {
            let (icon, name) = (e.kind, &e.name);
            let r = Rect::from_min_size(pos2(x, at.y), vec2(wide(ui.painter(), name, sans(13.0)).min(180.0) + 62.0, 34.0));
            if r.max.x > at.x + w {
                break;
            }
            let hit = press(ui, r, ("bit", i), &format!("Take out {name}"));
            ui.painter().rect_filled(r, 11.0, if hit.hovered() { look.glow } else { look.wash });
            art::icon(ui.painter(), icon, pos2(r.min.x + 17.0, r.center().y), 14.0, look.ink2);
            cut(ui.painter(), pos2(r.min.x + 32.0, r.center().y), name, sans(13.0), look.fg, 180.0);
            art::icon(ui.painter(), "x", pos2(r.max.x - 15.0, r.center().y), 12.0, look.ink3);
            if hit.clicked() {
                gone = Some(i);
            }
            x = r.max.x + 6.0;
        }
        if let Some(i) = gone {
            self.extras.remove(i);
        }
    }

    /// Effort: a moon that fills. Point, drag, or let omp choose.
    fn moons(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, line: Rect) {
        let all = self.levels(d);
        let levels: Vec<&String> = all.iter().filter(|l| *l != "auto").collect();
        if levels.is_empty() {
            return;
        }
        let (p, look) = (ui.painter().clone(), kit.look);
        let set = self.effort(d);
        let auto = set == "auto";
        let at = levels.iter().position(|l| **l == set);
        let room = levels.len() as f32 * 20.0 + if at.is_some() { 12.0 } else { 0.0 };
        let row = Rect::from_min_max(pos2(line.max.x + 4.0 - room, line.min.y), line.max + vec2(4.0, 0.0));
        let res = ui.interact(row, ui.scope_id().with("moons"), Sense::click_and_drag());
        res.widget_info(|| WidgetInfo::labeled(Role::Slider, true, format!("Effort: {}", level_name(&set))));
        if res.has_focus() {
            let by = ui.input(|i| i32::from(i.key_pressed(Key::ArrowRight)) - i32::from(i.key_pressed(Key::ArrowLeft)));
            if by != 0 {
                self.level = levels[(at.unwrap_or(0) as i32 + by).clamp(0, levels.len() as i32 - 1) as usize].clone();
            }
        }
        let near = |q: Pos2| (((q.x - row.min.x) / row.width() * levels.len() as f32) as usize).min(levels.len() - 1);
        let over = res.hover_pos().map(near);
        if (res.is_pointer_button_down_on() || res.clicked()) && let Some(q) = res.interact_pointer_pos() {
            self.level = levels[near(q)].clone();
        }
        let mut x = row.min.x;
        let now = if auto { kit.beat() } else { 0.0 };
        for i in 0..levels.len() {
            let on = at == Some(i);
            let step = if on { 32.0 } else { 20.0 };
            let far = at.map_or(1.0, |a| (i as f32 - a as f32).abs().min(2.0));
            let mut size = 14.0 * (1.75 - far.min(1.0) * 0.6 - (far - 1.0).max(0.0) * 0.15);
            let mut c = if on { look.accent } else { look.ink2.gamma_multiply(0.75) };
            if auto {
                // A light that walks along: rest, swell, rest.
                let u = ((now - i as f32 * 0.17) / 2.1).rem_euclid(1.0);
                let k = if u < 0.3 { u / 0.3 } else { (1.0 - (u - 0.3) / 0.3).max(0.0) };
                let k = k * k * (3.0 - 2.0 * k);
                (size, c) = (14.0 * (1.0 + 0.5 * k), look.accent.gamma_multiply(0.3 + 0.7 * k));
            } else if over == Some(i) && !on {
                (size, c) = (14.0 * 1.35, look.fg);
            }
            art::moon(&p, pos2(x + step / 2.0, row.center().y), size, i as f32 / (levels.len() - 1).max(1) as f32, look.ink2.gamma_multiply(if auto { 0.3 } else { 0.75 }), c);
            x += step;
        }
        let shown = over.map_or(set.as_str(), |i| levels[i]);
        let word = level_name(shown);
        let width = wide(&p, word, mid(14.0)) + 24.0;
        let r = Rect::from_min_size(pos2(row.min.x - width, line.min.y), vec2(width, 38.0));
        let res = press(ui, r, "level", word);
        p.text(r.center(), Align2::CENTER_CENTER, word, mid(14.0), if res.hovered() { look.fg } else { look.ink2 });
        if res.clicked() {
            self.level = if !auto { "auto".into() } else if levels.iter().any(|l| *l == "high") { "high".into() } else { levels[levels.len() - 1].clone() };
        }
    }

    /// What opens in the box: models with a search, or the folders used last.
    fn page(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, w: f32) {
        let look = kit.look;
        match self.pick {
            Pick::Model => {
                let now = self.model(d).map(|m| m["selector"].clone());
                if let Some(m) = models(ui, kit, d, &mut self.find, w, 228.0, |m| Some(&m["selector"]) == now.as_ref()) {
                    self.model = m["selector"].as_str().unwrap_or_default().into();
                    self.pick = Pick::None;
                }
            }
            Pick::Agent => match crate::role::choose(ui, kit, &self.agent, w, 224.0) {
                Some(crate::role::Act::Use(name)) => {
                    self.take(kit, name);
                    self.pick = Pick::None;
                }
                Some(crate::role::Act::Edit(name)) => {
                    crate::role::open(kit, &name, None);
                    self.pick = Pick::None;
                }
                None => {}
            },
            _ => {
                let mut all = d.recent_folders();
                if !all.iter().any(|f| f == &d.home) {
                    all.push(d.home.clone());
                }
                let now = self.cwd(d);
                let tall = ((all.len() + 1) as f32 * 38.0).min(228.0);
                ScrollArea::vertical().id_salt("folders").max_height(tall).auto_shrink(false).show_rows(ui, 38.0, all.len() + 1, |ui, range| {
                    let last = range.end > all.len();
                    for f in &all[range.start..range.end.min(all.len())] {
                        let (_, r) = ui.allocate_space(vec2(w, 38.0));
                        let on = *f == now;
                        let hit = press(ui, r, f, name_of(f));
                        if hit.hovered() {
                            ui.painter().rect_filled(r, 10.0, look.wash);
                        }
                        let end = cut(ui.painter(), pos2(r.min.x + 12.0, r.center().y), if *f == d.home { "No project" } else { name_of(f) }, mid(14.0), if on { look.accent_text } else { look.fg }, w * 0.5).max.x;
                        cut(ui.painter(), pos2(end + 10.0, r.center().y), &d.short(f), sans(12.25), look.ink3, r.max.x - end - 44.0);
                        if on {
                            art::icon(ui.painter(), "check", pos2(r.max.x - 18.0, r.center().y), 15.0, look.accent);
                        }
                        if hit.clicked() {
                            self.folder = f.clone();
                            self.pick = Pick::None;
                        }
                    }
                    if last {
                        let (_, r) = ui.allocate_space(vec2(w, 38.0));
                        let hit = press(ui, r, "another folder", "Another folder…");
                        if hit.hovered() {
                            ui.painter().rect_filled(r, 10.0, look.wash);
                        }
                        ui.painter().text(pos2(r.min.x + 12.0, r.center().y), Align2::LEFT_CENTER, "Another folder…", mid(14.0), look.fg);
                        if hit.clicked() {
                            kit.kept.sheet = Some("folder");
                            self.pick = Pick::None;
                        }
                    }
                });
            }
        }
    }
}
