//! omp desk without a web view: the window, and what holds its screens together.
#![windows_subsystem = "windows"]
mod art;
mod attach;
mod bench;
mod beside;
mod card;
mod chat;
mod composer;
mod convo;
mod cross;
mod desk;
#[cfg(debug_assertions)]
mod drive;
mod fonts;
mod form;
mod glide;
mod guide;
#[cfg(windows)]
mod hold;
mod html;
#[cfg(windows)]
mod install;
mod land;
mod logs;
mod map;
mod md;
mod pages;
mod pen;
mod pics;
mod plugs;
mod prefs;
mod providers;
mod read;
mod role;
mod sample;
mod settings;
#[cfg(windows)]
mod setup;
mod shell;
#[path = "../../src-tauri/src/shop.rs"]
mod shop;
mod side;
mod spot;
mod start;
mod theme;
#[cfg(windows)]
mod tray;
mod update;
mod views;
mod vim;
mod well;
// The engine both apps share.
#[path = "../../src-tauri/src/agents.rs"]
mod agents;
#[path = "../../src-tauri/src/host.rs"]
mod host;
#[path = "../../src-tauri/src/link.rs"]
mod link;
#[path = "../../src-tauri/src/log.rs"]
mod log;
#[path = "../../src-tauri/src/notes.rs"]
mod notes;
#[path = "../../src-tauri/src/open.rs"]
mod open;
#[path = "../../src-tauri/src/page.rs"]
mod page;
#[path = "../../src-tauri/src/plugins.rs"]
mod plugins;
#[path = "../../src-tauri/src/release.rs"]
mod release;
#[path = "../../src-tauri/src/services.rs"]
mod services;
#[path = "../../src-tauri/src/sessions.rs"]
#[allow(dead_code)]
mod sessions;
mod sky;

use convo::Level;
use desk::{Desk, Hand, Join, View};
use eframe::egui::*;
use pen::*;
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

struct App {
    hand: Hand,
    app: shell::App,
    kept: Kept,
    look: theme::Look,
    /// What the look was made from.
    of: (String, String, usize),
    start: start::Start,
    bag: start::Bag,
    side: side::Side,
    talk: Talk,
    /// Two conversations side by side, by their views; the second has a box and a place of its own.
    split: Option<[String; 2]>,
    other: Talk,
    cross: cross::Cross,
    /// The session that came to an end last, and until when that is news.
    ended: (String, f64),
    /// How wide the sidebar is just now.
    wide: f32,
    providers: bool,
    settings: settings::Settings,
    themes: settings::Themes,
    sheets: pages::Sheets,
    glide: glide::Glide,
    plugs: plugs::Plugs,
    bench: bench::Bench,
    map: map::Map,
    letters: (String, String),
    /// Shown in place of the conversation or the start screen; empty for neither.
    page: &'static str,
    home: bool,
    saved: prefs::Prefs,
    changed: Option<Instant>,
    #[cfg(debug_assertions)]
    drive: Option<drive::Drive>,
    /// The first steps, or the last one.
    setup: Option<setup::Setup>,
    /// Only the setup so far: another omp desk may be running beside it.
    /// Whether the window was measured against the screen.
    fits: bool,
    guest: bool,
}

/// What one conversation on screen keeps for itself.
#[derive(Default)]
struct Talk {
    composer: composer::Composer,
    scroll: chat::Scroll,
    drum: chat::Drum,
    stage: chat::Stage,
}

fn rgb(c: Color32) -> [f32; 3] {
    [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0)
}

