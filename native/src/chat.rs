//! One conversation: what was said, the steps in between, and what stands beside it.
use crate::{
    art,
    card::{self, Call},
    convo::{Advice, Block, Item, Kind, Level, Step},
    desk::{Desk, View},
    md::Ink,
    pen::*,
    theme::Look,
};
use base64::Engine;
use eframe::egui::*;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    f32::consts::TAU,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
};

// ---- pictures ----

pub enum Pic {
    Coming,
    Lost,
    Here(TextureHandle),
}
pub type Pics = Arc<Mutex<HashMap<String, Pic>>>;
fn key_of(data: &str) -> String {
    let mut h = std::hash::DefaultHasher::new();
    data.hash(&mut h);
    format!("{:x}", h.finish())
}
async fn bytes(h: &crate::desk::Hand, data: String) -> Option<Vec<u8>> {
    let text = if data.starts_with("blob:") { h.ask("blob", json!({ "ref": data })).await.ok()?.as_str()?.to_string() } else { data };
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}
/// Under the first name that is free: nothing there is written over.
fn save(dir: &str, raw: &[u8], mime: &str) -> std::io::Result<String> {
    let kind = mime.strip_prefix("image/").filter(|k| k.chars().all(char::is_alphanumeric)).unwrap_or("png");
    for n in 1.. {
        let path = std::path::Path::new(dir).join(if n == 1 { format!("omp image.{kind}") } else { format!("omp image {n}.{kind}") });
        match std::fs::File::create_new(&path) {
            Ok(mut f) => return std::io::Write::write_all(&mut f, raw).map(|()| path.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}
/// Has a picture read in the background, once.
fn load(ctx: &Context, kit: &Kit, data: &str) -> String {
    let key = key_of(data);
    let pics = kit.kept.pics.clone();
    let mut all = pics.lock().unwrap();
    if !all.contains_key(&key) {
        all.insert(key.clone(), Pic::Coming);
        let (h, ctx, data, pics, key) = (kit.hand.clone(), ctx.clone(), data.to_string(), pics.clone(), key.clone());
        kit.hand.run(async move {
            let read = async {
                let raw = bytes(&h, data).await?;
                tokio::task::spawn_blocking(move || {
                    let img = image::load_from_memory(&raw).ok()?;
                    // No screen shows more of it than this.
                    let img = if img.width().max(img.height()) > 2400 { img.thumbnail(2400, 2400) } else { img }.to_rgba8();
                    Some(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img))
                }).await.ok()?
            };
            let pic = read.await.map_or(Pic::Lost, |i| Pic::Here(ctx.load_texture(&key, i, TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)))));
            pics.lock().unwrap().insert(key, pic);
            ctx.request_repaint();
            Ok(())
        });
    }
    drop(all);
    key
}
pub fn texture(ctx: &Context, kit: &Kit, data: &str) -> Option<TextureHandle> {
    let key = load(ctx, kit, data);
    if let Pic::Here(t) = &kit.kept.pics.lock().unwrap()[&key] { Some(t.clone()) } else { None }
}
/// A picture from a message: small until pressed.
pub fn picture(ui: &mut Ui, kit: &mut Kit, data: &str, mime: &str, left: f32, width: f32) {
    let key = load(ui.ctx(), kit, data);
    let pics = kit.kept.pics.clone();
    let all = pics.lock().unwrap();
    match &all[&key] {
        Pic::Here(t) => {
            let full = format!("pic {key}");
            let big = kit.is_open(&full, false);
            let size = t.resolution_vec2();
            let k = (if big { width } else { width.min(320.0) } / size.x).min(1.0);
            let (id, r) = ui.allocate_space(vec2(ui.available_width(), size.y * k));
            let r = Rect::from_min_size(r.min + vec2(left, 0.0), size * k);
            let res = ui.interact(r, id, Sense::click()).on_hover_cursor(if big { CursorIcon::ZoomOut } else { CursorIcon::ZoomIn });
            res.widget_info(|| WidgetInfo::labeled(Role::Button, true, if big { "Shrink image" } else { "Enlarge image" }));
            ui.painter().add(epaint::RectShape::filled(r, 14.0, Color32::WHITE).with_texture(t.id(), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
            if res.clicked() {
                kit.turn(&full, !big);
            }
            if let Some(at) = kit.asked(ui, r) {
                let (ctx, one, two) = (ui.ctx().clone(), data.to_string(), data.to_string());
                let mime = mime.to_string();
                kit.menu(at, vec![
                    choice("copy", "Copy image", move |h, _, _| {
                        let me = h.clone();
                        h.run(async move {
                            let raw = bytes(&me, one).await.ok_or("This image could not be read")?;
                            let img = tokio::task::spawn_blocking(move || image::load_from_memory(&raw).map(|i| i.to_rgba8())).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
                            ctx.copy_image(ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], &img));
                            ctx.request_repaint();
                            me.with(|d| d.toast("Copied", Level::Info));
                            Ok(())
                        });
                    }),
                    choice("download", "Save to Downloads", move |h, _, _| {
                        let me = h.clone();
                        h.run(async move {
                            let raw = bytes(&me, two).await.ok_or("This image could not be read")?;
                            let places = crate::open::places();
                            let dir = places.as_array().into_iter().flatten().find(|p| p["name"] == "Downloads").and_then(|p| p["path"].as_str()).ok_or("There is no Downloads folder")?;
                            let path = save(dir, &raw, &mime).map_err(|e| format!("The image could not be saved: {e}"))?;
                            me.with(|d| d.toast("Saved to Downloads", Level::Info));
                            me.ask("reveal", json!({ "path": path })).await
                        });
                    }),
                ]);
            }
        }
        p => {
            let text = if matches!(p, Pic::Lost) { "Image not available" } else { "Loading the image…" };
            let (_, r) = ui.allocate_space(vec2(width, 40.0));
            ui.painter().text(pos2(r.min.x + left, r.center().y), Align2::LEFT_CENTER, text, sans(14.0), kit.look.ink3);
        }
    }
}

// ---- steps ----

/// Tools that show something of their own to follow or answer are never put away.
fn own(name: &str) -> bool {
    matches!(name, "task" | "ask")
}
fn is_step(b: Option<&Block>, tools: &str, thinking: &str) -> bool {
    tools != "open" && match b {
        Some(Block::Tool { name, .. }) => !own(name),
        Some(Block::Thinking(_)) => thinking != "open",
        Some(Block::Text(t)) => t.is_empty(),
        _ => false,
    }
}
/// The steps from here on, over as many messages as they take: which message, and which of its blocks.
/// Nothing when this is no step or an earlier one leads.
fn run_from(items: &[Item], i: usize, b: usize, tools: &str, thinking: &str) -> Option<Vec<(usize, usize)>> {
    let step = |x: Option<&Block>| is_step(x, tools, thinking);
    let of = |i: usize| match items.get(i).map(|i| &i.kind) {
        Some(Kind::Assistant { blocks, error, live, .. }) => Some((blocks, error.is_some(), *live)),
        _ => None,
    };
    let (blocks, ..) = of(i)?;
    let before = match b {
        0 => i.checked_sub(1).and_then(of).filter(|b| !b.1).and_then(|b| b.0.last()),
        b => blocks.get(b - 1),
    };
    if !step(blocks.get(b)) || step(before) {
        return None;
    }
    let (mut out, mut i, mut b) = (vec![], i, b);
    'run: while let Some((blocks, failed, live)) = of(i) {
        while let Some(x) = blocks.get(b) {
            if !step(Some(x)) {
                break 'run;
            }
            // Some models keep their thoughts to themselves: once such a thought is over there is nothing to show.
            let blank = match x {
                Block::Text(_) => true,
                Block::Thinking(t) => t.trim().is_empty() && !(live && b + 1 == blocks.len()),
                _ => false,
            };
            if !blank {
                out.push((i, b));
            }
            b += 1;
        }
        if failed {
            break;
        }
        (i, b) = (i + 1, 0);
    }
    (!out.is_empty()).then_some(out)
}
/// Words on the way: omp went on working after them. What it says last is the answer.
fn on_the_way(items: &[Item], i: usize, b: usize) -> bool {
    let mut skip = b + 1;
    for item in &items[i..] {
        let Kind::Assistant { blocks, .. } = &item.kind else { return false };
        if blocks.iter().skip(skip).any(|b| matches!(b, Block::Tool { .. })) {
            return true;
        }
        skip = 0;
    }
    false
}
/// What the line says about one kind of work: how often, and on what.
#[derive(Debug, PartialEq)]
struct Part {
    name: String,
    on: Vec<String>,
    n: usize,
    failed: bool,
}
impl Part {
    /// A todo update that did not go through.
    fn slip(&self) -> bool {
        self.name == "todo" && self.on[0] == card::UNCHANGED
    }
    fn more(&self, rest: usize) -> String {
        match self.on.len() - 1 + rest {
            0 if self.n > 1 => format!("{} times", self.n),
            0 => String::new(),
            n => format!("and {n} more"),
        }
    }
}
/// Each kind of work once, in the order it came. What failed stands for itself, and so does a todo update that missed.
fn parts(calls: impl Iterator<Item = (String, String, bool)>) -> Vec<Part> {
    let mut out: Vec<Part> = vec![];
    for (name, on, failed) in calls {
        let slip = name == "todo" && on == card::UNCHANGED;
        // A later update that went through put the list right: the line needs no word on the miss before it.
        if name == "todo" && !slip {
            out.retain(|p| !p.slip());
        }
        match out.iter_mut().find(|p| p.name == name && p.failed == failed && p.slip() == slip) {
            Some(p) => {
                p.n += 1;
                if !p.on.contains(&on) {
                    p.on.push(on);
                }
            }
            None => out.push(Part { name, on: vec![on], n: 1, failed }),
        }
    }
    out
}

/// The sentence a thought has got to, for a line that has no room for more. One that has only just begun brings the one before it.
fn newest(text: &str) -> String {
    let t = text.trim();
    let from = t.match_indices(['.', '?', '!', '\n']).filter(|(i, m)| *m == "\n" || t[i + 1..].starts_with(char::is_whitespace)).map(|(i, _)| i + 1).filter(|i| t[*i..].trim().chars().count() >= 12).last().unwrap_or(0);
    t[from..].split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect()
}
/// What a row of the transcript needs to know about the rest.
struct Talk<'a> {
    v: &'a View,
    place: Where<'a>,
    tools: &'a str,
    thinking: &'a str,
    last: Option<usize>,
    w: f32,
}
impl Talk<'_> {
    fn blocks(&self, i: usize) -> (&[Block], bool) {
        match &self.v.convo.items[i].kind {
            Kind::Assistant { blocks, live, .. } => (blocks, *live),
            _ => (&[], false),
        }
    }
    /// The step that is under way, or that shows how the last one went.
    fn one(&self, ui: &mut Ui, kit: &mut Kit, i: usize, b: usize, row: card::Row, w: f32) {
        let (blocks, live) = self.blocks(i);
        match &blocks[b] {
            // By time: the key changes when the message ends.
            Block::Thinking(t) => thinking(ui, kit, &format!("{}:{b}", self.v.convo.items[i].at), t, live && b + 1 == blocks.len(), self.thinking, row, w, self.place),
            block => {
                if let Some(c) = Call::of(block, &self.v.convo.tools, &self.v.agents, self.v.busy() && self.last == Some(i)) {
                    card::tool(ui, kit, c, self.tools, row, w, self.place);
                }
            }
        }
    }
}

