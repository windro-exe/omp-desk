//! What every screen draws with: letters, plates, presses, menus and running text.
use crate::{
    art,
    desk::{Desk, Hand},
    md::{self, Ink, Kind, Run},
    spot::{self, Spot},
    theme::Look,
};
use eframe::egui::{text::LayoutJob, text_selection::LabelSelectionState, *};
use serde_json::{Value, json};
use std::{collections::HashMap, hash::Hash, sync::Arc};

/// A change that a drawing asks for; it is made once the drawing is done and the state is free again.
pub type Later = Box<dyn FnOnce(&Hand, &mut Desk, &mut Kept)>;
pub struct Choice {
    pub icon: &'static str,
    pub label: String,
    pub hint: String,
    pub run: Later,
    /// A line stands above it: another kind of thing begins.
    pub apart: bool,
    /// It takes something away.
    pub bad: bool,
}
impl Choice {
    pub fn apart(self) -> Self {
        Self { apart: true, ..self }
    }
    pub fn hint(self, hint: impl Into<String>) -> Self {
        Self { hint: hint.into(), ..self }
    }
}
pub fn choice(icon: &'static str, label: impl Into<String>, run: impl FnOnce(&Hand, &mut Desk, &mut Kept) + 'static) -> Choice {
    Choice { icon, label: label.into(), hint: String::new(), run: Box::new(run), apart: false, bad: false }
}
pub fn copying(label: &str, text: String) -> Choice {
    choice("copy", label, move |_, d, k| {
        k.clip = Some(text);
        d.toast("Copied", crate::convo::Level::Info);
    })
}
impl Menu {
    pub fn new(at: Pos2, list: Vec<Choice>) -> Self {
        Self { at, list, born: 0.0, on: None, go: false, shut: false }
    }
}
/// Puts words of the conversation before what you are about to write.
pub fn quoting(view: &str, text: String) -> Choice {
    let view = view.to_string();
    choice("quote", "Quote in message", move |_, _, k| {
        let said = k.drafts.entry(view).or_default();
        *said = quoted(said, &crate::pics::strip(&text, 0));
        k.written = true;
    })
}
fn quoted(said: &str, text: &str) -> String {
    let lines: Vec<String> = text.trim().lines().map(|l| format!("> {l}").trim_end().into()).collect();
    format!("{}{}\n\n", if said.trim().is_empty() { String::new() } else { format!("{}\n\n", said.trim_end()) }, lines.join("\n"))
}
pub struct Menu {
    pub at: Pos2,
    pub list: Vec<Choice>,
    pub born: f64,
    /// The one the arrow keys are on.
    on: Option<usize>,
    go: bool,
    shut: bool,
}
impl Menu {
    fn key(&mut self, key: Key) {
        let n = self.list.len();
        match key {
            Key::ArrowDown => self.on = Some(self.on.map_or(0, |i| (i + 1) % n)),
            Key::ArrowUp => self.on = Some(self.on.map_or(n - 1, |i| (i + n - 1) % n)),
            Key::Enter => self.go = self.on.is_some(),
            _ => self.shut = true,
        }
    }
}
/// What a right click in a text field can do to it. Nothing here means all of it is selected.
pub type Edit = (Id, Option<ViewportCommand>);
/// Which text field the pointer is in, and whether it hides what is typed.
pub fn in_field(ui: &Ui, kit: &Kit, res: &Response, hidden: bool) {
    if kit.kept.right.is_some() && ui.rect_contains_pointer(res.rect) {
        ui.data_mut(|d| d.insert_temp(Id::unique("field"), (res.id, hidden)));
    }
}
/// Words that are selected are told only when a drawing ends.
pub struct Picks(pub Arc<std::sync::Mutex<String>>);
impl Plugin for Picks {
    fn debug_name(&self) -> &'static str {
        "Picks"
    }
    fn output_hook(&mut self, _: &Context, out: &mut FullOutput) {
        for c in &out.platform_output.commands {
            if let OutputCommand::TextSelectionSettled(t) = c {
                *self.0.lock().unwrap() = t.clone();
            }
        }
    }
}
/// Takes from the window what a menu answers to, before anything else sees it. The right button would end a selection as the left one does,
/// so only its place is kept; `turns` where it also turns the map.
pub fn aside(raw: &mut RawInput, kept: &mut Kept, turns: bool) {
    kept.right = None;
    raw.events.retain(|e| match e {
        Event::PointerButton { button: PointerButton::Secondary, pressed, pos, .. } => {
            if !pressed {
                kept.right = Some(*pos);
            }
            turns
        }
        Event::PointerButton { button: PointerButton::Primary, pressed: true, .. } if kept.menu.is_none() => {
            kept.picked.lock().unwrap().clear();
            true
        }
        Event::Key { key: key @ (Key::ArrowDown | Key::ArrowUp | Key::Enter | Key::Escape), pressed, .. } => match &mut kept.menu {
            Some(m) => {
                if *pressed {
                    m.key(*key);
                }
                false
            }
            None => true,
        },
        _ => true,
    });
}
/// What the window remembers for itself between two drawings.
#[derive(Default)]
pub struct Kept {
    /// What was opened or shut by hand, by its key.
    pub open: HashMap<String, bool>,
    /// What was open while you read further up. It stays so until you are back at the end.
    pub held: std::collections::HashSet<String>,
    pub away: bool,
    /// How tall a row was, and for which content.
    pub tall: HashMap<String, (u64, f32)>,
    /// Goes up with everything that can change the height of a row.
    pub turns: u64,
    pub menu: Option<Menu>,
    /// Where the right button was let go, until something there answers with its menu.
    pub right: Option<Pos2>,
    /// The words that are selected in a conversation.
    pub picked: Arc<std::sync::Mutex<String>>,
    pub edit: Option<Edit>,
    /// The view that goes back to its end.
    pub end: Option<String>,
    /// Where to open the settings, and what to look for there.
    pub wanted: Option<(String, String)>,
    /// What a reload would interrupt or lose, while it waits for a yes.
    pub losing: String,
    /// The main agent that is being written.
    pub role: Option<crate::role::Draft>,
    /// The project whose instructions were asked for.
    pub guide: Option<String>,
    /// What is typed into each view's box.
    pub drafts: HashMap<String, String>,
    /// How many pictures of each box have had their place in its text.
    pub placed: HashMap<String, usize>,
    /// The picture that is shown over the window.
    pub looking: Option<String>,
    pub panel: Option<&'static str>,
    /// The subagent that is open in its panel.
    pub agent: String,
    /// A file or folder to show in the panel: its path, whether it is a folder, and a line.
    pub seen: Option<(String, bool, usize)>,
    pub copied: Option<(Id, f64)>,
    /// For the clipboard, which only the window reaches.
    pub clip: Option<String>,
    /// A command from a reply that waits for your yes: its folder and its text, which you can still change.
    pub run: Option<(String, String)>,
    /// A session that is given a new name: its view and what is typed.
    pub naming: Option<(String, String)>,
    /// A saved session that waits for a yes before it goes to the bin: its file and its name.
    pub doomed: Option<(String, String)>,
    /// The name is for this point of the session instead.
    pub label: Option<String>,
    pub pics: crate::chat::Pics,
    /// A draft was changed from outside its box: the box takes the keys, and the caret goes to the end.
    pub written: bool,
    /// A page or a dialog that something asked for; the window opens it.
    pub go: Option<&'static str>,
    pub sheet: Option<&'static str>,
    /// An action chosen from a list; the window carries it out.
    pub act: Option<&'static str>,
    /// Which shelf of the plugins page is open.
    pub shelf: &'static str,
    /// The command whose dialog is open.
    pub chosen: Option<Value>,
    /// Which two conversations stand side by side: asked for, or given up.
    pub split: Option<Option<[String; 2]>>,
    pub beside: Vec<String>,
    /// A tab of the message box that something asked for.
    pub tab: Option<&'static str>,
    /// The folder the start screen should name.
    pub folder: Option<String>,
    /// What plugins add to the app, and the answer it was read from.
    pub added: Option<(Arc<Value>, Arc<crate::plugs::Added>)>,
    /// Answers of the host, by what was asked and with what; asked again once they are old.
    pub known: Known,
}
/// An answer that many drawings share.
pub type Said = Result<Arc<Value>, String>;
#[derive(Default)]
pub struct Told {
    pub value: Option<Said>,
    asked: Option<std::time::Instant>,
}
impl Told {
    /// The next look asks anew; until then the old answer stands.
    pub fn stale(&mut self) {
        self.asked = None;
    }
}
pub type Known = Arc<std::sync::Mutex<HashMap<String, Told>>>;
pub struct Kit<'a> {
    pub look: &'a Look,
    pub now: f64,
    /// False behind other windows and with motion switched off.
    pub moving: bool,
    pub hand: &'a Hand,
    pub kept: &'a mut Kept,
    pub later: Vec<Later>,
    /// Set by whatever moves by itself; the window is then drawn again soon.
    pub alive: bool,
}
impl Kit<'_> {
    pub fn later(&mut self, f: impl FnOnce(&Hand, &mut Desk, &mut Kept) + 'static) {
        self.later.push(Box::new(f));
    }
    pub fn is_open(&self, key: &str, or: bool) -> bool {
        self.kept.open.get(key).copied().unwrap_or(or)
    }
    pub fn turn(&mut self, key: &str, to: bool) {
        self.kept.open.insert(key.into(), to);
        self.kept.turns += 1;
    }
    /// What the host says to `op`: the last answer at once, and a new one in the background when that is older than `secs`.
    pub fn get(&mut self, op: &str, args: Value, secs: u64) -> Option<Said> {
        let (h, name) = (self.hand.clone(), op.to_string());
        self.fetch(format!("{op} {args}"), secs, async move { h.ask(&name, args).await })
    }
    /// The same for anything else that takes a while.
    pub fn fetch(&mut self, key: String, secs: u64, work: impl Future<Output = Result<Value, String>> + Send + 'static) -> Option<Said> {
        let mut all = self.kept.known.lock().unwrap();
        let t = all.entry(key.clone()).or_default();
        if t.asked.is_none_or(|a| a.elapsed().as_secs() >= secs) {
            t.asked = Some(std::time::Instant::now());
            let (h, known) = (self.hand.clone(), self.kept.known.clone());
            self.hand.run(async move {
                let r = work.await;
                known.lock().unwrap().entry(key).or_default().value = Some(r.map(Arc::new));
                h.with(|_| ());
                Ok(())
            });
        }
        t.value.clone()
    }
    /// The next look at `op` asks anew.
    pub fn forget(&mut self, op: &str) {
        self.kept.known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with(op)).for_each(|k| k.1.stale());
    }
    /// The time for things that move by themselves; asking for it keeps the window going.
    pub fn beat(&mut self) -> f32 {
        self.alive |= self.moving;
        if self.moving { self.now as f32 } else { 0.0 }
    }
    pub fn copy(&mut self, ui: &Ui, text: String, id: Id) {
        ui.ctx().copy_text(text);
        self.kept.copied = Some((id, self.now));
    }
    pub fn menu(&mut self, at: Pos2, list: Vec<Choice>) {
        if !list.is_empty() {
            self.kept.menu = Some(Menu { born: self.now, ..Menu::new(at, list) });
        }
    }
    /// Whether the right button was used here. The first to ask has it, so what lies inside asks before what holds it.
    pub fn asked(&mut self, ui: &Ui, r: Rect) -> Option<Pos2> {
        self.kept.right.take_if(|_| ui.rect_contains_pointer(r))
    }
    /// A menu in the conversation. Words that are selected come first.
    pub fn talk_menu(&mut self, ui: &Ui, at: Pos2, view: &str, mut list: Vec<Choice>) {
        let picked = self.picked(ui);
        if !picked.is_empty() {
            if let Some(c) = list.first_mut() {
                c.apart = true;
            }
            list.splice(0..0, [copying("Copy selected text", picked.clone()).hint("Ctrl+C"), Choice { label: "Quote selected text".into(), ..quoting(view, picked) }]);
        }
        self.menu(at, list);
    }
    fn picked(&self, ui: &Ui) -> String {
        let on = ui.ctx().plugin::<LabelSelectionState>().lock().has_selection();
        if on { self.kept.picked.lock().unwrap().trim().to_string() } else { String::new() }
    }
}