impl App {
    fn new(cc: &eframe::CreationContext, rt: &tokio::runtime::Runtime, step: Option<setup::Step>) -> Self {
        let app = shell::App::default();
        let host = rt.block_on(host::Host::start(app.clone()));
        let prefs = prefs::Prefs::load();
        let ctx = cc.egui_ctx.clone();
        let hand = Hand::new(host, rt.handle().clone(), prefs.clone(), move || ctx.request_repaint_after(Duration::from_millis(30)));
        hold::start(cc);
        // The window that puts the app in or takes it out must not be taken for the app.
        let guest = matches!(step, Some(setup::Step::App | setup::Step::Bye));
        if !guest {
            hand.with(|d| begin(&cc.egui_ctx, d, &app));
        }
        if step.is_none() {
            let _in = rt.enter();
            let (shown, working) = hand.host.carry_on();
            hand.with(|d| {
                if let Some((cwd, path, tab)) = shown {
                    hand.open_session(d, Some(&path), &cwd, tab.as_deref());
                }
                if working > 0 {
                    d.toast(if working == 1 { "omp goes on where it was cut off.".into() } else { format!("omp goes on in {working} sessions.") }, Level::Info);
                }
            });
        }
        let look = theme::look(&prefs.theme, &prefs.accent, &[]);
        dress(&cc.egui_ctx, &look);
        fonts::set(&cc.egui_ctx, &prefs.sans, &prefs.mono);
        let mut start = start::Start::new([look.fg, look.accent, look.peak].map(rgb));
        start.text = pics::strip(prefs.drafts.get("").map_or("", String::as_str), 0);
        let picked: std::sync::Arc<std::sync::Mutex<String>> = std::sync::Arc::default();
        cc.egui_ctx.add_plugin(Picks(picked.clone()));
        Self {
            glide: Default::default(),
            hand, app, kept: Kept { picked, panel: Some(prefs.drawer.as_str()).filter(|p| !p.is_empty()).map(plugs::known), ..Kept::default() }, settings: Default::default(), themes: Default::default(), sheets: Default::default(), plugs: Default::default(), bench: Default::default(), map: Default::default(), letters: (prefs.sans.clone(), prefs.mono.clone()), of: (prefs.theme.clone(), prefs.accent.clone(), 0), look, start, bag: Default::default(), side: Default::default(), talk: Default::default(),
            split: None, other: Default::default(), cross: Default::default(), ended: Default::default(), wide: 0.0, providers: false, page: "", home: true, saved: prefs, changed: None,
            #[cfg(debug_assertions)]
            drive: drive::Drive::new(),
            setup: step.map(|s| setup::Setup::new(s, &cc.egui_ctx)),
            guest,
            fits: false,
        }
    }
    /// Everything the app can do by a key or from the palette.
    fn act(&mut self, ctx: &Context, d: &mut Desk, id: &'static str) {
        let hand = self.hand.clone();
        let at = d.current.clone();
        let run = |kind: &'static str| composer::command(&hand, &at, kind, serde_json::json!({}));
        let mut page = |p: &'static str| self.page = if self.page == p { "" } else { p };
        match id {
            "palette" | "sessions" | "modes" | "usage" | "phone" | "compact" => self.kept.sheet = Some(id),
            "new" => self.kept.sheet = Some("folder"),
            "later" => self.kept.sheet = Some("schedule"),
            "talk" => beside::talk(&hand, d, &at),
            "tan" => self.kept.sheet = Some("tan"),
            "map" | "settings" | "themes" | "plugins" => page(id),
            "skills" => {
                self.kept.shelf = "skills";
                self.page = "plugins";
            }
            "install" => {
                self.go_home(ctx, d);
                self.home = true;
                self.start.sky.lock().unwrap().open();
                self.setup = Some(setup::Setup::new(setup::Step::App, ctx));
            }
            "updates" => {
                self.settings.place = "updates".into();
                self.page = "settings";
            }
            "logs" => {
                self.settings.place = "logs".into();
                self.page = "settings";
            }
            "providers" => {
                self.settings.place = "providers".into();
                self.page = "settings";
            }
            "home" => self.go_home(ctx, d),
            "model" => (self.page, self.talk.composer.tab) = ("", Some("model")),
            "thinking" => run("cycle_thinking_level"),
            "sidebar" => d.prefs.sidebar = !d.prefs.sidebar,
            "todos" | "agents" | "changes" | "files" | "tree" | "aside" | "info" => {
                self.page = "";
                self.kept.panel = if self.kept.panel == Some(id) { None } else { Some(id) };
            }
            "next" | "previous" => {
                let all: Vec<&str> = d.views.iter().map(|v| v.id.as_str()).filter(|v| *v != desk::SERVICE).collect();
                if !all.is_empty() {
                    let now = all.iter().position(|v| *v == at);
                    let to = match now { Some(i) if id == "next" => (i + 1) % all.len(), Some(i) => (i + all.len() - 1) % all.len(), None => 0 };
                    d.current = all[to].to_string();
                    self.page = "";
                }
            }
            "close" => hand.run({ let h = hand.clone(); async move { h.close_view(&at).await } }),
            "clear" => hand.run({ let h = hand.clone(); async move { h.command(&at, "clear_context", serde_json::json!({})).await?; h.reload(&at).await } }),
            "retry" => hand.run({ let h = hand.clone(); async move { h.ensure(&at).await?; h.rpc(&at, "resume", serde_json::json!({})).await } }),
            "pause" => hand.run({ let h = hand.clone(); async move { h.quietly(&at, "/pause").await } }),
            "restart" => hand.run({ let h = hand.clone(); async move { h.restart(&at).await } }),
            "terminal" => hand.run({ let h = hand.clone(); async move { h.hand_over(&at, "").await } }),
            "copy-file" => {
                self.kept.clip = d.now().and_then(|v| v.path.clone());
                d.toast("Copied", Level::Info);
            }
            "reload" => {
                let working = d.tabs.iter().filter(|t| t.busy && !t.service).count();
                let held = |i: usize, x: usize| i + x > 0;
                let mut lost = vec![];
                if working > 0 {
                    lost.push(format!("omp is working in {}. It stops for a moment and goes on where it was.", if working == 1 { "a session".into() } else { format!("{working} sessions") }));
                }
                let shown = |text: Option<&String>, n: usize| text.map_or(0, |t| pics::marks(t).iter().filter(|m| m.1 < n).count());
                if held(shown(Some(&self.start.text), self.start.images.len()), self.start.extras.len()) || d.views.iter().any(|v| held(shown(self.kept.drafts.get(&v.id), v.images.len()), v.extras.len())) {
                    lost.push("What you attached to a message you have not sent is let go.".into());
                }
                if self.settings.guide.unsaved() {
                    lost.push("A file you changed in the instructions is not saved yet.".into());
                }
                if self.kept.role.as_ref().is_some_and(role::Draft::unsaved) {
                    lost.push("An agent you are writing is not saved yet.".into());
                }
                if lost.is_empty() {
                    return self.act(ctx, d, "reload now");
                }
                (self.kept.losing, self.kept.sheet) = (lost.join(" "), Some("reload"));
            }
            "reload now" => {
                if let Err(e) = update::reload(ctx) {
                    d.toast(format!("The app could not be started again: {e}"), Level::Error);
                }
            }
            "bigger" => d.prefs.size = (d.prefs.size + 1.0).min(20.0),
            "smaller" => d.prefs.size = (d.prefs.size - 1.0).max(11.0),
            _ => {}
        }
    }
    /// The window while the first steps are on. True once they are over.
    fn set_up(&mut self, ui: &mut Ui, s: &mut setup::Setup, d: &mut Desk, now: f64, front: bool, held: bool) -> bool {
        let ctx = ui.ctx().clone();
        let window = ctx.content_rect();
        ui.painter().rect_filled(window, 0.0, self.look.bg);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        hold::strip(ui, window, self.kept.menu.is_some());
        let (hand, look) = (self.hand.clone(), self.look.clone());
        let mut kit = Kit { look: &look, now, moving: !held && d.prefs.moving(), hand: &hand, kept: &mut self.kept, later: vec![], alive: true };
        let over = s.show(ui, &mut kit, d, &mut self.start, window);
        toasts(ui, &mut kit, d, window);
        menus(ui, &mut kit, window);
        frame(ui, &kit, window);
        for f in kit.later {
            f(&hand, d, &mut self.kept);
        }
        // It runs from where it is after all.
        if self.guest && s.step == setup::Step::Omp {
            self.guest = false;
            if tray::first() {
                *CRASH.lock().unwrap() = log::start("omp desk");
                begin(&ctx, d, &self.app);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if let Some(t) = self.kept.clip.take() {
            ctx.copy_text(t);
        }
        if !held {
            ctx.request_repaint_after(Duration::from_millis(if front { 18 } else { 60 }));
        }
        if over {
            self.start.since = now;
        }
        over
    }
    fn go_home(&mut self, ctx: &Context, d: &mut Desk) {
        if self.page.is_empty() && d.now().is_some() && d.prefs.moving() {
            let window = ctx.content_rect();
            let (tall, side) = ((window.height() * 0.27).clamp(120.0, 250.0), self.wide);
            let now = ctx.input(|i| i.time);
            self.cross.start(ctx, window.with_min_x(side), Rect::from_center_size(pos2((side + window.width()) / 2.0, 92.0 + tall / 2.0), vec2(520.0, tall)), self.talk.composer.at.map_or(Rect::NOTHING, |r| Rect::from_min_max(r.min - vec2(20.0, 44.0), window.max)), now);
            (self.start.hold, self.start.from) = (now + cross::LAKE, self.talk.composer.at);
        }
        self.page = "";
        self.split = None;
        d.current.clear();
    }
}
/// The parts of egui's own style that show.
fn dress(ctx: &Context, look: &theme::Look) {
    ctx.set_theme(if look.light { Theme::Light } else { Theme::Dark });
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = look.bg;
        v.override_text_color = Some(look.fg);
        v.weak_text_color = Some(look.ink3);
        v.selection.bg_fill = look.accent.gamma_multiply(0.45);
        v.selection.stroke = Stroke::new(1.0, look.fg);
        v.text_cursor.stroke = Stroke::new(1.5, look.fg);
        v.window_fill = look.lift2;
        v.window_stroke = Stroke::NONE;
        v.menu_corner_radius = CornerRadius::same(10);
        v.popup_shadow = Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(90) };
        v.extreme_bg_color = Color32::TRANSPARENT;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.bg_fill = look.ink3.gamma_multiply(0.5);
            w.fg_stroke.color = look.ink3.gamma_multiply(0.6);
        }
        s.spacing.item_spacing = Vec2::ZERO;
        s.spacing.scroll = style::ScrollStyle { bar_width: 7.0, floating_width: 4.0, bar_outer_margin: 4.0, active_background_opacity: 0.0, interact_background_opacity: 0.0, active_handle_opacity: 0.45, interact_handle_opacity: 0.9, ..style::ScrollStyle::floating() };
        s.interaction.tooltip_delay = 0.35;
    });
}