/// What opens under a row grows out of it, and goes back into it.
fn unfold(ui: &mut Ui, kit: &mut Kit, key: &str, open: bool, w: f32, draw: impl FnOnce(&mut Ui, &mut Kit)) {
    let k = ui.ctx().animate_bool_with_time(Id::unique(("unfold", key)), open, if kit.moving { 0.24 } else { 0.0 });
    if k == 0.0 {
        return;
    }
    let k = k * k * (3.0 - 2.0 * k);
    let at = ui.cursor().min;
    let mut c = ui.new_child(UiBuilder::new().id_salt(key).max_rect(Rect::from_min_size(at, vec2(w, f32::INFINITY))));
    let tall = kit.kept.tall.get(key).map_or(0.0, |t| t.1);
    if k < 1.0 {
        c.set_clip_rect(ui.clip_rect().intersect(Rect::everything_above(at.y + tall * k)));
    }
    draw(&mut c, kit);
    let tall = c.cursor().min.y - at.y;
    kit.kept.tall.insert(key.into(), (0, tall));
    ui.allocate_space(vec2(w, tall * k));
}
/// Steps that follow each other, as one line under the words they belong to. It opens to every one of them.
fn steps(ui: &mut Ui, kit: &mut Kit, t: &Talk, lead: (usize, usize), list: &[(usize, usize)]) {
    let look = kit.look;
    let block = |s: (usize, usize)| &t.blocks(s.0).0[s.1];
    let run = |s: (usize, usize)| if let Block::Tool { id, .. } = block(s) { t.v.convo.tools.get(id) } else { None };
    let going = |s: &(usize, usize)| match block(*s) {
        Block::Tool { .. } => run(*s).map_or(t.v.busy() && t.last == Some(s.0), |r| matches!(r.state, Step::Running | Step::Waiting)),
        _ => { let (blocks, live) = t.blocks(s.0); live && s.1 + 1 == blocks.len() }
    };
    let call = |s: (usize, usize)| if let Block::Tool { name, args, raw, .. } = block(s) {
        let on = if card::missed(name, run(s)) { card::UNCHANGED.into() } else { card::short(name, &card::summary(name, args, raw)) };
        Some((name.clone(), on, card::failed(name, run(s))))
    } else { None };
    let now = list.iter().rfind(|s| going(s)).copied();
    let thought = |s: (usize, usize)| if let Block::Thinking(x) = block(s) { x.replace("**", "") } else { String::new() };
    let all: Vec<_> = list.iter().filter_map(|s| call(*s)).collect();
    let mut said = match now {
        Some(s) => parts(call(s).into_iter()),
        None => parts(all.into_iter()),
    };
    // By where it begins, which stays while more steps join: what you opened does not shut under your eyes.
    let key = format!("steps {}:{}", t.v.convo.items[lead.0].at, lead.1);
    let set = kit.kept.open.get(&key).copied();
    let open = set == Some(true);
    // While omp is at these steps its newest thought stands below them, through the tools between two thoughts too, so the page
    // moves once and not for each of them. It goes when omp goes on to something else, or once a reader further up is back.
    let mused = list.iter().rfind(|s| !thought(**s).trim().is_empty()).copied();
    let end = list[list.len() - 1];
    let at_it = now.is_some() || t.v.busy() && t.v.convo.items.iter().enumerate().skip(end.0).all(|(i, x)| match &x.kind {
        // The next message may have begun with nothing in it yet.
        Kind::Assistant { blocks, .. } => blocks.iter().skip(if i == end.0 { end.1 } else { 0 }).all(|b| is_step(Some(b), t.tools, t.thinking)),
        _ => false,
    });
    let lives = set.is_none() && t.thinking == "live" && mused.is_some();
    if lives && at_it && kit.kept.away {
        kit.kept.held.insert(key.clone());
    }
    let peek = lives && (at_it || kit.kept.held.contains(&key));
    // Thinking is only named when there was nothing else. Opened, its words stand below.
    let mut after = String::new();
    if said.is_empty() {
        let first = match now {
            _ if open || peek => String::new(),
            Some(_) if t.thinking == "closed" => String::new(),
            Some(s) => newest(&thought(s)),
            None => thought(list[0]).trim().lines().next().unwrap_or_default().chars().take(160).collect(),
        };
        let n = list.iter().filter(|s| call(**s).is_some()).count();
        if n > 0 {
            after = format!("after {n} step{}", if n == 1 { "" } else { "s" });
        }
        said.push(Part { name: "thought".into(), on: vec![first], n: 1, failed: false });
    }

    let (_, r) = ui.allocate_space(vec2(t.w, 38.0));
    let plate = Rect::from_min_max(pos2(r.min.x + 30.0, r.min.y), pos2(r.max.x + 10.0, r.max.y));
    let under = ui.painter().add(Shape::Noop);
    let hit = press(ui, plate, &key, "Steps");
    let (y, right) = (r.center().y, r.max.x);
    let ms: f64 = match now.and_then(run) {
        Some(r) => r.started.map_or(0.0, |a| ((crate::convo::now_ms() - a) / 1000.0).floor() * 1000.0),
        None => list.iter().map(|s| card::took(run(*s))).sum(),
    };
    let time = if ms > 1000.0 || now.is_some() && ms >= 1000.0 { duration(ms).replace(if now.is_some() { ".0" } else { "\0" }, "") } else { String::new() };
    arrow(ui, pos2(right - 6.0, y), open || peek, hit.id, if hit.hovered() { look.fg } else { look.ink3 });
    let time_w = ui.painter().text(pos2(right - 20.0, y), Align2::RIGHT_CENTER, &time, sans(12.25), look.ink3).width();

    const FONT: f32 = 13.6;
    let size = |ui: &Ui, text: &str| if text.is_empty() { 0.0 } else { wide(ui.painter(), text, sans(FONT)) + 7.0 };
    let word = |p: &Part| if p.name == "thought" { if now.is_some() { "Thinking".into() } else { "Thought".into() } } else { card::title(&p.name, now.is_some()) };
    let need = |ui: &Ui, p: &Part, rest: usize| 23.0 + size(ui, &word(p)) + size(ui, &p.on[0]).min(280.0) + size(ui, &p.more(rest)) + size(ui, &after) + if p.failed { size(ui, "failed") } else { 0.0 } + 14.0;
    let room = right - 20.0 - time_w - 14.0 - (r.min.x + 40.0);
    // What does not fit is counted at the end. A failure is the last to go.
    let mut rest = 0;
    while said.len() > 1 && said.iter().enumerate().map(|(i, p)| need(ui, p, if i + 1 == said.len() { rest } else { 0 })).sum::<f32>() > room {
        let i = said.iter().position(|p| !p.failed).unwrap_or(0);
        rest += said.remove(i).n;
    }
    let mut x = r.min.x + 40.0;
    let end = x + room;
    let beat = now.map(|_| kit.beat());
    for (i, p) in said.iter().enumerate() {
        let more = if after.is_empty() { p.more(if i + 1 == said.len() { rest } else { 0 }) } else { after.clone() };
        let ink = if p.failed { look.bad } else { look.ink2 };
        art::work(ui.painter(), pos2(x + 7.5, y), if p.failed { "failed" } else { &p.name }, if beat.is_some() { look.accent } else { ink }, beat);
        x = ui.painter().text(pos2(x + 23.0, y), Align2::LEFT_CENTER, word(p), sans(FONT), ink).max.x + 7.0;
        let tail = size(ui, &more) + if p.failed { size(ui, "failed") } else { 0.0 };
        let wide = if said.len() == 1 { end - x - tail } else { 280.0 };
        let quiet = p.name == "thought" || p.slip();
        if !p.on[0].is_empty() {
            x = cut(ui.painter(), pos2(x, y), &p.on[0], sans(FONT), if p.failed { look.bad } else if quiet { look.ink3 } else { look.fg }, wide).max.x + 7.0;
        }
        for (text, ink) in [(if p.failed { "failed" } else { "" }, look.bad), (more.as_str(), look.ink3)] {
            if !text.is_empty() {
                x = ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, text, sans(FONT), ink).max.x + 7.0;
            }
        }
        x += 14.0;
    }
    if hit.clicked() {
        kit.turn(&key, !(open || peek));
    }
    unfold(ui, kit, &key, open, t.w, |ui, kit| {
        let at = ui.cursor().min;
        let w = t.w - 25.0;
        let mut c = ui.new_child(UiBuilder::new().id_salt("in").max_rect(Rect::from_min_size(at + vec2(25.0, 0.0), vec2(w, f32::INFINITY))));
        // The line already names a step that is the only one: it opens straight to what is in it.
        let row = if list.len() == 1 { card::Row::Only } else { card::Row::Among };
        list.iter().for_each(|s| t.one(&mut c, kit, s.0, s.1, row, w));
        let tall = c.cursor().min.y - at.y + 6.0;
        ui.allocate_space(vec2(t.w, tall));
    });
    let below = format!("{key} now");
    unfold(ui, kit, &below, peek, t.w, |ui, kit| if let Some(s) = mused {
        let full = crate::theme::blend(look.bg, look.lift, 0.75);
        if glimpse(ui, kit, &below, &thought(s), now == Some(s), 25.0, t.w, full) {
            kit.turn(&key, true);
        }
    });
    let end = ui.cursor().min.y;
    if open || end > plate.max.y || hit.hovered() {
        ui.painter().set(under, Shape::rect_filled(plate.with_max_y(end.max(plate.max.y)), 12.0, crate::theme::blend(look.bg, look.lift, 0.75)));
    }
}
/// The last lines of a thought, under the line it belongs to. True when it was pressed, to read all of it.
#[allow(clippy::too_many_arguments)]
fn glimpse(ui: &mut Ui, kit: &mut Kit, key: &str, text: &str, live: bool, left: f32, w: f32, ground: Color32) -> bool {
    const TALL: f32 = 8.0 * 21.0;
    let (wide, text) = (w - 52.0 - left, text.trim());
    // Whole paragraphs from the end, more than fit: a line then never breaks at another word because the start moved.
    let mut lines = 0.0;
    let from = text.rmatch_indices('\n').map(|(i, _)| i + 1).chain([0]).scan(text.len(), |end, i| { let len = text[i..*end].len(); *end = i; Some((i, len)) }).find(|(_, len)| { lines += (*len as f32 * 6.0 / wide).ceil().max(1.0); lines > 14.0 }).map_or(0, |f| f.0);
    let id = format!("{key} text");
    let all = kit.kept.tall.get(&id).map_or(TALL, |t| t.1);
    let tall = all.min(TALL);
    let (_, r) = ui.allocate_space(vec2(w, tall + 12.0));
    let r = r.with_max_y(r.min.y + tall);
    let mut c = ui.new_child(UiBuilder::new().id_salt(&id).max_rect(Rect::from_min_size(r.min + vec2(left, tall - all), vec2(w - left, f32::INFINITY))));
    c.set_clip_rect(ui.clip_rect().intersect(r));
    let top = c.cursor().min.y;
    musing(&mut c, kit, &text[from..], live, wide);
    kit.kept.tall.insert(id, (0, c.cursor().min.y - top));
    if all > TALL || from > 0 {
        fade(ui.painter(), Rect::from_min_max(pos2(r.min.x + left + 40.0, r.min.y), pos2(r.max.x, r.min.y + 30.0)), ground, false);
    }
    press(ui, r.with_min_x(r.min.x + left + 40.0), ("glimpse", key), "Read the whole thought").on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// What omp turns over in its head: a question, code, itself, an idea. Its dots keep rearranging themselves.
pub fn swarm(ui: &Ui, kit: &mut Kit, at: Pos2) {
    const THOUGHTS: [&str; 4] = [" ### |#   #|    #|  ## |  #  |     |  #  ", "  # #  | #   # |#     #| #   # |  # #  ", " ######|# #  # |  #  # |  #  # | ##  ##", " ### |#   #|#   #| # # | ### |     |  #  "];
    let dots = |n: usize| {
        let rows: Vec<&str> = THOUGHTS[n % 4].split('|').collect();
        let (w, h) = (rows[0].len() as f32, rows.len() as f32);
        let at: Vec<Vec2> = rows.iter().enumerate().flat_map(|(y, r)| r.bytes().enumerate().filter(|c| c.1 == b'#').map(move |(x, _)| vec2(x as f32 - (w - 1.0) / 2.0, y as f32 - (h - 1.0) / 2.0) * 4.0)).collect();
        (0..18).map(|i| at[i % at.len()]).collect::<Vec<_>>()
    };
    let n = kit.beat() / 1.15;
    let (a, b) = (dots(n as usize), dots(n as usize + 1));
    ui.painter().circle_filled(at, 17.0, kit.look.bg);
    for i in 0..18 {
        // Each dot leaves a little after the one before it, on a curve of its own.
        let k = ((n.fract() - 0.42 - i as f32 * 0.009) / 0.42).clamp(0.0, 1.0);
        let e = k * k * (3.0 - 2.0 * k);
        let (d, lift) = (b[i] - a[i], (std::f32::consts::PI * e).sin());
        let away = lift * if i % 2 == 1 { 0.55 } else { -0.55 };
        ui.painter().circle_filled(at + a[i] + d * e + vec2(-d.y, d.x) * away, 1.55 - lift * 0.5, kit.look.accent);
    }
}
#[allow(clippy::too_many_arguments)]
fn thinking(ui: &mut Ui, kit: &mut Kit, key: &str, text: &str, live: bool, mode: &str, row: card::Row, w: f32, place: Where) {
    if text.trim().is_empty() && !live {
        return;
    }
    let look = kit.look;
    let id = format!("card {key}");
    // Nor does it fold under the eyes of someone who reads further up.
    if mode == "live" && live && kit.kept.away {
        kit.kept.held.insert(key.into());
    }
    let held = mode == "live" && kit.kept.held.contains(key);
    let bare = text.replace("**", "");
    let wide = w - 52.0;
    if row == card::Row::Only {
        // It stays open when more steps join it.
        kit.kept.open.insert(id, true);
        if live || held {
            musing(ui, kit, &bare, live, wide);
        } else {
            reply(ui, kit, text, 40.0, wide, card::note_ink(look), place);
        }
        ui.add_space(8.0);
        return;
    }
    let open = kit.is_open(&id, mode == "open" || mode == "live" && live || held);
    let peek = row == card::Row::Own && mode != "open" && open && !kit.kept.open.contains_key(&id);
    let under = ui.painter().add(Shape::Noop);
    let ground = crate::theme::blend(look.bg, look.lift, 0.75);
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    let y = r.center().y;
    let hit = press(ui, r.with_min_x(r.min.x + 34.0), key, "Thought");
    let x = card::head(ui, kit, r, "thought", if live { "Thinking" } else { "Thought" }, live, false, hit.hovered() || open);
    if !open && !live {
        cut(ui.painter(), pos2(x, y), &bare.trim().lines().next().unwrap_or_default().chars().take(160).collect::<String>(), sans(14.0), look.ink3, r.max.x - x - 24.0);
    }
    if hit.hovered() || hit.has_focus() {
        arrow(ui, pos2(r.max.x - 8.0, y), open, hit.id, look.ink3);
    }
    if hit.clicked() {
        kit.turn(&id, !open);
    }
    if !open {
        return;
    }
    if bare.trim().is_empty() {
        return;
    }
    if peek {
        if glimpse(ui, kit, &id, &bare, live, 0.0, w, ground) {
            kit.turn(&id, true);
        }
    } else {
        if live || held {
            musing(ui, kit, &bare, live, wide);
        } else {
            reply(ui, kit, text, 40.0, wide, card::note_ink(look), place);
        }
        ui.add_space(12.0);
    }
    if row == card::Row::Own {
        ui.painter().set(under, Shape::rect_filled(r.with_max_y(ui.cursor().min.y).expand2(vec2(10.0, 0.0)), 12.0, ground));
    }
}
/// A thought as it comes.
fn musing(ui: &mut Ui, kit: &mut Kit, bare: &str, live: bool, wide: f32) {
    let look = kit.look;
    // Only its last paragraph is laid out anew for each picture; the rest of a long thought stays as it was drawn.
    let bare = match bare.rfind('\n').filter(|_| live) {
        Some(i) => { words(ui, kit, say(&bare[..i], sans(14.0), 21.0, look.ink2, wide), 40.0); &bare[i + 1..] }
        None => bare,
    };
    // The newest letters are still signs; they settle into words as the thought goes on.
    let n = bare.chars().count();
    let from = bare.char_indices().nth(n.saturating_sub(if kit.moving && live { 18 } else { 0 })).map_or(bare.len(), |c| c.0);
    let mut job = say(&bare[..from], sans(14.0), 21.0, look.ink2, wide);
    let t = (kit.beat() * 14.0) as usize;
    for (i, c) in bare[from..].chars().enumerate() {
        let set = if "iljtfr.,' ".contains(c) { ".:·" } else { "-=+*/<{%#π" };
        let mut h = (t * 31 + i * 17) ^ (t >> 2);
        h = h.wrapping_mul(2654435761) >> 7;
        let sign = if c == '\n' { '\n' } else if c == ' ' { ' ' } else { set.chars().nth(h % set.chars().count()).unwrap_or('·') };
        job.append(&sign.to_string(), 0.0, TextFormat { font_id: mono(12.0), line_height: Some(21.0), color: crate::theme::blend(look.ink2, look.accent, i as f32 * 0.05).gamma_multiply(1.0 - i as f32 * 0.03), ..Default::default() });
    }
    words(ui, kit, job, 40.0);
}

// ---- messages ----

fn text_of(blocks: &[Block]) -> String {
    blocks.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.as_str()).filter(|t| !t.is_empty()) } else { None }).collect::<Vec<_>>().join("\n\n")
}
const MAGIC: [(&str, &str); 5] = [("ultrathink", "Thinks as hard as it can"), ("chillax", "Thinks only briefly"), ("orchestrate", "Hands the work to agents"), ("workflowz", "Runs agents in planned steps"), ("jevify", "Judges a long list in one go")];
/// Where a word stands that omp acts on, and what it does. Not inside a path or a name.
pub fn magic(text: &str) -> Vec<(std::ops::Range<usize>, &'static str)> {
    let mut out: Vec<_> = MAGIC.iter().flat_map(|(w, does)| text.match_indices(w).map(move |(i, _)| (i..i + w.len(), *does))).filter(|(r, _)| {
        let before = text[..r.start].chars().next_back();
        let mut after = text[r.end..].chars();
        let next = after.next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric() || "_/\\.:-".contains(c)) && !next.is_some_and(|c| c.is_ascii_alphanumeric() || "_/\\(:-".contains(c)) && !(next == Some('.') && after.next().is_some_and(|c| c.is_ascii_alphanumeric()))
    }).collect();
    out.sort_by_key(|r| r.0.start);
    out
}
/// Whether such a word still does something: each can be switched off in the settings.
pub fn acts(d: &Desk, word: &str) -> bool {
    ["enabled", word.replace("workflowz", "workflow").as_str()].iter().all(|k| d.settings[format!("magicKeywords.{k}")]["value"] != false)
}
/// Where a file or folder is named with `@`: up to the next space, or in quotes.
fn mentions(text: &str) -> Vec<std::ops::Range<usize>> {
    let (mut out, mut from) = (vec![], 0);
    while let Some(i) = text[from..].find('@').map(|i| i + from) {
        from = i + 1;
        if text[..i].chars().next_back().is_some_and(|c| !c.is_whitespace() && c != '(') {
            continue;
        }
        let rest = &text[from..];
        let n = match rest.strip_prefix('"') {
            Some(q) => q.find(['"', '\n']).filter(|n| *n > 0 && q[*n..].starts_with('"')).map_or(0, |n| n + 2),
            None => rest[..rest.find(char::is_whitespace).unwrap_or(rest.len())].trim_end_matches(['.', ',', ';', ':', '!', '?', ')']).len(),
        };
        // `@someone` is no file.
        if rest[..n].contains(['/', '\\', '.']) {
            out.push(i..from + n);
            from += n;
        }
    }
    out
}
/// Files named in a message that was sent stand on a plate, as code does.
fn plated(mut job: text::LayoutJob, look: &crate::theme::Look, size: f32) -> text::LayoutJob {
    let mut after = false;
    for s in &mut job.sections {
        let file = s.format.color == look.accent_text && job.text[s.byte_range.start.0..].starts_with(['@', '[']);
        if file || after {
            s.leading_space = crate::md::CHIP;
        }
        if file {
            (s.format.background, s.format.font_id) = (look.wash, FontId::monospace(size * 0.893));
        }
        after = file;
    }
    job
}
/// What you said, with the words omp acts on and the files marked.
pub fn said(kit: &mut Kit, text: &str, size: f32, width: f32) -> text::LayoutJob {
    said_with(kit, text, size, width, None)
}
/// The same for a message box, where the marks of its first pictures leave room for their chips.
pub fn said_with(kit: &mut Kit, text: &str, size: f32, width: f32, pics: Option<(&Painter, usize)>) -> text::LayoutJob {
    let look = kit.look;
    let mut job = say("", sans(size), size * 1.5, look.fg, width);
    let ink = |c: Color32| TextFormat { font_id: sans(size), line_height: Some(size * 1.5), color: c, valign: Align::Center, ..Default::default() };
    let mut from = 0;
    let files = mentions(text);
    let mut marks: Vec<_> = magic(text).into_iter().map(|m| (m.0, false)).filter(|m| !files.iter().any(|f| f.contains(&m.0.start))).collect();
    marks.extend(files.iter().cloned().chain(crate::pics::marks(text).into_iter().map(|m| m.0)).map(|f| (f, true)));
    marks.sort_by_key(|m| m.0.start);
    for (r, file) in marks {
        job.append(&text[from..r.start], 0.0, ink(look.fg));
        from = r.end;
        if let Some((p, n)) = pics && crate::pics::marks(&text[r.clone()]).first().is_some_and(|m| m.0.start == 0 && m.1 < n) {
            // A space that does not break keeps it in one line.
            job.append(&text[r.clone()].replace(' ', "\u{a0}"), 0.0, crate::pics::room(p, &text[r]));
            continue;
        }
        if file {
            job.append(&text[r], 0.0, ink(look.accent_text));
            continue;
        }
        let t = kit.beat();
        for (i, c) in text[r.clone()].chars().enumerate() {
            let k = if kit.moving { 0.5 + 0.5 * (t * 3.0 - i as f32 * 0.55).sin() } else { 0.0 };
            job.append(c.encode_utf8(&mut [0; 4]), 0.0, ink(crate::theme::blend(look.accent_text, look.fg, k)));
        }
    }
    job.append(&text[from..], 0.0, ink(look.fg));
    job
}