pub fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn mid(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mid".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
/// One line, cut with an ellipsis where `width` ends. `at` is its left end, in the middle of its height.
pub fn cut(p: &Painter, at: Pos2, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let mut job = LayoutJob::simple_singleline(text.lines().next().unwrap_or_default().into(), font, color);
    job.wrap = text::TextWrapping::truncate_at_width(width.max(0.0));
    let g = p.layout_job(job);
    let r = Align2::LEFT_CENTER.anchor_size(at, g.size());
    p.galley(r.min, g, color);
    r
}
pub fn wide(p: &Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.into(), font, Color32::WHITE).size().x
}
/// A place that can be pressed, by pointer or keyboard.
pub fn press(ui: &Ui, r: Rect, id: impl Hash + std::fmt::Debug, label: &str) -> Response {
    let res = ui.interact(r, ui.scope_id().with(id), Sense::click());
    res.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    // The ring is for the keyboard; a click leaves the focus where it was.
    if res.clicked() && ui.input(|i| i.pointer.any_released()) {
        res.surrender_focus();
    }
    if res.has_focus() {
        ui.painter().rect_stroke(r.shrink(1.0), 10.0, Stroke::new(1.5, ui.visuals().text_cursor.stroke.color), StrokeKind::Inside);
    }
    res
}
/// An icon to press, with its name beside the pointer.
pub fn button(ui: &Ui, kit: &Kit, mid: Pos2, size: f32, icon: &str, label: &str) -> Response {
    let r = Rect::from_center_size(mid, Vec2::splat(size));
    let res = press(ui, r, (icon, label), label);
    if res.hovered() {
        ui.painter().rect_filled(r, 10.0, kit.look.wash);
    }
    art::icon(ui.painter(), icon, mid, if size > 32.0 { 17.0 } else { 14.0 }, if res.hovered() { kit.look.fg } else { kit.look.ink3 });
    // An open menu would lie under it.
    if kit.kept.menu.is_some() { res } else { res.on_hover_text(label) }
}
/// Words to press, in the colour of links. Returns the response; its rectangle ends where the words do.
pub fn link(ui: &Ui, kit: &Kit, at: Pos2, text: &str, color: Color32) -> Response {
    let w = wide(ui.painter(), text, sans(14.0));
    let res = press(ui, Rect::from_min_size(at - vec2(4.0, 16.0), vec2(w + 8.0, 32.0)), (text, at.x as i32, at.y as i32), text);
    ui.painter().text(at, Align2::LEFT_CENTER, text, sans(14.0), if res.hovered() { kit.look.fg } else { color });
    res
}
/// The arrow of something that opens: it points right until it does.
pub fn arrow(ui: &Ui, mid: Pos2, open: bool, id: Id, color: Color32) {
    let k = ui.ctx().animate_bool_with_time(id.with("arrow"), open, 0.2);
    art::turned(ui.painter(), "chevron-down", mid, 13.0, color, (k - 1.0) * std::f32::consts::FRAC_PI_2);
}
/// Dots in a line, filled up to `k`.
pub fn dots(p: &Painter, from: Pos2, width: f32, k: f32, on: Color32, off: Color32) {
    let n = (width / 8.0) as usize;
    for i in 0..n {
        p.circle_filled(from + vec2(4.0 + i as f32 * 8.0, 0.0), 2.2, if (i as f32 + 0.5) / n as f32 <= k { on } else { off });
    }
}

