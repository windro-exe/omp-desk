//! The first steps, on omp's own lake: into Windows, omp itself, a model, a phone. The letter fills with what is done,
//! and at the end the same lake becomes the start screen. Taking the app out again happens here too.
use crate::{
    art, desk::{Desk, SERVICE}, form::{lamp, pick, pick_width}, install::{self, Is, OMP}, pages, pen::*, prefs::Prefs, providers::Providers, sky, start::{MODES, Start}, theme::blend, tray, update::VERSION,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::{sync::{Arc, Mutex, atomic::Ordering}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    App,
    Omp,
    Model,
    Phone,
    Done,
    Bye,
    Gone,
}
const NAMES: [&str; 4] = ["App", "omp", "Model", "Phone"];
pub const APK: &str = "https://github.com/windro-exe/omp-desk/releases/latest/download/omp-desk.apk";

pub struct Setup {
    pub step: Step,
    since: f64,
    /// When this step was finished: a moment to see it before the next.
    met: Option<f64>,
    desktop: bool,
    auto: bool,
    /// The version that is installed already.
    old: Option<String>,
    /// What the work of this step came to; `None` while it runs or has not begun.
    work: Arc<Mutex<Option<Result<(), String>>>>,
    busy: bool,
    error: String,
    providers: Providers,
    level: f32,
    code: usize,
    apk: Value,
    /// Phone access was switched on here.
    asked: bool,
    title: String,
    titled: f64,
}

fn me() -> String {
    std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default()
}
/// Where to begin, if anything is left to do.
pub fn due(p: &Prefs) -> Option<Step> {
    if !install::here() && p.here != me() {
        Some(Step::App)
    } else if !p.ready || crate::host::omp_at().is_none() {
        Some(Step::Omp)
    } else {
        None
    }
}

impl Setup {
    pub fn new(step: Step, ctx: &Context) -> Self {
        let (desktop, auto) = install::chosen();
        let s = Self { step, since: -1.0, met: None, desktop, auto, old: install::version(), work: Default::default(), busy: false, error: String::new(), providers: Default::default(), level: if step == Step::Bye { 1.0 } else { 0.0 }, code: 0, apk: crate::host::code(APK), asked: false, title: String::new(), titled: 0.0 };
        let ctx = ctx.clone();
        install::look(move || ctx.request_repaint());
        s
    }
    fn go(&mut self, to: Step, now: f64) {
        (self.step, self.since, self.met, self.busy) = (to, now, None, false);
        self.error.clear();
        *self.work.lock().unwrap() = None;
    }
    /// Does `f` beside the window; its end is seen in `done`.
    fn begin(&mut self, ctx: &Context, f: impl FnOnce() -> Result<(), String> + Send + 'static) {
        (self.busy, self.error) = (true, String::new());
        let (work, ctx) = (self.work.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = f();
            *work.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }
    fn done(&mut self) -> bool {
        match self.work.lock().unwrap().take() {
            Some(Ok(())) => true,
            Some(Err(e)) => {
                (self.busy, self.error) = (false, e);
                false
            }
            None => false,
        }
    }

    /// One picture of it. True once the app may begin.
    pub fn show(&mut self, ui: &mut Ui, kit: &mut Kit, d: &mut Desk, start: &mut Start, window: Rect) -> bool {
        let (ctx, look, now) = (ui.ctx().clone(), kit.look, kit.now);
        if self.since < 0.0 {
            self.since = now;
        }
        kit.alive = true;
        let age = if kit.moving { (now - self.since) as f32 } else { 9.0 };
        let is = OMP.lock().unwrap().is.clone();

        // What this step has come to.
        let (mut fill, mut mode, mut glow) = (1.0, "build", 0.55);
        match self.step {
            Step::App => {
                fill = if self.busy || self.met.is_some() { 1.0 } else { 0.0 };
                if self.done() {
                    self.met = Some(now);
                }
                // The letter fills, the picture closes, and the installed app opens the same one where this stood.
                if let Some(at) = self.met {
                    if now - at > 1.5 {
                        start.sky.lock().unwrap().leave();
                    }
                    if now - at > 2.4 && !tray::QUIT.load(Ordering::Relaxed) {
                        let r = ctx.input(|i| i.viewport().outer_rect.zip(i.viewport().inner_rect)).filter(|_| !ctx.input(|i| i.viewport().maximized.unwrap_or(false)));
                        let z = ctx.zoom_factor();
                        let place = r.map_or(String::new(), |(o, i)| format!("{} {} {} {}", o.min.x * z, o.min.y * z, i.width() * z, i.height() * z));
                        match install::hand_over(&place) {
                            Ok(()) => tray::QUIT.store(true, Ordering::Relaxed),
                            Err(e) => {
                                start.sky.lock().unwrap().open();
                                (self.met, self.busy, self.error) = (None, false, e);
                            }
                        }
                    }
                }
            }
            Step::Omp => {
                let o = OMP.lock().unwrap();
                fill = match &o.is {
                    Is::Here(_) => 1.0,
                    Is::Getting if o.size > 0 => (o.done as f32 / o.size as f32).min(0.97),
                    _ => 0.0,
                };
                drop(o);
                if is == Is::Getting {
                    // The lake shows the ways of working while you wait.
                    mode = MODES[self.tale(now)][0];
                }
                if matches!(is, Is::Here(_)) {
                    let at = *self.met.get_or_insert_with(|| {
                        // Only now is there an omp that can say what it knows.
                        kit.hand.run(kit.hand.clone().hello());
                        now
                    });
                    if now - at > 1.8 {
                        self.go(if d.prefs.ready { Step::Done } else { Step::Model }, now);
                    }
                }
            }
            Step::Model => {
                (mode, glow) = ("plan", 0.35);
                if !d.models.is_empty() && self.met.is_none() {
                    // It was there before: nothing to look at.
                    self.met = Some(if age < 0.8 { now - 9.0 } else { now });
                }
                if self.met.is_some_and(|at| now - at > 1.8) {
                    self.leave_providers(kit, d);
                    self.go(Step::Phone, now);
                }
            }
            Step::Phone => {
                self.done();
                (mode, glow) = ("goal", 0.8);
            }
            Step::Done => glow = 1.0,
            Step::Bye => {
                fill = if self.busy { 0.0 } else { 1.0 };
                if self.done() {
                    self.go(Step::Gone, now);
                }
            }
            Step::Gone => (fill, glow) = (0.0, 0.0),
        }

        // the lake
        let speed = if self.step == Step::App { 1.3 } else { 0.7 };
        let dt = ui.input(|i| i.unstable_dt).min(0.06);
        self.level = if kit.moving { self.level + (fill - self.level).clamp(-dt * speed, dt * speed) } else { fill };
        let w = (window.width() - 64.0).min(600.0);
        let foot = window.max.y - 78.0;
        let name = "setup";
        let tall = kit.kept.tall.get(name).map_or(190.0, |t| t.1);
        let top = foot - tall;
        let desk = Rect::from_min_max(pos2(window.center().x - w / 2.0, top - 62.0), pos2(window.center().x + w / 2.0, foot));
        let moon = (window.height() * 0.27).clamp(120.0, 250.0).min((desk.min.y - 92.0 - 24.0).max(40.0));
        // The start screen goes on from the same places.
        let moon = ctx.animate_value_with_time(Id::unique("letter"), moon, if kit.moving { 0.45 } else { 0.0 });
        ctx.animate_value_with_time(Id::unique("side"), 0.0, 0.0);
        let letter = Rect::from_center_size(pos2(window.center().x, 92.0 + moon / 2.0), vec2(520.0, moon));
        {
            let mut sky = start.sky.lock().unwrap();
            sky.level = self.level;
            let pointer = ui.input(|i| i.pointer.latest_pos());
            let dt = if kit.moving { dt } else if sky.fresh() { 1.0 } else { 0.0 };
            sky.step(dt, &sky::Scene { window, side: 0.0, letter, desk, mode, switches: &[], glow, pointer });
            if kit.moving && let Some(p) = pointer && ui.input(|i| i.pointer.primary_pressed()) && !desk.contains(p) && p.y > 44.0 && p.y < foot {
                sky.press(p);
            }
        }
        if !start.sky.lock().unwrap().gone() {
            sky::show(ui, &start.sky, window);
        }

        let size = OMP.lock().unwrap().size;
        let old = self.old.clone();
        let open = if matches!(self.step, Step::App | Step::Bye) && tray::running() { " The omp desk that is open will be closed." } else { "" };
        let (title, text): (&str, String) = match self.step {
            Step::App if self.met.is_some() => ("there we go", "Opening omp desk from its new place.".into()),
            Step::App if self.busy => ("moving in", "One moment.".into()),
            Step::App => match &old {
                Some(v) if v == VERSION => ("it lives here already", format!("omp desk {VERSION} is installed on this computer.")),
                Some(v) if !v.is_empty() => ("a newer one", format!("{VERSION} takes the place of {v}. Your sessions and settings stay.{open}")),
                _ => ("make yourself at home", format!("omp desk goes into your own folder. No administrator, nothing else on board.{open}")),
            },
            Step::Omp => match &is {
                Is::Looking => ("looking for omp", "The agent that does the work.".into()),
                Is::Here(v) => ("omp is here", format!("Version {v}, and it answers.")),
                Is::Missing => ("first, omp itself", format!("The agent that does the work.{} It comes signed from its makers and works in your terminal too.", if size > 0 { format!(" {} MB.", (size + 500_000) / 1_000_000) } else { String::new() })),
                Is::Getting => ("omp is on its way", String::new()),
                Is::Failed(e) => ("that did not work", e.clone()),
            },
            Step::Model if self.met.is_some() => ("good choice", format!("{} models are ready.", d.models.len())),
            Step::Model => ("who does the thinking?", "Sign in where you have an account, or add a key. Both go straight to omp.".into()),
            Step::Phone => ("take it with you?", "The same sessions on your phone, connected to this computer.".into()),
            Step::Done => ("all yours", String::new()),
            Step::Bye => ("leaving already?", format!("Only the app goes. omp, your sessions and your settings stay.{open}")),
            Step::Gone => ("until next time", "omp desk is gone. omp still works in your terminal.".into()),
        };
        if self.title != title {
            // Something was done: it makes a ring in the water.
            if !self.title.is_empty() && kit.moving {
                start.sky.lock().unwrap().press(pos2(letter.center().x, letter.max.y + moon * 0.5));
            }
            (self.title, self.titled) = (title.into(), now);
        }
        let k = 40.0f32.min(40.0 * w / art::lettering_width(title, 40.0));
        let closing = self.step == Step::App && self.met.is_some_and(|at| now - at > 1.5);
        let come = if !kit.moving { 1.0 } else if closing { (1.0 - (now - self.met.unwrap_or(now) - 1.5) / 0.5).clamp(0.0, 1.0) as f32 } else { ((now - self.titled - 0.25) / 0.4).clamp(0.0, 1.0) as f32 };
        let head = if closing { look.fg.gamma_multiply(come) } else { look.fg };
        art::lettering(ui.painter(), pos2(window.center().x - art::lettering_width(title, k) / 2.0, top - 54.0), title, k, head, if kit.moving { (now - self.titled) as f32 } else { 9.0 });

        let mut c = ui.new_child(UiBuilder::new().id_salt(("setup", self.step as u8)).max_rect(Rect::from_min_size(pos2(desk.min.x, top), vec2(w, 2000.0))));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        c.set_opacity(come);
        if !text.is_empty() {
            let bad = self.step == Step::Omp && matches!(is, Is::Failed(_));
            centre(&mut c, &text, 14.0, if bad { look.bad } else { look.ink2 }, w.min(480.0));
        }
        if !self.error.is_empty() {
            c.add_space(6.0);
            centre(&mut c, &self.error.clone(), 14.0, look.bad, w.min(480.0));
        }
        // Enter does what the main button does, unless something else has the keys.
        let enter = come > 0.9 && ctx.memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(Key::Enter));
        let mut over = false;
        match self.step {
            Step::App => self.app(&mut c, kit, d, w, enter),
            Step::Omp => self.omp(&mut c, kit, &is, w, enter),
            Step::Model if self.met.is_none() => self.model(&mut c, kit, d, w, (window.height() - 92.0 - 48.0 - 62.0 - 78.0 - 100.0).clamp(158.0, 380.0)),
            Step::Phone => self.phone(&mut c, kit, w, enter),
            Step::Done => {
                d.prefs.ready = true;
                over = age > 1.7;
            }
            Step::Bye if !self.busy => {
                c.add_space(20.0);
                let (a, b) = pair(&mut c, kit, w, "Remove", "Keep it");
                if a.clicked() {
                    self.begin(&ctx, install::remove);
                }
                if b.clicked() || enter {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Step::Gone => {
                c.add_space(20.0);
                if main(&mut c, kit, w, "Close").clicked() || enter {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            _ => {}
        }
        let used = c.min_rect().max.y - top;
        if (used - tall).abs() > 0.5 {
            // It takes its new height at a walk, so nothing jumps.
            let to = if kit.moving && kit.kept.tall.contains_key(name) { tall + (used - tall) * 0.3 } else { used };
            kit.kept.tall.insert(name.into(), (0, if (to - used).abs() < 1.0 { used } else { to }));
        }

        ui.painter().text(pos2(22.0, 22.0), Align2::LEFT_CENTER, format!("omp desk {VERSION}"), sans(12.6), look.ink3);
        if !matches!(self.step, Step::Bye | Step::Gone) {
            self.path(ui, kit, window, d.prefs.ready && self.step == Step::Omp);
        }
        if over {
            start.sky.lock().unwrap().level = 1.0;
        }
        over
    }

    /// The four steps as moons over the lower edge: new, waxing, full.
    fn path(&self, ui: &Ui, kit: &Kit, window: Rect, short: bool) {
        let look = kit.look;
        if short {
            return;
        }
        let at = match self.step { Step::App => 0, Step::Omp => 1, Step::Model => 2, Step::Phone => 3, _ => 4 };
        let (gap, y) = (112.0f32.min((window.width() - 80.0) / 4.0), window.max.y - 47.0);
        let x = window.center().x - gap * 1.5;
        for (i, name) in NAMES.iter().enumerate() {
            let q = pos2(x + i as f32 * gap, y);
            let k = if i < at || (i == at && self.met.is_some()) { 1.0 } else if i > at { 0.0 } else if i < 2 { self.level * 0.9 + 0.08 } else { 0.5 };
            let k = ui.ctx().animate_value_with_time(Id::unique(("moon", i)), k, if kit.moving { 0.6 } else { 0.0 });
            art::moon(ui.painter(), q, 22.0, k, blend(look.bg, look.fg, 0.3), if i == at { look.accent } else { look.fg });
            ui.painter().text(q + vec2(0.0, 25.0), Align2::CENTER_CENTER, name, sans(12.6), if i == at { look.fg } else { look.ink3 });
            if i > 0 {
                for n in 1..8 {
                    let p = q - vec2(gap * n as f32 / 8.0, 0.0);
                    if (p.x - q.x).abs() > 17.0 && (p.x - q.x + gap).abs() > 17.0 {
                        ui.painter().circle_filled(p, 1.2, if i <= at { look.ink2 } else { look.hair });
                    }
                }
            }
        }
    }
    fn tale(&self, now: f64) -> usize {
        ((now - self.since) / 9.0) as usize % MODES.len()
    }

    fn app(&mut self, ui: &mut Ui, kit: &mut Kit, d: &mut Desk, w: f32, enter: bool) {
        if self.busy || self.met.is_some() {
            ui.allocate_space(vec2(w, 100.0));
            return;
        }
        let same = self.old.as_deref() == Some(VERSION);
        ui.add_space(14.0);
        if !same {
            let names = ["On the desktop", "Start with Windows"];
            let widths = names.map(|n| wide(ui.painter(), n, mid(14.0)) + 44.0);
            let (_, r) = ui.allocate_space(vec2(w, 40.0));
            let mut x = r.center().x - (widths[0] + widths[1] + 8.0) / 2.0;
            for (i, on) in [&mut self.desktop, &mut self.auto].into_iter().enumerate() {
                let r = Rect::from_min_size(pos2(x, r.min.y), vec2(widths[i], 40.0));
                let hit = press(ui, r, names[i], names[i]);
                lamp(ui, kit, r, &hit, names[i], *on);
                *on ^= hit.clicked();
                x += widths[i] + 8.0;
            }
            ui.add_space(14.0);
        }
        let go = main(ui, kit, w, if same { "Open omp desk" } else if self.old.is_some() { "Update" } else { "Install" }).clicked();
        if go || enter {
            if same {
                self.met = Some(kit.now);
            } else {
                let (desktop, auto) = (self.desktop, self.auto);
                self.begin(ui.ctx(), move || install::put(desktop, auto));
            }
            return;
        }
        if under(ui, kit, w, "Run it from here instead") {
            d.prefs.here = me();
            self.go(Step::Omp, kit.now);
        }
    }

    fn omp(&mut self, ui: &mut Ui, kit: &mut Kit, is: &Is, w: f32, enter: bool) {
        let look = kit.look;
        let ctx = ui.ctx().clone();
        match is {
            Is::Missing | Is::Failed(_) => {
                ui.add_space(20.0);
                let failed = *is != Is::Missing;
                if main(ui, kit, w, if failed { "Try again" } else { "Install omp" }).clicked() || enter {
                    self.since = kit.now;
                    install::get(move || ctx.request_repaint());
                }
                if under(ui, kit, w, if failed { "Copy the command for a terminal" } else { "I have it already, look again" }) {
                    if failed {
                        kit.kept.clip = Some(install::COMMAND.into());
                        kit.later(|_, d, _| d.toast("Copied. Paste it into PowerShell, then start omp desk again.", crate::convo::Level::Info));
                    } else {
                        let ctx = ui.ctx().clone();
                        OMP.lock().unwrap().is = Is::Looking;
                        install::look(move || ctx.request_repaint());
                    }
                }
            }
            Is::Getting => {
                let (done, size) = { let o = OMP.lock().unwrap(); (o.done, o.size) };
                let mb = |n: u64| (n + 500_000) / 1_000_000;
                let past = kit.now - self.since;
                let text = if done == 0 {
                    "Asking for the newest one".into()
                } else if size > 0 && done >= size {
                    "Checking its signature".into()
                } else {
                    let left = (size.saturating_sub(done)) as f64 * past / done as f64;
                    let left = if past < 4.0 || size == 0 { String::new() } else if left < 60.0 { ", less than a minute".into() } else { format!(", about {} min", (left / 60.0).ceil()) };
                    if size > 0 { format!("{} of {} MB{left}", mb(done), mb(size)) } else { format!("{} MB", mb(done)) }
                };
                centre(ui, &text, 14.0, look.ink2, w);
                ui.add_space(18.0);
                // One way of working after the other, with the lake as its picture.
                let i = self.tale(kit.now);
                let k = ((past % 9.0).min(9.0 - past % 9.0) / 0.5).clamp(0.0, 1.0) as f32;
                let (_, r) = ui.allocate_space(vec2(w, 52.0));
                let mut p = ui.painter().clone();
                p.multiply_opacity(if kit.moving { k } else { 1.0 });
                p.text(r.center_top() + vec2(0.0, 12.0), Align2::CENTER_CENTER, MODES[i][1], mid(14.0), look.accent_text);
                p.text(r.center_top() + vec2(0.0, 36.0), Align2::CENTER_CENTER, MODES[i][2], sans(14.0), look.ink2);
                if under(ui, kit, w, "Stop") {
                    install::stop();
                }
            }
            _ => drop(ui.allocate_space(vec2(w, 60.0))),
        }
    }

    fn model(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, w: f32, most: f32) {
        ui.add_space(16.0);
        let top = ui.cursor().min;
        let known = kit.kept.tall.get("setup model").map_or(200.0, |t| t.1);
        let mut c = ui.new_child(UiBuilder::new().id_salt("model").max_rect(Rect::from_min_size(top, vec2(w, known.min(most)))));
        c.set_clip_rect(Rect::from_min_size(top - vec2(4.0, 0.0), vec2(w + 8.0, known.min(most))));
        let all = ScrollArea::vertical().id_salt("model").auto_shrink(false).show(&mut c, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let from = ui.cursor().min.y;
            // Room for the bar when it does not all fit.
            crate::providers::first(ui, kit, d, &mut self.providers, if known > most { w - 12.0 } else { w });
            ui.min_rect().max.y - from
        }).inner;
        kit.kept.tall.insert("setup model".into(), (0, all));
        ui.allocate_space(vec2(w, known.min(most)));
        if under(ui, kit, w, "Later, in the settings") {
            self.leave_providers(kit, d);
            self.go(Step::Phone, kit.now);
        }
    }
    /// The omp that providers sign in with is not needed any more.
    fn leave_providers(&mut self, kit: &Kit, d: &Desk) {
        if d.view(SERVICE).is_some() {
            let h = kit.hand.clone();
            kit.hand.run(async move { h.close_view(SERVICE).await });
        }
    }

    fn phone(&mut self, ui: &mut Ui, kit: &mut Kit, w: f32, enter: bool) {
        let look = kit.look;
        let info = kit.get("remote", json!({}), 2).and_then(Result::ok).unwrap_or_default();
        ui.add_space(20.0);
        if info["on"] == true && !self.asked {
            // It was on before.
            self.go(Step::Done, kit.now);
            return;
        }
        if info["on"] != true {
            let (a, b) = pair(ui, kit, w, "Connect a phone", "Not now");
            if a.clicked() {
                self.asked = true;
                let h = kit.hand.clone();
                let work = self.work.clone();
                pages::put(kit, "remote {}", async move {
                    match h.ask("remote", json!({ "on": true })).await {
                        Err(e) => {
                            *work.lock().unwrap() = Some(Err(e));
                            Ok(json!({}))
                        }
                        r => r,
                    }
                });
            }
            if b.clicked() || enter {
                self.go(Step::Done, kit.now);
            }
            return;
        }
        let names = ["Get the app", "Connect it"];
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        if let Some(i) = pick(ui, kit, pos2(r.center().x + pick_width(ui.painter(), &names) / 2.0, r.center().y), "What the code is for", &names, Some(self.code)) {
            self.code = i;
        }
        ui.add_space(14.0);
        let link = &info["links"][0];
        let (_, r) = ui.allocate_space(vec2(w, 176.0));
        let side = Rect::from_min_size(pos2(r.center().x - 220.0f32.min(w / 2.0), r.min.y), Vec2::splat(176.0));
        pages::qr(ui.painter(), side, if self.code == 0 { &self.apk } else { link });
        let phone = info["phones"].as_array().into_iter().flatten().find(|p| p["on"] == true).and_then(|p| p["name"].as_str());
        let says = match (self.code, phone) {
            (_, Some(p)) => format!("{p} is connected."),
            (0, _) => "Scan it with your phone’s camera and install the app. Android asks whether you trust it.".into(),
            _ => "Now scan this one in the app. Both have to be in the same Wi-Fi; an address for everywhere goes into the Phone window later.".into(),
        };
        let more = if self.code == 1 && phone.is_none() { "Whoever has this code can run commands here." } else { "" };
        let tw = r.max.x - side.max.x - 24.0;
        let a = ui.painter().layout_job(say(&says, sans(14.0), 21.0, look.fg, tw.min(240.0)));
        let b = ui.painter().layout_job(say(more, sans(12.6), 18.0, look.ink3, tw.min(240.0)));
        let y = r.center().y - (a.size().y + b.size().y + 8.0) / 2.0;
        let h = a.size().y;
        ui.painter().galley(pos2(side.max.x + 24.0, y), a, look.fg);
        ui.painter().galley(pos2(side.max.x + 24.0, y + h + 8.0), b, look.ink3);
        ui.add_space(16.0);
        if main(ui, kit, w, if phone.is_some() || self.code == 1 { "Done" } else { "Next" }).clicked() || enter {
            if phone.is_some() || self.code == 1 { self.go(Step::Done, kit.now) } else { self.code = 1 }
        }
    }
}

/// Words in the middle of the column.
fn centre(ui: &mut Ui, text: &str, size: f32, ink: Color32, w: f32) {
    let full = ui.available_width();
    let lay = |w: f32| {
        let mut job = say(text, sans(size), size * 1.5, ink, w);
        job.halign = Align::Center;
        ui.painter().layout_job(job)
    };
    // As narrow as it can be without another line, so no word stands alone.
    let lines = lay(w).rows.len();
    let g = (1..24).map(|i| lay(w * (1.0 - i as f32 * 0.025))).take_while(|g| g.rows.len() == lines).last().unwrap_or_else(|| lay(w));
    let (_, r) = ui.allocate_space(vec2(full, g.size().y));
    ui.painter().galley(r.center_top(), g, ink);
}
fn large(ui: &Ui, kit: &Kit, r: Rect, text: &str, first: bool) -> Response {
    let look = kit.look;
    let hit = press(ui, r, text, text);
    let fill = if first { look.accent } else { look.lift2 };
    ui.painter().rect_filled(r, 16.0, if hit.hovered() || hit.has_focus() { blend(fill, look.fg, 0.14) } else { fill });
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, mid(15.0), if first { look.on_accent } else { look.fg });
    hit
}
fn main(ui: &mut Ui, kit: &Kit, w: f32, text: &str) -> Response {
    let (_, r) = ui.allocate_space(vec2(w, 46.0));
    large(ui, kit, Rect::from_center_size(r.center(), vec2((wide(ui.painter(), text, mid(15.0)) + 56.0).max(150.0), 46.0)), text, true)
}
fn pair(ui: &mut Ui, kit: &Kit, w: f32, a: &str, b: &str) -> (Response, Response) {
    let (_, r) = ui.allocate_space(vec2(w, 46.0));
    let [wa, wb] = [a, b].map(|t| (wide(ui.painter(), t, mid(15.0)) + 56.0).max(130.0));
    let x = r.center().x - (wa + wb + 10.0) / 2.0;
    (large(ui, kit, Rect::from_min_size(pos2(x, r.min.y), vec2(wa, 46.0)), a, true), large(ui, kit, Rect::from_min_size(pos2(x + wa + 10.0, r.min.y), vec2(wb, 46.0)), b, false))
}
/// The quiet way out below the main one.
fn under(ui: &mut Ui, kit: &Kit, w: f32, text: &str) -> bool {
    ui.add_space(8.0);
    let (_, r) = ui.allocate_space(vec2(w, 32.0));
    let tw = wide(ui.painter(), text, sans(14.0));
    link(ui, kit, r.center() - vec2(tw / 2.0, 0.0), text, kit.look.ink3).clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn begins_where_something_is_missing() {
        // A test build is never the installed app.
        assert_eq!(due(&Prefs::default()), Some(Step::App));
        let here = Prefs { here: me(), ..Prefs::default() };
        assert_eq!(due(&here), Some(Step::Omp));
        let ready = Prefs { ready: true, ..here };
        assert_eq!(due(&ready), crate::host::omp_at().is_none().then_some(Step::Omp));
    }
}