fn user(ui: &mut Ui, kit: &mut Kit, t: &Talk, i: usize, item: &Item, blocks: &[Block], room: f32) {
    let look = kit.look;
    ui.add_space(if i == 0 { 8.0 } else { 28.0 * room });
    let most = (t.w * 0.86).min(543.0) - 32.0;
    let jobs: Vec<(Option<text::LayoutJob>, Option<(&str, &str)>)> = blocks.iter().filter_map(|b| match b {
        Block::Text(x) => Some((Some(plated(said(kit, x.trim(), 14.0, most), look, 14.0)), None)),
        Block::Image { data, mime } => Some((None, Some((data.as_str(), mime.as_str())))),
        _ => None,
    }).collect();
    let widest = jobs.iter().map(|j| match j {
        (Some(j), _) => ui.painter().layout_job(j.clone()).size().x,
        (_, Some((data, _))) => {
            let key = key_of(data);
            let all = kit.kept.pics.lock().unwrap();
            if let Some(Pic::Here(t)) = all.get(&key) { t.resolution_vec2().x.min(if kit.is_open(&format!("pic {key}"), false) { most } else { most.min(320.0) }) } else { 160.0 }
        }
        _ => 0.0,
    }).fold(0.0, f32::max).ceil();
    let (top, left) = (ui.cursor().min, t.w - widest - 16.0);
    // The bubble lies under what is in it, and its height is known only then.
    let under = ui.painter().add(Shape::Noop);
    ui.add_space(12.0);
    for (n, (job, pic)) in jobs.into_iter().enumerate() {
        if n > 0 {
            ui.add_space(10.0);
        }
        if let Some(job) = job {
            let set = words(ui, kit, job, left);
            names(ui, kit, &set, t.place);
        }
        if let Some((data, mime)) = pic {
            picture(ui, kit, data, mime, left, widest);
        }
    }
    ui.add_space(12.0);
    let r = Rect::from_min_max(pos2(top.x + left - 16.0, top.y), pos2(top.x + t.w, ui.cursor().min.y));
    ui.painter().set(under, epaint::RectShape::filled(r, CornerRadius { nw: 20, ne: 20, sw: 20, se: 6 }, look.lift));
    let acts = || {
        let (id, key) = (t.v.id.clone(), item.key.clone());
        let go = |kind: &'static str| { let (id, key) = (id.clone(), key.clone()); move |h: &crate::desk::Hand, _: &mut Desk, _: &mut Kept| back(h, id, key, kind, None) };
        vec![choice("undo-2", "Edit from here", go("branch")).hint("new branch"), choice("git-fork", "Fork the session here", go("fork"))]
    };
    if let Some(at) = kit.asked(ui, r) {
        let mut list = acts();
        list[0].apart = true;
        list.insert(0, copying("Copy", text_of(blocks)));
        kit.talk_menu(ui, at, &t.v.id, list);
    }
    let over = ui.rect_contains_pointer(r.with_min_x(r.min.x - 80.0)) || kit.kept.menu.is_some() && kit.is_open(&format!("menu {}", item.key), false);
    if over {
        let y = r.max.y - 19.0;
        let more = button(ui, kit, pos2(r.min.x - 21.0, y), 30.0, "ellipsis", "Message actions");
        if more.clicked() {
            kit.menu(more.rect.left_bottom() + vec2(0.0, 4.0), acts());
        }
        copy_button(ui, kit, pos2(r.min.x - 53.0, y), text_of(blocks), "Copy");
    }
    ui.add_space(24.0 * room);
}
fn copy_button(ui: &Ui, kit: &mut Kit, at: Pos2, text: String, label: &str) {
    let id = ui.scope_id().with(("copy", at.y as i32));
    let done = kit.kept.copied.is_some_and(|(i, t)| i == id && kit.now - t < 1.2);
    if button(ui, kit, at, 30.0, if done { "check" } else { "copy" }, if done { "Copied" } else { label }).clicked() {
        kit.copy(ui, text, id);
    }
}
/// Leaves a later part of the conversation behind, in the same file or in a copy.
pub fn back(h: &crate::desk::Hand, view: String, key: String, kind: &'static str, text: Option<String>) {
    let me = h.clone();
    h.run(async move {
        let found = me.item(&view, &key).ok_or("This message is gone")?;
        let entry = match found.entry {
            Some(e) => e,
            // Live messages carry no entry id; the saved file does, under the same role and time.
            None => {
                let path = me.path(&view).ok_or("omp has not saved this message yet")?;
                let r = me.ask("read", json!({ "path": path, "limit": 400 })).await?;
                r["entries"].as_array().into_iter().flatten().rfind(|e| e["message"]["role"] == "user" && e["message"]["timestamp"].as_f64() == Some(found.at)).and_then(|e| e["id"].as_str()).map(String::from).ok_or("omp has not saved this message yet")?
            }
        };
        let r = me.command(&view, kind, json!({ "entryId": entry })).await?;
        if r["cancelled"] == true {
            return Ok(());
        }
        me.reload(&view).await?;
        let was = if let Kind::User(b) = &found.kind { text_of(&b) } else { String::new() };
        me.with(|d| {
            if kind == "branch" {
                d.editor = Some((view, text.or(r["text"].as_str().map(String::from)).unwrap_or(was), crate::desk::Join::Replace));
            } else {
                d.toast("Continuing in a copy of this session", Level::Info);
            }
        });
        Ok(())
    });
}

