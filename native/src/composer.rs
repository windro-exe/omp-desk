//! The message box, what stands on its edge, and what omp asks above it.
use crate::{
    art, card,
    chat::{Drum, Stage},
    convo::{Item, Kind},
    desk::{Desk, Extra, Hand, Image, Join, View, name_of},
    pen::*,
    well,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

pub const LEVELS: [[&str; 2]; 9] = [["auto", "Auto"], ["off", "Off"], ["minimal", "Minimal"], ["low", "Low"], ["medium", "Medium"], ["high", "High"], ["xhigh", "Extra high"], ["max", "Max"], ["persistent", "Persistent"]];
pub fn level_name(l: &str) -> &str {
    LEVELS.iter().find(|x| x[0] == l).map_or(l, |x| x[1])
}

// ---- small things several screens use ----

/// Enter on its own. egui takes Shift and Enter for the same, but that is a new line.
pub fn enter(i: &mut InputState) -> bool {
    !i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.shift)) && i.consume_key(Modifiers::NONE, Key::Enter)
}
/// What a new line after `line` puts in when that is numbered: the next number, or nothing after an empty one, which ends the list.
fn next_number(line: &str) -> Option<String> {
    let body = line.trim_start();
    let digits = body.find(|c: char| !c.is_ascii_digit()).filter(|n| (1..=6).contains(n))?;
    let (n, rest) = body.split_at(digits);
    let mark = rest.chars().next().filter(|c| matches!(c, '.' | ')'))?;
    let said = rest[1..].strip_prefix(' ')?;
    Some(if said.trim().is_empty() { String::new() } else { format!("\n{}{}{mark} ", &line[..line.len() - body.len()], n.parse::<u32>().ok()? + 1) })
}
/// Shift and Enter goes on with a numbered list. The field gets it as typed, so undo takes it back.
fn numbering(ctx: &Context, id: Id, text: &str) {
    let Some(at) = text_edit::TextEditState::load(ctx, id).and_then(|s| s.cursor.char_range()).filter(|c| c.is_empty()).map(|c| usize::from(c.primary.index)) else { return };
    ctx.input_mut(|i| {
        let Some(e) = i.events.iter().position(|e| matches!(e, Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if modifiers.shift)) else { return };
        let before: String = text.chars().take(at).collect();
        let line = before.rsplit('\n').next().unwrap_or_default();
        let Some(put) = next_number(line) else { return };
        let back = Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let new = if put.is_empty() { vec![back; line.chars().count()] } else { vec![Event::Text(put)] };
        i.events.splice(e..=e, new);
    });
}
/// A text field without a frame. Enter is left to whoever holds it; Shift and Enter makes a new line.
#[allow(clippy::too_many_arguments)]
pub fn write_in(ui: &mut Ui, kit: &mut Kit, id: Id, text: &mut String, hint: &str, size: f32, width: f32, many: bool) -> text_edit::TextEditOutput {
    write_with(ui, kit, id, text, hint, size, width, many, &[])
}
#[allow(clippy::too_many_arguments)]
pub fn write_with(ui: &mut Ui, kit: &mut Kit, id: Id, text: &mut String, hint: &str, size: f32, width: f32, many: bool, pics: &[Image]) -> text_edit::TextEditOutput {
    if many && ui.memory(|m| m.has_focus(id)) {
        numbering(ui.ctx(), id, text);
        crate::pics::whole(ui.ctx(), id, text, pics.len());
    }
    let moving = kit.moving && !crate::chat::magic(text).is_empty();
    let mut set = |ui: &Ui, t: &dyn TextBuffer, w: f32| ui.painter().layout_job(crate::chat::said_with(kit, t.as_str(), size, w, Some((ui.painter(), pics.len()))));
    let edit = if many { TextEdit::multiline(text) } else { TextEdit::singleline(text) };
    let look_hint = ui.visuals().weak_text_color();
    let out = edit.id(id).hint_text(RichText::new(hint).font(sans(size)).color(look_hint)).font(sans(size)).frame(Frame::NONE).margin(Margin::ZERO).desired_rows(1).desired_width(width)
        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter)).layouter(&mut set).show(ui);
    crate::pics::chips(ui, kit, id, text, pics, &out.galley, out.galley_pos);
    in_field(ui, kit, &out.response.response, false);
    // Otherwise Escape would only leave the field, before anything here could hear it.
    let keep = EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: true, escape: true };
    ui.memory_mut(|m| m.set_focus_lock_filter(id, keep));
    if moving {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(40));
    }
    out
}
/// Draws something whose height is known only once it is drawn, standing on `bottom`. Its height comes back.
pub fn stand(ui: &mut Ui, kit: &mut Kit, key: &str, bottom: f32, x: f32, w: f32, draw: impl FnOnce(&mut Ui, &mut Kit)) -> f32 {
    let known = kit.kept.tall.get(key).map(|t| t.1);
    let tall = known.unwrap_or(200.0);
    let mut c = ui.new_child(UiBuilder::new().id_salt(key).max_rect(Rect::from_min_size(pos2(x, bottom - tall), vec2(w, 4000.0))));
    c.spacing_mut().item_spacing = Vec2::ZERO;
    if known.is_none() {
        c.set_opacity(0.0);
    }
    draw(&mut c, kit);
    let now = c.min_rect().max.y - (bottom - tall);
    if known.is_none_or(|k| (k - now).abs() > 0.5) {
        kit.kept.tall.insert(key.into(), (0, now));
        ui.ctx().request_repaint();
    }
    tall
}
/// Best first. Letters found here and there only count when nothing has the words themselves.
pub fn rank<T: Clone>(list: &[T], q: &str, text: impl Fn(&T) -> String) -> Vec<T> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return list.to_vec();
    }
    let score = |t: &str| -> f64 {
        let n = t.chars().count() as f64 / 100.0;
        if let Some(i) = t.find(&q) {
            return 1000.0 - i as f64 - n;
        }
        let (mut c, mut gaps) = (t.chars(), 0);
        for x in q.chars().filter(|c| *c != ' ') {
            match c.position(|y| y == x) {
                Some(g) => gaps += g,
                None => return 0.0,
            }
        }
        (500.0 - gaps as f64 * 4.0 - n).max(1.0)
    };
    let all: Vec<(f64, bool, &T)> = list.iter().map(|x| { let t = text(x).to_lowercase(); (score(&t), t.contains(&q), x) }).collect();
    let whole = all.iter().any(|x| x.1);
    let mut all: Vec<_> = all.into_iter().filter(|x| x.0 > 0.0 && (!whole || x.1)).collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().map(|x| x.2.clone()).collect()
}
/// A round-cornered button with words, filled when it is the main one.
pub fn pill(ui: &Ui, kit: &Kit, at: Pos2, text: &str, main: bool, bad: bool) -> Response {
    let look = kit.look;
    let w = wide(ui.painter(), text, mid(14.0)) + 32.0;
    let r = Rect::from_min_size(at, vec2(w, 36.0));
    let res = press(ui, r, (text, "pill"), text);
    let fill = if main { look.accent } else if res.hovered() { look.glow } else { look.wash };
    ui.painter().rect_filled(r, 12.0, if main && res.hovered() { crate::theme::blend(fill, look.fg, 0.12) } else { fill });
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, mid(14.0), if main { look.on_accent } else if bad { look.bad } else { look.fg });
    res
}

// ---- what omp uses here ----

#[derive(Clone)]
struct Hint {
    put: String,
    label: String,
    more: String,
    tag: String,
}
#[derive(Default)]
pub struct Composer {
    pub tab: Option<&'static str>,
    of: String,
    hints: Vec<Hint>,
    chosen: usize,
    /// The text the suggestions were made for, or that you shut them on.
    asked: Option<(String, usize)>,
    past: Option<usize>,
    find: String,
    picker: well::Picker,
    dial: well::Dial,
    pub focus: bool,
    /// Where the box stood last.
    pub at: Option<Rect>,
    ghost: Arc<Mutex<(String, String)>>,
    vim: Option<crate::vim::Vim>,
    /// What stood in the box when dictation began.
    before: Option<String>,
}
pub fn used(v: &View) -> f64 {
    v.st["contextUsage"]["percent"].as_f64().unwrap_or(0.0)
}
pub fn on(v: &View, key: &str) -> bool {
    v.st[key] == true
}
fn modes(kit: &mut Kit, v: &View) -> Vec<String> {
    [(v.vibe(), "Vibe"), (on(v, "planModeEnabled"), "Plan"), (v.told()["precise"] == true, "Precise"), (on(v, "advisorEnabled"), "Advisor"), (v.st["fastModeActive"].as_bool().unwrap_or(on(v, "fastModeEnabled")), "Fast"), (on(v, "slowModeEnabled"), "Slow"), (on(v, "computerActive"), "Computer")]
        .into_iter().filter(|m| m.0).map(|m| m.1.to_string()).chain(crate::role::now(v)).chain(crate::plugs::added(kit).switches.iter().filter(|s| v.status.get(&s.status).is_some_and(|t| !t.is_empty())).map(|s| s.name.clone())).collect()
}
/// The model of the session: what omp says, or what the file says before omp runs. Never another model's name, such as the advisor's.
pub fn model_of(v: &View) -> String {
    let saved = v.convo.items.iter().rev().find_map(|i| if let Kind::Assistant { model, .. } = &i.kind { Some(model.as_str()).filter(|m| !m.is_empty()) } else { None });
    v.st["model"]["name"].as_str().or(saved).unwrap_or("Model").trim_start_matches("Claude ").into()
}
fn levels(v: &View) -> Vec<String> {
    v.st["thinkingLevels"].as_array().into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect()
}
fn slash(h: &Hand, id: &str, line: &str) {
    let (me, id, line) = (h.clone(), id.to_string(), line.to_string());
    h.run(async move { me.prompt(&id, &line, vec![], None).await });
}
pub fn quietly(h: &Hand, id: &str, line: &str) {
    let (me, id, line) = (h.clone(), id.to_string(), line.to_string());
    h.run(async move { me.quietly(&id, &line).await });
}
pub fn command(h: &Hand, id: &str, kind: &'static str, args: Value) {
    let (me, id) = (h.clone(), id.to_string());
    h.run(async move { me.command(&id, kind, args).await });
}