/// Every row of text that can be selected, pressed or pointed at is set by this one.
pub struct Set {
    pub res: Response,
    pub at: Pos2,
    pub galley: Arc<Galley>,
}
impl Set {
    /// The letter under the pointer.
    fn letter(&self) -> Option<usize> {
        let q = self.res.hover_pos()? - self.at;
        let row = self.galley.rows.iter().find(|r| r.rect().y_range().contains(q.y))?;
        (row.rect().x_range().contains(q.x)).then(|| usize::from(self.galley.cursor_from_pos(q).index))
    }
}
/// Sets words into the column, `left` in from its edge. They can be selected.
pub fn words(ui: &mut Ui, kit: &Kit, mut job: LayoutJob, left: f32) -> Set {
    // Code stands on a rounded plate, which the text's own background cannot be.
    let mut chips = vec![];
    for s in &mut job.sections {
        let c = std::mem::replace(&mut s.format.background, Color32::TRANSPARENT);
        if c != Color32::TRANSPARENT {
            let from = job.text[..s.byte_range.start.0].chars().count();
            chips.push((from, from + job.text[s.byte_range.start.0..s.byte_range.end.0].chars().count(), c));
        }
    }
    let galley = ui.painter().layout_job(job);
    let (id, r) = ui.allocate_space(vec2(ui.available_width(), galley.size().y));
    let at = r.min + vec2(left, 0.0);
    let on = Rect::from_min_size(at, galley.size());
    let res = ui.interact(on, id, Sense::click_and_drag());
    if ui.is_rect_visible(on) {
        let mut first = 0;
        for row in galley.rows.iter().filter(|_| !chips.is_empty()) {
            let n = row.glyphs.len();
            for (a, b, c) in chips.iter().map(|c| (c.0.max(first) - first, c.1.min(first + n).saturating_sub(first), c.2)).filter(|c| c.0 < c.1) {
                let (g, h) = (&row.glyphs[a], &row.glyphs[b - 1]);
                let mid = at.y + row.rect().center().y;
                let r = Rect::from_min_max(pos2(at.x + row.pos.x + g.pos.x, mid), pos2(at.x + row.pos.x + h.pos.x + h.advance_width, mid));
                ui.painter().rect_filled(r.expand2(vec2(md::CHIP, g.font_height / 2.0 + 1.6)), 5.0, c);
            }
            first += n + usize::from(row.ends_with_newline);
        }
        res.widget_info(|| WidgetInfo::labeled(Role::Label, true, galley.text()));
        LabelSelectionState::label_text_selection(ui, &res, at, galley.clone(), kit.look.fg, Stroke::NONE);
    }
    Set { res, at, galley }
}
pub fn say(text: &str, font: FontId, line: f32, color: Color32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    job.append(text, 0.0, TextFormat { font_id: font, line_height: Some(line), color, ..Default::default() });
    job
}