impl eframe::App for App {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        self.look.bg.to_normalized_gamma_f32()
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        let now = self.hand.desk.lock().unwrap().prefs.clone();
        if now != self.saved {
            let _ = now.save();
        }
        let front = self.hand.desk.lock().unwrap().now().filter(|_| !self.home).and_then(|v| Some((v.cwd.clone(), v.path.clone()?)));
        // The setup's window must not throw away what the app it replaces has just written down.
        if !self.guest {
            let back = tray::BACK.load(Ordering::Relaxed);
            self.hand.host.leave(back, front);
            log::end(if back { "omp desk was started again" } else { "omp desk was quit" });
        }
        install::stop();
        if self.setup.as_ref().is_some_and(|s| s.step == setup::Step::Gone) {
            install::last();
        }
    }

    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        #[cfg(debug_assertions)]
        if let Some(d) = &mut self.drive {
            d.feed(ctx, raw, &self.hand);
        }
        aside(raw, &mut self.kept, self.page == "map");
        self.glide.feed(raw, self.saved.moving());
    }
    /// Runs even while the window is hidden or minimised.
    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        let (front, closing) = ctx.input(|i| (i.raw.focused && i.viewport().visible() != Some(false), i.viewport().close_requested()));
        self.app.front.store(front, Ordering::Relaxed);
        // On a small or much enlarged screen the usual size would hang over its edges.
        if !self.fits && ctx.cumulative_frame_nr() > 2 && let Some((all, now)) = ctx.input(|i| i.viewport().monitor_size.zip(i.viewport().inner_rect)) {
            self.fits = true;
            // The taskbar takes about 48.
            if all.x > 1.0 && (now.width() > all.x || now.height() > all.y - 48.0) {
                let size = (vec2(all.x, all.y - 48.0) * 0.88).max(vec2(760.0, 520.0));
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(((vec2(all.x, all.y - 48.0) - size) / 2.0).max(Vec2::ZERO).to_pos2()));
                hold::full(true);
            }
        }
        #[cfg(windows)]
        {
            if tray::QUIT.load(Ordering::Relaxed) {
                if !closing {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            } else if closing && tray::up() && self.hand.host.should_stay() {
                // A phone or a running task still needs omp: only the window goes.
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else if tray::up() && tray::HIDE.swap(false, Ordering::Relaxed) {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            } else if tray::SHOW.swap(false, Ordering::Relaxed) {
                ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
        }
        #[cfg(not(windows))]
        let _ = closing;
    }
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Windows leaves a minimised window only a strip, in which nothing fits.
        if ui.max_rect().height() < 120.0 {
            return;
        }
        let (now, front) = ctx.input(|i| (i.time, i.focused));
        // Windows says when the screen is ready for the next picture. NVIDIA's own wait (`vsync`) now and then spins a whole processor core.
        // Not while Windows moves the window: it does that on this same thread, and every wait would be a step behind the hand.
        let held = hold::held();
        #[cfg(windows)]
        if !held {
            unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() };
        }
        if self.glide.runs() {
            ctx.request_repaint();
        }
        let state = self.hand.desk.clone();
        let mut d = state.lock().unwrap();
        // A message of Windows was pressed.
        let wanted = self.app.wanted.lock().unwrap().take();
        if wanted.as_deref() == Some("updates") {
            self.kept.act = Some("updates");
        }
        let fresh = update::UP.lock().unwrap().fresh.take();
        if let Some(v) = fresh.filter(|_| self.page != "settings") {
            d.toast(format!("omp desk {v} is here. Click to see what is new."), Level::Info);
            if let Some(t) = d.toasts.last_mut() {
                t.to = "updates";
                t.until += Duration::from_secs(8);
            }
        }
        if let Some(t) = wanted.and_then(|id| d.tabs.iter().find(|t| t.id == id).cloned()) {
            self.hand.open_session(&mut d, t.path.as_deref(), &t.cwd, Some(&t.id));
            self.kept.go = Some("");
        }
        *self.app.shows.lock().unwrap() = d.now().filter(|_| self.page.is_empty() && !self.home).and_then(|v| v.tab.clone());

        // the look follows its settings
        let name = if d.prefs.theme == "omp" { d.settings["theme.dark"]["value"].as_str().unwrap_or_default().to_string() } else { d.prefs.theme.clone() };
        let of = (name, d.prefs.accent.clone(), d.themes.len());
        if of != self.of {
            self.look = theme::look(&of.0, &of.1, &d.themes);
            self.of = of;
            dress(&ctx, &self.look);
            self.start.sky.lock().unwrap().colours = [self.look.fg, self.look.accent, self.look.peak].map(rgb);
        }
        if self.letters != (d.prefs.sans.clone(), d.prefs.mono.clone()) {
            self.letters = (d.prefs.sans.clone(), d.prefs.mono.clone());
            fonts::set(&ctx, &self.letters.0, &self.letters.1);
        }
        let zoom = (d.prefs.size / 14.0).clamp(0.7, 1.6);
        if (ctx.zoom_factor() - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(zoom);
        }
        if let Some(mut s) = self.setup.take() {
            if !self.set_up(ui, &mut s, &mut d, now, front, held) {
                self.setup = Some(s);
            }
            return;
        }
        if let Some((view, text, join)) = d.editor.take() {
            // Pictures that come back stand after those that are there, and keep to their marks.
            let mut pics = std::mem::take(&mut d.returned);
            let text = pics::strip(&text, pics.len());
            let had = d.view_mut(&view).map_or(vec![], |v| std::mem::take(&mut v.images));
            let t = self.kept.drafts.entry(view.clone()).or_default();
            let (now, mut all) = if matches!(join, Join::Replace) { (String::new(), had) } else { pics::settle(t, &had) };
            let text = pics::shift(&text, all.len());
            all.append(&mut pics);
            if let Some(v) = d.view_mut(&view) {
                v.images = all;
            }
            self.kept.placed.remove(&view);
            *t = now;
            *t = match join {
                Join::Replace => text,
                Join::Before => format!("{text}{t}").trim_end_matches('\n').into(),
                Join::After => format!("{t}{}{text}", if t.is_empty() || t.ends_with(char::is_whitespace) { "" } else { " " }),
            };
            self.kept.written = true;
        }

        let home = d.now().is_none();
        if home != self.home {
            self.home = home;
            let mut sky = self.start.sky.lock().unwrap();
            if home { sky.open() } else { sky.leave() }
            self.start.since = if now < self.start.hold { self.start.hold - cross::LAKE + cross::DESK } else { now };
        }
        let window = ctx.content_rect();
        ui.painter().rect_filled(window, 0.0, self.look.bg);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        hold::strip(ui, window, self.kept.menu.is_some());
        let moving = front && !held && d.prefs.moving();
        // An open dialog has the keys to itself.
        let front = front && self.kept.sheet.is_none() && self.kept.looking.is_none();
        let rail = !d.prefs.sidebar || window.width() < 900.0;
        let wide = ctx.animate_value_with_time(Id::unique("side"), if rail { 78.0 } else { d.prefs.sidebar_width.clamp(220.0, 420.0) }, if moving { 0.28 } else { 0.0 });
        self.wide = wide;
        let lake = self.page.is_empty() && self.start.ground(ui, &d, window, wide, now, moving, home);

        let hand = self.hand.clone();
        let look = self.look.clone();
        let mut kit = Kit { look: &look, now, moving, hand: &hand, kept: &mut self.kept, later: vec![], alive: lake && moving };
        let was = self.page;
        let seen = side::Seen { home, page: was };
        let known = self.side.done.clone();
        let go = side::side(ui, &mut kit, &d, &mut self.side, Rect::from_min_max(window.min, pos2(wide, window.max.y)), &seen);
        let stage = Rect::from_min_max(pos2(wide, 0.0), window.max);
        if !rail {
            bench::grip(ui, &mut kit, wide, window.y_range(), true, d.prefs.sidebar_width, Rangef::new(230.0, 420.0));
        }
        if self.page == "settings" {
            self.settings.page(ui, &mut kit, &d, stage);
        } else if self.page == "themes" {
            self.themes.page(ui, &mut kit, &d, &mut self.settings, stage);
        } else if self.page == "plugins" {
            self.plugs.page(ui, &mut kit, &d, stage);
        } else if !self.page.is_empty() {
            let keys = front && kit.kept.menu.is_none();
            if self.map.page(ui, &mut kit, &d, stage, keys, &self.side.done, &self.side.pointed, &self.side.find) {
                self.page = "";
            }
        } else if let Some(v) = d.now() {
            let area = beside(ui, &mut kit, &d, v, &mut self.bench, stage);
            let both = self.split.as_ref().filter(|s| s.contains(&v.id) && stage.width() > 800.0).and_then(|s| Some([d.view(&s[0])?, d.view(&s[1])?]));
            if let Some(both) = both {
                let half = (area.width() - 20.0) / 2.0;
                for (i, (v, talk)) in both.into_iter().zip([&mut self.talk, &mut self.other]).enumerate() {
                    let r = Rect::from_min_size(area.min + vec2(i as f32 * (half + 20.0), 0.0), vec2(half, area.height()));
                    let here = d.current == v.id;
                    // Whatever is pressed in one of them makes it the one in front.
                    if !here && ui.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|q| r.contains(q))) {
                        let id = v.id.clone();
                        kit.later(move |_, d, _| d.current = id);
                    }
                    ui.push_id(&v.id, |ui| talk.show(ui, &mut kit, &d, v, r, front && here, true));
                }
            } else {
                self.talk.show(ui, &mut kit, &d, v, area, front, false);
            }
        } else {
            self.cross.under(ui, stage, &look, now);
            self.start.screen(ui, &mut kit, &d, stage, front, &self.bag);
        }
        if home && self.page.is_empty() {
            self.cross.over(ui, &look, now);
        } else {
            self.cross.stop();
        }
        if let Some(id) = self.side.done.iter().find(|id| !known.contains(*id)) {
            self.ended = (id.clone(), now + 6.0);
        }
        let looked = beacon(ui, &mut kit, &d, stage, self.page.is_empty(), Some(&self.ended).filter(|e| e.1 > now && self.side.done.contains(&e.0)).map(|e| e.0.as_str()));
        carried(ui, &mut kit, &d, &mut self.side.carry, stage, self.page.is_empty());
        self.sheets.show(ui, &mut kit, &d, home && self.page.is_empty());
        dialogs(ui, &mut kit, window);
        pics::show(ui, &mut kit);
        delete(ui, &mut kit, &d);
        toasts(ui, &mut kit, &d, window);
        menus(ui, &mut kit, window);
        frame(ui, &kit, window);

        // what was let go over the window
        let files: Vec<String> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().display().to_string()).filter(|p| !p.is_empty()).collect());
        if !files.is_empty() {
            match d.now() {
                Some(v) => {
                    let id = v.id.clone();
                    attach::dropped(&hand, v.cwd.clone(), files, move |d, t| if let Some(v) = d.view_mut(&id) { attach::toggle(&mut v.images, &mut v.extras, t) });
                }
                None => {
                    let bag = self.bag.clone();
                    attach::dropped(&hand, self.start.cwd(&d), files, move |_, t| bag.lock().unwrap().push(t));
                }
            }
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let r = stage.shrink(14.0);
            let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("drop")));
            p.rect_filled(r, 20.0, look.bg.gamma_multiply(0.8));
            p.rect_stroke(r, 20.0, Stroke::new(1.5, look.accent), StrokeKind::Inside);
            p.text(r.center(), Align2::CENTER_CENTER, "Let go to attach", mid(18.0), look.fg);
        }

        // The drawing is done: now what it asked for is done to the state.
        let (later, alive) = (kit.later, kit.alive);
        let acted = !later.is_empty();
        for f in later {
            f(&hand, &mut d, &mut self.kept);
        }
        match go {
            side::Go::Home => self.go_home(&ctx, &mut d),
            side::Go::Chat => self.page = "",
            side::Go::Page(p) => self.act(&ctx, &mut d, p),
            side::Go::Stay => {}
        }
        if looked {
            self.page = "";
        }
        if let Some(s) = self.kept.split.take() {
            self.split = s;
        }
        // The omp that providers sign in with goes when you leave them.
        let at_providers = self.page == "settings" && self.settings.place.starts_with("providers");
        if std::mem::replace(&mut self.providers, at_providers) && !at_providers && d.view(desk::SERVICE).is_some() {
            let h = hand.clone();
            hand.run(async move { h.close_view(desk::SERVICE).await });
        }
        if let Some(p) = self.kept.go.take() {
            self.page = p;
        }
        if let Some(t) = self.kept.tab.take() {
            (self.page, self.talk.composer.tab) = ("", Some(t));
        }
        if let Some(f) = self.kept.folder.take() {
            self.start.folder = f;
        }
        // Whatever has the keyboard keeps the keys it used; a dialog leaves only what works above it.
        let pressed = ctx.input(|i| i.events.iter().find_map(|e| match e {
            Event::Key { key, pressed: true, modifiers: m, .. } if m.ctrl || m.command || m.alt || *key >= Key::F1 && *key <= Key::F35 => Some((settings::describe(*key, *m), *key, *m)),
            _ => None,
        }));
        if let Some((said, key, m)) = pressed.filter(|_| !self.settings.listens())
            && let Some(a) = settings::actions().map(|a| a.0).find(|a| settings::key_of(&d.prefs, a) == said)
            && (self.kept.sheet.is_none() || matches!(a, "bigger" | "smaller" | "palette"))
            && pages::can(&d, a)
        {
            ctx.input_mut(|i| i.consume_key(m, key));
            self.act(&ctx, &mut d, a);
        }
        if let Some(a) = self.kept.act.take().filter(|a| pages::can(&d, a)) {
            self.act(&ctx, &mut d, a);
        }
        if !self.page.is_empty() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.page = "";
        }
        if let Some(t) = self.kept.clip.take() {
            ctx.copy_text(t);
        }

        if d.prefs.drafts.get("").map_or("", String::as_str) != self.start.text {
            if self.start.text.is_empty() { drop(d.prefs.drafts.remove("")) } else { drop(d.prefs.drafts.insert(String::new(), self.start.text.clone())) }
        }
        let drawer = self.kept.panel.unwrap_or_default();
        if d.prefs.drawer != drawer {
            d.prefs.drawer = drawer.into();
        }
        // Settings are written a moment after the last change, not with every letter.
        if d.prefs != self.saved {
            match self.changed {
                None => self.changed = Some(Instant::now()),
                Some(at) if at.elapsed() > Duration::from_millis(800) => {
                    self.saved = d.prefs.clone();
                    self.changed = None;
                    let p = self.saved.clone();
                    hand.run(async move { tokio::task::spawn_blocking(move || p.save()).await.map_err(|e| e.to_string())?.map_err(|e| format!("Your settings could not be saved: {e}")) });
                }
                _ => {}
            }
            ctx.request_repaint_after(Duration::from_millis(850));
        }
        // Nothing is drawn again unless something moves: the lake smoothly while it is touched and calmly while it drifts, a sign of work calmly, an idle window not at all.
        if acted || self.page != was {
            ctx.request_repaint();
        } else if lake && moving && self.start.stirred() {
            // Anything under a sixtieth of a second makes egui spin a whole processor core between two drawings.
            ctx.request_repaint_after(Duration::from_millis(18));
        } else if alive {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if d.now().is_some_and(View::busy) || d.toasts.iter().any(|t| t.until > Instant::now()) {
            ctx.request_repaint_after(Duration::from_millis(1000));
        }
    }
}