#[allow(clippy::too_many_arguments)]
pub fn dock(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, s: &mut Composer, drum: &mut Drum, stage: &mut Stage, bottom: f32, x: f32, w: f32, roomy: bool, end: bool, front: bool) -> f32 {
    let look = kit.look;
    let ctx = ui.ctx().clone();
    let key = v.path.clone().unwrap_or_else(|| v.cwd.clone());
    if s.of != v.id {
        *s = Composer { of: v.id.clone(), ..Composer::default() };
        kit.kept.written = true;
        if !kit.kept.drafts.contains_key(&v.id) {
            kit.kept.drafts.insert(v.id.clone(), crate::pics::strip(d.prefs.drafts.get(&key).map_or("", String::as_str), v.images.len()));
        }
    }
    let mut text = kit.kept.drafts.get(&v.id).cloned().unwrap_or_default();
    let was = text.clone();
    let id = Id::unique(("message box", &v.id));
    crate::pics::place(&ctx, id, kit.kept, &v.id, &mut text, v.images.len());
    let shell = text.starts_with('!');
    let running = on(v, "isStreaming");

    // keys the field would keep for itself
    let mine = ctx.memory(|m| m.has_focus(id));
    let mut send: Option<Option<&'static str>> = None;
    let mut stop = false;
    let mut caret = None;
    if d.current == v.id && std::mem::take(&mut kit.kept.written) {
        s.focus = true;
        caret = Some(text.chars().count());
    }
    if let (Some(b), Some((said, end))) = (&s.before, &d.dictated) {
        text = [b.trim_end(), said].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
        caret = Some(text.chars().count());
        if *end {
            s.before = None;
        }
        kit.later(|_, d, _| d.dictated = None);
    }
    let set = |k: &str| &d.settings[k]["value"];
    if (set("tui.vimMode") == true) != s.vim.is_some() {
        s.vim = (set("tui.vimMode") == true).then(|| { let mut m = crate::vim::Vim::default(); m.on = set("tui.vimStartMode") == "normal"; m });
    }
    let open = !s.hints.is_empty();
    if mine {
        let take = |m: Modifiers, k: Key| ctx.input_mut(|i| if (m, k) == (Modifiers::NONE, Key::Enter) { enter(i) } else { i.consume_key(m, k) });
        if open {
            if take(Modifiers::NONE, Key::ArrowDown) {
                s.chosen = (s.chosen + 1) % s.hints.len();
            }
            if take(Modifiers::NONE, Key::ArrowUp) {
                s.chosen = (s.chosen + s.hints.len() - 1) % s.hints.len();
            }
            if take(Modifiers::NONE, Key::Escape) {
                s.hints.clear();
            }
        }
        if let Some(h) = s.hints.get(s.chosen).cloned() {
            let whole = s.asked.as_ref().is_some_and(|(t, c)| token(t, *c) == h.put.trim());
            if take(Modifiers::NONE, Key::Tab) || !whole && take(Modifiers::NONE, Key::Enter) {
                caret = Some(put(&mut text, s, &h));
            }
        } else {
            let ghost = s.ghost.lock().unwrap().clone();
            if !ghost.1.is_empty() && ghost.0 == text && take(Modifiers::NONE, Key::Tab) {
                text.push_str(&ghost.1);
                caret = Some(text.chars().count());
                let (h, view, args) = (kit.hand.clone(), v.id.clone(), json!({ "text": was, "cursor": was.encode_utf16().count(), "suggestion": ghost.1, "accepted": true }));
                kit.hand.run(async move { let _ = h.rpc(&view, "predict_word_feedback", args).await; Ok(()) });
            }
        }
        if let Some(vim) = &mut s.vim {
            vim_keys(&ctx, id, vim, &mut text);
        }
        let (ctrl, plain) = (take(Modifiers::CTRL, Key::Enter), Modifiers::NONE);
        if ctrl {
            send = Some(running.then_some("followUp"));
        } else if take(Modifiers::ALT, Key::Enter) {
            send = Some(Some("followUp"));
        } else if d.prefs.enter_sends && take(plain, Key::Enter) {
            send = Some(None);
        } else if take(plain, Key::Enter) {
            // Enter is a new line here; the field itself only knows Shift and Enter.
            ctx.input_mut(|i| i.events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::SHIFT }));
        }
        if running && s.tab.is_none() && !open && kit.kept.menu.is_none() && take(plain, Key::Escape) {
            stop = true;
        }
        let past = &d.prefs.history;
        if s.hints.is_empty() && (s.past.is_some() || text.is_empty()) {
            let to = s.past.map_or(0, |p| p + 1);
            if to < past.len() && take(plain, Key::ArrowUp) {
                (s.past, text) = (Some(to), past[to].clone());
                caret = Some(text.chars().count());
                s.asked = Some((text.clone(), text.chars().count()));
            } else if let Some(p) = s.past && take(plain, Key::ArrowDown) {
                s.past = p.checked_sub(1);
                text = s.past.map_or(String::new(), |p| past[p].clone());
                caret = Some(text.chars().count());
                s.asked = Some((text.clone(), text.chars().count()));
            }
        }
    }

    // the box, from its lower end up
    let inner = w - 24.0;
    let set = crate::chat::said_with(kit, &text, 14.0, inner - 16.0, Some((ui.painter(), v.images.len())));
    let lines = ui.painter().layout_job(set).size().y.clamp(23.1, ctx.content_rect().height() * 0.45);
    let extras = if v.extras.is_empty() { 0.0 } else { 44.0 };
    let well_key = s.tab.map(|t| format!("well {t}"));
    let well_to = well_key.as_ref().map_or(0.0, |k| kit.kept.tall.get(k).map_or(0.0, |t| t.1 + 12.0));
    let well = ctx.animate_value_with_time(id.with("well"), well_to, if kit.moving { 0.28 } else { 0.0 });
    let tall = 16.0 + well + extras + lines + 8.0 + 36.0 + 12.0;
    let r = Rect::from_min_size(pos2(x, bottom - tall), vec2(w, tall));
    s.at = Some(r);
    // An open tab at either end runs straight down into the box.
    let corner = CornerRadius { nw: if s.tab == Some("model") { 0 } else { 20 }, ne: if s.tab == Some("session") { 0 } else { 20 }, sw: 20, se: 20 };
    ui.painter().rect_filled(r, corner, look.lift);
    if shell {
        ui.painter().rect_stroke(r, 20.0, Stroke::new(1.0, look.accent.gamma_multiply(0.6)), StrokeKind::Inside);
    }
    ui.interact(r, id.with("box"), Sense::click());
    if let Some(t) = s.tab {
        let mut c = ui.new_child(UiBuilder::new().id_salt("well").max_rect(Rect::from_min_size(r.min + vec2(18.0, 14.0), vec2(w - 36.0, 4000.0))));
        c.set_clip_rect(Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + 16.0 + well)));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let from = c.cursor().min.y;
        page(&mut c, kit, d, v, s, t, w - 36.0);
        kit.kept.tall.insert(format!("well {t}"), (0, c.min_rect().max.y - from));
        let out = ctx.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|q| r.expand2(vec2(0.0, 40.0)).contains(q)));
        if (out && kit.kept.menu.is_none()) || ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            s.tab = None;
            s.focus = true;
        }
    }
    let y = r.min.y + 16.0 + well;
    if extras > 0.0 {
        attached(ui, kit, v, pos2(r.min.x + 14.0, y), inner);
    }
    let area = Rect::from_min_size(pos2(r.min.x + 20.0, y + extras), vec2(inner - 16.0, lines));
    let mut c = ui.new_child(UiBuilder::new().id_salt("entry").max_rect(area));
    c.set_clip_rect(area.expand2(vec2(4.0, 2.0)));
    let hint = if !v.asks.is_empty() { "Answer above, or say it here" } else if running { "Add something, or press Esc to stop" } else if v.vibe() { "Give a direction" } else if on(v, "planModeEnabled") { "What should be planned?" } else { "What next?" };
    let out = ScrollArea::vertical().id_salt("entry").max_height(lines).show(&mut c, |ui| write_with(ui, kit, id, &mut text, hint, 14.0, inner - 16.0, true, &v.images)).inner;
    // Tab completes and never walks off to the buttons. An empty box lets it go, and Shift with Tab always does.
    let tab = !text.is_empty() && !ctx.input(|i| i.modifiers.shift);
    ctx.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { tab, horizontal_arrows: true, vertical_arrows: true, escape: true }));
    if out.response.response.has_focus() && let Some(pic) = ctx.input(|i| i.events.iter().find_map(|e| if let Event::PasteImage(p) = e { Some(p.clone()) } else { None })) {
        let (h, view) = (kit.hand.clone(), v.id.clone());
        kit.later(move |_, _, _| crate::attach::pasted(&h, pic, move |d, i| if let Some(v) = d.view_mut(&view) { v.images.push(i) }));
    }
    // All of the box is its field, not only the lines that are written.
    in_field(ui, kit, &out.response.response.clone().with_new_rect(r), false);
    if let Some(n) = caret {
        let mut st = text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(text::CCursorRange::one(text::CCursor::new(n))));
        st.store(&ctx, id);
        ctx.request_repaint();
    }
    // Typing goes to the box unless something else was chosen for it.
    if s.focus || front && ctx.memory(|m| m.focused().is_none()) && v.asks.is_empty() {
        out.response.request_focus();
        s.focus = false;
    }
    let at = out.cursor_range.map_or(text.chars().count(), |c| usize::from(c.primary.index));
    if out.response.changed() {
        s.past = None;
        // omp takes a few seconds to start; typing is the first sign it will be needed.
        if v.tab.is_none() && !v.starting {
            let (h, view) = (kit.hand.clone(), v.id.clone());
            kit.later(move |_, _, _| { let me = h.clone(); h.run(async move { me.ensure(&view).await }) });
        }
        predict(kit, d, v, s, &text, at);
    }
    if mine || out.response.changed() {
        suggest(kit, v, s, &text, at);
    }
    let ghost = s.ghost.lock().unwrap().clone();
    if ghost.0 == text && !ghost.1.is_empty() && s.hints.is_empty() {
        let end = out.galley.pos_from_cursor(text::CCursor::new(at));
        ui.painter().with_clip_rect(area).text(out.galley_pos + end.min.to_vec2(), Align2::LEFT_TOP, &ghost.1, sans(14.0), look.ink3);
    }

    if s.vim.as_ref().is_some_and(|v| v.on) && mine {
        // In normal mode the caret covers the sign it stands on.
        let at = |n| out.galley.pos_from_cursor(text::CCursor::new(n)).translate(out.galley_pos.to_vec2());
        let (a, b) = (at(at_now(&out, &text)), at(at_now(&out, &text) + 1));
        ui.painter().with_clip_rect(area).rect_filled(a.with_max_x(if b.min.y == a.min.y && b.min.x > a.min.x { b.min.x } else { a.min.x + 8.0 }), 2.0, look.accent.gamma_multiply(0.45));
    }

    // the row under the text
    let y = r.max.y - 30.0;
    let clip = button(ui, kit, pos2(r.min.x + 30.0, y), 36.0, "paperclip", "Attach");
    if clip.clicked() {
        let id = v.id.clone();
        crate::attach::offer(kit, clip.rect.left_top() + vec2(0.0, -88.0), v.cwd.clone(), move |d, t| if let Some(v) = d.view_mut(&id) { crate::attach::toggle(&mut v.images, &mut v.extras, t) });
    }
    if button(ui, kit, pos2(r.min.x + 68.0, y), 36.0, "square-slash", "Commands (/)").clicked() {
        if text.is_empty() {
            text = "/".into();
        }
        kit.kept.written = true;
        let (h, view) = (kit.hand.clone(), v.id.clone());
        kit.hand.run(async move { h.ensure(&view).await });
    }
    let mut left = r.min.x + 106.0;
    for (i, b) in crate::plugs::added(kit).buttons.iter().enumerate() {
        if ui.push_id(i, |ui| button(ui, kit, pos2(left, y), 36.0, &b.icon, &format!("{} ({})", b.name, b.from))).inner.clicked() {
            slash(kit.hand, &v.id, &b.run);
        }
        left += 38.0;
    }
    if on(v, "dictationAvailable") {
        let hit = button(ui, kit, pos2(left, y), 36.0, "mic", if s.before.is_some() { "Stop dictation" } else { "Dictate with the computer's microphone" });
        if s.before.is_some() {
            art::icon(ui.painter(), "mic", hit.rect.center(), 17.0, look.accent);
        }
        if hit.clicked() {
            let (h, view) = (kit.hand.clone(), v.id.clone());
            if s.before.is_some() {
                kit.hand.run(async move { h.rpc(&view, "dictation_stop", json!({})).await });
            } else {
                s.before = Some(text.clone());
                let take = format!("d{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis()));
                kit.hand.run(async move {
                    h.with(|d| d.dictated = None);
                    let r = h.rpc(&view, "dictation_start", json!({ "captureId": take })).await;
                    if r.is_err() {
                        h.with(|d| d.dictated = Some((String::new(), true)));
                    }
                    r
                });
            }
        }
        left += 38.0;
    }
    left -= 12.0;
    if let Some(vim) = &s.vim {
        let t = ui.painter().text(pos2(left, y), Align2::LEFT_CENTER, if vim.on { "NORMAL" } else { "INSERT" }, mono(12.25), look.ink3);
        left = ui.painter().text(pos2(t.max.x + 8.0, y), Align2::LEFT_CENTER, &vim.wait, mono(12.25), look.accent_text).max.x + 10.0;
    }
    if shell {
        ui.painter().text(pos2(left, y), Align2::LEFT_CENTER, "Runs in the shell. !! keeps it from omp.", sans(12.25), look.ink3);
    }
    let ready = !text.trim().is_empty() || !v.extras.is_empty();
    let halts = running && !ready;
    let mut right = r.max.x - 56.0;
    if running && ready {
        let w = wide(ui.painter(), "After this run", mid(14.0)) + 20.0;
        let l = Rect::from_min_size(pos2(right - w, y - 17.0), vec2(w, 34.0));
        let hit = press(ui, l, "later", "Send after this run");
        if hit.hovered() {
            ui.painter().rect_filled(l, 10.0, look.wash);
        }
        ui.painter().text(l.center(), Align2::CENTER_CENTER, "After this run", mid(14.0), if hit.hovered() { look.fg } else { look.ink2 });
        if hit.clicked() {
            send = Some(Some("followUp"));
        }
        right = l.min.x - 8.0;
    }
    if let Some((_, does)) = crate::chat::magic(&text).into_iter().find(|(w, _)| crate::chat::acts(d, &text[w.clone()])) {
        let w = wide(ui.painter(), does, sans(12.6));
        if right - w - 26.0 > left {
            ui.painter().text(pos2(right - 6.0, y), Align2::RIGHT_CENTER, does, sans(12.6), look.accent_text);
            let t = if kit.moving { kit.beat() } else { 0.0 };
            for i in 0..9 {
                let at = vec2((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0) * 4.6;
                let lit = 0.35 + 0.65 * (0.5 + 0.5 * (at.y.atan2(at.x) - t * 3.9).cos());
                ui.painter().circle_filled(pos2(right - w - 18.0, y) + at, 1.3, look.accent_text.gamma_multiply(lit));
            }
        }
    }
    let go = press(ui, Rect::from_center_size(pos2(r.max.x - 30.0, y), Vec2::splat(38.0)), "send", if halts { "Stop" } else if running { "Send now, at the next step" } else { "Send" });
    if ready || halts {
        ui.painter().circle_filled(go.rect.center(), 17.0, if halts { look.lift2 } else { look.accent });
    }
    if halts {
        ui.painter().rect_filled(Rect::from_center_size(go.rect.center(), Vec2::splat(11.0)), 3.0, look.fg);
    } else {
        art::icon(ui.painter(), "arrow-up", go.rect.center(), 17.0, if ready { look.on_accent } else { look.ink3 });
    }
    if go.clicked() {
        if halts { stop = true } else { send = Some(None) }
    }
    if stop {
        let (h, view) = (kit.hand.clone(), v.id.clone());
        kit.hand.run(async move {
            let r = h.rpc(&view, "abort_and_restore_queue", json!({})).await?;
            let back: Vec<Value> = ["steering", "followUp"].iter().flat_map(|k| r[*k].as_array().cloned().unwrap_or_default()).collect();
            let (mut said, mut pics) = (vec![], vec![]);
            for m in &back {
                said.extend(m["text"].as_str().map(|t| crate::pics::shift(t, pics.len())));
                pics.extend(images_of(&m["images"]));
            }
            h.with(|d| {
                if !said.is_empty() {
                    d.editor = Some((view.clone(), format!("{}\n\n", said.join("\n\n")), Join::Before));
                    d.returned = pics;
                }
            });
            Ok(())
        });
    }
    if let Some((id, line)) = d.typed.as_ref().filter(|t| t.0 == v.id) {
        crate::pages::open_typed(kit, id, line);
        kit.later(|_, d, _| d.typed = None);
    }
    if send.is_some() && v.images.is_empty() && v.extras.is_empty() && crate::pages::open_typed(kit, &v.id, text.trim()) {
        text.clear();
        s.hints.clear();
        s.past = None;
    } else if let Some(how) = send.filter(|_| ready) {
        // A shell command cannot take attachments, so they stay for the next message.
        let (said, pics) = if shell { (crate::pics::strip(&text, 0), vec![]) } else { crate::pics::settle(&text, &v.images) };
        let said = said.trim().to_string();
        let more = if shell { vec![] } else { v.extras.clone() };
        text.clear();
        kit.kept.placed.remove(&v.id);
        s.past = None;
        s.hints.clear();
        s.tab = None;
        s.asked = None;
        let view = v.id.clone();
        kit.later(move |h, d, _| {
            if let Some(v) = d.view_mut(&view) && !shell {
                v.images.clear();
                v.extras.clear();
            }
            let me = h.clone();
            h.run(async move {
                let whole = with_extras(&said, &more);
                let r = me.prompt(&view, &whole, pics.clone(), how).await;
                if r.is_err() {
                    // Nothing typed is ever lost to a failed send.
                    me.with(|d| {
                        d.editor = Some((view.clone(), format!("{said}\n\n"), Join::Before));
                        d.returned = pics;
                        if let Some(v) = d.view_mut(&view) {
                            v.extras.splice(0..0, more);
                        }
                    });
                }
                r
            });
        });
    }
    if text != was {
        kit.kept.drafts.insert(v.id.clone(), text.clone());
        kit.later(move |_, d, _| {
            if text.is_empty() { drop(d.prefs.drafts.remove(&key)) } else { drop(d.prefs.drafts.insert(key, text)) }
        });
    }

    let mut top = r.min.y;
    top -= 36.0;
    tabs(ui, kit, d, v, s, Rect::from_min_size(pos2(x, top), vec2(w, 36.0)));
    top -= 8.0;
    if !s.hints.is_empty() && mine {
        hints(ui, kit, s, &mut top, x, w).into_iter().for_each(|h| {
            let mut t = kit.kept.drafts.get(&v.id).cloned().unwrap_or_default();
            let n = put(&mut t, s, &h);
            kit.kept.drafts.insert(v.id.clone(), t);
            let mut st = text_edit::TextEditState::load(&ctx, id).unwrap_or_default();
            st.cursor.set_char_range(Some(text::CCursorRange::one(text::CCursor::new(n))));
            st.store(&ctx, id);
            s.focus = true;
        });
    }

    // what waits its turn
    let queue: Vec<(&str, String, bool)> = {
        let list = |k: &str| v.queue[k].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect::<Vec<_>>();
        let fixed = v.queue["liveSteered"].as_u64().unwrap_or(0) as usize;
        list("steering").into_iter().enumerate().map(|(i, t)| ("steering", t, i < fixed)).chain(list("followUp").into_iter().map(|t| ("followUp", t, false))).collect()
    };
    for (n, (kind, said, fixed)) in queue.iter().enumerate().rev() {
        top -= 36.0;
        let y = top + 18.0;
        let end = ui.painter().text(pos2(x + 14.0, y), Align2::LEFT_CENTER, if *kind == "steering" { "Next step" } else { "After this" }, sans(12.25), look.ink3).max.x;
        cut(ui.painter(), pos2(end + 10.0, y), said, sans(14.0), look.ink2, w - (end - x) - 90.0);
        if *fixed {
            continue;
        }
        let view = v.id.clone();
        if ui.push_id(n, |ui| button(ui, kit, pos2(x + w - 24.0, y), 30.0, "pencil", "Take back and edit")).inner.clicked() {
            let (h, view, args, said) = (kit.hand.clone(), view.clone(), json!({ "message": said, "queue": kind }), said.clone());
            kit.hand.run(async move {
                let r = h.rpc(&view, "remove_queued_message", args).await?;
                if r["removed"] == true {
                    h.with(|d| (d.editor, d.returned) = (Some((view, said, Join::After)), images_of(&r["images"])));
                }
                Ok(())
            });
        }
        if *kind == "followUp" && ui.push_id(n, |ui| button(ui, kit, pos2(x + w - 56.0, y), 30.0, "arrow-up", "Send at the next step instead")).inner.clicked() {
            let (h, args) = (kit.hand.clone(), json!({ "message": said }));
            kit.hand.run(async move { h.rpc(&view, "promote_queued_message", args).await });
        }
    }
    let shown = crate::plugs::added(kit);
    for (_, lines) in v.widgets.iter().filter(|(k, _)| !shown.panels.iter().any(|p| p.widget == **k)).collect::<Vec<_>>().into_iter().rev() {
        let g = ui.painter().layout_job(say(&strip(&lines.join("\n")), mono(12.6), 19.0, look.ink2, w - 24.0));
        top -= g.size().y + 8.0;
        ui.painter().galley(pos2(x + 12.0, top), g, look.ink2);
    }
    top = crate::beside::strips(ui, kit, v, top, x, w);
    top = bars(ui, kit, v, top, x, w, roomy);
    top -= crate::chat::drum(ui, kit, v, drum, top, x, w, end);
    if v.vibe() && !roomy && !crate::chat::housed(kit, d, v) {
        top -= 40.0;
        let n = v.agents.values().filter(|a| crate::desk::tier(a).is_some()).count();
        let r = Rect::from_min_size(pos2(x, top), vec2(w, 40.0));
        let open = kit.is_open("stage", false);
        let hit = press(ui, r.with_max_x(r.max.x - 70.0), "stage", "Vibe");
        art::lettering(ui.painter(), r.min + vec2(14.0, 8.0), "vibe", 22.0, look.accent_text, 9.0);
        let busy = v.agents.values().filter(|a| crate::desk::tier(a).is_some() && card::running(a)).count();
        ui.painter().text(pos2(x + 72.0, r.center().y), Align2::LEFT_CENTER, match (n, busy) { (0, _) => "Say what you want; omp sends out workers.".to_string(), (n, 0) => format!("{n} ready for more"), (n, b) => format!("{b} of {n} at work") }, sans(14.0), if hit.hovered() { look.fg } else { look.ink2 });
        if link(ui, kit, pos2(r.max.x - 56.0, r.center().y), "Leave", look.accent_text).clicked() {
            quietly(kit.hand, &v.id, "/vibe");
        }
        if hit.clicked() {
            kit.turn("stage", !open);
        }
        if open {
            top -= stand(ui, kit, "stage tall", top, x, w, |ui, kit| {
                let r = ui.max_rect();
                let tall = crate::chat::stage(ui, kit, v, stage, r, false);
                ui.allocate_space(vec2(w, tall));
            });
        }
    }
    // What omp asks about a rule stands in the rule's own window while that is open.
    if let Some(a) = v.asks.first().filter(|_| !(kit.kept.sheet == Some("omfg") && crate::beside::rule_asks(v))) {
        top -= 8.0;
        let key = format!("ask {}", a["id"]);
        // A long question scrolls under the head of the chat instead of growing past it.
        let most = (top - 110.0).max(200.0);
        top -= stand(ui, kit, &key, top, x, w, |ui, kit| drop(ScrollArea::vertical().id_salt(&key).max_height(most).show(ui, |ui| ask(ui, kit, v, a, w, text_empty(&was)))));
    }
    top
}
fn id_of(what: &str, view: &str) -> Id {
    Id::unique((what, view))
}
fn at_now(out: &text_edit::TextEditOutput, text: &str) -> usize {
    out.cursor_range.map_or(text.chars().count(), |c| usize::from(c.primary.index))
}
/// Gives Vim the keys it has a use for, before the field sees them.
fn vim_keys(ctx: &Context, id: Id, vim: &mut crate::vim::Vim, text: &mut String) {
    let mut st = text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let mut at = st.cursor.char_range().map_or(text.chars().count(), |c| usize::from(c.primary.index).min(usize::from(c.secondary.index)));
    let was = at;
    let mut key = |vim: &mut crate::vim::Vim, k: &str| {
        let Some((t, n)) = vim.press(k, text, at) else { return false };
        (*text, at) = (t, n);
        true
    };
    ctx.input_mut(|i| i.events.retain_mut(|e| match e {
        Event::Key { key: Key::Escape, pressed: true, modifiers, .. } if modifiers.is_none() => {
            let ours = !vim.on || !vim.wait.is_empty();
            vim.on = true;
            vim.wait.clear();
            !ours
        }
        Event::Key { key: k, pressed: true, modifiers, .. } if vim.on && !modifiers.ctrl && !modifiers.alt && !modifiers.command => match k {
            Key::ArrowLeft => !key(vim, "ArrowLeft"),
            Key::ArrowRight => !key(vim, "ArrowRight"),
            Key::ArrowUp => !key(vim, "ArrowUp"),
            Key::ArrowDown => !key(vim, "ArrowDown"),
            Key::Home => !key(vim, "Home"),
            Key::End => !key(vim, "End"),
            Key::Backspace => !key(vim, "Backspace"),
            _ => true,
        },
        // What follows an `i` in the same moment is typed, so it stays.
        Event::Text(t) if vim.on => {
            let (mut any, mut rest) = (false, t.chars());
            while vim.on && let Some(c) = rest.next() {
                any |= key(vim, &c.to_string());
            }
            let left = rest.as_str().to_string();
            let keep = !any || !left.is_empty();
            if !left.is_empty() {
                *t = left;
            }
            keep
        }
        _ => true,
    }));
    if at != was {
        st.cursor.set_char_range(Some(text::CCursorRange::one(text::CCursor::new(at))));
        st.store(ctx, id);
    }
}
fn images_of(list: &Value) -> Vec<Image> {
    list.as_array().into_iter().flatten().filter_map(|i| Some(Image { data: i["data"].as_str()?.into(), mime: i["mimeType"].as_str()?.into() })).collect()
}
fn text_empty(t: &str) -> bool {
    t.trim().is_empty()
}

/// What goes along with a message, as omp reads it: `@` before a place on disk, a link as it is.
pub fn with_extras(said: &str, more: &[Extra]) -> String {
    let more = more.iter().map(|x| if x.kind == "link" { x.text.clone() } else { mention(&x.text).trim().to_string() }).collect::<Vec<_>>().join(" ");
    [said, &more].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(if said.starts_with('/') { " " } else { "\n\n" })
}
fn attached(ui: &mut Ui, kit: &mut Kit, v: &View, at: Pos2, w: f32) {
    let look = kit.look;
    let mut x = at.x;
    for (i, e) in v.extras.iter().enumerate() {
        let (icon, name) = (match e.kind { "link" => "link", "folder" => "folder", _ => "file" }, e.name.clone());
        let tw = wide(ui.painter(), &name, sans(13.0)).min(180.0);
        let r = Rect::from_min_size(pos2(x, at.y), vec2(tw + 62.0, 34.0));
        if r.max.x > at.x + w {
            break;
        }
        let hit = press(ui, r, ("extra", i), &format!("Take out {name}"));
        ui.painter().rect_filled(r, 11.0, if hit.hovered() { look.glow } else { look.wash });
        art::icon(ui.painter(), icon, pos2(r.min.x + 17.0, r.center().y), 14.0, look.ink2);
        cut(ui.painter(), pos2(r.min.x + 32.0, r.center().y), &name, sans(13.0), look.fg, 180.0);
        art::icon(ui.painter(), "x", pos2(r.max.x - 15.0, r.center().y), 12.0, look.ink3);
        if hit.clicked() {
            let id = v.id.clone();
            kit.later(move |_, d, _| if let Some(v) = d.view_mut(&id) {
                v.extras.remove(i);
            });
        }
        x = r.max.x + 6.0;
    }
}

fn tabs(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, s: &mut Composer, r: Rect) {
    let look = kit.look;
    let y = r.center().y;
    let mut x = r.min.x;
    let has = |k: &str| d.prefs.segments.iter().any(|s| s == k);
    let mut chosen = None;
    let open = s.tab;
    let first = if has("model") { "model" } else if has("thinking") && !levels(v).is_empty() { "effort" } else { "modes" };
    let mut tab = |ui: &Ui, x: &mut f32, id: &'static str, text: &str, label: String, lead: f32, tint: Option<Color32>| -> Rect {
        // The outer tabs share the box's side.
        let (l, e) = (if id == first { 30.0 } else { 14.0 }, if id == "session" { 30.0 } else { 14.0 });
        let w = wide(ui.painter(), text, mid(14.0)).min(220.0) + lead + l + e;
        let t = Rect::from_min_size(pos2(*x, r.min.y), vec2(w, 36.0));
        let hit = press(ui, t, ("tab", id), &label);
        if s.tab == Some(id) {
            ui.painter().rect_filled(t, CornerRadius { nw: 14, ne: 14, sw: 0, se: 0 }, look.lift);
            for (at, side) in [(t.left_bottom(), -1.0), (t.right_bottom(), 1.0)].into_iter().filter(|c| if c.1 < 0.0 { id != first } else { id != "session" }) {
                // The inner corner where the tab meets the box: a square less a quarter of a circle.
                let mut line = vec![at];
                line.extend((0..=8).map(|i| { let a = i as f32 / 8.0 * std::f32::consts::FRAC_PI_2; at + vec2(side * 12.0 * (1.0 - a.cos()), -12.0 * (1.0 - a.sin())) }));
                (1..line.len() - 1).for_each(|i| { ui.painter().add(Shape::convex_polygon(vec![at, line[i], line[i + 1]], look.lift, Stroke::NONE)); });
            }
        }
        cut(ui.painter(), pos2(t.min.x + l + lead, y), text, mid(14.0), if let Some(c) = tint { c } else if s.tab == Some(id) || hit.hovered() { look.fg } else { look.ink2 }, 220.0);
        if hit.clicked() {
            chosen = Some(id);
        }
        *x = t.max.x + 2.0;
        t
    };
    if has("model") {
        let m = model_of(v);
        tab(ui, &mut x, "model", &m, format!("Model: {m}"), 0.0, None);
    }
    let all = levels(v);
    if has("thinking") && !all.is_empty() {
        let (set, now) = (v.st["configuredThinkingLevel"].as_str(), v.st["thinkingLevel"].as_str().unwrap_or("off"));
        let auto = set == Some("auto");
        let name = if auto { format!("Auto, {}", level_name(now).to_lowercase()) } else { level_name(set.unwrap_or(now)).to_string() };
        let t = tab(ui, &mut x, "effort", &name, format!("Effort: {name}"), 44.0, None);
        let can: Vec<&String> = all.iter().filter(|l| *l != "auto").collect();
        let k = can.iter().position(|l| *l == now).map_or(0.0, |i| i as f32 / (can.len() - 1).max(1) as f32);
        let spot = Rect::from_min_size(pos2(t.min.x + if first == "effort" { 30.0 } else { 14.0 }, y - 8.0), vec2(36.0, 16.0));
        well::halftone(ui, kit, id_of("effort dots", &v.id), spot, well::Shades { value: 0.12 + k * 0.88, auto, stops: can.len(), cell: 4.0, live: v.busy() || open == Some("effort") });
    }
    let m = modes(kit, v);
    let name = match m.len() { 0 => "Modes".to_string(), 1 => m[0].clone(), n => format!("{n} modes") };
    tab(ui, &mut x, "modes", &name, "Modes".into(), 0.0, (!m.is_empty()).then_some(look.accent_text));
    let changes = v.git["status"].as_str().map_or(0, |s| s.lines().filter(|l| !l.is_empty()).count());
    let told: Vec<String> = d.prefs.segments.iter().filter_map(|k| match k.as_str() {
        "path" => Some(name_of(&v.cwd).into()),
        "git" => v.git["branch"].as_str().map(|b| if changes > 0 { format!("{b} ±{changes}") } else { b.into() }),
        "context" => v.st["contextUsage"].is_object().then(|| format!("Context {}%", used(v).round())),
        "cost" => v.stats["cost"].as_f64().filter(|c| *c > 0.0).map(money),
        "speed" => v.st["tokensPerSecond"].as_f64().filter(|c| *c > 0.0).map(|t| format!("{} tok/s", t.round())),
        _ => None,
    }).collect();
    let told = if told.is_empty() { "Session".to_string() } else { told.join("  ") };
    let left = x + 12.0;
    let mut x = r.max.x - wide(ui.painter(), &told, mid(14.0)).min(220.0) - 44.0;
    let mut bars = well::bars(kit, d, v);
    let size = |b: &[Value]| b.iter().map(|l| well::bar_width(ui.painter(), l) + 16.0).sum::<f32>() - 16.0;
    while !bars.is_empty() && x - size(&bars) - 30.0 < left {
        bars.pop();
    }
    if !bars.is_empty() {
        let mut at = x - size(&bars) - 30.0;
        let label = bars.iter().map(|l| format!("{} {}% used", l["label"].as_str().unwrap_or_default(), (crate::providers::spent(l).unwrap_or(0.0) * 100.0).round())).collect::<Vec<_>>().join(", ");
        let t = tab(ui, &mut at, "usage", "", format!("Plan limits: {label}"), size(&bars), None);
        let mut q = pos2(t.min.x + 14.0, y);
        for l in &bars {
            well::bar(ui.painter(), look, q, l);
            q.x += well::bar_width(ui.painter(), l) + 16.0;
        }
    }
    tab(ui, &mut x, "session", &told, format!("Session: {}% of the context used", used(v).round()), 0.0, (used(v) > 80.0).then_some(look.warn));
    if let Some(id) = chosen {
        s.tab = if s.tab == Some(id) { None } else { Some(id) };
        s.find.clear();
        s.picker = Default::default();
        if v.tab.is_none() && !v.starting {
            let (h, view) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.ensure(&view).await });
        }
    }
}