fn assistant(ui: &mut Ui, kit: &mut Kit, t: &Talk, i: usize, item: &Item) {
    let Kind::Assistant { blocks, live, model, usage, error, ms, .. } = &item.kind else { return };
    let look = kit.look;
    let top = ui.cursor().min;
    let ink = Ink { text: crate::theme::blend(look.fg, look.ink2, 0.4), size: 15.4, line: 25.4, face: "" };
    for (b, block) in blocks.iter().enumerate() {
        if is_step(Some(block), t.tools, t.thinking) {
            if let Some(list) = run_from(&t.v.convo.items, i, b, t.tools, t.thinking) {
                steps(ui, kit, t, (i, b), &list);
            }
            continue;
        }
        match block {
            Block::Text(x) if !x.is_empty() => {
                let items = &t.v.convo.items;
                let way = on_the_way(items, i, b);
                let step = |b: Option<&Block>| is_step(b, t.tools, t.thinking);
                let after = if b > 0 { step(blocks.get(b - 1)) } else { i.checked_sub(1).is_some_and(|i| step(t.blocks(i).0.last())) };
                ui.add_space(if !after { 10.0 } else if way { 14.0 } else { 26.0 });
                let ink = if way { Ink { text: crate::theme::blend(look.fg, look.ink2, 0.75), size: 14.6, line: 23.4, face: "" } } else { ink };
                let last = crate::pen::reply_to(ui, kit, x, 40.0, t.w - 40.0, ink, t.place);
                if *live && b + 1 == blocks.len() {
                    // Where the next word will stand.
                    let at = pos2(top.x + 44.0, ui.cursor().min.y + 8.0);
                    let k = 0.75 + 0.25 * (kit.beat() * 5.0).sin();
                    ui.painter().circle_filled(at, 3.8 * k, look.accent);
                    ui.add_space(12.0);
                } else if !t.v.busy() && i + 1 == t.v.convo.items.len() && b + 1 == blocks.len() && crate::md::asks(x) {
                    // It is your turn.
                    art::pi_dots(ui.painter(), pos2(top.x + 1.0, last + ink.line / 2.0 - 7.5), look.accent);
                }
                ui.add_space(6.0);
            }
            Block::Image { data, mime } => picture(ui, kit, data, mime, 40.0, t.w - 40.0),
            Block::Text(_) => {}
            _ => t.one(ui, kit, i, b, card::Row::Own, t.w),
        }
    }
    if let Some(e) = error {
        note(ui, kit, "", Level::Error, "", e, t);
    }
    let text = text_of(blocks);
    if !text.trim().is_empty() && let Some(at) = kit.asked(ui, Rect::from_min_max(top, pos2(top.x + t.w, ui.cursor().min.y + if *live { 0.0 } else { 30.0 }))) {
        kit.talk_menu(ui, at, &t.v.id, vec![copying("Copy reply", crate::md::plain(&text)), copying("Copy as Markdown", text.clone()), quoting(&t.v.id, text.clone())]);
    }
    if !live && !text.is_empty() && !blocks.iter().any(|b| matches!(b, Block::Tool { .. })) {
        let (_, r) = ui.allocate_space(vec2(t.w, 30.0));
        // The last reply shows its foot; the others when pointed at.
        if t.last == Some(i) || ui.rect_contains_pointer(Rect::from_min_max(top, r.max)) {
            copy_button(ui, kit, pos2(r.min.x + 49.0, r.center().y), text, "Copy reply");
            let mut foot = vec![model.clone()];
            foot.extend(usage["output"].as_f64().filter(|n| *n > 0.0).map(|n| format!("{} tokens", compact(n))));
            foot.extend(usage["cost"]["total"].as_f64().filter(|n| *n > 0.0).map(money));
            if *ms > 0.0 {
                foot.push(duration(*ms));
            }
            foot.retain(|t| !t.is_empty());
            cut(ui.painter(), pos2(r.min.x + 68.0, r.center().y), &foot.join(" · "), sans(12.25), look.ink3, t.w - 80.0);
        }
    }
}