/// The side panel. What it leaves for the conversation comes back.
fn beside(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, bench: &mut bench::Bench, whole: Rect) -> Rect {
        let mut area = whole;
        let full = d.prefs.drawer_width.min(ui.ctx().content_rect().width() * 0.46).min((whole.width() - 440.0).max(280.0));
        let id = Id::unique("bench");
        let slide = ui.ctx().animate_bool_with_time_and_easing(id, kit.kept.panel.is_some(), if kit.moving { 0.32 } else { 0.0 }, emath::easing::cubic_out);
        if slide > 0.0 {
            bench.last = kit.kept.panel.unwrap_or(bench.last);
            area.max.x -= full * slide;
            let mut r = Rect::from_min_size(area.right_top(), vec2(full, whole.height()));
            if chat::housed(kit, d, v) {
                let tall = kit.kept.tall.get("stage under").map_or(200.0, |t| t.1);
                r.max.y -= (tall + 36.0).min(whole.height() * 0.6);
                let at = Rect::from_min_size(r.left_bottom() + vec2(14.0, 10.0), vec2(full - 34.0, tall));
                let mut c = ui.new_child(UiBuilder::new().id_salt("stage under").max_rect(at));
                let tall = chat::stage(&mut c, kit, v, &mut bench.stage, at, true);
                kit.kept.tall.insert("stage under".into(), (0, tall));
            }
            let mut c = ui.new_child(UiBuilder::new().id_salt("bench").max_rect(r));
            c.set_clip_rect(r.intersect(whole));
            bench.show(&mut c, kit, d, v, bench.last, r);
            if slide == 1.0 {
                bench::grip(ui, kit, area.max.x, whole.y_range(), false, full, Rangef::new(320.0, 760.0));
            }
        }
        area
}
impl Talk {
    fn show(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, area: Rect, front: bool, split: bool) {
        let look = kit.look;
        let w = match d.prefs.width.as_str() { "narrow" => 640.0, "wide" => 980.0, "full" => f32::INFINITY, _ => 816.0 }.min(area.width()) - 48.0;
        // The room beside the column, for notes and the stage of the workers. For the stage the column moves over.
        let housed = chat::housed(kit, d, v);
        let aside = v.vibe() && !housed && area.width() >= 884.0;
        let w = if aside { w.min(area.width() - 324.0) } else { w };
        let x = if aside { (area.center().x - w / 2.0).min(area.max.x - 300.0 - w) } else { area.center().x - w / 2.0 };
        let room = area.max.x - (x + w) - 24.0;
        let roomy = room >= 230.0;
        self.head(ui, kit, d, v, area, split);
        let blank = v.convo.items.is_empty() && !v.loading && v.sending.is_empty();
        let top = composer::dock(ui, kit, d, v, &mut self.composer, &mut self.drum, &mut self.stage, area.max.y - 20.0, x, w, roomy, self.scroll.end, front);
        let talk = Rect::from_min_max(pos2(area.min.x, 94.0), pos2(area.max.x - 2.0, top - 6.0));
        if blank {
            let mid_y = talk.center().y - 60.0;
            art::lettering(ui.painter(), pos2(area.center().x - art::lettering_width("what's the job?", 40.0) / 2.0, mid_y - 40.0), "what's the job?", 40.0, look.fg, 9.0);
            for (i, t) in ["Explain what this project does", "Find a bug worth fixing", "Review my uncommitted changes"].iter().enumerate() {
                let r = Rect::from_center_size(pos2(area.center().x, mid_y + 44.0 + i as f32 * 40.0), vec2(wide(ui.painter(), t, sans(14.0)) + 32.0, 38.0));
                let hit = press(ui, r, ("begin", i), t);
                if hit.hovered() {
                    ui.painter().rect_filled(r, 12.0, look.wash);
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, t, sans(14.0), if hit.hovered() { look.fg } else { look.ink2 });
                if hit.clicked() {
                    kit.kept.drafts.insert(v.id.clone(), t.to_string());
                    kit.kept.written = true;
                }
            }
            ui.painter().text(pos2(area.center().x, mid_y + 180.0), Align2::CENTER_CENTER, "/ commands     @ files     ! shell", mono(12.25), look.ink3);
        } else {
            self.scroll.over = 0.0;
            if v.vibe() && roomy && !housed {
                // The stage stands beside the conversation, at its lower end.
                let column = w;
                let w = (room - 40.0).min(300.0);
                let tall = kit.kept.tall.get("stage beside").map_or(200.0, |t| t.1);
                let r = Rect::from_min_size(pos2(area.max.x - 20.0 - w, area.max.y - 26.0 - tall), vec2(w, tall));
                self.scroll.over = tall + 40.0;
                chat::transcript(ui, kit, d, v, &mut self.scroll, talk, x, column, room);
                let tall = chat::stage(ui, kit, v, &mut self.stage, r, true);
                kit.kept.tall.insert("stage beside".into(), (0, tall));
            } else {
                chat::transcript(ui, kit, d, v, &mut self.scroll, talk, x, w, room);
            }
            if self.scroll.back.is_some() {
                self.looking_back(ui, kit, v, x, w, top);
            }
        }
        if let Some(at) = kit.asked(ui, talk) {
            let mut list = vec![choice("plus", "New session", |_, _, k| k.act = Some("home")).hint(settings::key_text(&d.prefs, "home"))];
            if !blank && !self.scroll.end {
                let id = v.id.clone();
                list.push(choice("arrow-down", "Jump to the latest message", move |_, _, k| k.end = Some(id)));
            }
            for (i, (name, label)) in [("narrow", "Narrow chat"), ("medium", "Medium chat"), ("wide", "Wide chat"), ("full", "Full width chat")].into_iter().enumerate() {
                let c = choice(if d.prefs.width == name { "check" } else { "" }, label, move |_, d, _| d.prefs.width = name.into());
                list.push(if i == 0 { c.apart() } else { c });
            }
            kit.talk_menu(ui, at, &v.id, list);
        }
    }
    fn head(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, area: Rect, split: bool) {
        let look = kit.look;
        let y = 65.0;
        let x = area.min.x + 20.0;
        let t = (v.busy() || !v.asks.is_empty()).then(|| kit.beat());
        art::island(ui.painter(), pos2(x + 14.0, y), 28.0, v.path.as_deref().unwrap_or(&v.id), if !v.asks.is_empty() { look.warn } else if v.busy() { look.accent } else { look.fg }, t);
        let tools = if split { 2.0 } else if kit.kept.panel.is_some() { 1.0 } else { 5.0 };
        let right = area.max.x - 20.0 - tools * 36.0;
        let title = d.title(v);
        let n = composer::turns(&v.convo.items);
        let room = right - if n > 1 { 124.0 } else { 14.0 } - x - 42.0;
        let r = cut(ui.painter(), pos2(x + 42.0, y - 9.0), &title, mid(15.4), look.fg, room);
        let hit = press(ui, r.expand2(vec2(6.0, 2.0)), "title", &title);
        if hit.on_hover_text("Rename").clicked() {
            kit.kept.naming = Some((v.id.clone(), title.lines().next().unwrap_or_default().chars().take(80).collect()));
        }
        let f = cut(ui.painter(), pos2(x + 42.0, y + 10.0), desk::name_of(&v.cwd), sans(12.25), look.ink3, room * 0.6);
        if let Some(b) = v.git["branch"].as_str() {
            let r = cut(ui.painter(), pos2(f.max.x + 12.0, y + 10.0), b, mono(11.4), look.ink3, x + 42.0 + room - f.max.x - 12.0);
            if press(ui, r.expand(3.0), "branch", b).on_hover_text("Changes").clicked() {
                kit.kept.panel = Some("changes");
            }
        }
        let mut at = area.max.x - 20.0 - 17.0;
        let id = v.id.clone();
        if split {
            if button(ui, kit, pos2(at, y), 34.0, "x", "Close this side").clicked() {
                let id = id.clone();
                kit.later(move |_, d, k| {
                    if let Some(o) = k.beside.iter().find(|x| **x != id) {
                        d.current = o.clone();
                    }
                    k.split = Some(None);
                });
            }
            at -= 36.0;
        }
        let menu = button(ui, kit, pos2(at, y), 34.0, "ellipsis", "Session menu");
        if menu.clicked() {
            let (a, c) = (id.clone(), id.clone());
            let name: String = title.chars().take(80).collect();
            let quick = ["todos", "agents", "changes", "files"];
            let extra = plugs::added(kit);
            let mut list: Vec<Choice> = bench::PANELS.iter().filter(|p| split || !quick.contains(&p.0)).map(|p| (p.0, p.1.to_string(), p.2)).chain(extra.panels.iter().map(|p| (p.id, p.icon.clone(), p.label.as_str())))
                .map(|(id, icon, label)| Choice { icon: plugs::known(&icon), ..choice("", label, move |_, _, k| k.panel = Some(id)) }).collect();
            list.extend([
                choice("sliders-horizontal", "Modes", |_, _, k| k.sheet = Some("modes")),
                choice("pencil", "Rename", move |_, _, k| k.naming = Some((a, name))),
                choice("archive", "Compact context", |_, _, k| k.sheet = Some("compact")),
                choice("download", "Export as HTML", move |h, _, _| bench::export(h, &c)),
                choice("x", if v.tab.is_some() { "Close and stop omp" } else { "Close" }, move |h, _, _| {
                    let me = h.clone();
                    h.run(async move { me.close_view(&id).await });
                }).apart(),
            ]);
            if let Some(s) = d.sessions.iter().find(|s| v.path.as_ref() == Some(&s.path)) {
                let gone = (s.path.clone(), title.lines().next().unwrap_or_default().to_string());
                list.push(Choice { bad: true, ..choice("trash-2", "Delete", move |_, _, k| k.doomed = Some(gone)) });
            }
            kit.menu(menu.rect.left_bottom() + vec2(0.0, 4.0), list);
        }
        if kit.kept.panel.is_none() && !split {
            for (icon, label, id) in [("files", "Files", "files"), ("file-diff", "Changes", "changes"), ("bot", "Agents", "agents"), ("list-todo", "Todos", "todos")] {
                at -= 36.0;
                if button(ui, kit, pos2(at, y), 34.0, icon, label).clicked() {
                    kit.kept.panel = Some(id);
                }
            }
        }
        if n > 1 {
            // Drag to look back; every notch is one of your messages.
            let r = Rect::from_min_size(pos2(right - 14.0 - (right - 14.0 - r.max.x.max(f.max.x) - 14.0).clamp(90.0, 160.0), y - 13.0), vec2((right - 14.0 - r.max.x.max(f.max.x) - 14.0).clamp(90.0, 160.0), 26.0));
            let hit = ui.interact(r, ui.scope_id().with("timeline"), Sense::click_and_drag());
            hit.widget_info(|| WidgetInfo::labeled(Role::Slider, true, "Look back in this session"));
            let mut turn = self.scroll.back.map_or(n - 1, |b| b.min(n - 1));
            if hit.is_pointer_button_down_on() && let Some(q) = hit.interact_pointer_pos() {
                turn = (((q.x - r.min.x) / r.width() * n as f32).ceil() as i64 - 1).clamp(0, n as i64 - 1) as usize;
            }
            if hit.has_focus() {
                ui.input(|i| {
                    if i.key_pressed(Key::ArrowLeft) { turn = turn.saturating_sub(1) }
                    if i.key_pressed(Key::ArrowRight) { turn = (turn + 1).min(n - 1) }
                    if i.key_pressed(Key::End) { turn = n - 1 }
                    if i.key_pressed(Key::Home) { turn = 0 }
                });
            }
            self.scroll.back = (turn + 1 < n).then_some(turn);
            let k = (turn + 1) as f32 / n as f32;
            let back = self.scroll.back.is_some();
            let nx = r.min.x + r.width() * k;
            ui.painter().hline(r.x_range(), y, Stroke::new(2.0, look.hair));
            ui.painter().hline(r.min.x..=nx, y, Stroke::new(2.0, look.ink3));
            let size = ui.ctx().animate_bool_with_time(hit.id.with("grown"), hit.hovered() || back, if kit.moving { 0.2 } else { 0.0 });
            ui.painter().circle_filled(pos2(nx, y), 4.0 + 2.0 * size, look.fg);
            hit.on_hover_text(if back { format!("Message {} of {n}", turn + 1) } else { "Look back".into() });
        }
    }
    fn looking_back(&mut self, ui: &mut Ui, kit: &mut Kit, v: &View, x: f32, w: f32, top: f32) {
        let look = kit.look;
        let r = Rect::from_center_size(pos2(x + w / 2.0, top - 40.0), vec2(470.0f32.min(w), 52.0));
        ui.painter().add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 18.0));
        ui.painter().rect_filled(r, 18.0, look.lift2);
        art::icon(ui.painter(), "history", pos2(r.min.x + 24.0, r.center().y), 15.0, look.ink2);
        ui.painter().text(pos2(r.min.x + 42.0, r.center().y), Align2::LEFT_CENTER, "You’re looking back", sans(14.0), look.fg);
        let to = composer::pill(ui, kit, pos2(r.max.x - 128.0, r.min.y + 8.0), "Back to now", false, false);
        if to.clicked() {
            self.scroll.back = None;
        }
        let users: Vec<_> = v.convo.items.iter().filter(|i| matches!(i.kind, convo::Kind::User(_))).collect();
        let next = self.scroll.back.and_then(|b| users.get(b + 1));
        if let Some(i) = next.filter(|_| !v.busy()) && composer::pill(ui, kit, pos2(r.max.x - 292.0, r.min.y + 8.0), "Branch from here", true, false).clicked() {
            chat::back(kit.hand, v.id.clone(), i.key.clone(), "branch", Some(String::new()));
            self.scroll.back = None;
        }
    }
}