// ---- suggestions ----

/// From the caret back to the `/` or `@` being typed.
fn token(text: &str, at: usize) -> String {
    let before: String = text.chars().take(at).collect();
    if let Some(rest) = before.strip_prefix('/') {
        let spaces = rest.matches(char::is_whitespace).count();
        if spaces == 0 || spaces == 1 && rest.contains(' ') && !rest.starts_with(' ') {
            return before;
        }
    }
    let from = before.rfind(char::is_whitespace).map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8));
    if before[from..].starts_with('@') { before[from..].into() } else { String::new() }
}
fn put(text: &mut String, s: &mut Composer, h: &Hint) -> usize {
    let at = s.asked.as_ref().map_or(text.chars().count(), |a| a.1);
    let gone = token(text, at).chars().count();
    let chars: Vec<char> = text.chars().collect();
    let (before, after): (String, String) = (chars[..at.min(chars.len()) - gone.min(at)].iter().collect(), chars[at.min(chars.len())..].iter().collect());
    *text = format!("{before}{}{after}", h.put);
    s.hints.clear();
    s.asked = None;
    before.chars().count() + h.put.chars().count()
}
fn suggest(kit: &mut Kit, v: &View, s: &mut Composer, text: &str, at: usize) {
    if s.asked.as_ref().is_some_and(|a| a.0 == text && a.1 == at) {
        return;
    }
    let t = token(text, at);
    let mut found = vec![];
    if t.starts_with('/') && v.commands.is_empty() {
        // omp is still starting: ask again with the next drawing.
        s.hints.clear();
        return;
    }
    if let Some(rest) = t.strip_prefix('/') {
        let field = |c: &Value, k: &str| c[k].as_str().unwrap_or_default().to_string();
        if let Some((name, sub)) = rest.split_once(' ') {
            if let Some(c) = v.commands.iter().find(|c| c["name"] == name) {
                found = rank(c["subcommands"].as_array().map_or(&[][..], |l| l), sub, |c| field(c, "name")).iter().map(|c| Hint { put: format!("/{name} {} ", field(c, "name")), label: field(c, "name"), more: c["description"].as_str().or(c["usage"].as_str()).unwrap_or_default().into(), tag: String::new() }).collect();
            }
        } else {
            let all = |c: &Value| format!("{} {}", field(c, "name"), c["aliases"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
            found = rank(&v.commands, rest, all).iter().map(|c| Hint { put: format!("/{} ", field(c, "name")), label: format!("/{}", field(c, "name")), more: field(c, "description"), tag: Some(field(c, "source")).filter(|t| t != "builtin").unwrap_or_default() }).collect();
        }
    } else if let Some(q) = t.strip_prefix('@') {
        let Some(list) = kit.get("files", json!({ "cwd": v.cwd }), 30) else {
            // Not here yet: ask again with the next drawing.
            s.hints.clear();
            return;
        };
        let list: Vec<String> = list.unwrap_or_default().as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
        found = rank(&list, q, String::clone).iter().take(60).map(|f| Hint { put: mention(f), label: name_of(f).into(), more: f.clone(), tag: String::new() }).collect();
    }
    found.truncate(60);
    (s.hints, s.chosen) = (found, 0);
    s.asked = Some((text.into(), at));
}
fn hints(ui: &mut Ui, kit: &mut Kit, s: &mut Composer, top: &mut f32, x: f32, w: f32) -> Option<Hint> {
    let look = kit.look;
    let tall = (s.hints.len() as f32 * 38.0 + 16.0).min(380.0).min(ui.ctx().content_rect().height() * 0.46);
    let r = Rect::from_min_size(pos2(x, *top + 44.0 - tall), vec2(w, tall));
    let mut done = None;
    Area::new(id_of("hints", &s.of)).order(Order::Foreground).fixed_pos(r.min).show(ui.ctx(), |ui| {
        ui.allocate_space(r.size());
        ui.painter().add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 18.0));
        ui.painter().rect_filled(r, 18.0, look.lift2);
        let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink(8.0)));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        let was = c.ctx().data(|d| d.get_temp::<usize>(Id::unique("hint at")));
        ScrollArea::vertical().id_salt("hints").show(&mut c, |ui| {
            for (i, h) in s.hints.iter().enumerate() {
                let (_, row) = ui.allocate_space(vec2(w - 16.0, 38.0));
                if i == s.chosen && was != Some(i) {
                    ui.scroll_to_rect(row, None);
                    ui.data_mut(|d| d.insert_temp(Id::unique("hint at"), i));
                }
                if !ui.is_rect_visible(row) {
                    continue;
                }
                let hit = ui.interact(row, ui.scope_id().with(("hint", i)), Sense::click());
                hit.widget_info(|| WidgetInfo::selected(Role::Button, true, i == s.chosen, &h.label));
                if hit.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                    s.chosen = i;
                }
                if i == s.chosen {
                    ui.painter().rect_filled(row, 12.0, look.wash);
                }
                let end = cut(ui.painter(), pos2(row.min.x + 12.0, row.center().y), &h.label, mid(14.0), if i == s.chosen { look.accent_text } else { look.fg }, 240.0).max.x;
                let tag = wide(ui.painter(), &h.tag, sans(12.25));
                cut(ui.painter(), pos2(end + 12.0, row.center().y), &h.more, sans(14.0), look.ink3, row.max.x - end - tag - 40.0);
                ui.painter().text(pos2(row.max.x - 12.0, row.center().y), Align2::RIGHT_CENTER, &h.tag, sans(12.25), look.ink3);
                if hit.clicked() {
                    done = Some(h.clone());
                }
            }
        });
    });
    done
}
/// omp guesses how the word goes on; Tab takes the guess.
fn predict(kit: &Kit, d: &Desk, v: &View, s: &mut Composer, text: &str, at: usize) {
    *s.ghost.lock().unwrap() = Default::default();
    if !d.prefs.predict || v.tab.is_none() || !v.st["sessionId"].is_string() || text.trim().is_empty() || at != text.chars().count() || text.starts_with('/') {
        return;
    }
    let (h, view, text, ghost) = (kit.hand.clone(), v.id.clone(), text.to_string(), s.ghost.clone());
    ghost.lock().unwrap().0 = text.clone();
    kit.hand.run(async move {
        tokio::time::sleep(std::time::Duration::from_millis(90)).await;
        if ghost.lock().unwrap().0 != text {
            return Ok(());
        }
        if let Ok(r) = h.rpc(&view, "predict_word", json!({ "text": text, "cursor": text.encode_utf16().count() })).await {
            let mut g = ghost.lock().unwrap();
            if g.0 == text {
                g.1 = r["suffix"].as_str().unwrap_or_default().into();
            }
        }
        h.with(|_| ());
        Ok(())
    });
}