fn note(ui: &mut Ui, kit: &mut Kit, key: &str, level: Level, title: &str, text: &str, t: &Talk) {
    let look = kit.look;
    let quiet = level == Level::Quiet;
    let (icon, color) = match level {
        Level::Error => ("triangle-alert", look.bad),
        Level::Warning => ("triangle-alert", look.warn),
        _ => ("corner-down-right", look.ink2),
    };
    ui.add_space(6.0);
    let left = if quiet { 40.0 } else { 30.0 };
    if !quiet {
        art::icon(ui.painter(), icon, ui.cursor().min + vec2(13.0, 10.5), 14.0, color);
    }
    if !title.is_empty() {
        words(ui, kit, say(title, bold(14.0), 21.0, if level == Level::Error { look.bad } else { look.ink2 }, t.w - left), left);
        ui.add_space(4.0);
    }
    let text = strip(text);
    let (lines, key) = (text.lines().count(), format!("print {key}"));
    let open = lines <= 40 || kit.is_open(&key, false);
    if lines > 40 {
        let (_, r) = ui.allocate_space(vec2(t.w, 24.0));
        let r = r.with_min_x(r.min.x + left);
        let hit = press(ui, r, "print", "What omp printed");
        arrow(ui, pos2(r.min.x + 6.0, r.min.y + 10.5), open, hit.id, look.ink3);
        ui.painter().text(pos2(r.min.x + 20.0, r.min.y + 10.5), Align2::LEFT_CENTER, format!("omp printed {lines} lines"), sans(14.0), if hit.hovered() { look.fg } else { look.ink2 });
        if hit.clicked() {
            kit.turn(&key, !open);
        }
    }
    if !open {
    } else if level == Level::Info {
        reply(ui, kit, &text, left, t.w - left, card::note_ink(look), t.place);
    } else {
        let set = words(ui, kit, say(&text, sans(14.0), 21.0, if quiet { look.ink3 } else { look.ink2 }, t.w - left), left);
        names(ui, kit, &set, t.place);
    }
    ui.add_space(6.0);
}
fn weight(look: &Look, severity: &str) -> (&'static str, Color32) {
    match severity {
        "blocker" => ("octagon-alert", look.bad),
        "concern" => ("triangle-alert", look.warn),
        "nit" => ("lightbulb", look.ink3),
        _ => ("info", look.ink3),
    }
}
fn named(a: &Advice) -> (&str, String) {
    let kind = if a.severity.is_empty() { "note" } else { &a.severity };
    let mut c = kind.chars();
    (if a.advisor.is_empty() { "Advisor" } else { &a.advisor }, c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default())
}
/// With no room beside the conversation a note is one quiet line until you open it; only a blocker opens itself.
fn advice(ui: &mut Ui, kit: &mut Kit, key: &str, list: &[&Advice], t: &Talk) {
    let look = kit.look;
    for (n, a) in list.iter().enumerate() {
        let key = format!("note {key} {n}");
        let open = kit.is_open(&key, a.severity == "blocker");
        let (icon, color) = weight(look, &a.severity);
        let (who, kind) = named(a);
        let (_, r) = ui.allocate_space(vec2(t.w, 34.0));
        let hit = press(ui, r.with_min_x(r.min.x - 8.0), &key, who);
        if hit.hovered() {
            ui.painter().rect_filled(hit.rect, 10.0, look.wash);
        }
        let y = r.center().y;
        art::icon(ui.painter(), icon, pos2(r.min.x + 13.0, y), 15.0, color);
        let x = ui.painter().text(pos2(r.min.x + 28.0, y), Align2::LEFT_CENTER, who, mid(13.0), look.ink2).max.x;
        let x = ui.painter().text(pos2(x + 8.0, y), Align2::LEFT_CENTER, kind, sans(13.0), color).max.x;
        if !open {
            cut(ui.painter(), pos2(x + 8.0, y), &a.note.replace(['*', '`'], ""), sans(13.0), look.ink3, r.max.x - x - 40.0);
        }
        arrow(ui, pos2(r.max.x - 14.0, y), open, hit.id, look.ink3);
        if hit.clicked() {
            kit.turn(&key, !open);
        }
        if open {
            let top = ui.cursor().min;
            ui.add_space(2.0);
            reply(ui, kit, &a.note, 40.0, (t.w - 40.0).min(510.0), Ink { text: look.ink2, size: 13.3, line: 20.0, face: "" }, t.place);
            ui.painter().vline(top.x + 12.5, top.y..=ui.cursor().min.y, Stroke::new(1.0, color.gamma_multiply(0.55)));
            ui.add_space(12.0);
        }
    }
}
/// A note beside the conversation, with a line of dots in the colour of its weight. How tall it came out comes back.
fn beside(ui: &mut Ui, kit: &mut Kit, key: &str, a: &Advice, at: Pos2, w: f32, place: Where) -> f32 {
    let look = kit.look;
    let (icon, color) = weight(look, &a.severity);
    let (who, kind) = named(a);
    let open = kit.is_open(key, a.severity == "blocker");
    let mut c = ui.new_child(UiBuilder::new().id_salt(key).max_rect(Rect::from_min_size(at + vec2(14.0, 0.0), vec2(w - 14.0, 4000.0))));
    c.spacing_mut().item_spacing.y = 0.0;
    let (_, r) = c.allocate_space(vec2(w - 14.0, 24.0));
    let x = c.painter().text(r.left_center(), Align2::LEFT_CENTER, who, mid(13.0), look.ink2).max.x;
    art::icon(c.painter(), icon, pos2(x + 18.0, r.center().y), 15.0, color);
    c.painter().text(pos2(x + 31.0, r.center().y), Align2::LEFT_CENTER, kind, sans(13.0), color);
    let from = c.cursor().min.y;
    const FOLD: f32 = 5.0 * 20.0;
    let clip = c.clip_rect();
    if !open {
        c.set_clip_rect(clip.intersect(Rect::from_min_size(pos2(at.x, from), vec2(w, FOLD))));
    }
    reply(&mut c, kit, &a.note, 0.0, w - 14.0, Ink { text: look.ink2, size: 13.0, line: 20.0, face: "" }, place);
    c.set_clip_rect(clip);
    let full = c.cursor().min.y - from;
    let mut end = from + if open { full } else { full.min(FOLD) };
    if full > FOLD + 4.0 {
        if link(&c, kit, pos2(at.x + 14.0, end + 15.0), if open { "Less" } else { "Read on" }, look.accent_text).clicked() {
            kit.turn(key, !open);
        }
        end += 30.0;
    }
    let mut y = at.y + 7.0;
    while y < end - 4.0 {
        ui.painter().circle_filled(pos2(at.x + 1.5, y), 1.1, color);
        y += 6.0;
    }
    end - at.y
}

fn fold(ui: &mut Ui, kit: &mut Kit, key: &str, title: &str, text: &str, t: &Talk) {
    let look = kit.look;
    let id = format!("fold {key}");
    let open = kit.is_open(&id, false);
    let (_, r) = ui.allocate_space(vec2(t.w, 36.0));
    let hit = press(ui, r, &id, title);
    let color = if hit.hovered() { look.fg } else { look.ink3 };
    arrow(ui, pos2(r.min.x + 12.0, r.center().y), open, hit.id, color);
    cut(ui.painter(), pos2(r.min.x + 27.0, r.center().y), title, sans(14.0), color, t.w - 40.0);
    if hit.clicked() {
        kit.turn(&id, !open);
    }
    if open {
        ui.add_space(2.0);
        reply(ui, kit, text, 27.0, t.w - 27.0, card::note_ink(look), t.place);
        ui.add_space(12.0);
    }
}

// ---- the transcript ----

#[derive(Default)]
pub struct Scroll {
    /// The end is in sight, with some leeway so that folding does not make it flicker.
    pub end: bool,
    /// Follows what is new.
    stuck: bool,
    of: String,
    sent: usize,
    /// The turn looked back to.
    pub back: Option<usize>,
    was_back: Option<usize>,
    /// How tall everything was before older messages came in on top.
    older: Option<(usize, f32)>,
    /// How far down the reader is: what folds below must not pull the page away. At the end it glides after what is new.
    low: f32,
    /// How tall the conversation itself was, and until when it may settle after opening.
    tall: f32,
    fresh: Option<f64>,
    /// Something was opened or closed by hand: when to see whether the end is still in sight.
    peek: Option<f64>,
    held: std::collections::HashSet<String>,
    at: f32,
    /// How much the stage beside the conversation covers, from its lower end up.
    pub over: f32,
}