/// Words set so that no single one is left alone on the last line.
pub fn pretty(p: &Painter, text: &str, font: FontId, line: f32, color: Color32, width: f32) -> Arc<Galley> {
    let set = |w: f32| p.layout_job(say(text, font.clone(), line, color, w));
    let first = set(width);
    let last = |g: &Galley| g.rows.last().map_or(0.0, |r| r.rect().width());
    if first.rows.len() < 2 || last(&first) > width * 0.3 {
        return first;
    }
    (1..=6).map(|i| set(width * (1.0 - i as f32 * 0.07))).take_while(|g| g.rows.len() == first.rows.len()).find(|g| last(g) > width * 0.3).unwrap_or(first)
}

/// What a click on a name in the conversation offers.
pub fn offers(w: Where, s: Spot) -> Vec<Choice> {
    let Where { cwd, view, explorer, git } = w;
    let copy = |t: String| copying("Copy", t);
    match s {
        Spot::Site(url) => {
            let u = url.clone();
            vec![choice("globe", "Open in browser", move |h, _, _| ask(h, "browse", json!({ "url": u }))), copy(url)]
        }
        Spot::Command(c) => {
            let (cwd, run) = (cwd.to_string(), c.clone());
            vec![choice("terminal", "Run in terminal…", move |_, _, k| k.run = Some((cwd, run))), copy(c)]
        }
        Spot::Path { name, line } => {
            // shortcut: looked up while drawing, which a slow network drive would show; ask in the background if that is ever felt.
            let found = crate::open::find(cwd, &[name.into()])[0].take();
            let Some(path) = found["path"].as_str().map(String::from) else { return vec![] };
            let dir = found["dir"] == true;
            let one = |icon, label: String, op: &'static str, key: &'static str| {
                let p = path.clone();
                choice(icon, label, move |h: &Hand, _: &mut Desk, _: &mut Kept| ask(h, op, json!({ key: p })))
            };
            let mut out = vec![one("folder-open", format!("Open in {explorer}"), "reveal", "path")];
            if found["opens"] == true {
                out.push(one("external-link", "Open file".into(), "open-file", "path"));
            }
            let (p, line) = (path.clone(), line.unwrap_or(0) as usize);
            out.push(choice("eye", if line > 0 { format!("View here, line {line}") } else { "View here".into() }, move |_, _, k| (k.panel, k.seen) = (Some("files"), Some((p, dir, line)))));
            if !dir && crate::bench::changed(git, &path) {
                let p = path.clone();
                out.push(choice("file-diff", "See changes", move |_, _, k| (k.panel, k.seen) = (Some("changes"), Some((p, false, 0)))));
            }
            if dir {
                out.push(one("terminal", "Open terminal here".into(), "console", "cwd"));
                let p = path.clone();
                out.push(choice("plus", "New session here", move |h, d, _| drop(h.new_session(d, &p))));
            }
            let (v, p) = (view.to_string(), path.clone());
            out.push(choice("at-sign", "Add to message", move |_, _, k| {
                let said = k.drafts.entry(v).or_default();
                *said = format!("{}{}", if said.is_empty() || said.ends_with(char::is_whitespace) { said.clone() } else { format!("{said} ") }, mention(&p));
                k.written = true;
            }));
            out.push(Choice { label: "Copy path".into(), ..copy(path) });
            out
        }
    }
}
pub fn mention(path: &str) -> String {
    let p = path.replace('\\', "/");
    if p.contains(char::is_whitespace) { format!("@\"{p}\" ") } else { format!("@{p} ") }
}
/// Asks the host for something that needs no answer; what goes wrong is told.
pub fn ask(h: &Hand, op: &'static str, args: Value) {
    let me = h.clone();
    h.run(async move { me.ask(op, args).await });
}

/// Where a conversation is, for the names in it.
#[derive(Clone, Copy)]
pub struct Where<'a> {
    pub cwd: &'a str,
    pub view: &'a str,
    pub explorer: &'a str,
    /// What Git says about the project.
    pub git: &'a Value,
}
/// Lines of code or output on which names can be pressed.
pub fn names(ui: &Ui, kit: &mut Kit, set: &Set, w: Where) {
    let Some(at) = set.letter() else { return };
    let text = set.galley.text();
    let at = text.char_indices().nth(at).map_or(text.len(), |c| c.0);
    let from = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let line = text[from..].split('\n').next().unwrap_or_default();
    if line.len() > 2000 {
        return;
    }
    if let Some((_, s)) = spot::spot_at(line, at - from) {
        point(ui, kit, &set.res, s, w);
    }
}
fn point(ui: &Ui, kit: &mut Kit, res: &Response, s: Spot, w: Where) {
    ui.set_cursor_icon(CursorIcon::PointingHand);
    if let Some(at) = kit.asked(ui, res.rect) {
        kit.talk_menu(ui, at, w.view, offers(w, s));
    } else if res.clicked() {
        let list = offers(w, s);
        kit.menu(res.interact_pointer_pos().unwrap_or(res.rect.left_bottom()) + vec2(-8.0, 12.0), list);
    }
}
fn press_run(ui: &Ui, kit: &mut Kit, set: &Set, runs: &[Run], w: Where) {
    let Some(at) = set.letter() else { return };
    let mut seen = 0;
    let Some(r) = runs.iter().find(|r| { seen += r.text.chars().count(); at < seen }) else { return };
    match &r.link {
        Some(url) if url.starts_with("http") => {
            ui.set_cursor_icon(CursorIcon::PointingHand);
            if set.res.clicked() {
                let u = url.clone();
                kit.later(move |h, _, _| ask(h, "browse", json!({ "url": u })));
            }
            if let Some(at) = kit.asked(ui, set.res.rect) {
                kit.talk_menu(ui, at, w.view, offers(w, Spot::Site(url.clone())));
            }
            set.res.clone().on_hover_text_at_pointer(url);
        }
        Some(url) => {
            if let Some(s) = spot::path_in(url) {
                point(ui, kit, &set.res, s, w);
            }
        }
        None if r.code => {
            if let Some(s) = spot::spot_in(&r.text) {
                point(ui, kit, &set.res, s, w);
            }
        }
        None => {}
    }
}