// ---- what the box opens ----

fn page(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, s: &mut Composer, tab: &str, w: f32) {
    let look = kit.look;
    match tab {
        "model" => {
            if well::models(ui, kit, d, v, &mut s.picker, &mut s.find, w) {
                s.tab = None;
                s.focus = true;
            }
        }
        "effort" => {
            let all = levels(v);
            let now = v.st["thinkingLevel"].as_str().unwrap_or("off");
            if all.iter().all(|l| l == "auto") {
                let (_, r) = ui.allocate_space(vec2(w, 30.0));
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, if v.starting { "Starting omp" } else { "This model has no effort to set." }, sans(14.0), look.ink3);
            } else if let Some(level) = well::dial(ui, kit, &mut s.dial, &all, v.st["configuredThinkingLevel"].as_str().unwrap_or(now), now, w) {
                command(kit.hand, &v.id, "set_thinking_level", json!({ "level": level }));
            }
        }
        "usage" => if well::usage(ui, kit, d, v, w) {
            s.tab = None;
        },
        "modes" => {
            let id = v.id.clone();
            let (vibe, plan, precise) = (v.vibe(), on(v, "planModeEnabled"), v.told()["precise"] == true);
            let taken = |own: bool, others: [(bool, &'static str); 2]| if own { None } else { others.into_iter().find(|o| o.0).map(|o| format!("Not while {} is on", o.1)) };
            let own = crate::plugs::added(kit);
            let says: Vec<String> = own.switches.iter().map(|f| if f.say.is_empty() { format!("From {}", f.from) } else { f.say.clone() }).collect();
            let mut rows: Vec<(&str, &str, &str, bool, Option<String>)> = vec![
                ("clipboard-list", "Plan", "Read only until you approve", plan, taken(plan, [(vibe, "Vibe"), (precise, "Precise")])),
                ("bot", "Vibe", "omp directs, its workers do the work", vibe, taken(vibe, [(plan, "Plan"), (precise, "Precise")])),
                ("crosshair", "Precise", "Checks itself for cut corners", precise, taken(precise, [(plan, "Plan"), (vibe, "Vibe")])),
                ("eye", "Advisor", "A second model reads along", on(v, "advisorEnabled"), None),
            ];
            if on(v, "fastModeSupported") || on(v, "fastModeEnabled") {
                rows.push(("zap", "Fast", "Quicker, at a higher price", on(v, "fastModeEnabled"), None));
            }
            if on(v, "slowModeSupported") {
                rows.push(("turtle", "Slow", "Cheaper, takes its time", on(v, "slowModeEnabled"), None));
            }
            rows.push(("monitor", "Computer", "Sees and uses your screen", on(v, "computerActive"), None));
            let built_in = rows.len();
            rows.extend(own.switches.iter().zip(&says).map(|(f, say)| (f.icon.as_str(), f.name.as_str(), say.as_str(), v.status.get(&f.status).is_some_and(|t| !t.is_empty()), None)));
            crate::role::of_session(ui, kit, v, w, 140.0, None);
            let (_, r) = ui.allocate_space(vec2(w, 13.0));
            ui.painter().hline(r.x_range().shrink(12.0), r.center().y - 2.0, Stroke::new(1.0, look.wash));
            for (n, pair) in rows.chunks(2).enumerate() {
                let (_, r) = ui.allocate_space(vec2(w, 56.0));
                for (i, (icon, name, text, is, off)) in pair.iter().enumerate() {
                    let c = Rect::from_min_size(r.min + vec2(i as f32 * (w / 2.0 + 3.0), 0.0), vec2(w / 2.0 - 3.0, 52.0));
                    let hit = press(ui, c, ("mode", n * 2 + i), name);
                    if hit.hovered() && off.is_none() {
                        ui.painter().rect_filled(c, 14.0, look.wash);
                    }
                    let y = c.center().y;
                    art::icon(ui.painter(), icon, pos2(c.min.x + 21.0, y), 17.0, if *is { look.accent } else { look.ink2 });
                    let dim = if off.is_some() { 0.55 } else { 1.0 };
                    ui.painter().text(pos2(c.min.x + 42.0, y - 10.0), Align2::LEFT_CENTER, name, mid(14.0), look.fg.gamma_multiply(dim));
                    cut(ui.painter(), pos2(c.min.x + 42.0, y + 9.0), off.as_deref().unwrap_or(text), sans(12.25), look.ink3, c.width() - 100.0);
                    switch(ui, kit, pos2(c.max.x - 28.0, y), *is, hit.id, dim);
                    if hit.clicked() && off.is_none() {
                        let to = !is;
                        let word = if to { "on" } else { "off" };
                        if let Some(f) = (n * 2 + i).checked_sub(built_in).map(|i| &own.switches[i]) {
                            quietly(kit.hand, &id, if to { &f.on } else { &f.off });
                            continue;
                        }
                        match *name {
                            "Plan" => slash(kit.hand, &id, &format!("/plan {word}")),
                            "Advisor" => slash(kit.hand, &id, &format!("/advisor {word}")),
                            "Vibe" => quietly(kit.hand, &id, "/vibe"),
                            "Precise" => quietly(kit.hand, &id, "/precise"),
                            "Fast" => command(kit.hand, &id, "set_fast_mode", json!({ "enabled": to })),
                            "Slow" => command(kit.hand, &id, "set_slow_mode", json!({ "enabled": to })),
                            _ => slash(kit.hand, &id, "/computer"),
                        }
                    }
                }
            }
            let talk = if v.live.is_some() { "End the talk" } else { "Talk to omp" };
            if let Some(t) = well::links(ui, kit, w, &["All modes and approvals", "Ask on the side", "Send later", talk]) {
                s.tab = None;
                match t {
                    "All modes and approvals" => kit.kept.sheet = Some("modes"),
                    "Ask on the side" => kit.kept.panel = Some("aside"),
                    "Send later" => kit.kept.sheet = Some("schedule"),
                    _ => kit.later(move |h, d, _| crate::beside::talk(h, d, &id)),
                }
            }
        }
        _ => if well::session(ui, kit, v, w) {
            s.tab = None;
        },
    }
    ui.add_space(6.0);
}
pub fn switch(ui: &Ui, kit: &mut Kit, mid: Pos2, on: bool, id: Id, dim: f32) {
    let look = kit.look;
    let k = ui.ctx().animate_bool_with_time(id.with("switch"), on, if kit.moving { 0.2 } else { 0.0 });
    let r = Rect::from_center_size(mid, vec2(36.0, 21.0));
    ui.painter().rect_filled(r, 10.5, crate::theme::blend(crate::theme::blend(look.bg, look.fg, 0.16), look.accent, k).gamma_multiply(dim));
    ui.painter().circle_filled(pos2(r.min.x + 10.5 + 15.0 * k, mid.y), 7.5, crate::theme::blend(look.ink2, look.on_accent, k).gamma_multiply(dim));
}

/// The models omp can use, by their makers; what you type looks through all of them.
pub fn models(ui: &mut Ui, kit: &mut Kit, d: &Desk, find: &mut String, w: f32, tall: f32, is: impl Fn(&Value) -> bool) -> Option<Value> {
    let look = kit.look;
    let all: Vec<&Value> = d.models.iter().filter(|m| m["kind"].as_str().is_none_or(|k| k == "chat")).collect();
    let mut makers: Vec<&str> = vec![];
    for m in &all {
        let p = m["provider"].as_str().unwrap_or_default();
        if !makers.contains(&p) {
            makers.push(p);
        }
    }
    let key = Id::unique("maker");
    let now = all.iter().find(|m| is(m)).and_then(|m| m["provider"].as_str());
    let maker = ui.data(|d| d.get_temp::<String>(key)).filter(|m| makers.contains(&m.as_str())).or(now.map(String::from)).or(makers.first().map(|m| m.to_string())).unwrap_or_default();
    let (_, bar) = ui.allocate_space(vec2(w, 40.0));
    let mut c = ui.new_child(UiBuilder::new().id_salt("makers").max_rect(bar));
    ScrollArea::horizontal().id_salt("makers").scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden).show(&mut c, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for m in &makers {
                let on = find.is_empty() && *m == maker;
                let (_, r) = ui.allocate_space(vec2(wide(ui.painter(), m, mid(14.0)) + 24.0, 34.0));
                let hit = press(ui, r, ("maker", m), m);
                if on || hit.hovered() {
                    ui.painter().rect_filled(r, 12.0, if on { look.glow } else { look.wash });
                }
                ui.painter().text(r.center(), Align2::CENTER_CENTER, m, mid(14.0), if on { look.accent_text } else { look.ink2 });
                if hit.clicked() {
                    find.clear();
                    ui.data_mut(|d| d.insert_temp(key, m.to_string()));
                }
            }
        });
    });
    let (_, r) = ui.allocate_space(vec2(w, 40.0));
    art::icon(ui.painter(), "search", pos2(r.min.x + 12.0, r.center().y), 15.0, look.ink3);
    let mut c = ui.new_child(UiBuilder::new().id_salt("find").max_rect(Rect::from_min_max(pos2(r.min.x + 30.0, r.min.y + 10.0), r.max)));
    let out = write_in(&mut c, kit, Id::unique("find model"), find, &format!("Search {} models", all.len()), 14.0, w - 40.0, false);
    if ui.memory(|m| m.focused().is_none()) {
        out.response.request_focus();
    }
    let rows: Vec<&Value> = if find.trim().is_empty() { all.iter().filter(|m| m["provider"] == maker.as_str()).copied().collect() } else { rank(&all, find, |m| format!("{} {}", m["name"].as_str().unwrap_or_default(), m["selector"].as_str().unwrap_or_default())).into_iter().take(40).collect() };
    if rows.is_empty() {
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        ui.painter().text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, if d.models.is_empty() { "Asking omp for its models…".into() } else { format!("No model matches “{find}”.") }, sans(14.0), look.ink3);
        return None;
    }
    let mut done = None;
    let first = !find.trim().is_empty() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let tall = (rows.len() as f32 * 38.0).min(tall);
    ScrollArea::vertical().id_salt(("models", &maker, find.is_empty())).max_height(tall).auto_shrink(false).show_rows(ui, 38.0, rows.len(), |ui, range| {
        for m in &rows[range] {
            let (_, r) = ui.allocate_space(vec2(w, 38.0));
            let name = m["name"].as_str().unwrap_or_default();
            let hit = press(ui, r, m["selector"].as_str(), name);
            if hit.hovered() {
                ui.painter().rect_filled(r, 10.0, look.wash);
            }
            let on = is(m);
            let mut end = cut(ui.painter(), pos2(r.min.x + 12.0, r.center().y), name, mid(14.0), if on { look.accent_text } else { look.fg }, w * 0.5).max.x;
            // Two of the same name are told apart by their ids.
            if rows.iter().filter(|x| x["name"] == m["name"]).count() > 1 {
                end = cut(ui.painter(), pos2(end + 10.0, r.center().y), m["id"].as_str().unwrap_or_default(), mono(12.0), look.ink3, w * 0.3).max.x;
            }
            if !find.is_empty() {
                cut(ui.painter(), pos2(end + 10.0, r.center().y), m["provider"].as_str().unwrap_or_default(), sans(12.25), look.ink3, 140.0);
            }
            if let Some(n) = m["contextWindow"].as_f64() {
                ui.painter().text(pos2(r.max.x - if on { 34.0 } else { 12.0 }, r.center().y), Align2::RIGHT_CENTER, format!("{} memory", compact(n).replace(".0", "")), sans(12.25), look.ink3);
            }
            if on {
                art::icon(ui.painter(), "check", pos2(r.max.x - 18.0, r.center().y), 15.0, look.accent);
            }
            if hit.clicked() {
                done = Some((*m).clone());
            }
        }
    });
    if first { rows.first().map(|m| (*m).clone()) } else { done }
}