pub fn transcript(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, s: &mut Scroll, area: Rect, x: f32, w: f32, side: f32) {
    let look = kit.look;
    let p = &d.prefs;
    let place = Where { cwd: &v.cwd, view: &v.id, explorer: &d.explorer, git: &v.git };
    let items = &v.convo.items;
    let t = Talk { v, place, tools: &p.tools, thinking: &p.thinking, last: items.iter().rposition(|i| matches!(i.kind, Kind::Assistant { .. })), w };
    let room = match p.density.as_str() { "compact" => 0.72, "roomy" => 1.34, _ => 1.0 };
    let roomy = side >= 230.0;
    if s.of != v.id {
        *s = Scroll { end: true, stuck: true, of: v.id.clone(), over: s.over, ..Scroll::default() };
    }
    if v.sending.len() > s.sent {
        (s.stuck, s.back) = (true, None);
    }
    if kit.kept.end.take_if(|id| *id == v.id).is_some() {
        (s.stuck, s.end) = (true, true);
    }
    s.sent = v.sending.len();
    let users: Vec<usize> = items.iter().enumerate().filter(|i| matches!(i.1.kind, Kind::User(_))).map(|i| i.0).collect();
    let cut_at = s.back.and_then(|b| users.get(b + 1)).copied();
    let goal = (s.back != s.was_back).then(|| s.back.and_then(|b| users.get(b))).flatten().copied();
    s.was_back = s.back;

    // Read before the page takes it: only the reader leaves the end or comes back to it.
    let wheel = if ui.rect_contains_pointer(area) { ui.input(|i| i.smooth_scroll_delta().y) } else { 0.0 };
    if wheel > 0.0 {
        s.stuck = false;
    }
    let mut child = ui.new_child(UiBuilder::new().id_salt(("talk", &v.id)).max_rect(area));
    child.set_clip_rect(area);
    let mut scroll = ScrollArea::vertical().id_salt("talk").auto_shrink(false);
    let count = items.len();
    if let Some((n, tall)) = s.older.filter(|o| count > o.0) {
        // Older messages came in above: what you read stays where it was.
        let extra: f32 = items[..count - n].iter().map(|i| kit.kept.tall.get(&i.key).map_or(0.0, |t| t.1)).sum();
        if extra > 0.0 {
            scroll = scroll.vertical_scroll_offset(tall + extra);
            (s.low, s.tall) = (s.low + extra, s.tall + extra);
            s.older = None;
        }
    }
    let follows = s.stuck && s.back.is_none();
    let fresh = kit.now < *s.fresh.get_or_insert(kit.now + 0.5);
    if follows {
        let end = s.tall.max(area.height());
        let left = end - s.low;
        // Far away it goes there at once: nobody can read what would rush past.
        s.low = if fresh || !kit.moving || left.abs() < 0.5 || left.abs() > area.height() { end } else { ui.ctx().request_repaint(); end - left * (-15.0 * ui.input(|i| i.stable_dt).min(0.05)).exp() };
        scroll = scroll.vertical_scroll_offset(s.low - area.height());
    }
    if s.stuck && !s.held.is_empty() {
        s.held.clear();
        kit.kept.turns += 1;
    }
    kit.kept.away = !s.stuck;
    kit.kept.held = std::mem::take(&mut s.held);
    let before = kit.kept.turns;
    let out = scroll.show(&mut child, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let whole = ui.max_rect();
        let mut notes: Vec<(usize, f32, f32)> = vec![];
        ui.scope_builder(UiBuilder::new().max_rect(Rect::from_min_size(pos2(x, whole.min.y), vec2(w, f32::INFINITY))), |ui| {
            ui.set_width(w);
            ui.add_space(16.0);
            if v.loading {
                let (_, r) = ui.allocate_space(vec2(w, 40.0));
                ui.painter().text(r.center(), Align2::CENTER_CENTER, if items.is_empty() { "Opening the session…" } else { "Loading earlier messages…" }, sans(14.0), look.ink3);
            }
            let sight = ui.clip_rect().expand(400.0);
            for (i, item) in items.iter().enumerate() {
                let top = ui.cursor().min.y;
                let mut h = std::hash::DefaultHasher::new();
                (item.rev, w as i32, kit.kept.turns, roomy, (room * 100.0) as i32, t.last == Some(i), &p.tools, &p.thinking, v.busy()).hash(&mut h);
                if let Kind::Assistant { blocks, live, .. } = &item.kind {
                    live.hash(&mut h);
                    blocks.iter().rposition(|b| matches!(b, Block::Text(_))).map(|b| on_the_way(items, i, b)).hash(&mut h);
                    // What stands in this row may belong to the messages after it.
                    let mut j = i;
                    let mut more: Option<&Vec<Block>> = Some(blocks);
                    while let Some(blocks) = more {
                        for b in blocks {
                            if let Block::Tool { id, .. } = b {
                                v.convo.tools.get(id).map(|r| r.rev).hash(&mut h);
                            }
                        }
                        j += 1;
                        more = match items.get(j) {
                            Some(Item { kind: Kind::Assistant { blocks, .. }, rev, .. }) if blocks.iter().all(|b| is_step(Some(b), &p.tools, &p.thinking)) => { rev.hash(&mut h); Some(blocks) }
                            _ => None,
                        };
                    }
                }
                let stamp = h.finish();
                let known = kit.kept.tall.get(&item.key).filter(|k| k.0 == stamp).map(|k| k.1);
                // Out of sight and unchanged: only its height counts.
                if let Some(tall) = known.filter(|t| (top + t < sight.min.y || top > sight.max.y) && goal != Some(i)) {
                    ui.allocate_space(vec2(w, tall));
                } else {
                    let later = cut_at.is_some_and(|c| i >= c);
                    ui.push_id(&item.key, |ui| {
                        if later {
                            ui.set_opacity(0.16);
                            ui.disable();
                        }
                        match &item.kind {
                            Kind::User(b) => user(ui, kit, &t, i, item, b, room),
                            Kind::Assistant { .. } => assistant(ui, kit, &t, i, item),
                            Kind::Note { level, title, text } => note(ui, kit, &item.key, *level, title, text, &t),
                            Kind::Fold { title, text } => fold(ui, kit, &item.key, title, text, &t),
                            Kind::Shell { command, output, code } => {
                                let open = kit.is_open(&format!("card {}", item.key), true);
                                card::command(ui, kit, card::Command { id: &item.key, line: command, text: output.clone(), going: false, stopped: false, behind: false, failed: code.is_some_and(|c| c != 0), code: *code, ms: 0.0, mine: true, open }, w, place);
                            }
                            Kind::Reports(list) => {
                                for (n, r) in list.iter().enumerate() {
                                    ui.add_space(12.0);
                                    let at = ui.cursor().min;
                                    art::island(ui.painter(), at + vec2(14.0, 14.0), 28.0, &r.who, if r.ok { look.ink2 } else { look.bad }, None);
                                    let (_, row) = ui.allocate_space(vec2(w, 28.0));
                                    let end = ui.painter().text(pos2(row.min.x + 40.0, row.center().y), Align2::LEFT_CENTER, &r.who, mid(14.0), look.fg).max.x;
                                    ui.painter().text(pos2(end + 8.0, row.center().y), Align2::LEFT_CENTER, format!("{}{}{}", if r.ok { "reports back" } else { "did not finish" }, if r.note.is_empty() { "" } else { " · " }, r.note), sans(12.25), look.ink3);
                                    // The start of it, and the rest when you ask.
                                    let id = format!("report {} {n}", item.key);
                                    let (all, short) = (kit.is_open(&id, false), crate::md::brief(&r.text));
                                    let more = short.len() < crate::md::nested(&r.text).trim().len();
                                    reply(ui, kit, if all { &r.text } else { &short }, 40.0, (w - 40.0).min(560.0), card::note_ink(look), place);
                                    // omp passes on only the start of a very long one.
                                    let rest = r.cut && (all || !more) && t.v.agents.contains_key(&r.who);
                                    if more || rest {
                                        let (_, row) = ui.allocate_space(vec2(w, 36.0));
                                        let mut x = row.min.x + 40.0;
                                        if more {
                                            let hit = link(ui, kit, pos2(x, row.center().y), if all { "Show less" } else { "Show all" }, look.accent_text);
                                            x = hit.rect.max.x + 16.0;
                                            if hit.clicked() {
                                                kit.turn(&id, !all);
                                            }
                                        }
                                        if rest && link(ui, kit, pos2(x, row.center().y), "Read the rest", look.accent_text).clicked() {
                                            kit.kept.panel = Some("agents");
                                            kit.kept.agent = r.who.clone();
                                        }
                                    }
                                    ui.add_space(12.0);
                                }
                            }
                            Kind::Advice(_) => {
                                // Notes that came one after the other stand together, with the first.
                                if !(i > 0 && matches!(items[i - 1].kind, Kind::Advice(_))) && !roomy {
                                    advice(ui, kit, &item.key, &group(items, i), &t);
                                }
                            }
                        }
                    });
                    if goal == Some(i) {
                        ui.scroll_to_rect(Rect::from_min_size(pos2(x, top), vec2(w, area.height() - 40.0)), Some(Align::TOP));
                    }
                    kit.kept.tall.insert(item.key.clone(), (stamp, ui.cursor().min.y - top));
                }
                if roomy && matches!(item.kind, Kind::Advice(_)) && !(i > 0 && matches!(items[i - 1].kind, Kind::Advice(_))) {
                    notes.push((i, top, ui.cursor().min.y));
                }
            }
            for text in &v.sending {
                ui.add_space(if items.is_empty() { 8.0 } else { 28.0 * room });
                let mut job = plated(said(kit, text.trim(), 14.0, (w * 0.86).min(543.0) - 32.0), look, 14.0);
                job.sections.iter_mut().for_each(|s| s.format.background = Color32::TRANSPARENT);
                let g = ui.painter().layout_job(job);
                let (_, r) = ui.allocate_space(vec2(w, g.size().y + 24.0));
                let b = r.with_min_x(r.max.x - g.size().x - 32.0);
                ui.painter().rect_filled(b, CornerRadius { nw: 20, ne: 20, sw: 20, se: 6 }, look.lift.gamma_multiply(0.7));
                ui.painter().galley_with_override_text_color(b.min + vec2(16.0, 12.0), g, look.ink3);
                ui.add_space(24.0 * room);
            }
            // A step or a thought that moves by itself already says that omp is working.
            let shows = t.last.is_some_and(|l| l + 1 == items.len() && matches!(&items[l].kind, Kind::Assistant { blocks, live, .. } if blocks.last().is_some_and(|b| match b {
                Block::Tool { id, .. } => v.convo.tools.get(id).is_none_or(|r| matches!(r.state, Step::Running | Step::Waiting)),
                Block::Image { .. } => false,
                _ => *live,
            })));
            if (v.busy() || !v.activity.is_empty()) && v.asks.is_empty() && !shows {
                let (_, r) = ui.allocate_space(vec2(w, 42.0));
                swarm(ui, kit, pos2(r.min.x + 14.0, r.center().y));
                let does = if v.starting { "Starting omp" } else if v.activity.is_empty() { "Working" } else { &v.activity };
                let end = cut(ui.painter(), pos2(r.min.x + 40.0, r.center().y), does, sans(14.0), look.ink2, w - 140.0).max.x;
                let ms = crate::convo::now_ms() - v.since;
                if v.since > 0.0 && ms > 3000.0 {
                    ui.painter().text(pos2(end + 10.0, r.center().y), Align2::LEFT_CENTER, duration((ms / 1000.0).floor() * 1000.0).replace(".0", ""), sans(12.25), look.ink3);
                }
            }
            ui.add_space(32.0);
            s.tall = ui.cursor().min.y - whole.min.y;
            ui.add_space((s.low - s.tall).max(0.0));
        });

        // Notes stand level with what they are about, below the note before them, and may rise a little to stay clear of the stage.
        let (nx, nw) = (x + w + 24.0 + 34.0, (side - 52.0).min(300.0));
        let mut last = f32::NEG_INFINITY;
        let floor = area.max.y - s.over - 22.0;
        for (i, top, end) in notes {
            let list = group(items, i);
            let key = format!("beside {}", items[i].key);
            let tall = kit.kept.tall.get(&key).map_or(120.0, |t| t.1);
            let at = (end - tall).max(last + 18.0);
            let from = (at - 260.0).max(last + 18.0);
            let y = at.min(floor - tall).max(from);
            last = at + tall;
            let _ = top;
            if !(y - 40.0..y + tall + 40.0).contains(&ui.clip_rect().min.y) && !ui.clip_rect().y_range().intersects(Rangef::new(y, y + tall)) {
                continue;
            }
            let mut yy = y;
            for (n, a) in list.iter().enumerate() {
                yy += beside(ui, kit, &format!("{key} {n}"), a, pos2(nx, yy), nw, place) + 18.0;
            }
            kit.kept.tall.insert(key, (0, yy - 18.0 - y));
        }
    });
    s.held = std::mem::take(&mut kit.kept.held);
    kit.kept.away = false;
    let (offset, most) = (out.state.clamped_offset().y, (out.content_size.y - out.inner_rect.height()).max(0.0));
    let left = most - offset;
    if !follows || wheel != 0.0 {
        s.low = offset + out.inner_rect.height();
    }
    // Without the wheel only the bar can move the page.
    let pulled = offset - s.at;
    s.at = offset;
    let bar = ui.input(|i| i.pointer.primary_down()) && pulled != 0.0;
    if s.back.is_some() || bar && pulled < 0.0 && left > 1.0 {
        s.stuck = false;
    } else if left < 24.0 && (wheel < 0.0 || bar && pulled > 0.0) {
        s.stuck = true;
    }
    // The conversation came back shorter and ends above what is in sight.
    s.stuck |= s.back.is_none() && offset > 0.0 && offset >= s.tall - 32.0;
    // The row that was pressed stays where it is. If the end is still in sight afterwards, the page follows again.
    if kit.kept.turns != before {
        (s.stuck, s.peek) = (false, Some(kit.now + 0.35));
    }
    if let Some(t) = s.peek {
        if kit.now > t {
            s.peek = None;
            s.stuck |= s.back.is_none() && s.tall <= s.low + 24.0;
        }
        ui.ctx().request_repaint();
    }
    s.end = s.stuck || s.end && left <= 320.0;
    if s.stuck && (s.tall.max(area.height()) - s.low).abs() > 0.5 {
        ui.ctx().request_repaint();
    }
    if offset < 400.0 && v.more && !v.loading && !items.is_empty() {
        s.older = Some((count, offset));
        let (h, id) = (kit.hand.clone(), v.id.clone());
        kit.later(move |_, _, _| { let me = h.clone(); h.run(async move { me.load_older(&id).await }) });
    }
    // The text fades out at both ends.
    fade(ui.painter(), Rect::from_min_size(area.min, vec2(area.width() - 12.0, 18.0)), look.bg, false);
    fade(ui.painter(), Rect::from_min_max(pos2(area.min.x, area.max.y - 22.0), pos2(area.max.x - 12.0, area.max.y)), look.bg, true);
    if !s.stuck && s.back.is_none() {
        let r = Rect::from_center_size(pos2(x + w / 2.0, area.max.y - 31.0), Vec2::splat(38.0));
        let hit = press(ui, r, "to-end", "Jump to the latest message");
        let p = ui.painter();
        p.add(epaint::Shadow { offset: [0, 6], blur: 22, spread: 0, color: Color32::from_black_alpha(100) }.as_shape(r, 19.0));
        p.circle_filled(r.center(), 19.0, look.lift2);
        art::icon(p, "arrow-down", r.center(), 17.0, if hit.hovered() { look.accent_text } else { look.fg });
        if hit.clicked() {
            (s.stuck, s.end) = (true, true);
        }
    }
}
fn group(items: &[Item], from: usize) -> Vec<&Advice> {
    items[from..].iter().map_while(|i| if let Kind::Advice(l) = &i.kind { Some(l) } else { None }).flatten().collect()
}
pub fn fade(p: &Painter, r: Rect, c: Color32, down: bool) {
    let mut m = Mesh::default();
    let (a, b) = if down { (Color32::TRANSPARENT, c) } else { (c, Color32::TRANSPARENT) };
    for (at, c) in [(r.left_top(), a), (r.right_top(), a), (r.left_bottom(), b), (r.right_bottom(), b)] {
        m.colored_vertex(at, c);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(1, 2, 3);
    p.add(m);
}

// ---- the todos ----

#[derive(Default)]
pub struct Drum {
    by: i64,
    sum: f32,
    now: usize,
    /// The session whose todos were seen unfinished in this run.
    seen: Option<String>,
}
/// The todos on a drum. It turns to the next one as each is done; the wheel turns it to look around. Its height comes back.
pub fn drum(ui: &mut Ui, kit: &mut Kit, v: &View, s: &mut Drum, bottom: f32, x: f32, w: f32, end: bool) -> f32 {
    let look = kit.look;
    let tasks: Vec<&Value> = v.todos.iter().flat_map(|p| p["tasks"].as_array().into_iter().flatten()).filter(|t| t["status"] != "abandoned").collect();
    let done = tasks.iter().filter(|t| t["status"] == "completed").count();
    if done < tasks.len() {
        s.seen = Some(v.id.clone());
    } else if !v.busy() {
        s.seen = None;
    }
    // A finished list stays to the end of the run that finished it; the next question has nothing to do with it.
    if tasks.is_empty() || kit.kept.panel == Some("todos") || done == tasks.len() && s.seen.as_ref() != Some(&v.id) {
        return 0.0;
    }
    let now = tasks.iter().position(|t| t["status"] == "in_progress").or_else(|| tasks.iter().position(|t| t["status"] != "completed")).unwrap_or(tasks.len() - 1);
    if s.now != now {
        (s.now, s.by) = (now, 0);
    }
    let ctx = ui.ctx().clone();
    let slim = ctx.animate_bool_with_time(Id::unique(("drum slim", &v.id)), !end, if kit.moving { 0.35 } else { 0.0 });
    let tall = 92.0 - 52.0 * slim;
    let r = Rect::from_min_size(pos2(x, bottom - tall), vec2(w, tall));
    let hit = press(ui, r, "drum", &format!("{done} of {} done", tasks.len()));
    if hit.hovered() {
        s.sum -= ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta).y);
        if s.sum.abs() > 80.0 {
            s.by += s.sum.signum() as i64;
            s.sum = 0.0;
        }
    } else {
        s.by = 0;
    }
    if hit.has_focus() {
        ui.input(|i| s.by += i64::from(i.key_pressed(Key::ArrowDown)) - i64::from(i.key_pressed(Key::ArrowUp)));
    }
    let at = (now as i64 + s.by).clamp(0, tasks.len() as i64 - 1);
    s.by = at - now as i64;
    let turn = ctx.animate_value_with_time(Id::unique(("drum turn", &v.id)), at as f32, if kit.moving { 0.6 } else { 0.0 });
    let part = done as f32 / tasks.len() as f32;
    let y = r.center().y;
    let full = done == tasks.len();
    // The share of the step at work breathes, so a list that has just begun does not look dead.
    let glow = if v.busy() && !full { 0.55 - 0.35 * (kit.beat() * 2.6).cos() } else { 0.0 };
    let lit = ctx.animate_value_with_time(Id::unique(("drum moon", &v.id)), part, 0.5);
    art::waxing(ui.painter(), pos2(x + 35.0, y), 46.0 - 20.0 * slim, lit, (lit + 1.0 / tasks.len() as f32, glow), look.ink3.gamma_multiply(0.6), if full { look.good } else { look.accent });
    let count = if full { "All done".into() } else { format!("Step {} of {}", now + 1, tasks.len()) };
    let count_w = ui.painter().text(pos2(r.max.x - 14.0, y), Align2::RIGHT_CENTER, count, sans(12.25), look.ink3).width();
    let left = x + 76.0;
    let room = r.max.x - 14.0 - count_w - 18.0 - left;
    let p = ui.painter().with_clip_rect(r);
    // The first has nothing above it and the last nothing below: then the two that show stand in the middle together.
    let last = tasks.len() as f32 - 1.0;
    let y = y + if last > 0.0 { 15.0 * (1.0 - slim) * ((turn - last + 1.0).max(0.0) - (1.0 - turn).max(0.0)) } else { 0.0 };
    for (i, t) in tasks.iter().enumerate() {
        let far = i as f32 - turn;
        if far.abs() > 1.6 {
            continue;
        }
        // The names lie on a round of 64 px; what turns away grows flatter and fainter.
        let a = far * 25f32.to_radians();
        let near = (1.0 - far.abs()).clamp(0.0, 1.0);
        let fade = if far.abs() > 1.0 { (1.6 - far.abs()) / 0.6 } else { 1.0 } * if slim > 0.0 { near.max(1.0 - slim) } else { 1.0 };
        let c = crate::theme::blend(look.ink3, look.fg, near).gamma_multiply(fade * (0.45 + 0.55 * near.max(0.2)));
        let yy = y + a.sin() * 72.0;
        let on = i as i64 == at;
        let text = cut(&p, pos2(left, yy), t["content"].as_str().unwrap_or_default(), if on { mid(16.0) } else { sans(14.0) }, c, room - 24.0);
        if t["status"] == "completed" {
            art::icon(&p, "check", pos2(text.max.x + 15.0, yy), 14.0, look.good.gamma_multiply(fade * (0.45 + 0.55 * near)));
        }
    }
    let open = kit.is_open("drum", false);
    if hit.clicked() {
        kit.turn("drum", !open);
    }
    if open {
        let tall = kit.kept.tall.get("drum pop").map_or(200.0, |t| t.1);
        let high = tall.min(ctx.content_rect().height() * 0.46);
        let r = Rect::from_min_size(pos2(x, r.min.y - high - 28.0), vec2(w, high + 28.0));
        Area::new(Id::unique(("drum pop", &v.id))).order(Order::Middle).fixed_pos(r.min).show(&ctx, |ui| {
            ui.painter().add(epaint::Shadow { offset: [0, 10], blur: 34, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(r, 16.0));
            ui.painter().rect_filled(r, 16.0, look.lift2);
            let mut c = ui.new_child(UiBuilder::new().max_rect(r.shrink2(vec2(16.0, 14.0))));
            c.spacing_mut().item_spacing.y = 0.0;
            let out = ScrollArea::vertical().max_height(high).show(&mut c, |ui| card::todos(ui, look, &v.todos, 0.0, w - 32.0));
            kit.kept.tall.insert("drum pop".into(), (0, out.content_size.y));
            ui.allocate_rect(r, Sense::hover());
        });
        if ctx.input(|i| i.key_pressed(Key::Escape) || i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|q| r.contains(q) || hit.rect.contains(q))) {
            kit.turn("drum", false);
        }
    }
    tall
}