/// Code or output on its own plate. It scrolls sideways instead of breaking its lines.
pub fn code(ui: &mut Ui, kit: &mut Kit, job: LayoutJob, left: f32, width: f32, plate: bool, tall: f32, w: Where) {
    let pad = if plate { vec2(16.0, 12.0) } else { Vec2::ZERO };
    let g = ui.painter().layout_job(job.clone());
    let high = g.size().y.min(tall);
    let (id, r) = ui.allocate_space(vec2(ui.available_width(), high + pad.y * 2.0));
    let r = Rect::from_min_size(r.min + vec2(left, 0.0), vec2(width, r.height()));
    if !ui.is_rect_visible(r) {
        return;
    }
    if plate {
        ui.painter().rect_filled(r, 14.0, kit.look.lift);
    }
    let mut inner = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r.shrink2(pad)));
    if g.size().x <= width - pad.x * 2.0 && g.size().y <= tall {
        let set = words(&mut inner, kit, job, 0.0);
        return names(&inner, kit, &set, w);
    }
    ScrollArea::new([true, g.size().y > tall]).id_salt("code").auto_shrink(false).max_height(high).show(&mut inner, |ui| {
        ui.set_min_width(g.size().x);
        let set = words(ui, kit, job, 0.0);
        names(ui, kit, &set, w);
    });
}

/// A reply, `left` in and at most `width` wide.
pub fn reply(ui: &mut Ui, kit: &mut Kit, text: &str, left: f32, width: f32, ink: Ink, w: Where) {
    reply_to(ui, kit, text, left, width, ink, w);
}
/// The same, and how far down its last part begins.
pub fn reply_to(ui: &mut Ui, kit: &mut Kit, text: &str, left: f32, width: f32, ink: Ink, w: Where) -> f32 {
    let look = kit.look;
    let open = ink.open();
    let (mut before, mut under, mut last) = (false, false, ui.cursor().min.y);
    for (n, part) in md::parts(text).into_iter().enumerate() {
        let entry = part.depth > 0;
        if n > 0 {
            ui.add_space(match part.kind {
                Kind::Head(..) => ink.size * if open { 1.9 } else { 1.2 },
                // Entries of one list stand closer than paragraphs.
                _ if entry && before && part.mark.is_some() => ink.size * if open { 0.6 } else { 0.3 },
                _ if under && open => ink.size * 0.6,
                _ => ink.size * if open { 0.95 } else { 0.72 },
            });
        }
        (before, under) = (entry, matches!(part.kind, Kind::Head(..)));
        last = ui.cursor().min.y;
        let mut x = left + part.depth as f32 * ink.size * 1.45;
        if part.quote {
            x += ink.size;
        }
        let width = width - (x - left);
        let top = ui.cursor().min.y;
        if let Some(m) = &part.mark {
            let sign = if open { look.accent_text } else { look.token("mdListBullet") };
            let at = pos2(ui.max_rect().min.x + x - ink.size * 0.5, top + ink.line / 2.0);
            match m.as_str() {
                "•" => drop(ui.painter().circle_filled(at - vec2(2.0, 0.0), if open { 2.7 } else { 2.3 }, sign)),
                "☐" | "☑" => {
                    let r = Rect::from_center_size(at - vec2(4.0, 0.0), Vec2::splat(13.0));
                    if m == "☑" {
                        ui.painter().rect_filled(r, 4.0, look.accent);
                        art::icon(ui.painter(), "check", r.center(), 10.0, look.on_accent);
                    } else {
                        ui.painter().rect_stroke(r, 4.0, Stroke::new(1.5, look.ink3), StrokeKind::Inside);
                    }
                }
                m => drop(ui.painter().text(at + vec2(2.0, 0.0), Align2::RIGHT_CENTER, m, if open { mid(ink.size) } else { sans(ink.size) }, sign)),
            }
        }
        let text_ink = if part.quote { Ink { text: look.token("mdQuote"), ..ink } } else { ink };
        match &part.kind {
            Kind::Text(runs) => {
                let set = words(ui, kit, md::job(runs, text_ink, look, width), x);
                press_run(ui, kit, &set, runs, w);
            }
            Kind::Head(level, runs) => {
                let size = ink.size * if open { [1.34, 1.24, 1.16] } else { [1.24, 1.08, 0.95] }[level.min(&3) - 1];
                let set = words(ui, kit, md::job(runs, Ink { text: look.token("mdHeading"), size, line: size * 1.3, face: "bold" }, look, width), x);
                press_run(ui, kit, &set, runs, w);
            }
            Kind::Rule => {
                let (_, r) = ui.allocate_space(vec2(width, 17.0));
                ui.painter().hline(r.min.x + x..=r.min.x + x + width, r.center().y, Stroke::new(1.0, look.hair));
            }
            Kind::Code(lang, body) => {
                let (_, r) = ui.allocate_space(vec2(width, 28.0));
                let y = r.center().y;
                ui.painter().text(pos2(r.min.x + x, y), Align2::LEFT_CENTER, if lang.is_empty() { "text" } else { lang }, mono(12.25), look.ink3);
                let id = ui.scope_id().with(("copy", n, r.min.y as i32));
                let done = kit.kept.copied.is_some_and(|(i, t)| i == id && kit.now - t < 1.2);
                let label = if done { "Copied" } else { "Copy" };
                let end = r.min.x + x + width - wide(ui.painter(), label, sans(14.0));
                if link(ui, kit, pos2(end, y), label, look.ink3).clicked() {
                    kit.copy(ui, body.clone(), id);
                }
                // More than one line is for you to go through: a terminal would run them all at once.
                let runs = matches!(lang.to_ascii_lowercase().as_str(), "sh" | "bash" | "zsh" | "fish" | "shell" | "console" | "terminal" | "cmd" | "bat" | "powershell" | "pwsh" | "ps1" | "ps");
                let one = spot::command(body).filter(|_| runs);
                if let Some(c) = one.clone() {
                    let label = "Run in terminal";
                    if link(ui, kit, pos2(end - 22.0 - wide(ui.painter(), label, sans(14.0)), y), label, look.ink3).clicked() {
                        let cwd = w.cwd.to_string();
                        kit.kept.run = Some((cwd, c));
                    }
                }
                code(ui, kit, md::colour(body, lang, look, if open { 13.4 } else { 12.6 }, if open { 22.4 } else { 20.2 }, look.token("mdCodeBlock")), x, width, true, f32::INFINITY, w);
                if let Some(at) = kit.asked(ui, Rect::from_min_max(r.min + vec2(x, 0.0), pos2(r.min.x + x + width, ui.cursor().min.y))) {
                    let mut list = vec![copying("Copy code", body.clone())];
                    if let Some(c) = one {
                        let cwd = w.cwd.to_string();
                        list.push(choice("terminal", "Run in terminal…", move |_, _, k| k.run = Some((cwd, c))));
                    }
                    list.push(quoting(w.view, body.clone()));
                    kit.talk_menu(ui, at, w.view, list);
                }
            }
            Kind::Table(rows) => table(ui, kit, rows, x, width, text_ink, n, w),
        }
        if part.quote {
            ui.painter().vline(ui.max_rect().min.x + x - ink.size + 1.0, top..=ui.cursor().min.y, Stroke::new(2.0, look.token("mdQuoteBorder")));
        }
    }
    last
}