// ---- what omp is held to ----

fn bars(ui: &mut Ui, kit: &mut Kit, v: &View, mut top: f32, x: f32, w: f32, _roomy: bool) -> f32 {
    let look = kit.look;
    let st = &v.st;
    let mut list: Vec<(&str, String, Option<f32>, String, Vec<(&str, &str)>)> = vec![];
    if on(v, "planModeEnabled") {
        list.push(("Plan", "omp reads and thinks. Nothing is changed until you approve the plan.".into(), None, String::new(), vec![("Leave", "/plan off")]));
    }
    let g = &st["goal"];
    if g["enabled"] == true || g["goal"]["status"] == "paused" {
        let g = &g["goal"];
        let n = |k: &str| g[k].as_f64().unwrap_or(0.0);
        let time = if n("timeUsedSeconds") >= 1.0 { format!(", {}", duration(n("timeUsedSeconds") * 1000.0).replace(".0", "")) } else { String::new() };
        let mut does = vec![];
        if !matches!(g["status"].as_str(), Some("complete" | "completed")) {
            does.push(if g["status"] == "paused" { ("Resume", "resume") } else { ("Pause", "pause") });
        }
        does.push(("Drop", "drop"));
        list.push(("Goal", g["objective"].as_str().unwrap_or_default().into(), g["tokenBudget"].as_f64().filter(|b| *b > 0.0).map(|b| (n("tokensUsed") / b).min(1.0) as f32), format!("{} tokens{time}", compact(n("tokensUsed"))), does));
    }
    if st["loop"].is_object() {
        let l = &st["loop"];
        let lim = &l["limit"];
        let n = |k: &str| lim[k].as_f64().unwrap_or(0.0);
        let state = match l["state"].as_str() { Some("waiting") => "Send a prompt and omp repeats it", Some("paused") => "Paused until your next message", _ => "Running" };
        let (left, at) = if lim["kind"] == "iterations" { (format!(", {} of {} rounds left", n("remaining"), n("initial")), Some(1.0 - n("remaining") / n("initial").max(1.0))) }
            else if lim.is_object() { let ms = (n("deadlineMs") - crate::convo::now_ms()).max(0.0); (format!(", {} left", duration(ms)), Some(1.0 - ms / n("durationMs").max(1.0))) } else { (String::new(), None) };
        let until = l["condition"]["command"].as_str().map_or(String::new(), |c| format!(", {} {c}", if l["condition"]["until"] == true { "until" } else { "while" }));
        list.push(("Loop", format!("{state}{left}{until}"), at.map(|a| a as f32), String::new(), vec![("Stop", "/loop off")]));
    }
    for (name, text, at, small, does) in list.into_iter().rev() {
        top -= if at.is_some() { 48.0 } else { 40.0 };
        let y = top + 20.0;
        let end = ui.painter().text(pos2(x + 14.0, y), Align2::LEFT_CENTER, name, mid(14.0), look.accent_text).max.x;
        let mut right = x + w - 14.0;
        for (label, op) in does.iter().rev() {
            right -= wide(ui.painter(), label, sans(14.0));
            if link(ui, kit, pos2(right, y), label, look.accent_text).clicked() {
                if name == "Goal" { command(kit.hand, &v.id, "goal", json!({ "op": op })) } else { slash(kit.hand, &v.id, op) }
            }
            right -= 16.0;
        }
        if !small.is_empty() {
            right = ui.painter().text(pos2(right, y), Align2::RIGHT_CENTER, small, sans(12.25), look.ink3).min.x - 12.0;
        }
        cut(ui.painter(), pos2(end + 12.0, y), &text, sans(14.0), look.ink2, right - end - 20.0);
        if let Some(k) = at {
            dots(ui.painter(), pos2(x + 12.0, y + 18.0), w - 24.0, k, look.accent, look.ink3.gamma_multiply(0.45));
        }
    }
    top
}