/// Dots drift round omp's mark, and every worker it sends out draws some of them into a thread. Work runs down the
/// thread as a swell, a report runs back up.
#[derive(Default)]
pub struct Stage {
    dots: Vec<[f32; 4]>,
    news: HashMap<String, (bool, f64, f64)>,
}
/// Whether the stage has its place under the open panel.
pub fn housed(kit: &Kit, d: &Desk, v: &View) -> bool {
    v.vibe() && kit.kept.panel.is_some() && d.current == v.id
}
/// `named`: with its name and the way out, where nothing above it says so already.
pub fn stage(ui: &mut Ui, kit: &mut Kit, v: &View, s: &mut Stage, r: Rect, named: bool) -> f32 {
    let look = kit.look;
    let mut crew: Vec<&Value> = v.agents.values().filter(|a| crate::desk::tier(a).is_some()).collect();
    crew.sort_by_key(|a| a["index"].as_i64());
    let id = |a: &Value| a["id"].as_str().unwrap_or_default().to_string();
    let t = kit.beat();
    if named {
        art::lettering(ui.painter(), r.min + vec2(12.0, 8.0), "vibe", 24.0, look.accent_text, 9.0);
    }
    if named && link(ui, kit, pos2(r.max.x - 48.0, r.min.y + 20.0), "Leave", look.accent_text).clicked() {
        let (h, id) = (kit.hand.clone(), v.id.clone());
        kit.later(move |_, _, _| { let me = h.clone(); h.run(async move { me.prompt(&id, "/vibe", vec![], None).await }) });
    }
    // In a narrow place the rings go under the name instead of beside it.
    let from = pos2(r.center().x, r.min.y + if named && r.width() < 370.0 { 72.0 } else { 28.0 });
    let k = 24.0 / 28.5;
    let glow = if v.busy() || !v.asks.is_empty() { 0.5 - 0.5 * (t * 3.4).cos() } else { 0.0 };
    art::lettering(ui.painter(), pos2(from.x - 8.0 * k - 2.0, from.y - 12.0 * k - 3.0), "π", 24.0, crate::theme::blend(look.fg, look.accent, glow), 9.0);
    // Two to a row where the room is narrow.
    let per = ((r.width() / 116.0) as usize).clamp(1, crew.len().max(1));
    let cell = (r.width() / per as f32).min(190.0);
    let mut ends = vec![];
    let mut over = None;
    let mut low = from.y + 58.0;
    for (n, a) in crew.iter().enumerate() {
        let (row, col) = (n / per, n % per);
        let here = (crew.len() - row * per).min(per);
        let mid = pos2(r.center().x + (col as f32 - (here as f32 - 1.0) / 2.0) * cell, from.y + 58.0 + row as f32 * 108.0);
        let name = id(a);
        let hit = press(ui, Rect::from_center_size(mid + vec2(0.0, 47.0), vec2(cell - 4.0, 94.0)), ("worker", &name), &name);
        let (live, failed) = (card::running(a), a["status"].as_str().is_some_and(|s| ["fail", "abort", "error"].iter().any(|w| s.contains(w))));
        let color = if live { look.accent } else if failed { look.bad } else { look.ink2 };
        art::island(ui.painter(), mid + vec2(0.0, 23.0 - if hit.hovered() { 3.0 } else { 0.0 }), if hit.hovered() { 42.0 } else { 38.0 }, &name, color, live.then_some(t));
        let g = &a["progress"];
        let does = if live { ["currentToolIntent", "lastIntent", "currentTool"].iter().find_map(|k| g[k].as_str().filter(|t| !t.is_empty())).unwrap_or("Working") } else if failed { "Stopped" } else { "Ready for more" };
        for (y, text, font, c) in [(57.0, name.as_str(), mid_font(), look.fg), (76.0, does, sans(12.25), look.ink2)] {
            let w = wide(ui.painter(), text, font.clone()).min(cell - 14.0);
            cut(ui.painter(), mid + vec2(-w / 2.0, y), text, font, c, cell - 12.0);
        }
        if hit.hovered() {
            over = Some(n);
        }
        if hit.clicked() {
            kit.kept.panel = Some("agents");
            kit.kept.agent = name.clone();
        }
        let news = s.news.entry(name).or_insert((live, if live { kit.now } else { -9.0 }, -9.0));
        if news.0 != live {
            news.0 = live;
            if live { news.1 = kit.now } else { news.2 = kit.now }
        }
        ends.push((mid + vec2(0.0, 3.0), *news));
        low = low.max(mid.y + 94.0);
    }
    if crew.is_empty() {
        let g = ui.painter().layout_job(text::LayoutJob { halign: Align::Center, ..say("Say what you want. omp sends out workers and checks what they bring back.", sans(14.0), 21.0, look.ink2, r.width().min(320.0) - 24.0) });
        ui.painter().galley(pos2(r.center().x, from.y + 54.0), g.clone(), look.ink2);
        low = from.y + 54.0 + g.size().y + 14.0;
    }
    const N: usize = 132;
    let swell = |d: f32, wide: f32| (-(d / wide).powi(2)).exp();
    let room = if ends.is_empty() { 0 } else { (N - 28) / ends.len() };
    // A thread takes as many dots as its length needs, and some always stay with omp.
    let needs: Vec<usize> = ends.iter().map(|e| (((e.0 - from - vec2(0.0, 22.0)).length() / 7.0).round() as usize).clamp(4, room.max(4))).collect();
    let loose = N.saturating_sub(needs.iter().sum()).max(1);
    s.dots.resize(N, [f32::NAN, 0.0, 0.0, 0.0]);
    let dt = ui.input(|i| i.unstable_dt).min(0.06);
    let (mut k, mut step) = (0, 0);
    for i in 0..N {
        while k < ends.len() && step >= needs[k] {
            (k, step) = (k + 1, 0);
        }
        let (at, size, lit) = if let Some((end, (live, sent, back))) = ends.get(k) {
            let u = (step as f32 + 0.5) / needs[k] as f32;
            step += 1;
            let (y0, v) = (from.y + 22.0, 1.0 - u);
            let mid = (y0 + end.y) / 2.0;
            let x = (v.powi(3) + 3.0 * v * v * u) * from.x + (3.0 * v * u * u + u.powi(3)) * end.x;
            let y = v.powi(3) * y0 + (3.0 * v * v * u + 3.0 * v * u * u) * mid + u.powi(3) * end.y;
            let flow = if *live { swell((u - t * 0.42 - k as f32 * 0.31).rem_euclid(1.0) - 0.5, 0.16) * 0.55 } else { 0.0 };
            let down = swell(u - ((kit.now - sent) / 0.8).min(99.0) as f32, 0.13);
            let up = swell(v - ((kit.now - back) / 0.8).min(99.0) as f32, 0.13);
            let lit = flow.max(down).max(up).min(1.0);
            (pos2(x, y), 1.05 + lit * 1.5 + if over == Some(k) { 0.5 } else { 0.0 }, lit)
        } else {
            // Three flat rings round omp: what is in front is larger than what is behind.
            let ring = (i % 3) as f32;
            let alone = ends.is_empty();
            let wide = if alone { (r.width() * 0.42).min(58.0 + ring * 34.0) } else { 27.0 + ring * 7.0 };
            let a = i as f32 / loose as f32 * TAU + t * (0.42 - ring * 0.1);
            let near = a.sin() * 0.5 + 0.5;
            let lit = swell((t * 0.24 - ring * 0.12).rem_euclid(1.0) * 2.4 - 0.6 - near, 0.3) * if alone { 0.8 } else { 0.25 };
            (from + vec2(a.cos() * wide, a.sin() * if alone { 14.0 + ring * 8.0 } else { wide * 0.5 }), 0.55 + near * 0.95 + lit * 0.7, lit)
        };
        let q = &mut s.dots[i];
        if q[0].is_nan() || !kit.moving {
            *q = [at.x, at.y, size, lit];
        }
        let go = 1.0 - (-dt * (5.0 + ((i * 7) % 11) as f32 * 0.45)).exp();
        q[0] += (at.x - q[0]) * go;
        q[1] += (at.y - q[1]) * go;
        q[2] += (size - q[2]) * (dt * 16.0).min(1.0);
        q[3] += (lit - q[3]) * (dt * 16.0).min(1.0);
        ui.painter().circle_filled(pos2(q[0], q[1]), q[2], if q[3] > 0.3 { look.accent } else { look.fg }.gamma_multiply((0.2 + q[2] * 0.17 + q[3] * 0.4).min(1.0)));
    }
    low - r.min.y
}
fn mid_font() -> FontId {
    mid(14.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn said(key: &str, blocks: Vec<Block>, error: Option<String>) -> Item {
        Item { key: key.into(), entry: None, at: 0.0, rev: 0, kind: Kind::Assistant { blocks, live: false, model: String::new(), provider: String::new(), usage: Value::Null, error, ms: 0.0 } }
    }
    fn tool(name: &str) -> Block {
        Block::Tool { id: name.into(), name: name.into(), args: Value::Null, raw: String::new() }
    }
    #[test]
    fn steps_are_gathered_over_messages() {
        let items = [said("a", vec![Block::Text("hi".into()), tool("vibe_spawn"), tool("grep")], None), said("b", vec![Block::Thinking("x".into()), tool("bash")], None), said("c", vec![tool("edit"), Block::Text("done".into()), tool("task")], None)];
        assert_eq!(run_from(&items, 0, 1, "preview", "live").unwrap(), [(0, 1), (0, 2), (1, 0), (1, 1), (2, 0)]);
        assert!(run_from(&items, 0, 2, "preview", "live").is_none() && run_from(&items, 1, 0, "preview", "live").is_none() && run_from(&items, 2, 2, "preview", "live").is_none());
        // One that failed is an end of its own.
        let items = [said("a", vec![tool("read")], Some("no".into())), said("b", vec![tool("grep")], None)];
        assert_eq!((run_from(&items, 0, 0, "preview", "live").unwrap().len(), run_from(&items, 1, 0, "preview", "live").unwrap().len()), (1, 1));
        assert!(run_from(&items, 0, 0, "open", "live").is_none());
        assert!(run_from(&[said("a", vec![Block::Text(String::new())], None)], 0, 0, "preview", "live").is_none());
        // A thought without words shows only while it lasts.
        let mut items = [said("a", vec![Block::Thinking(String::new())], None)];
        assert!(run_from(&items, 0, 0, "preview", "live").is_none());
        if let Kind::Assistant { live, .. } = &mut items[0].kind {
            *live = true;
        }
        assert_eq!(run_from(&items, 0, 0, "preview", "live").unwrap(), [(0, 0)]);
        let items = [said("a", vec![Block::Thinking(String::new()), tool("read")], None)];
        assert_eq!(run_from(&items, 0, 0, "preview", "live").unwrap(), [(0, 1)]);
    }
    #[test]
    fn the_line_names_each_kind_of_work_once() {
        let call = |n: &str, on: &str, bad: bool| (n.to_string(), on.to_string(), bad);
        let p = parts([call("read", "a.rs", false), call("bash", "npm test", true), call("read", "b.rs", false), call("bash", "npm test", false), call("bash", "npm test", false)].into_iter());
        assert_eq!(p.iter().map(|p| (p.name.as_str(), p.more(0), p.failed)).collect::<Vec<_>>(), [("read", "and 1 more".into(), false), ("bash", String::new(), true), ("bash", "2 times".into(), false)]);
        assert_eq!(p[0].more(2), "and 3 more");
    }
    #[test]
    fn a_todo_update_that_missed_is_told_quietly() {
        let run = crate::convo::ToolRun { state: Step::Error, ..Default::default() };
        assert!(card::missed("todo", Some(&run)) && !card::failed("todo", Some(&run)) && card::failed("bash", Some(&run)) && !card::missed("bash", Some(&run)));
        let line = |calls: &[&str]| parts(calls.iter().map(|on| ("todo".to_string(), on.to_string(), false))).into_iter().map(|p| (p.on.join(", "), p.n)).collect::<Vec<_>>();
        // A later update put it right: not named. Nothing did: it stands for itself and says so.
        assert_eq!(line(&["init", card::UNCHANGED, "done a"]), [("init, done a".to_string(), 2)]);
        assert_eq!(line(&["init", card::UNCHANGED]), [("init".to_string(), 1), (card::UNCHANGED.to_string(), 1)]);
    }
    #[test]
    fn a_line_shows_the_sentence_a_thought_has_got_to() {
        assert_eq!(newest("I read the file. Now I look for\n the caller"), "Now I look for the caller");
        assert_eq!(newest("I use v1.2 of it. Then"), "I use v1.2 of it. Then");
        assert_eq!(newest("One is done.\n\nThe other one is still é"), "The other one is still é");
        assert_eq!((newest(""), newest("hm")), (String::new(), "hm".into()));
    }
    #[test]
    fn the_last_words_are_the_answer() {
        let text = |t: &str| Block::Text(t.into());
        let items = [said("a", vec![text("let me look"), tool("read")], None), said("b", vec![text("one more")], None), said("c", vec![tool("grep")], None), said("d", vec![Block::Thinking("x".into()), text("done")], None)];
        assert!(on_the_way(&items, 0, 0) && on_the_way(&items, 1, 0) && !on_the_way(&items, 3, 1));
    }
    #[test]
    fn magic_words_stand_alone() {
        let files = |t: &str| mentions(t).into_iter().map(|r| t[r].to_string()).collect::<Vec<_>>();
        assert_eq!(files("see @C:/a/b.json, (@src/) and @\"a b/c.rs\"."), ["@C:/a/b.json", "@src/", "@\"a b/c.rs\""]);
        assert!(files("me@x.org @someone @ \"@\" @\"a.b").is_empty());
        let found = |t: &str| magic(t).len();
        assert_eq!((found("please ultrathink about chillax."), found("src/ultrathink"), found("ultrathink.ts"), found("ultrathinking"), found("ultrathink(")), (2, 0, 0, 0, 0));
    }
    #[test]
    fn saving_a_picture_writes_over_nothing() {
        let dir = std::env::temp_dir().join(format!("omp-desk-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = dir.display().to_string();
        let (one, two) = (super::save(&at, b"a", "image/jpeg").unwrap(), super::save(&at, b"b", "image/jpeg").unwrap());
        assert!(one.ends_with("omp image.jpeg") && two.ends_with("omp image 2.jpeg"));
        assert_eq!((std::fs::read(one).unwrap(), std::fs::read(two).unwrap()), (b"a".to_vec(), b"b".to_vec()));
        assert!(super::save(&at, b"c", "image/../x").unwrap().ends_with("omp image.png"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