/// News from the other sessions: who waits for an answer, and who has just finished. It opens, says it, and closes again.
fn beacon(ui: &mut Ui, kit: &mut Kit, d: &Desk, stage: Rect, chat: bool, ended: Option<&str>) -> bool {
    let look = kit.look;
    let here = d.now().filter(|_| chat).and_then(|v| v.tab.as_deref());
    let open = || d.tabs.iter().filter(|t| !t.service && here != Some(&t.id));
    let news = open().find(|t| !t.asks.is_empty()).or_else(|| open().find(|t| Some(t.id.as_str()) == ended));
    let id = Id::unique("beacon");
    let up = ui.ctx().animate_bool_with_time_and_easing(id, news.is_some(), if kit.moving { 0.3 } else { 0.0 }, emath::easing::back_out);
    let Some(t) = news else { return false };
    // Under the title and the line of messages, which stay in reach.
    let top = if chat { 76.0 } else { 14.0 };
    let name = side::tab_title(d, t);
    let does = t.asks.first().map_or_else(|| "Finished".to_string(), |a| strip(a["title"].as_str().unwrap_or("Needs your answer")).lines().next().unwrap_or_default().to_string());
    let p = ui.ctx().layer_painter(LayerId::new(Order::Middle, id));
    let w = (wide(&p, &name, mid(14.0)).max(wide(&p, &does, sans(12.25))) + 140.0).min(560.0).min(stage.width() - 150.0);
    let r = Rect::from_min_size(pos2(stage.center().x - w / 2.0, top - (top + 56.0) * (1.0 - up)), vec2(w, 46.0));
    let mut hit = false;
    Area::new(id).order(Order::Middle).fixed_pos(r.min).show(ui.ctx(), |ui| {
        ui.allocate_rect(r, Sense::hover());
        ui.painter().add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 20.0));
        ui.painter().rect_filled(r, 20.0, look.lift);
        let ask = !t.asks.is_empty();
        let beat = ask.then(|| kit.beat());
        art::island(ui.painter(), pos2(r.min.x + 26.0, r.center().y), 32.0, t.path.as_deref().unwrap_or(&t.id), if ask { look.warn } else { look.accent }, beat);
        cut(ui.painter(), pos2(r.min.x + 52.0, r.center().y - 9.0), &name, mid(14.0), look.fg, w - 140.0);
        cut(ui.painter(), pos2(r.min.x + 52.0, r.center().y + 9.0), &does, sans(12.25), if ask { look.warn } else { look.ink3 }, w - 140.0);
        hit = composer::pill(ui, kit, pos2(r.max.x - 76.0, r.min.y + 5.0), "Look", false, false).clicked();
    });
    if hit {
        let (path, cwd, tab) = (t.path.clone(), t.cwd.clone(), t.id.clone());
        kit.later(move |h, d, _| h.open_session(d, path.as_deref(), &cwd, Some(&tab)));
    }
    hit
}
/// A session carried out of the list; let go over the conversation, it opens beside that one.
fn carried(ui: &mut Ui, kit: &mut Kit, d: &Desk, carry: &mut Option<side::Carry>, stage: Rect, chat: bool) {
    let Some(c) = carry.clone() else { return };
    let look = kit.look;
    let Some(q) = ui.ctx().pointer_latest_pos().filter(|_| !ui.input(|i| i.key_pressed(Key::Escape))) else { return *carry = None };
    let front = d.now().filter(|v| chat && stage.width() > 800.0 && stage.contains(q) && v.path != c.path && (c.tab.is_none() || v.tab != c.tab));
    if !ui.input(|i| i.pointer.primary_down()) {
        if let Some(v) = front {
            let was = v.id.clone();
            kit.later(move |h, d, k| {
                h.open_session(d, c.path.as_deref(), &c.cwd, c.tab.as_deref());
                if d.current != was {
                    k.beside = vec![was.clone(), d.current.clone()];
                    k.split = Some(Some([was, d.current.clone()]));
                }
            });
        }
        return *carry = None;
    }
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("carried")));
    let text = if front.is_some() { "Open beside" } else { &c.name };
    let w = wide(&p, text, mid(14.0)).min(220.0) + 64.0;
    let r = Rect::from_min_size(q - vec2(20.0, 24.0), vec2(w, 44.0));
    p.add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 22.0));
    p.rect_filled(r, 22.0, if front.is_some() { look.accent } else { look.lift2 });
    let ink = if front.is_some() { look.on_accent } else { look.fg };
    let t = kit.beat();
    art::island(&p, pos2(r.min.x + 24.0, r.center().y), 32.0, c.path.as_deref().or(c.tab.as_deref()).unwrap_or(""), if front.is_some() { ink } else { look.accent }, Some(t));
    cut(&p, pos2(r.min.x + 48.0, r.center().y), text, mid(14.0), ink, 220.0);
    ui.ctx().request_repaint();
}