// ---- questions ----

/// Approves this one call. omp lists wider grants first, so the first option is not it.
pub fn once(a: &Value) -> Option<&str> {
    if a["approval"] != true {
        return None;
    }
    a["options"].as_array()?.iter().filter_map(Value::as_str).find(|o| matches!(o.to_ascii_lowercase().as_str(), "approve" | "approve once" | "approve file"))
}
pub fn reply_to(kit: &mut Kit, v: &View, a: &Value, r: Value) {
    let (id, a) = (v.id.clone(), a.clone());
    kit.later(move |h, d, _| h.answer(d, &id, &a, r));
}
pub fn ask(ui: &mut Ui, kit: &mut Kit, v: &View, a: &Value, w: f32, quiet: bool) {
    let look = kit.look;
    let from = ui.max_rect().min;
    let under = ui.painter().add(Shape::Noop);
    let key = format!("answer {}", a["id"]);
    let inner = w - 40.0;
    let (me, approval) = (Id::unique(&key), a["approval"] == true || a["planFilePath"].is_string());
    // The card itself takes the keys, never one of its buttons: a key meant for something else must not grant anything.
    let hold = ui.interact(Rect::from_min_size(from, vec2(w, 1.0)), me, Sense::focusable_noninteractive());
    if quiet && ui.data(|d| d.get_temp::<bool>(me)).is_none() {
        hold.request_focus();
    }
    ui.data_mut(|d| d.insert_temp(me, true));
    let esc = ui.memory(|m| m.has_focus(me)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if let Some(yes) = once(a) && ui.memory(|m| m.has_focus(me)) && ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers, .. } if modifiers.ctrl))) {
        reply_to(kit, v, a, json!({ "value": yes }));
    }
    let mut c = ui.new_child(UiBuilder::new().id_salt(&key).max_rect(Rect::from_min_size(from + vec2(20.0, 18.0), vec2(inner, 4000.0))));
    c.spacing_mut().item_spacing = Vec2::ZERO;
    let title = strip(a["title"].as_str().unwrap_or("omp asks"));
    let (first, rest) = title.split_once('\n').unwrap_or((&title, ""));
    let method = a["method"].as_str().unwrap_or_default();
    let head = |ui: &mut Ui, kit: &mut Kit, text: &str, icon: &str| {
        let top = ui.cursor().min;
        if approval {
            let t = kit.beat();
            art::island(ui.painter(), top + vec2(14.0, 11.0), 28.0, v.path.as_deref().unwrap_or(&v.id), look.warn, Some(t));
        } else {
            art::icon(ui.painter(), icon, top + vec2(9.0, 11.0), 18.0, look.accent);
        }
        let left = if approval { 40.0 } else { 28.0 };
        words(ui, kit, say(text, mid(15.4), 22.0, look.fg, inner - left - 30.0), left);
        ui.add_space(12.0);
    };
    let place = Where { cwd: &v.cwd, view: &v.id, explorer: "the file manager", git: &v.git };
    match method {
        "select" => {
            head(&mut c, kit, first, "message-circle-question-mark");
            if !rest.trim().is_empty() {
                // What would run is in plain sight, all of it.
                code(&mut c, kit, say(rest.trim_matches('\n'), mono(12.6), 20.2, look.fg, f32::INFINITY), 0.0, inner, true, 260.0, place);
                c.add_space(12.0);
            }
            let options: Vec<&str> = a["options"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            let detail = |i: usize| a["optionDetails"][i]["description"].as_str().unwrap_or_default();
            let row = options.len() <= 4 && !a["optionDetails"].is_array();
            let widths: f32 = options.iter().map(|o| wide(c.painter(), o, mid(14.0)) + 40.0).sum::<f32>() + if once(a).is_some() { 80.0 } else { 0.0 };
            if row && widths < inner {
                let (_, r) = c.allocate_space(vec2(inner, 38.0));
                let mut x = r.min.x;
                for (i, o) in options.iter().enumerate() {
                    let main = Some(*o) == once(a) || a["planFilePath"].is_string() && i == 0;
                    let low = o.to_lowercase();
                    let hit = pill(&c, kit, pos2(x, r.min.y), o, main, a["approval"] == true && (low.starts_with("deny") || low.starts_with("reject")));
                    x = hit.rect.max.x + 8.0;
                    if Some(*o) == once(a) {
                        x = c.painter().text(pos2(x, r.min.y + 18.0), Align2::LEFT_CENTER, "Ctrl Enter", mono(11.5), look.ink3).max.x + 14.0;
                    }
                    if hit.clicked() {
                        reply_to(kit, v, a, json!({ "value": o }));
                    }
                }
            } else {
                let marks = a["markableCount"].as_u64().unwrap_or(options.len() as u64) as usize;
                for (i, o) in options.iter().enumerate() {
                    let marked = (a["selectionMarker"].is_string() && i < marks).then(|| a["checkedIndices"].as_array().is_some_and(|l| l.iter().any(|n| n.as_u64() == Some(i as u64))));
                    if option(&mut c, kit, i, o, detail(i), marked, a["selectionMarker"] == "checkbox", Some(*o) == once(a), inner).clicked() {
                        reply_to(kit, v, a, json!({ "value": o }));
                    }
                }
            }
        }
        "confirm" => {
            head(&mut c, kit, &title, "message-circle-question-mark");
            let text = a["message"].as_str().unwrap_or_default();
            if !text.is_empty() {
                words(&mut c, kit, say(text, sans(14.0), 21.0, look.ink2, inner), 0.0);
                c.add_space(12.0);
            }
            let (_, r) = c.allocate_space(vec2(inner, 38.0));
            let yes = pill(&c, kit, r.min, "Yes", true, false);
            let no = pill(&c, kit, pos2(yes.rect.max.x + 8.0, r.min.y), "No", false, false);
            if yes.clicked() || no.clicked() {
                reply_to(kit, v, a, json!({ "confirmed": yes.clicked() }));
            }
        }
        "input" | "editor" => {
            head(&mut c, kit, &title, "message-circle-question-mark");
            let many = method == "editor";
            let mut t = kit.kept.drafts.get(&key).cloned().unwrap_or_else(|| a["prefill"].as_str().unwrap_or_default().into());
            let id = me.with("field");
            let (_, r) = c.allocate_space(vec2(inner, if many { 180.0 } else { 42.0 }));
            c.painter().rect_filled(r, 12.0, look.wash);
            let mut f = c.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(14.0, 11.0))));
            let sent = if a["secret"] == true {
                // A secret is not shown, not remembered, and gone once it is sent.
                f.add(TextEdit::singleline(&mut t).id(id).password(true).frame(Frame::NONE).margin(Margin::ZERO).desired_width(inner - 28.0)).lost_focus() && f.input(|i| i.key_pressed(Key::Enter))
            } else {
                ScrollArea::vertical().id_salt("field").show(&mut f, |ui| write_in(ui, kit, id, &mut t, a["placeholder"].as_str().unwrap_or_default(), 14.0, inner - 28.0, many)).inner;
                f.memory(|m| m.has_focus(id)) && f.input_mut(|i| i.consume_key(if many { Modifiers::CTRL } else { Modifiers::NONE }, Key::Enter))
            };
            if f.memory(|m| m.has_focus(me)) {
                f.memory_mut(|m| m.request_focus(id));
            }
            c.add_space(12.0);
            let (_, r) = c.allocate_space(vec2(inner, 38.0));
            if pill(&c, kit, r.min, "Submit", true, false).clicked() || sent {
                kit.kept.drafts.remove(&key);
                reply_to(kit, v, a, json!({ "value": t }));
            } else {
                kit.kept.drafts.insert(key.clone(), t);
            }
        }
        "ask" => questions(&mut c, kit, v, a, &key, inner),
        "open_url" => {
            head(&mut c, kit, "Continue in your browser", "external-link");
            let url = a["url"].as_str().unwrap_or_default().to_string();
            if let Some(t) = a["instructions"].as_str() {
                words(&mut c, kit, say(t, sans(14.0), 21.0, look.ink2, inner), 0.0);
                c.add_space(8.0);
            }
            words(&mut c, kit, say(&url, mono(12.6), 20.0, look.ink2, inner), 0.0);
            c.add_space(12.0);
            let (_, r) = c.allocate_space(vec2(inner, 38.0));
            let open = pill(&c, kit, r.min, "Open link", true, false);
            if pill(&c, kit, pos2(open.rect.max.x + 8.0, r.min.y), "Copy link", false, false).clicked() {
                kit.copy(&c, url.clone(), me);
            }
            if open.clicked() {
                let h = kit.hand.clone();
                kit.hand.run(async move { h.ask("browse", json!({ "url": url })).await });
                reply_to(kit, v, a, json!({}));
            }
        }
        "form" => {
            head(&mut c, kit, "omp has a question", "message-circle-question-mark");
            crate::html::form(&mut c, kit, v, a, me, inner);
        }
        // Something newer than this app: it still says what it is, and can be put away.
        _ => head(&mut c, kit, &title, "message-circle-question-mark"),
    }
    let tall = c.min_rect().max.y - from.y + 18.0;
    if v.asks.len() > 1 {
        c.painter().text(pos2(from.x + w - 20.0, from.y + tall - 16.0), Align2::RIGHT_CENTER, format!("{} more waiting", v.asks.len() - 1), sans(12.25), look.ink3);
    }
    let r = Rect::from_min_size(from, vec2(w, tall));
    ui.painter().set(under, epaint::RectShape::filled(r, 20.0, look.lift));
    if button(ui, kit, pos2(r.max.x - 24.0, r.min.y + 24.0), 30.0, "x", "Dismiss").clicked() || esc {
        reply_to(kit, v, a, json!({ "cancelled": true }));
    }
    ui.allocate_rect(r, Sense::hover());
}
#[allow(clippy::too_many_arguments)]
pub fn option(ui: &mut Ui, kit: &mut Kit, i: usize, name: &str, more: &str, mark: Option<bool>, many: bool, main: bool, w: f32) -> Response {
    let look = kit.look;
    let left = if mark.is_some() { 40.0 } else { 16.0 };
    let a = ui.painter().layout_job(say(name, mid(14.0), 21.0, look.fg, w - left - 16.0));
    let b = (!more.is_empty()).then(|| ui.painter().layout_job(say(more, sans(12.6), 18.0, look.ink3, w - left - 16.0)));
    let (_, r) = ui.allocate_space(vec2(w, a.size().y + b.as_ref().map_or(0.0, |b| b.size().y + 2.0) + 18.0 + 6.0));
    let r = r.with_max_y(r.max.y - 6.0);
    let hit = press(ui, r, ("option", i), name);
    ui.painter().rect_filled(r, 13.0, if mark == Some(true) || hit.hovered() { look.glow } else { look.wash });
    if main {
        ui.painter().rect_stroke(r, 13.0, Stroke::new(1.0, look.accent), StrokeKind::Inside);
    }
    if let Some(on) = mark {
        let m = Rect::from_center_size(pos2(r.min.x + 21.0, r.min.y + 19.0), Vec2::splat(15.0));
        let round = if many { 4.0 } else { 7.5 };
        if on {
            ui.painter().rect_filled(m, round, look.accent);
            art::icon(ui.painter(), "check", m.center(), 11.0, look.on_accent);
        } else {
            ui.painter().rect_stroke(m, round, Stroke::new(1.5, look.ink3), StrokeKind::Inside);
        }
    }
    let at = r.min + vec2(left, 9.0);
    let y = a.size().y;
    ui.painter().galley(at, a, look.fg);
    if let Some(b) = b {
        ui.painter().galley(at + vec2(0.0, y + 2.0), b, look.ink3);
    }
    hit
}
/// Several questions, one after the other, each with room for an answer of your own.
fn questions(ui: &mut Ui, kit: &mut Kit, v: &View, a: &Value, key: &str, w: f32) {
    let look = kit.look;
    let all = a["questions"].as_array().cloned().unwrap_or_default();
    let mem = Id::unique(key).with("picked");
    let (mut step, mut picked) = ui.data(|d| d.get_temp::<(usize, Vec<Vec<String>>)>(mem)).unwrap_or((0, vec![vec![]; all.len()]));
    let Some(q) = all.get(step) else { return };
    let own = |i: usize| format!("{key} own {i}");
    let many = q["multi"] == true;
    let (_, r) = ui.allocate_space(vec2(w, 0.0));
    if all.len() > 1 {
        ui.painter().text(pos2(r.max.x - 34.0, r.min.y + 11.0), Align2::RIGHT_CENTER, format!("{} of {}", step + 1, all.len()), sans(12.25), look.ink3);
    }
    art::icon(ui.painter(), "message-circle-question-mark", r.min + vec2(9.0, 11.0), 18.0, look.accent);
    words(ui, kit, say(q["question"].as_str().unwrap_or_default(), mid(15.4), 22.0, look.fg, w - 110.0), 28.0);
    ui.add_space(12.0);
    let mut next = false;
    let mut mine = kit.kept.drafts.get(&own(step)).cloned().unwrap_or_default();
    for (i, o) in q["options"].as_array().into_iter().flatten().enumerate() {
        let label = o["label"].as_str().unwrap_or_default();
        let on = picked[step].iter().any(|x| x == label);
        let more = [if q["recommended"].as_u64() == Some(i as u64) { "Recommended. " } else { "" }, o["description"].as_str().unwrap_or_default()].concat();
        if option(ui, kit, i, label, more.trim(), Some(on), many, false, w).clicked() {
            if !many {
                picked[step] = vec![label.into()];
                next = mine.trim().is_empty();
            } else if on {
                picked[step].retain(|x| x != label);
            } else {
                picked[step].push(label.into());
            }
        }
        if let Some(t) = o["preview"].as_str().filter(|t| !t.is_empty()) {
            code(ui, kit, say(t, mono(12.0), 18.0, look.ink2, f32::INFINITY), 16.0, w - 32.0, false, 160.0, Where { cwd: &v.cwd, view: &v.id, explorer: "the file manager", git: &v.git });
            ui.add_space(8.0);
        }
    }
    let (_, r) = ui.allocate_space(vec2(w, 42.0));
    ui.painter().rect_filled(r, 12.0, look.wash);
    let mut f = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(14.0, 11.0))));
    let id = mem.with(step);
    write_in(&mut f, kit, id, &mut mine, "Something else…", 14.0, w - 28.0, false);
    let enter = ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    let done = !picked[step].is_empty() || !mine.trim().is_empty();
    kit.kept.drafts.insert(own(step), mine);
    ui.add_space(12.0);
    let (_, r) = ui.allocate_space(vec2(w, 38.0));
    let mut x = r.min.x;
    if step > 0 {
        let b = pill(ui, kit, pos2(x, r.min.y), "Back", false, false);
        x = b.rect.max.x + 8.0;
        if b.clicked() {
            step -= 1;
        }
    }
    let last = step + 1 >= all.len();
    if done {
        next |= pill(ui, kit, pos2(x, r.min.y), if last { "Send answers" } else { "Next" }, true, false).clicked() || enter;
    }
    if next && !last {
        step += 1;
    } else if next {
        let answers: Vec<Value> = all.iter().enumerate().map(|(i, q)| {
            let mut one = json!({ "id": q["id"], "selectedOptions": picked[i] });
            if let Some(t) = kit.kept.drafts.remove(&own(i)).filter(|t| !t.trim().is_empty()) {
                one["customInput"] = t.trim().into();
            }
            one
        }).collect();
        reply_to(kit, v, a, json!({ "answers": answers }));
    }
    ui.data_mut(|d| d.insert_temp(mem, (step, picked)));
}