/// Columns as wide as their words, narrowed together where the room ends; what then breaks, breaks between words.
#[allow(clippy::too_many_arguments)]
fn table(ui: &mut Ui, kit: &mut Kit, rows: &[Vec<Vec<Run>>], left: f32, width: f32, ink: Ink, n: usize, w: Where) {
    let look = kit.look;
    let open = ink.open();
    let ink = if open { Ink { size: 14.4, line: 22.0, ..ink } } else { Ink { size: 13.0, line: 21.0, ..ink } };
    let (pad, gap) = if open { (20.0, 26.0) } else { (13.0, 14.0) };
    // A result has its tick in front; where it was only a sign, the tick says it all.
    let tick = |r: usize, c: &[Run]| md::verdict(c).filter(|_| r > 0);
    let room_for = |r: usize, c: &[Run]| if tick(r, c).is_some() { 20.0 } else { 0.0 };
    let set = |c: &[Run], head: bool, width: f32| match tick(usize::from(!head), c) {
        Some(good) => {
            let c: Vec<Run> = c.iter().filter(|r| r.text.contains(|x: char| x.is_ascii_alphabetic())).map(|r| Run { bold: false, ..r.clone() }).collect();
            md::job(&c, Ink { text: if good { look.good } else { look.bad }, ..ink }, look, (width - 20.0).max(1.0))
        }
        None => md::job(c, if head { Ink { text: if open { look.fg } else { look.ink2 }, face: "mid", ..ink } } else { ink }, look, width),
    };
    let cols = rows.iter().map(Vec::len).max().unwrap_or_default();
    if cols == 0 {
        return;
    }
    let size = |i: usize, width: f32| rows.iter().enumerate().filter_map(|(r, row)| { let c = row.get(i)?; Some(ui.painter().layout_job(set(c, r == 0, width)).size().x + room_for(r, c)) }).fold(0.0, f32::max) + 1.0;
    let full: Vec<f32> = (0..cols).map(|i| size(i, f32::INFINITY)).collect();
    // As narrow as the longest word. shortcut: a word over 240 points still breaks, or one address would push the rest out of sight.
    let word = |r: usize, c: &[Run]| { let mut j = set(c, r == 0, f32::INFINITY); j.text = j.text.replace(' ', "\n"); ui.painter().layout_job(j).size().x + 1.0 + room_for(r, c) };
    let least: Vec<f32> = (0..cols).map(|i| rows.iter().enumerate().filter_map(|(r, row)| Some(word(r, row.get(i)?))).fold(0.0, f32::max).min(240.0).min(full[i])).collect();
    let room = width - gap * cols as f32;
    let (all, need) = (full.iter().sum::<f32>(), least.iter().sum::<f32>());
    let k = if all <= room { 1.0 } else { ((room - need) / (all - need).max(1.0)).clamp(0.0, 1.0) };
    let widths: Vec<f32> = full.iter().zip(&least).map(|(f, l)| l + (f - l) * k).collect();
    let total = widths.iter().sum::<f32>() + gap * cols as f32;
    let laid: Vec<Vec<(LayoutJob, f32)>> = rows.iter().enumerate().map(|(r, row)| row.iter().enumerate().map(|(i, c)| { let j = set(c, r == 0, widths[i]); let h = ui.painter().layout_job(j.clone()).size().y; (j, h) }).collect()).collect();
    let heights: Vec<f32> = laid.iter().map(|r| r.iter().map(|c| c.1).fold(ink.line, f32::max) + pad).collect();
    let (_, r) = ui.allocate_space(vec2(width, heights.iter().sum()));
    if !ui.is_rect_visible(r) {
        return;
    }
    let area = Rect::from_min_size(r.min + vec2(left, 0.0), vec2(width, r.height()));
    let mut inner = ui.new_child(UiBuilder::new().id_salt(("table", n)).max_rect(area));
    let draw = |ui: &mut Ui| {
        let from = ui.cursor().min;
        ui.allocate_space(vec2(total, area.height()));
        let mut y = from.y;
        for (r, row) in laid.into_iter().enumerate() {
            let mut x = from.x;
            for (i, (job, high)) in row.into_iter().enumerate() {
                let lead = room_for(r, &rows[r][i]);
                if let Some(good) = tick(r, &rows[r][i]) {
                    art::tick(ui.painter(), pos2(x + 6.0, y + (pad - 1.0) / 2.0 + ink.line / 2.0), good, if good { look.good } else { look.bad });
                }
                let mut cell = ui.new_child(UiBuilder::new().id_salt((r, i)).max_rect(Rect::from_min_size(pos2(x + lead, y + ((pad - 1.0) / 2.0).floor()), vec2(widths[i] - lead, high))));
                let set = words(&mut cell, kit, job, 0.0);
                press_run(&cell, kit, &set, &rows[r][i], w);
                x += widths[i] + gap;
            }
            y += heights[r];
            ui.painter().hline(from.x..=from.x + total.max(width.min(total)), y - 0.5, Stroke::new(1.0, look.hair));
        }
    };
    if total > width + 1.0 { drop(ScrollArea::horizontal().id_salt("wide").show(&mut inner, |ui| draw(ui))) } else { draw(&mut inner) }
}