/// The small questions of the app's own: a new name, and a yes before a command runs.
fn dialogs(ui: &mut Ui, kit: &mut Kit, window: Rect) {
    let look = kit.look;
    let (naming, run) = (kit.kept.naming.take(), if kit.kept.naming.is_none() { kit.kept.run.take() } else { None });
    if naming.is_none() && run.is_none() {
        return;
    }
    let ask = naming.is_some();
    let (about, mut text) = naming.clone().or(run.clone()).expect("one of them");
    let r = Rect::from_center_size(window.center() - vec2(0.0, 60.0), vec2(520.0f32.min(window.width() - 40.0), if ask { 170.0 } else { 200.0 }));
    let id = Id::unique(("dialog", ask));
    let (mut done, mut stop) = (false, false);
    Area::new(id).order(Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        let back = ui.allocate_rect(window, Sense::click());
        ui.painter().rect_filled(window, 0.0, Color32::from_black_alpha(120));
        ui.painter().rect_filled(r, 20.0, look.lift2);
        ui.painter().text(r.min + vec2(24.0, 32.0), Align2::LEFT_CENTER, if ask { if kit.kept.label.is_some() { "Label this point" } else { "Rename session" } } else { "Run this in a terminal?" }, mid(16.0), look.fg);
        if !ask {
            cut(ui.painter(), r.min + vec2(24.0, 58.0), &format!("In {about}. You can change it first."), sans(12.6), look.ink3, r.width() - 48.0);
        }
        let f = Rect::from_min_size(r.min + vec2(24.0, if ask { 56.0 } else { 80.0 }), vec2(r.width() - 48.0, 42.0));
        ui.painter().rect_filled(f, 12.0, look.wash);
        let mut c = ui.new_child(UiBuilder::new().max_rect(f.shrink2(vec2(14.0, 11.0))));
        c.set_clip_rect(f);
        let field = id.with("field");
        composer::write_in(&mut c, kit, field, &mut text, "", 14.0, f.width() - 28.0, false);
        if ui.data(|d| d.get_temp::<bool>(field)).is_none() {
            ui.data_mut(|d| d.insert_temp(field, true));
            ui.memory_mut(|m| m.request_focus(field));
        }
        let ok = composer::pill(ui, kit, pos2(r.min.x + 24.0, r.max.y - 56.0), if !ask { "Run" } else if kit.kept.label.is_some() { "Save" } else { "Rename" }, true, false);
        let no = composer::pill(ui, kit, pos2(ok.rect.max.x + 8.0, r.max.y - 56.0), "Cancel", false, false);
        // A name goes with Enter; a command only runs when its button is pressed.
        done = ok.clicked() || ask && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        stop = no.clicked() || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) || back.clicked() && !back.interact_pointer_pos().is_some_and(|q| r.contains(q));
    });
    if done || stop {
        ui.data_mut(|d| d.remove::<bool>(id.with("field")));
    }
    let label = if done || stop { kit.kept.label.take() } else { None };
    if done && (label.is_some() || !text.trim().is_empty()) {
        let known = kit.kept.known.clone();
        let (h, text) = (kit.hand.clone(), text.trim().to_string());
        kit.hand.run(async move {
            if let Some(e) = label {
                h.command(&about, "set_label", serde_json::json!({ "entryId": e, "label": Some(text).filter(|t| !t.is_empty()) })).await?;
                known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with("outline")).for_each(|k| k.1.stale());
                h.with(|_| ());
                Ok(())
            } else if ask {
                h.command(&about, "set_session_name", serde_json::json!({ "name": text })).await?;
                h.load_sessions().await
            } else {
                h.ask("console", serde_json::json!({ "cwd": about, "run": text })).await.map(drop)
            }
        });
    } else if !stop && !done {
        if ask { kit.kept.naming = Some((about, text)) } else { kit.kept.run = Some((about, text)) }
    }
}