/// The messages you sent: a session can be looked back through by them.
pub fn turns(items: &[Item]) -> usize {
    items.iter().filter(|i| matches!(i.kind, Kind::User(_))).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shift_and_enter_does_not_send() {
        let sends = |modifiers| {
            let mut i = InputState::default();
            i.events.push(Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers });
            enter(&mut i)
        };
        assert_eq!((sends(Modifiers::NONE), sends(Modifiers::SHIFT)), (true, false));
    }
    #[test]
    fn a_new_line_goes_on_with_the_numbers() {
        assert_eq!(next_number("1. one").as_deref(), Some("\n2. "));
        assert_eq!(next_number("  9) nine").as_deref(), Some("\n  10) "));
        assert_eq!(next_number("2. ").as_deref(), Some(""));
        assert!(["one", "1.5 litres", "1.", "", "12"].iter().all(|l| next_number(l).is_none()));
    }
    #[test]
    fn finds_what_is_being_typed() {
        assert_eq!(token("/mod", 4), "/mod");
        assert_eq!(token("/model son", 10), "/model son");
        assert_eq!(token("look at @src/ma", 15), "@src/ma");
        assert_eq!((token("a@b", 3), token("/model a b", 10), token("hi", 2)), Default::default());
    }
    #[test]
    fn puts_a_suggestion_where_the_caret_is() {
        let mut s = Composer { asked: Some(("see @ma now".into(), 7)), ..Default::default() };
        let mut t = "see @ma now".to_string();
        let n = put(&mut t, &mut s, &Hint { put: "@main.rs ".into(), label: String::new(), more: String::new(), tag: String::new() });
        assert_eq!((t.as_str(), n), ("see @main.rs  now", 13));
    }
    #[test]
    fn only_a_single_grant_counts_as_once() {
        let a = |o: &[&str]| json!({ "approval": true, "options": o });
        assert_eq!(once(&a(&["Always approve", "Approve once", "Deny"])), Some("Approve once"));
        assert_eq!(once(&a(&["Approve all", "Deny"])), None);
        assert_eq!(once(&json!({ "options": ["Approve"] })), None);
    }
    #[test]
    fn ranks_whole_words_first() {
        let l = ["src/chat.rs", "crash", "chat"].map(String::from);
        assert_eq!(rank(&l, "chat", String::clone), ["chat", "src/chat.rs"]);
        assert_eq!(rank(&l, "crs", String::clone), ["crash", "src/chat.rs"].iter().filter(|x| **x != "").copied().collect::<Vec<_>>());
    }
    #[test]
    fn attachments_follow_the_words() {
        let x = [Extra { kind: "file", name: "a".into(), text: "src/a b.rs".into() }, Extra { kind: "link", name: "l".into(), text: "https://x.y".into() }];
        assert_eq!(with_extras("look", &x), "look\n\n@\"src/a b.rs\" https://x.y");
        assert_eq!(with_extras("/review", &x[1..]), "/review https://x.y");
    }
}