/// The open menu, above everything. A press beside it or Escape shuts it.
pub fn menus(ui: &Ui, kit: &mut Kit, window: Rect) {
    if let Some((id, what)) = kit.kept.edit.take() {
        ui.memory_mut(|m| m.request_focus(id));
        match what {
            Some(c) => ui.ctx().send_viewport_cmd(c),
            None => if let Some(mut st) = text_edit::TextEditState::load(ui.ctx(), id) {
                st.cursor.set_char_range(Some(text::CCursorRange::two(text::CCursor::new(0), text::CCursor::new(usize::MAX))));
                st.store(ui.ctx(), id);
            },
        }
        ui.ctx().request_repaint();
    }
    // Nothing of its own answered: a text field has the usual, and selected words can be copied anywhere.
    let field = ui.data_mut(|d| { let f = d.get_temp::<(Id, bool)>(Id::unique("field")); d.remove::<(Id, bool)>(Id::unique("field")); f });
    if let Some(at) = kit.kept.right.take() {
        kit.kept.menu = None;
        if let Some((id, hidden)) = field {
            let some = !hidden && text_edit::TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range()).is_some_and(|r| !r.is_empty());
            let edit = |icon, label: &str, hint: &str, what: Option<ViewportCommand>| choice(icon, label, move |_, _, k| k.edit = Some((id, what))).hint(hint);
            let mut list = vec![];
            if some {
                list.extend([edit("scissors", "Cut", "Ctrl+X", Some(ViewportCommand::RequestCut)), edit("copy", "Copy", "Ctrl+C", Some(ViewportCommand::RequestCopy))]);
            }
            list.extend([edit("clipboard-paste", "Paste", "Ctrl+V", Some(ViewportCommand::RequestPaste)), edit("text-select", "Select all", "Ctrl+A", None).apart()]);
            kit.menu(at, list);
        } else {
            let picked = kit.picked(ui);
            if !picked.is_empty() {
                kit.menu(at, vec![copying("Copy", picked).hint("Ctrl+C")]);
            }
        }
    }
    let Some(mut m) = kit.kept.menu.take() else { return };
    let look = kit.look;
    let p = ui.painter();
    let w = m.list.iter().map(|c| wide(p, &c.label, sans(14.0)) + if c.hint.is_empty() { 0.0 } else { wide(p, &c.hint, sans(12.25)) + 24.0 }).fold(0.0, f32::max) + 62.0;
    const GAP: f32 = 11.0;
    let full = m.list.len() as f32 * 36.0 + m.list.iter().filter(|c| c.apart).count() as f32 * GAP;
    let size = vec2(w.max(180.0), full.min(432.0).min(window.height() - 80.0) + 12.0);
    let at = pos2(m.at.x.min(window.max.x - size.x - 8.0).max(8.0), if m.at.y + size.y > window.max.y - 8.0 { (m.at.y - size.y - 24.0).max(8.0) } else { m.at.y });
    let k = if kit.moving { ((kit.now - m.born) as f32 / 0.16).clamp(0.0, 1.0) } else { 1.0 };
    kit.alive |= k < 1.0;
    let r = Rect::from_min_size(at + vec2(0.0, (1.0 - k) * -6.0), size);
    let mut done = None;
    Area::new(Id::unique("menu")).order(Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        ui.set_opacity(k);
        ui.allocate_space(size);
        let p = ui.painter();
        p.add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 14.0));
        p.rect_filled(r, 14.0, look.lift2);
        let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink(6.0)));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical().id_salt(m.born.to_bits()).auto_shrink(false).show(&mut c, |ui| for i in 0..m.list.len() {
            let c = &m.list[i];
            if c.apart {
                let (_, g) = ui.allocate_space(vec2(size.x - 12.0, GAP));
                ui.painter().hline(g.min.x + 8.0..=g.max.x - 8.0, g.center().y, Stroke::new(1.0, look.hair));
            }
            let (_, row) = ui.allocate_space(vec2(size.x - 12.0, 36.0));
            let res = press(ui, row, ("choice", i), &c.label);
            if res.hovered() && ui.input(|i| i.pointer.is_moving()) {
                m.on = Some(i);
            }
            if m.on == Some(i) {
                ui.painter().rect_filled(row, 10.0, look.wash);
                if !res.hovered() {
                    res.scroll_to_me(None);
                }
            }
            let ink = if c.bad { look.bad } else { look.fg };
            if !c.icon.is_empty() {
                art::icon(ui.painter(), c.icon, pos2(row.min.x + 18.0, row.center().y), 15.0, if c.bad { ink } else { look.ink2 });
            }
            ui.painter().text(pos2(row.min.x + 38.0, row.center().y), Align2::LEFT_CENTER, &c.label, sans(14.0), ink);
            ui.painter().text(pos2(row.max.x - 12.0, row.center().y), Align2::RIGHT_CENTER, &c.hint, sans(12.25), look.ink3);
            if res.clicked() {
                done = Some(i);
            }
        });
    });
    let out = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|q| r.contains(q)));
    match done.or(m.on.filter(|_| m.go)) {
        Some(i) => kit.later.push(m.list.into_iter().nth(i).expect("pressed").run),
        // The press that opened it is still going on in its first drawing.
        None if m.shut || out && m.born != kit.now => {}
        None => kit.kept.menu = Some(m),
    }
}