fn delete(ui: &mut Ui, kit: &mut Kit, d: &Desk) {
    let Some((path, name)) = kit.kept.doomed.clone() else { return };
    let look = kit.look;
    let all = d.family(&path);
    let ours = |p: &Option<String>| p.as_ref().is_some_and(|p| all.contains(p));
    let busy = d.views.iter().any(|v| ours(&v.path) && v.busy()) || d.tabs.iter().any(|t| ours(&t.path) && t.busy);
    let (mut yes, mut no) = (false, false);
    let shut = sheet(ui, kit, "delete", 460.0, |ui, kit, w| {
        head(ui, kit, "Delete this session?", "", w);
        words(ui, kit, say(&name.chars().take(160).collect::<String>(), mid(14.6), 22.0, look.fg, w), 0.0);
        ui.add_space(8.0);
        let what = if all.len() > 1 { format!("All {} versions of it go", all.len()) } else { "It goes".into() };
        let stop = if busy { "omp is still working in it and will be stopped. " } else { "" };
        words(ui, kit, say(&format!("{stop}{what} to the Recycle Bin. Your project’s files stay as they are."), sans(14.0), 21.0, look.ink2, w), 0.0);
        ui.add_space(20.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let b = composer::pill(ui, kit, r.min, if all.len() > 1 { "Delete all" } else { "Delete" }, false, true);
        yes = b.clicked();
        no = composer::pill(ui, kit, pos2(b.rect.max.x + 8.0, r.min.y), "Keep it", false, false).clicked();
    });
    if yes {
        let h = kit.hand.clone();
        kit.hand.run(async move {
            h.ask("delete", serde_json::json!({ "path": path, "all": true })).await?;
            h.with(|d| d.toast("In the Recycle Bin", Level::Info));
            Ok(())
        });
    }
    if yes || no || shut {
        kit.kept.tall.remove("sheet delete");
        kit.kept.doomed = None;
    }
}

fn toasts(ui: &mut Ui, kit: &mut Kit, d: &Desk, window: Rect) {
    let look = kit.look;
    let mut y = window.max.y - 24.0;
    let p = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("toasts")));
    for t in d.toasts.iter().rev().filter(|t| t.until > Instant::now()) {
        let g = p.layout_job(say(&t.text, sans(14.0), 21.0, look.fg, 340.0));
        let r = Rect::from_min_size(pos2(window.max.x - g.size().x - 76.0, y - g.size().y - 24.0), g.size() + vec2(56.0, 24.0));
        p.add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 14.0));
        p.rect_filled(r, 14.0, look.lift2);
        let at = pos2(r.min.x + 22.0, r.min.y + 22.5);
        match t.level {
            Level::Error => art::tick(&p, at, false, look.bad),
            Level::Warning => art::mind(&p, at, look.warn),
            _ => art::tick(&p, at, true, look.good),
        }
        p.galley(r.min + vec2(40.0, 12.0), g, look.fg);
        y = r.min.y - 8.0;
        if !t.to.is_empty() && press(ui, r, ("toast", t.id), &t.text).clicked() {
            kit.kept.act = Some(t.to);
            let id = t.id;
            kit.later(move |_, d, _| d.toasts.retain(|t| t.id != id));
        }
    }
}

/// The window has no frame of the system's: it is moved, sized and closed from here.
fn frame(ui: &mut Ui, kit: &Kit, window: Rect) {
    let look = kit.look;
    let ctx = ui.ctx().clone();
    let full = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    for (i, (icon, label, does)) in [("x", "Close", ViewportCommand::Close), (if full { "copy" } else { "square" }, if full { "Restore" } else { "Maximise" }, ViewportCommand::Maximized(!full)), ("minus", "Minimise", ViewportCommand::Minimized(true))].into_iter().enumerate() {
        let r = Rect::from_center_size(pos2(window.max.x - 22.0 - i as f32 * 44.0, 17.0), vec2(44.0, 34.0));
        let res = press(ui, r, label, label);
        if res.hovered() {
            ui.painter().rect_filled(r, 0.0, if i == 0 { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { look.wash });
        }
        // Windows' sign for it has the window in front at the lower left.
        art::turned(ui.painter(), icon, r.center(), 13.0, if res.hovered() && i == 0 { Color32::WHITE } else { look.ink2 }, if icon == "copy" { std::f32::consts::FRAC_PI_2 } else { 0.0 });
        if res.clicked() {
            match does {
                ViewportCommand::Maximized(on) => hold::full(on),
                does => ctx.send_viewport_cmd(does),
            }
        }
    }
    if let Some(q) = ctx.input(|i| i.pointer.hover_pos()).filter(|_| !full) {
        hold::edges(&ctx, window, q);
    }
}

/// What ended the run before this one, until it is told.
static CRASH: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// This is the running omp desk from here on: its icon by the clock, and looking for updates.
fn begin(ctx: &Context, d: &mut Desk, app: &shell::App) {
    install::started();
    if let Some(what) = CRASH.lock().unwrap().take() {
        d.toast(format!("omp desk crashed last time: {what}. Click here for the log."), Level::Error);
        if let Some(t) = d.toasts.last_mut() {
            t.to = "logs";
            t.until += Duration::from_secs(12);
        }
    }
    tray::start({ let ctx = ctx.clone(); move || ctx.request_repaint() });
    if update::start(ctx, app) {
        d.toast(format!("Updated to {}", update::VERSION), Level::Info);
    }
}
fn main() -> eframe::Result {
    if update::first() {
        return Ok(());
    }
    let args: Vec<String> = std::env::args().collect();
    let has = |a: &str| args.iter().position(|x| x == a);
    let step = if has("--uninstall").is_some() && install::here() {
        Some(setup::Step::Bye)
    } else {
        let step = setup::due(&prefs::Prefs::load());
        if step != Some(setup::Step::App) && !tray::first() {
            return Ok(());
        }
        step
    };
    if !matches!(step, Some(setup::Step::App | setup::Step::Bye)) {
        *CRASH.lock().unwrap() = log::start("omp desk");
    }
    tray::HIDE.store(has("--hidden").is_some() && step.is_none(), Ordering::Relaxed);
    // The installed app takes over where the setup's window stood.
    let at: Vec<f32> = has("--at").and_then(|i| args.get(i + 1)).map(|t| t.split(' ').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
    let place = |v: ViewportBuilder| match at[..] { [x, y, w, h] => v.with_position([x, y]).with_inner_size([w, h]), _ => v };
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("the system gives threads");
    let options = eframe::NativeOptions {
        viewport: place(ViewportBuilder::default().with_title("omp").with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../../src-tauri/icons/128x128.png")).expect("our own picture")).with_decorations(false).with_inner_size([1320.0, 860.0]).with_min_inner_size([760.0, 520.0])),
        renderer: eframe::Renderer::Glow,
        glow_options: eframe::egui_glow::GlowConfiguration { vsync: cfg!(not(windows)), ..Default::default() },
        // The map hides what lies behind a mountain.
        depth_buffer: 24,
        persist_window: false,
        ..Default::default()
    };
    let r = eframe::run_native("omp-desk-native", options, Box::new(|cc| Ok(Box::new(App::new(cc, &rt, step)))));
    #[cfg(windows)]
    tray::end();
    r
}