/// A dialog over the window, as tall as what it holds. True when it should shut: Escape, its cross, or a press beside it.
pub fn sheet(ui: &Ui, kit: &mut Kit, key: &str, width: f32, draw: impl FnOnce(&mut Ui, &mut Kit, f32)) -> bool {
    let look = kit.look;
    let window = ui.ctx().content_rect();
    let name = format!("sheet {key}");
    let known = kit.kept.tall.get(&name).map(|t| t.1);
    let size = vec2(width.min(window.width() - 32.0), known.unwrap_or(300.0).min(720.0).min(window.height() - 48.0));
    let id = Id::unique(&name);
    // It comes up from a little below, the way the web app's does.
    let k = ui.ctx().animate_bool_with_time(id.with("come"), known.is_some(), if kit.moving && known.is_some() { 0.22 } else { 0.0 });
    let r = Rect::from_center_size(window.center() + vec2(0.0, (1.0 - k) * 14.0), size);
    let mut shut = false;
    Area::new(id).order(Order::Middle).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
        ui.set_opacity(k);
        let back = ui.allocate_rect(window, Sense::click());
        ui.painter().rect_filled(window, 0.0, look.bg.gamma_multiply(0.62));
        ui.interact(r, id.with("plate"), Sense::click());
        ui.painter().add(epaint::Shadow { offset: [0, 14], blur: 44, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(r, 20.0));
        ui.painter().rect_filled(r, 20.0, look.lift);
        let mut c = ui.new_child(UiBuilder::new().id_salt("body").max_rect(r.shrink(2.0)));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        // The bar keeps clear of the round corners.
        ScrollArea::vertical().id_salt("body").auto_shrink(false).scroll_bar_rect(r.shrink2(vec2(2.0, 18.0))).show(&mut c, |ui| {
            let from = ui.cursor().min + vec2(22.0, 22.0);
            let mut c = ui.new_child(UiBuilder::new().id_salt("in").max_rect(Rect::from_min_size(from, vec2(size.x - 48.0, 9000.0))));
            draw(&mut c, kit, size.x - 48.0);
            let tall = c.min_rect().height() + 48.0;
            if known.is_none_or(|h| (h - tall).abs() > 0.5) {
                kit.kept.tall.insert(name.clone(), (0, tall));
                ui.ctx().request_repaint();
            }
            ui.allocate_space(vec2(size.x - 8.0, tall - 4.0));
        });
        shut = button(ui, kit, pos2(r.max.x - 30.0, r.min.y + 30.0), 32.0, "x", "Close").clicked() || back.clicked();
        // An open menu takes the key first.
        shut |= kit.kept.menu.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    });
    if shut {
        kit.kept.tall.remove(&name);
    }
    shut
}
/// The title of a dialog, and a line that says what it is for.
pub fn head(ui: &mut Ui, kit: &Kit, title: &str, text: &str, w: f32) {
    let look = kit.look;
    let (_, r) = ui.allocate_space(vec2(w, 27.0));
    cut(ui.painter(), r.left_center(), title, bold(21.0), look.fg, w - 40.0);
    if !text.is_empty() {
        ui.add_space(2.0);
        words(ui, kit, say(text, sans(14.0), 21.0, look.ink2, w), 0.0);
    }
    ui.add_space(20.0);
}

pub fn compact(n: f64) -> String {
    match n {
        n if n >= 1e6 => format!("{:.1}M", n / 1e6),
        n if n >= 1e4 => format!("{}k", (n / 1e3).round()),
        n if n >= 1e3 => format!("{:.1}k", n / 1e3),
        n => format!("{}", n.round()),
    }
}
pub fn money(n: f64) -> String {
    if n < 1.0 { format!("${n:.3}") } else { format!("${n:.2}") }
}
pub fn duration(ms: f64) -> String {
    match ms {
        ms if ms < 1000.0 => format!("{}ms", ms.round()),
        ms if ms < 60_000.0 => format!("{:.1}s", ms / 1000.0),
        ms => format!("{}m {}s", (ms / 60_000.0).floor(), ((ms % 60_000.0) / 1000.0).floor()),
    }
}
/// Terminal colour codes mean nothing here.
pub fn strip(t: &str) -> String {
    static CODES: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| regex_lite::Regex::new("\x1b\\[[0-9;?]*[ -/]*[@-~]|\x1b\\][^\x07]*?(?:\x07|\x1b\\\\)").unwrap());
    CODES.replace_all(t, "").replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_and_names() {
        assert_eq!([950.0, 1500.0, 23_400.0, 2.5e6].map(compact), ["950", "1.5k", "23k", "2.5M"]);
        assert_eq!([12.0, 3100.0, 119_900.0].map(duration), ["12ms", "3.1s", "1m 59s"]);
        assert_eq!((money(0.0123), money(4.5)), ("$0.012".into(), "$4.50".into()));
        assert_eq!(strip("\x1b[31mred\x1b[0m\r\nb\x1b]0;t\x07"), "red\nb");
        assert_eq!(mention("C:\\a b\\c"), "@\"C:/a b/c\" ");
    }
    #[test]
    fn a_quote_goes_after_what_is_written() {
        assert_eq!((quoted("", "a\n\nb "), quoted("Hi \n", "a")), ("> a\n>\n> b\n\n".into(), "Hi\n\n> a\n\n".into()));
    }
    #[test]
    fn the_arrow_keys_go_round_a_menu() {
        let mut m = Menu { at: Pos2::ZERO, list: vec![copying("a", String::new()), copying("b", String::new())], born: 0.0, on: None, go: false, shut: false };
        m.key(Key::Enter);
        assert!(!m.go);
        m.key(Key::ArrowUp);
        assert_eq!(m.on, Some(1));
        m.key(Key::ArrowDown);
        m.key(Key::Enter);
        assert!(m.on == Some(0) && m.go);
    }
}
