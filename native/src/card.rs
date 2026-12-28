//! What omp did: a command as a line with stops and a readout of what it printed, and a card for every other tool.
use crate::{
    art,
    convo::{self, Block, Step, ToolRun},
    md,
    pen::*,
    read::{self, Part, bytes},
    theme::Look,
};
use eframe::egui::*;
use serde_json::Value;
use std::f32::consts::TAU;

/// The dot of a step on the path, with two rings running off it while it is under way.
pub fn station(ui: &Ui, kit: &mut Kit, at: Pos2, live: bool, failed: bool) {
    let look = kit.look;
    ui.painter().circle_filled(at, 9.0, look.bg);
    if live {
        let t = kit.beat();
        for k in [0.0, 0.5] {
            let a = (t / 1.5 + k).fract();
            ui.painter().circle_stroke(at, 12.0 * (0.4 + a * 0.95), Stroke::new(1.5, look.accent.gamma_multiply((0.9 - a * 0.9).max(0.0))));
        }
    }
    ui.painter().circle_filled(at, 4.0, if live { look.accent } else if failed { look.bad } else { look.ink3 });
}
fn folding(key: String, open: bool, what: &str) -> Choice {
    choice(if open { "chevron-right" } else { "chevron-down" }, format!("{} {what}", if open { "Hide" } else { "Show" }), move |_, _, k| {
        k.open.insert(key, !open);
        k.turns += 1;
    })
}
fn turn_key(id: &str) -> String {
    format!("card {id}")
}

// ---- a command ----

pub struct Command<'a> {
    pub id: &'a str,
    pub line: &'a str,
    pub text: String,
    pub going: bool,
    pub stopped: bool,
    pub behind: bool,
    pub failed: bool,
    pub code: Option<i64>,
    pub ms: f64,
    pub mine: bool,
    pub open: bool,
}
fn said(join: &str) -> &'static str {
    match join {
        "|" => "into",
        "&&" => "if fine",
        "||" => "or else",
        ";" => "then",
        _ => "",
    }
}
/// Its program is not on this computer: every shell says so in the same words.
fn lost(name: &str, text: &str) -> bool {
    text.lines().any(|l| [format!("{name}: command not found"), format!("{name}: not found")].iter().any(|n| l.find(n.as_str()).is_some_and(|i| !l[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_'))))
}

/// The shell's own last word about how it went, which the row already says.
static EXIT: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| regex_lite::Regex::new(r"(\s*(\n|^)(\[?Command exited with code \d+\]?|\[(exit code \d+|took [^\]\n]+|ended by [^\]\n]+)\]))+\s*$").unwrap());
pub fn command(ui: &mut Ui, kit: &mut Kit, c: Command, w: f32, place: Where) {
    let look = kit.look;
    let text = EXIT.replace(&strip(&c.text), "").trim_end().to_string();
    let all = read::steps(c.line);
    let whole = kit.is_open(&format!("line {}", c.id), false);
    let down = whole || all.len() > 5;
    let stops: Vec<_> = all.iter().take(if whole { usize::MAX } else { 8 }).map(|s| {
        let name = s.text.split_whitespace().next().unwrap_or(&s.text);
        (name, s.text[s.text.find(name).unwrap_or_default() + name.len()..].trim(), s.join, lost(name, &text))
    }).collect();
    let top = ui.cursor().min;
    let row = Rect::from_min_size(top, vec2(w, 36.0));
    let y = top.y + 18.0;

    // the end of the line: how it went, and how long it took
    let end = if c.mine { "You ran this".into() } else if c.going { "Running".into() } else if c.stopped { "Stopped".into() } else if c.behind { "In the background".into() } else if c.ms > 0.0 { duration(c.ms) } else if c.failed { "Failed".into() } else { "Done".to_string() };
    let code = c.code.filter(|n| *n != 0).map(|n| format!("exit {n}"));
    let end_w = 40.0 + wide(ui.painter(), &end, sans(14.0)) + code.as_ref().map_or(0.0, |t| wide(ui.painter(), t, sans(12.25)) + 8.0) + 22.0;
    let copy_w = 34.0;
    let end_x = top.x + w - end_w - copy_w;
    let left = top.x + 40.0;
    let track_w = end_x - 4.0 - left;
    let mut bottom = y + 18.0;
    let dots = |ui: &Ui, from: f32, to: f32, step: f32, r: f32, color: Color32, slip: f32| {
        let mut x = from + step / 2.0 + slip;
        while x < to {
            ui.painter().circle_filled(pos2(x, y), r, color);
            x += step;
        }
    };
    let slip = if c.going { kit.beat() * 18.0 % 9.0 } else { 0.0 };
    let (dot, dot_r) = if c.going { (look.accent, 1.4) } else { (look.ink3, 1.0) };
    station(ui, kit, pos2(top.x + 14.0, y), c.going, c.failed);
    dots(ui, left - 18.0, left - 2.0, 9.0, 1.0, look.ink3, 0.0);
    let line_key = format!("line {}", c.id);
    let mut flip = false;
    if down {
        let mut at = top.y + 7.0;
        for (i, (name, rest, join, lost)) in stops.iter().enumerate() {
            let word = said(join);
            let from = left + if all.len() == 1 { 0.0 } else { 24.0 } + if word.is_empty() { 0.0 } else { 58.0 };
            let mut job = text::LayoutJob::default();
            job.wrap.max_width = end_x - 10.0 - from;
            let ink = |c: Color32, gone: bool| TextFormat { font_id: mono(13.0), line_height: Some(21.0), color: c, strikethrough: if gone { Stroke::new(1.0, c) } else { Stroke::NONE }, ..Default::default() };
            job.append(name, 0.0, ink(if *lost { look.bad } else { look.fg }, *lost));
            job.append(&format!(" {rest}"), 0.0, ink(look.ink2, false));
            if *lost {
                job.append("   not on this computer", 0.0, TextFormat { font_id: sans(12.25), line_height: Some(21.0), color: look.bad, ..Default::default() });
            }
            let g = ui.painter().layout_job(job);
            let r = Rect::from_min_size(pos2(from, at), g.size());
            let res = press(ui, r, (c.id, "stop", i), name);
            flip |= res.clicked();
            if !word.is_empty() {
                ui.painter().text(pos2(left + 24.0, at + 10.5), Align2::LEFT_CENTER, word, sans(11.5), look.ink3);
            }
            if all.len() > 1 {
                let mid = pos2(left + 4.5, at + 10.5);
                if i + 1 < stops.len() || all.len() > stops.len() {
                    let mut v = mid.y + 10.0;
                    while v < at + g.size().y + 6.0 {
                        ui.painter().circle_filled(pos2(mid.x, v), 1.0, look.ink3);
                        v += 7.0;
                    }
                }
                stop(ui, look, mid, *lost, c.going);
            }
            ui.painter().galley(r.min, g.clone(), look.fg);
            at += g.size().y + 12.0;
        }
        if all.len() > stops.len() {
            let res = link(ui, kit, pos2(left + 24.0, at + 10.0), &format!("{} more", all.len() - stops.len()), look.accent_text);
            flip |= res.clicked();
            at += 30.0;
        }
        bottom = bottom.max(at - 4.0);
    } else if let [(name, rest, _, gone)] = stops[..] {
        // One command alone needs no column: it is written out along its line.
        let mut job = text::LayoutJob::default();
        job.wrap = text::TextWrapping { max_width: track_w - 24.0, max_rows: 2, ..Default::default() };
        let ink = |c: Color32| TextFormat { font_id: mono(13.4), line_height: Some(24.0), color: c, strikethrough: if gone && c == look.bad { Stroke::new(1.0, c) } else { Stroke::NONE }, ..Default::default() };
        job.append(name, 0.0, ink(if gone { look.bad } else { look.fg }));
        job.append(&format!(" {}", if gone { "not on this computer" } else { rest }), 0.0, TextFormat { color: if gone { look.bad.gamma_multiply(0.95) } else { look.ink2 }, strikethrough: Stroke::NONE, ..ink(look.ink2) });
        let g = ui.painter().layout_job(job);
        let r = Rect::from_min_size(pos2(left, y - 12.0), g.size());
        flip = press(ui, r, (c.id, "stop"), c.line).clicked();
        dots(ui, r.max.x + 12.0, end_x - 6.0, 9.0, dot_r, dot, slip);
        bottom = bottom.max(r.max.y + 6.0);
        ui.painter().galley(r.min, g, look.fg);
    } else {
        let share = track_w / (stops.len() as f32 + 0.15);
        for (i, (name, rest, join, gone)) in stops.iter().enumerate() {
            let x = left + i as f32 * share;
            let to = if i + 1 == stops.len() { end_x - 6.0 } else { x + share - 6.0 };
            let piped = stops.get(i + 1).is_some_and(|s| s.2 == "|");
            if piped && !c.going { dots(ui, x + 14.0, to, 5.0, 1.4, look.ink2, 0.0) } else { dots(ui, x + 14.0, to, 9.0, dot_r, dot, slip) }
            stop(ui, look, pos2(x + 4.5, y), *gone, c.going);
            let word = said(join);
            if !word.is_empty() {
                let g = ui.painter().layout_no_wrap(word.into(), sans(11.5), look.ink3);
                let r = Rect::from_center_size(pos2(x - 14.0 - g.size().x / 2.0 - 7.0, y), g.size() + vec2(14.0, 4.0));
                ui.painter().rect_filled(r, 0.0, look.bg);
                ui.painter().galley(r.center() - g.size() / 2.0, g, look.ink3);
            }
            let room = to - x - 6.0;
            let hit = press(ui, Rect::from_min_size(pos2(x, y + 12.0), vec2(room, 60.0)), (c.id, "stop", i), name);
            flip |= hit.clicked();
            let r = cut(ui.painter(), pos2(x, y + 24.0), name, mono(13.4), if *gone { look.bad } else { look.fg }, room);
            if *gone {
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, look.bad));
            }
            let mut job = say(if *gone { "not on this computer" } else { rest }, if *gone { sans(12.2) } else { mono(12.2) }, 17.7, if *gone { look.bad } else if hit.hovered() { look.ink2 } else { look.ink3 }, room);
            (job.wrap.max_rows, job.wrap.break_anywhere) = (2, false);
            let g = ui.painter().layout_job(job);
            bottom = bottom.max(y + 34.0 + g.size().y + 6.0);
            ui.painter().galley(pos2(x, y + 34.0), g, look.ink3);
        }
    }
    if flip {
        kit.turn(&line_key, !whole);
    }

    let hit = press(ui, Rect::from_min_size(pos2(end_x, top.y), vec2(end_w, 36.0)), (c.id, "end"), &end);
    let mid = pos2(end_x + 12.0, y);
    if c.going {
        let k = 0.9 + 0.2 * (kit.beat() / 1.1 * TAU / 2.0).sin();
        for i in 0..16 {
            let d = vec2((i % 4) as f32 - 1.5, (i / 4) as f32 - 1.5) * 5.0 * k;
            if d.length() < 10.0 {
                ui.painter().circle_filled(mid + d, 1.5 * k, look.accent);
            }
        }
    } else {
        ui.painter().circle_filled(mid, 10.0, if c.failed { look.bad } else { look.fg });
        art::icon(ui.painter(), if c.failed || c.stopped { "x" } else { "check" }, mid, 12.0, look.bg);
    }
    let mut x = ui.painter().text(pos2(end_x + 31.0, y), Align2::LEFT_CENTER, &end, sans(14.0), if hit.hovered() { look.fg } else { look.ink2 }).max.x;
    if let Some(t) = &code {
        x = ui.painter().text(pos2(x + 8.0, y), Align2::LEFT_CENTER, t, sans(12.25), look.bad).max.x;
    }
    arrow(ui, pos2(x + 15.0, y), c.open, hit.id, look.ink3);
    if hit.clicked() {
        kit.turn(&turn_key(c.id), !c.open);
    }
    let over = ui.rect_contains_pointer(Rect::from_min_max(top, pos2(top.x + w, bottom)));
    let copy = press(ui, Rect::from_center_size(pos2(top.x + w - 15.0, y), Vec2::splat(30.0)), (c.id, "copy"), "Copy command");
    if over || copy.has_focus() {
        let done = kit.kept.copied.is_some_and(|(i, t)| i == copy.id && kit.now - t < 1.2);
        art::icon(ui.painter(), if done { "check" } else { "copy" }, copy.rect.center(), 14.0, if copy.hovered() { look.fg } else { look.ink3 });
    }
    if copy.clicked() {
        kit.copy(ui, c.line.into(), copy.id);
    }
    ui.allocate_space(vec2(w, bottom.max(row.max.y) - top.y));
    if c.open {
        let gone: Vec<&str> = stops.iter().filter(|s| s.3).map(|s| s.0).collect();
        ui.add_space(12.0);
        readout(ui, kit, c.id, &text, c.going, c.failed, &gone, w, place);
        ui.add_space(18.0);
    }
    if let Some(at) = kit.asked(ui, Rect::from_min_max(top, pos2(top.x + w, ui.cursor().min.y))) {
        let mut list = vec![copying("Copy command", c.line.into())];
        if !text.trim().is_empty() {
            list.push(copying("Copy output", text));
        }
        list.push(folding(turn_key(c.id), c.open, "output"));
        kit.talk_menu(ui, at, place.view, list);
    }
    ui.add_space(6.0);
}
fn stop(ui: &Ui, look: &Look, at: Pos2, lost: bool, live: bool) {
    if lost {
        ui.painter().circle(at, 3.5, look.bg, Stroke::new(2.0, look.bad));
    } else {
        ui.painter().circle_filled(at, 4.5, if live { look.accent } else { look.fg });
    }
}

// ---- what it printed ----

/// A field of dots, filled up to `k`: two rows for a line in a list, more for one that stands alone.
fn field(p: &Painter, r: Rect, rows: usize, k: f32, on: Color32, look: &Look) {
    let cell = r.height() / rows as f32;
    let cols = (r.width() / cell) as usize;
    for i in 0..cols {
        let lit = (i as f32 + 0.5) / cols as f32 <= k.max(0.5 / cols as f32 + 0.001);
        for j in 0..rows {
            p.circle_filled(r.min + vec2((i as f32 + 0.5) * cell, (j as f32 + 0.5) * cell), if lit { cell * 0.36 } else { cell * 0.17 }, if lit { on } else { look.ink3.gamma_multiply(0.55) });
        }
    }
}
fn gauges(ui: &mut Ui, look: &Look, rows: &[(String, String, f32)], w: f32) {
    for (n, (name, value, k)) in rows.iter().enumerate() {
        let (_, r) = ui.allocate_space(vec2(w, if n + 1 == rows.len() { 21.0 } else { 30.0 }));
        let y = r.min.y + 10.5;
        let x = r.min.x + 40.0;
        let label = (w * 0.3).min(189.0);
        cut(ui.painter(), pos2(x, y), name, sans(14.0), look.ink2, label);
        ui.painter().text(pos2(r.min.x + w, y), Align2::RIGHT_CENTER, value, mid(14.0), look.fg);
        field(ui.painter(), Rect::from_min_max(pos2(x + label + 18.0, y - 6.0), pos2(r.min.x + w - 103.0, y + 6.0)), 2, *k, look.accent, look);
    }
}
fn hero(ui: &mut Ui, look: &Look, number: &str, color: Color32, line: &str, more: &str) {
    let (_, r) = ui.allocate_space(vec2(300.0, 46.0));
    let x = r.min.x + 40.0;
    art::lettering(ui.painter(), pos2(x, r.min.y), number, 46.0, color, 9.0);
    let x = x + art::lettering_width(number, 46.0) + 14.0;
    let y = r.center().y;
    ui.painter().text(pos2(x, if more.is_empty() { y } else { y - 10.0 }), Align2::LEFT_CENTER, line, mid(14.0), look.fg);
    ui.painter().text(pos2(x, y + 10.0), Align2::LEFT_CENTER, more, sans(12.25), look.ink3);
}
fn wrong(ui: &mut Ui, kit: &Kit, icon: &str, text: &str, times: usize, w: f32) {
    let look = kit.look;
    let y = ui.cursor().min.y + 10.5;
    let set = words(ui, kit, say(&if times > 1 { format!("{text}   {times} times") } else { text.to_string() }, sans(14.0), 21.0, look.bad, w - 66.0), 64.0);
    art::icon(ui.painter(), icon, pos2(set.at.x - 16.5, y), 15.0, look.bad);
}

#[allow(clippy::too_many_arguments)]
fn readout(ui: &mut Ui, kit: &mut Kit, id: &str, text: &str, going: bool, failed: bool, gone: &[&str], w: f32, place: Where) {
    let look = kit.look;
    let bare = |t: &str| { let t = t.trim(); t.rfind(" (").filter(|i| t.ends_with("s)") && t[i + 2..].starts_with(|c: char| c.is_ascii_digit())).map_or(t, |i| t[..i].trim_end()).to_string() };
    let raw_key = format!("raw {id}");
    let raw = kit.is_open(&raw_key, false);
    let all = read::read(text, failed);
    let bad: Vec<String> = all.iter().flat_map(|p| if let Part::Checks(l) = p { l.iter().filter(|c| !c.1).map(|c| bare(&c.0)).collect() } else { vec![] }).collect();
    let tested = all.iter().any(|p| matches!(p, Part::Checks(_)));
    let summary = |l: &str| {
        let l = l.trim_start_matches(|c: char| !c.is_alphanumeric());
        let (word, rest) = l.split_once([' ', ':']).unwrap_or((l, ""));
        matches!(word, "tests" | "suites" | "pass" | "fail" | "cancelled" | "skipped" | "todo" | "duration_ms") && rest.trim().chars().all(|c| c.is_ascii_digit() || c == '.') || l == "failing tests:"
    };
    let mut made = false;
    let mut n = 0;
    let gap = |ui: &mut Ui, n: &mut usize| { if *n > 0 { ui.add_space(22.0) } *n += 1 };
    if raw {
        code(ui, kit, md::colour(text, "", look, 12.6, 20.8, look.ink2), 40.0, w - 40.0, false, 420.0, place);
        n = 1;
    } else {
        for (i, part) in all.into_iter().enumerate() {
            match part {
                Part::Text(lines) => {
                    // What the dots already say is not said again.
                    let kept: Vec<String> = lines.into_iter().filter(|l| !tested || !summary(l)).collect();
                    let from = kept.iter().position(|l| !l.trim().is_empty());
                    let Some(from) = from else { continue };
                    let to = kept.iter().rposition(|l| !l.trim().is_empty()).expect("one is not empty") + 1;
                    let kept = &kept[from..to];
                    gap(ui, &mut n);
                    let key = format!("all {id} {i}");
                    let cut = kept.len() > 10 && !kit.is_open(&key, false);
                    if cut {
                        let (_, r) = ui.allocate_space(vec2(w, 32.0));
                        if link(ui, kit, pos2(r.min.x + 40.0, r.center().y), &format!("{} lines before this", kept.len() - 8), look.ink3).clicked() {
                            kit.turn(&key, true);
                        }
                    }
                    let shown = if cut { &kept[kept.len() - 8..] } else { kept }.join("\n");
                    code(ui, kit, md::colour(&shown, "", look, 12.6, 20.8, look.ink2), 40.0, w - 40.0, false, 420.0, place);
                }
                Part::Bad { text, times } => {
                    // The stop itself already says that its program is missing.
                    if bad.contains(&bare(&text)) || gone.iter().any(|g| text.contains(&format!("{g}: "))) {
                        continue;
                    }
                    made = true;
                    gap(ui, &mut n);
                    wrong(ui, kit, "circle-alert", &text, times, w);
                }
                Part::Facts(list) => {
                    made = true;
                    gap(ui, &mut n);
                    let amounts: Vec<_> = list.iter().filter_map(|(k, v)| Some((k, v, bytes(v).filter(|b| *b > 0.0)?))).collect();
                    let amounts = if amounts.len() > 1 { amounts } else { vec![] };
                    let said: Vec<_> = list.iter().filter(|(k, _)| !amounts.iter().any(|a| a.0 == k)).collect();
                    let cols = (((w - 40.0) + 28.0) / 223.0).floor().max(1.0) as usize;
                    let each = (w - 40.0 + 28.0) / cols as f32 - 28.0;
                    for row in said.chunks(cols) {
                        let top = ui.cursor().min;
                        let mut tall = 0.0f32;
                        for (i, (k, v)) in row.iter().enumerate() {
                            let x = top.x + 40.0 + i as f32 * (each + 28.0);
                            cut(ui.painter(), pos2(x, top.y + 9.0), k, sans(12.25), look.ink3, each);
                            let mut cell = ui.new_child(UiBuilder::new().id_salt((id, k)).max_rect(Rect::from_min_size(pos2(x, top.y + 19.0), vec2(each, 400.0))));
                            tall = tall.max(words(&mut cell, kit, say(v, mid(16.0), 21.5, look.fg, each), 0.0).galley.size().y);
                        }
                        ui.allocate_space(vec2(w, tall + 33.0));
                    }
                    let most = amounts.iter().map(|a| a.2).fold(0.0, f64::max);
                    gauges(ui, look, &amounts.iter().map(|(k, v, b)| (k.to_string(), v.to_string(), (b / most) as f32)).collect::<Vec<_>>(), w);
                }
                Part::Sizes(mut list) => {
                    made = true;
                    gap(ui, &mut n);
                    list.sort_by(|a, b| b.2.total_cmp(&a.2));
                    let total: f64 = list.iter().map(|x| x.2).sum();
                    let sum = if total >= 1e6 { format!("{:.1} MB", total / 1e6) } else { format!("{} kB", (total / 1e3).round()) };
                    let kind = if list.iter().all(|x| x.0.contains(['.', '/'])) { "files" } else { "sizes" };
                    hero(ui, look, &list.len().to_string(), look.fg, &format!("{kind}, {sum} together"), if list.len() > 5 { "The largest first" } else { "" });
                    ui.add_space(14.0);
                    let key = format!("all {id} {i}");
                    let every = kit.is_open(&key, false);
                    let most = list[0].2.max(1.0);
                    gauges(ui, look, &list.iter().take(if every { usize::MAX } else { 5 }).map(|(n, s, b)| (n.rsplit('/').next().unwrap_or(n).to_string(), s.clone(), (b / most) as f32)).collect::<Vec<_>>(), w);
                    if list.len() > 5 {
                        let (_, r) = ui.allocate_space(vec2(w, 40.0));
                        if link(ui, kit, pos2(r.min.x + 40.0, r.center().y + 4.0), &if every { "Only the largest".into() } else { format!("Show all {}", list.len()) }, look.ink3).clicked() {
                            kit.turn(&key, !every);
                        }
                    }
                }
                Part::Checks(list) => {
                    made = true;
                    gap(ui, &mut n);
                    checks(ui, kit, &list, w);
                }
                Part::Table { head, rows } => {
                    made = true;
                    gap(ui, &mut n);
                    grid(ui, kit, id, &head, &rows, w);
                }
            }
        }
    }
    if n == 0 && !going && gone.is_empty() {
        ui.allocate_space(vec2(w, 21.0));
        let at = ui.cursor().min;
        ui.painter().text(pos2(at.x + 40.0, at.y - 10.5), Align2::LEFT_CENTER, "It printed nothing.", sans(14.0), look.ink3);
    }
    if made || raw {
        let (_, r) = ui.allocate_space(vec2(w, 54.0));
        if link(ui, kit, pos2(r.min.x + 40.0, r.center().y + 11.0), if raw { "Show the readout" } else { "Show as printed" }, look.ink3).clicked() {
            kit.turn(&raw_key, !raw);
        }
    }
}

/// One dot to a test, in the groups their names make.
fn checks(ui: &mut Ui, kit: &mut Kit, list: &[(String, bool)], w: f32) {
    let look = kit.look;
    let mut groups: Vec<(&str, Vec<&(String, bool)>)> = vec![];
    for c in list {
        let name = c.0.split(|c: char| c.is_whitespace() || matches!(c, ':' | '>' | '/' | '.')).next().unwrap_or_default();
        match groups.iter_mut().find(|g| g.0 == name) {
            Some(g) => g.1.push(c),
            None => groups.push((name, vec![c])),
        }
    }
    if groups.len() > 12 || list.len() < groups.len() * 2 {
        groups = vec![("", list.iter().collect())];
    }
    let failed: Vec<_> = list.iter().filter(|c| !c.1).collect();
    let head = ui.cursor().min;
    ui.allocate_space(vec2(w, 60.0));
    let mut on = "Point at a dot to read its name";
    let (mut x, mut y, mut low) = (head.x + 40.0, head.y + 60.0, 0.0f32);
    for (name, tests) in &groups {
        let head_h = if name.is_empty() { 0.0 } else { 20.0 };
        let per = (((w - 40.0) / 15.0) as usize).min(tests.len()).max(1);
        let wide = (per as f32 * 15.0).max(if name.is_empty() { 0.0 } else { crate::pen::wide(ui.painter(), name, sans(12.25)) });
        if x > head.x + 40.0 && x + wide > head.x + w {
            (x, y, low) = (head.x + 40.0, y + low + 12.0, 0.0);
        }
        cut(ui.painter(), pos2(x, y + 9.0), name, sans(12.25), look.ink3, w);
        for (i, t) in tests.iter().enumerate() {
            let at = pos2(x + 4.5 + (i % per) as f32 * 15.0, y + head_h + 9.0 + (i / per) as f32 * 18.0);
            let over = ui.rect_contains_pointer(Rect::from_center_size(at, vec2(15.0, 18.0)));
            if over {
                on = &t.0;
            }
            ui.painter().circle_filled(at, 4.5 * if over { 1.6 } else if t.1 { 1.0 } else { 1.5 }, if t.1 { look.good } else { look.bad });
        }
        low = low.max(head_h + tests.len().div_ceil(per) as f32 * 18.0);
        x += wide + 26.0;
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(head, vec2(w, 46.0))));
    hero(&mut child, look, &(list.len() - failed.len()).to_string(), if failed.is_empty() { look.good } else { look.fg }, &format!("of {} passed", list.len()), on);
    ui.allocate_space(vec2(w, y + low - head.y - 60.0));
    for f in failed {
        ui.add_space(10.0);
        wrong(ui, kit, "x", &f.0, 1, w);
    }
}

fn number(t: &str) -> bool {
    let t = t.trim();
    let end = t.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%').trim_end();
    !end.is_empty() && t.len() - end.len() <= 3 && end.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
}
fn grid(ui: &mut Ui, kit: &mut Kit, id: &str, head: &[String], rows: &[Vec<String>], w: f32) {
    let look = kit.look;
    let cell = |r: &Vec<String>, i: usize| r.get(i).cloned().unwrap_or_default();
    let full = |t: &str| t.strip_suffix('%').filter(|n| !n.is_empty() && n.len() < 4).and_then(|n| n.parse::<u32>().ok());
    let num: Vec<bool> = (0..head.len()).map(|i| rows.iter().all(|r| number(&cell(r, i)))).collect();
    let share = (0..head.len()).find(|i| rows.iter().all(|r| full(&cell(r, *i)).is_some()));
    if let Some(at) = share.filter(|_| rows.len() <= 8) {
        // How full something is comes first; its other columns say the rest in a line.
        for (n, r) in rows.iter().enumerate() {
            let k = full(&cell(r, at)).unwrap_or_default();
            let (_, b) = ui.allocate_space(vec2(w, if n + 1 == rows.len() { 72.0 } else { 92.0 }));
            let (x, y) = (b.min.x + 40.0, b.min.y);
            let t = k.to_string();
            let end = x + 92.0 - 16.0;
            art::lettering(ui.painter(), pos2(end - art::lettering_width(&t, 46.0), y + 12.0), &t, 46.0, look.fg, 9.0);
            ui.painter().text(pos2(end + 4.0, y + 42.0), Align2::LEFT_CENTER, "%", sans(16.8), look.ink3);
            let x = x + 112.0;
            cut(ui.painter(), pos2(x, y + 9.0), r.last().map_or("", |s| s), mono(13.4), look.fg, b.min.x + w - x);
            field(ui.painter(), Rect::from_min_size(pos2(x, y + 23.0), vec2(b.min.x + w - x, 28.0)), 4, k as f32 / 100.0, if k > 85 { look.warn } else { look.accent }, look);
            let more: Vec<String> = (0..head.len().min(r.len()).saturating_sub(1)).filter(|i| *i != at && num[*i]).map(|i| { let h = head[i].to_lowercase(); format!("{} {}", r[i], if h == "avail" { "free" } else { &h }) }).collect();
            cut(ui.painter(), pos2(x, y + 62.0), &more.join(", "), sans(12.25), look.ink3, b.min.x + w - x);
        }
        return;
    }
    let widths: Vec<f32> = (0..head.len()).map(|i| rows.iter().map(|r| wide(ui.painter(), &cell(r, i), sans(14.0))).fold(wide(ui.painter(), &head[i], sans(12.25)), f32::max) + 26.0).collect();
    let total: f32 = widths.iter().sum();
    let area = Rect::from_min_size(ui.cursor().min + vec2(40.0, 0.0), vec2(w - 40.0, 33.0 * (rows.len() + 1) as f32));
    ui.allocate_space(vec2(w, area.height()));
    let mut inner = ui.new_child(UiBuilder::new().max_rect(area));
    ScrollArea::horizontal().id_salt(("grid", id)).show(&mut inner, |ui| {
        let (_, r) = ui.allocate_space(vec2(total, area.height()));
        for (n, row) in std::iter::once(head).chain(rows.iter().map(|r| r.as_slice())).enumerate() {
            let y = r.min.y + n as f32 * 33.0;
            if n > 0 {
                ui.painter().hline(r.min.x..=r.min.x + total, y, Stroke::new(1.0, look.hair));
            }
            let mut x = r.min.x;
            for (i, wide) in widths.iter().enumerate() {
                let (font, color) = if n == 0 { (sans(12.25), look.ink3) } else { (sans(14.0), look.fg) };
                let (at, to) = if num[i] { (x + wide - 26.0, Align2::RIGHT_CENTER) } else { (x, Align2::LEFT_CENTER) };
                ui.painter().text(pos2(at, y + 16.5), to, row.get(i).map_or("", |t| t), font, color);
                x += wide;
            }
        }
    });
}

// ---- every other tool ----

pub fn title(name: &str, live: bool) -> String {
    let now = match name {
        "read" => "Reading", "edit" | "ast_edit" => "Editing", "write" => "Writing", "grep" => "Searching", "ast_grep" | "find" => "Searching code", "glob" => "Looking for", "bash" => "Running", "eval" => "Running code",
        "wait" => "Waiting", "web_search" => "Searching the web", "ask" => "Asking you", "debug" => "Debugging", "advise" => "Advising", "vibe_spawn" => "Sending out", "vibe_send" => "Telling",
        "vibe_wait" => "Waiting for", "vibe_kill" => "Letting go of", "vibe_list" => "Looking at the workers", _ => "",
    };
    let done = match name {
        "read" => "Read", "edit" | "ast_edit" => "Edited", "write" => "Wrote", "grep" => "Searched", "ast_grep" | "find" => "Searched code", "glob" => "Looked for", "bash" => "Ran", "eval" => "Ran code", "task" => "Agents", "todo" => "Todos",
        "wait" => "Waited", "web_search" => "Searched the web", "ask" => "Asked you", "lsp" => "Language server", "debug" => "Debugged", "advise" => "Advised", "github" => "GitHub", "goal" => "Goal",
        "vibe_spawn" => "Sent out", "vibe_send" => "Told", "vibe_wait" => "Waited for", "vibe_kill" => "Let go of", "vibe_list" => "Looked at the workers", _ => "",
    };
    if live && !now.is_empty() {
        return now.into();
    }
    if !done.is_empty() {
        return done.into();
    }
    let s = name.strip_prefix("mcp__").unwrap_or(name).replace("__", " ").replace('_', " ");
    let mut c = s.chars();
    c.next().map_or_else(|| "Tool".into(), |f| f.to_uppercase().chain(c).collect())
}
/// Arguments that still stream in are broken JSON; pulls out the one worth showing.
fn partial(raw: &str, key: &str) -> Option<String> {
    let at = raw.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = raw[at..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let (mut out, mut c) = (String::new(), rest.chars());
    while let Some(x) = c.next() {
        match x {
            '"' => break,
            '\\' => match c.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(x) => out.push(x),
                None => break,
            },
            x => out.push(x),
        }
    }
    Some(out)
}
fn arg(args: &Value, raw: &str, key: &str) -> Option<String> {
    args[key].as_str().map(String::from).or_else(|| partial(raw, key))
}
pub fn summary(name: &str, args: &Value, raw: &str) -> String {
    let f = |k: &str| arg(args, raw, k);
    let all = |l: Vec<Option<String>>, by: &str| l.into_iter().flatten().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(by);
    let some = match name {
        "bash" => f("command"),
        "edit" => f("input").and_then(|i| { let t = i.strip_prefix('[').unwrap_or(&i); let t = t.split([']', '#', '\n']).next().unwrap_or_default().to_string(); (!t.is_empty()).then_some(t) }).or_else(|| f("path")),
        "grep" => Some(all(vec![f("pattern"), f("path")], "  in  ")),
        "glob" => f("pattern").or_else(|| f("path")),
        "eval" => f("title").or_else(|| f("language")),
        "task" => f("description").or_else(|| {
            let l = args["tasks"].as_array()?;
            Some(l.iter().filter_map(|t| t["name"].as_str().or(t["description"].as_str()).or(t["task"].as_str().and_then(|t| t.lines().next()))).collect::<Vec<_>>().join(", "))
        }).or_else(|| f("agent")),
        "vibe_spawn" => f("name").or(Some("a worker".into())),
        "vibe_send" | "vibe_kill" => f("session"),
        "vibe_wait" => Some(args["sessions"].as_array().filter(|l| !l.is_empty()).map_or("the workers".into(), |l| l.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))),
        "ask" => f("html").map(|h| {
            let mut tag = false;
            let bare: String = h.chars().map(|c| { let was = tag; tag = c == '<' || tag && c != '>'; if tag || was { ' ' } else { c } }).collect();
            bare.split_whitespace().collect::<Vec<_>>().join(" ")
        }),
        "todo" => Some(all(vec![f("op"), f("task")], " ")),
        _ => ["path", "query", "url", "note", "question", "i"].into_iter().find_map(f),
    };
    some.unwrap_or_default()
}
fn diffs(d: &Value) -> Vec<(&str, &str)> {
    let list: Vec<&Value> = d["perFileResults"].as_array().map_or_else(|| vec![d], |l| l.iter().collect());
    list.into_iter().filter_map(|x| Some((x["path"].as_str().unwrap_or_default(), x["diff"].as_str().filter(|t| !t.is_empty())?))).collect()
}
fn count(n: &Value, one: &str, many: &str) -> String {
    n.as_i64().map_or(String::new(), |n| format!("{n} {}", if n == 1 { one } else { many }))
}

const QUIET: [&str; 12] = ["vibe_wait", "vibe_kill", "vibe_list", "read", "grep", "glob", "find", "ast_grep", "lsp", "wait", "web_search", "todo_read"];
/// Adds up what a tool took, as omp or the clock measured it.
pub fn took(run: Option<&ToolRun>) -> f64 {
    run.map_or(0.0, |r| r.result["details"]["wallTimeMs"].as_f64().unwrap_or_else(|| r.started.zip(r.ended).map_or(0.0, |(a, b)| b - a)))
}
/// What stands where a failed todo update is named.
pub const UNCHANGED: &str = "list not changed";
/// A todo call that did not go through: the model's slip, mostly put right by its next call, so it is told quietly.
pub fn missed(name: &str, run: Option<&ToolRun>) -> bool {
    name == "todo" && run.is_some_and(|r| r.state == Step::Error)
}
pub fn failed(name: &str, run: Option<&ToolRun>) -> bool {
    !missed(name, run) && run.is_some_and(|r| r.state == Step::Error || r.result["details"]["exitCode"].as_i64().is_some_and(|c| c != 0))
}
pub struct Call<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub args: &'a Value,
    pub raw: &'a str,
    pub run: Option<&'a ToolRun>,
    /// omp is working on this message right now.
    pub live: bool,
    pub agents: Vec<&'a Value>,
}
impl<'a> Call<'a> {
    pub fn of(b: &'a Block, tools: &'a std::collections::HashMap<String, ToolRun>, agents: &'a convo::Named, live: bool) -> Option<Self> {
        let Block::Tool { id, name, args, raw } = b else { return None };
        let mut own: Vec<&Value> = if name == "task" { agents.values().filter(|a| a["parentToolCallId"] == id.as_str()).collect() } else { vec![] };
        own.sort_by_key(|a| a["index"].as_i64());
        Some(Self { id, name, args, raw, run: tools.get(id), live, agents: own })
    }
}
/// Whether a tool works on one file, so its line can be taken for a path.
pub fn on_file(name: &str) -> bool {
    matches!(name, "read" | "write" | "edit" | "ast_edit")
}
/// The start of a row: what kind of work it was, in dots and in a word. Gives back where the rest begins.
pub fn head(ui: &Ui, kit: &mut Kit, r: Rect, name: &str, word: &str, going: bool, failed: bool, lit: bool) -> f32 {
    let look = kit.look;
    let beat = going.then(|| kit.beat());
    art::work(ui.painter(), pos2(r.min.x + 22.5, r.center().y), if failed { "failed" } else { name }, if going { look.accent } else if failed { look.bad } else { look.ink2 }, beat);
    let end = ui.painter().text(pos2(r.min.x + 40.0, r.center().y), Align2::LEFT_CENTER, word, sans(14.0), if lit { look.fg } else { look.ink2 }).max.x;
    (r.min.x + 108.0).max(end + 10.0)
}
/// How a step stands: on its own, as one row of an opened line, or as all that line holds. Then the line is its head.
#[derive(Clone, Copy, PartialEq)]
pub enum Row {
    Own,
    Among,
    Only,
}
/// What a line of steps says a call was about.
pub fn short(name: &str, line: &str) -> String {
    if on_file(name) { crate::desk::name_of(line).to_string() } else { line.lines().next().unwrap_or_default().split("  in  ").next().unwrap_or_default().trim().to_string() }
}
/// One tool call. Among others it is shut until you ask for it, unless it failed.
pub fn tool(ui: &mut Ui, kit: &mut Kit, c: Call, mode: &str, row: Row, w: f32, place: Where) {
    let look = kit.look;
    // A call with no result is still going only if omp is; otherwise it was cut off.
    let state = c.run.map(|r| r.state);
    let going = matches!(state, Some(Step::Running | Step::Waiting)) || state.is_none() && c.live;
    let stopped = state.is_none() && !c.live;
    let (missed, failed) = (missed(c.name, c.run), failed(c.name, c.run));
    let none = Value::Null;
    let d = c.run.map_or(&none, |r| &r.result["details"]);
    let quiet = QUIET.contains(&c.name) || c.name == "task" && c.agents.is_empty() && !going;
    let key = turn_key(c.id);
    let open = kit.is_open(&key, failed || mode == "open" || mode == "preview" && !quiet && row == Row::Own);
    let only = row == Row::Only;
    if only {
        // It stays open when more steps join it.
        kit.kept.open.insert(key.clone(), true);
    }
    let open = open || only;
    let line = summary(c.name, c.args, c.raw);
    let ms = took(c.run);
    if c.name == "bash" && row == Row::Own {
        let text = c.run.map_or(String::new(), |r| convo::plain(&r.result["content"]));
        return command(ui, kit, Command { id: c.id, line: &line, text, going, stopped, behind: d["async"]["jobId"].is_string(), failed, code: d["exitCode"].as_i64(), ms, mine: false, open }, w, place);
    }
    let top = ui.cursor().min;
    let what = if missed { UNCHANGED } else { d["spawned"]["id"].as_str().unwrap_or(&line) };
    // What the line above says already is not said again.
    let named = only && (c.name == "bash" || missed || what == short(c.name, &line));
    let (_, r) = ui.allocate_space(vec2(w, if named { 0.0 } else { 36.0 }));
    let y = r.center().y;
    let hit = (!only).then(|| press(ui, r.with_min_x(r.min.x + 34.0), c.id, &line));
    let lit = hit.as_ref().is_some_and(|h| h.hovered());
    let x = if only { r.min.x + 40.0 } else { head(ui, kit, r, c.name, &title(c.name, going), going, failed, lit || open) };
    let mut badge: Vec<(String, Color32)> = match c.name {
        "grep" => vec![(count(&d["matchCount"], "match", "matches"), look.ink3)],
        "glob" => vec![(count(&d["fileCount"], "file", "files"), look.ink3)],
        "read" => vec![(count(&d["totalLines"], "line", "lines"), look.ink3)],
        "web_search" => vec![(d["response"]["sources"].as_array().map_or(String::new(), |l| count(&l.len().into(), "source", "sources")), look.ink3)],
        "edit" | "ast_edit" if !diffs(d).is_empty() => {
            let n = |s: char| diffs(d).iter().flat_map(|x| x.1.lines()).filter(|l| l.starts_with(s)).count();
            vec![(format!("+{}", n('+')), look.token("toolDiffAdded")), (format!("−{}", n('-')), look.token("toolDiffRemoved"))]
        }
        "bash" => vec![(d["exitCode"].as_i64().filter(|n| *n != 0).map_or(String::new(), |n| format!("exit {n}")), look.bad)],
        _ => vec![],
    };
    if ms > 1000.0 {
        badge.push((duration(ms), look.ink3));
    }
    if stopped {
        badge.push(("stopped".into(), look.ink3));
    }
    badge.retain(|b| !b.0.is_empty());
    let badge_w: f32 = badge.iter().map(|b| wide(ui.painter(), &b.0, sans(12.25)) + 6.0).sum();
    // Its end stands at the right, clear of the arrow.
    let shown = hit.as_ref().filter(|h| h.hovered() || h.has_focus() || open);
    let from = r.max.x - badge_w - if shown.is_some() { 18.0 } else { 0.0 };
    if !named {
        cut(ui.painter(), pos2(x, y), what, if missed { sans(14.0) } else { mono(13.0) }, if missed { look.ink3 } else if lit || open && !only { look.fg } else { look.ink2 }, from - x - 10.0);
        let mut x = from + 6.0;
        for (t, color) in badge {
            x = ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, t, sans(12.25), color).max.x + 6.0;
        }
    }
    if let Some(hit) = shown {
        arrow(ui, pos2(r.max.x - 6.0, y), open, hit.id, look.ink3);
    }
    if hit.is_some_and(|h| h.clicked()) {
        kit.turn(&key, !open);
    }
    if open && c.name == "bash" {
        // The row has room for one line of it.
        if line.contains('\n') || wide(ui.painter(), &line, mono(13.0)) > w - 200.0 {
            code(ui, kit, md::colour(&line, "bash", look, 12.6, 20.2, look.ink2), 40.0, w - 40.0, false, 240.0, place);
        }
        ui.add_space(8.0);
        let text = EXIT.replace(&strip(&c.run.map_or(String::new(), |r| convo::plain(&r.result["content"]))), "").trim_end().to_string();
        readout(ui, kit, c.id, &text, going, failed, &[], w, place);
        ui.add_space(12.0);
    } else if open {
        body(ui, kit, &c, d, &line, failed, w, place);
        ui.add_space(12.0);
    }
    if let Some(at) = kit.asked(ui, Rect::from_min_max(top, pos2(top.x + w, ui.cursor().min.y))) {
        let mut list = if on_file(c.name) { crate::spot::path_in(&line).map_or(vec![], |s| offers(place, s)) } else { vec![] };
        let text = c.run.map_or(String::new(), |r| strip(&convo::plain(&r.result["content"])));
        let from = list.len();
        if !text.trim().is_empty() {
            list.push(copying("Copy output", text));
        }
        if !only {
            list.push(folding(key, open, "details"));
        }
        if let Some(first) = list.get_mut(from) {
            first.apart = from > 0;
        }
        kit.talk_menu(ui, at, place.view, list);
    }
}

/// Long output folds to its first lines, or its last where the end matters.
#[allow(clippy::too_many_arguments)]
fn output(ui: &mut Ui, kit: &mut Kit, id: &str, text: &str, lang: &str, tail: bool, color: Color32, w: f32, place: Where) {
    const MAX: usize = 14;
    let text = strip(text);
    let text = text.trim_end();
    if text.trim().is_empty() {
        return;
    }
    let look = kit.look;
    let lines: Vec<&str> = text.split('\n').collect();
    let key = format!("out {id}");
    let all = kit.is_open(&key, false);
    let long = lines.len() > MAX + 2;
    let shown = if all || !long { text.to_string() } else if tail { lines[lines.len() - MAX..].join("\n") } else { lines[..MAX].join("\n") };
    code(ui, kit, md::colour(&shown, lang, look, 12.6, 20.2, color), 40.0, w - 40.0, false, 460.0, place);
    if long {
        let (_, r) = ui.allocate_space(vec2(w, 32.0));
        if link(ui, kit, pos2(r.min.x + 40.0, r.center().y), &if all { "Show less".into() } else { format!("Show all {} lines", lines.len()) }, look.ink3).clicked() {
            kit.turn(&key, !all);
        }
    }
}
fn language(path: &str) -> &str {
    path.split(['?', '#', ':']).find(|p| p.contains('.')).unwrap_or(path).rsplit('.').next().unwrap_or_default()
}
pub fn note_ink(look: &Look) -> md::Ink {
    md::Ink { text: look.ink2, size: 14.0, line: 21.0, face: "" }
}

#[allow(clippy::too_many_arguments)]
fn body(ui: &mut Ui, kit: &mut Kit, c: &Call, d: &Value, line: &str, failed: bool, w: f32, place: Where) {
    let look = kit.look;
    let text = c.run.map_or(String::new(), |r| convo::plain(&r.result["content"]));
    let field = |k: &str| arg(c.args, c.raw, k).unwrap_or_default();
    let files = diffs(d);
    match c.name {
        // What it tried, then omp's words. Whole and wrapped: both can be long.
        _ if missed(c.name, c.run) => {
            for t in [line, strip(&text).trim_end()] {
                let set = words(ui, kit, say(t, mono(12.6), 20.2, look.ink2, w - 40.0), 40.0);
                names(ui, kit, &set, place);
                ui.add_space(8.0);
            }
        }
        _ if failed => output(ui, kit, c.id, &text, "", false, look.bad, w, place),
        _ if !files.is_empty() => {
            for (i, (path, diff)) in files.iter().enumerate() {
                if files.len() > 1 {
                    ui.add_space(6.0);
                    let set = words(ui, kit, say(path, mono(12.6), 20.0, look.ink2, w - 40.0), 40.0);
                    names(ui, kit, &set, place);
                }
                self::diff(ui, kit, &format!("{} {i}", c.id), diff, language(if path.is_empty() { line } else { path }), 40.0, w - 40.0, place);
            }
        }
        "write" if !field("content").is_empty() => output(ui, kit, c.id, &field("content"), language(line), c.run.is_none(), look.ink2, w, place),
        "todo" if d["phases"].is_array() => todos(ui, look, d["phases"].as_array().expect("checked"), 40.0, w),
        "eval" => {
            output(ui, kit, &format!("{} in", c.id), &field("code"), if c.args["language"] == "py" { "python" } else { "javascript" }, false, look.fg, w, place);
            ui.add_space(8.0);
            output(ui, kit, c.id, &text, "", true, look.ink2, w, place);
        }
        "web_search" if d["response"]["sources"].as_array().is_some_and(|l| !l.is_empty()) => {
            let list: Vec<String> = d["response"]["sources"].as_array().into_iter().flatten().map(|s| format!("- [{}]({})", s["title"].as_str().unwrap_or(s["url"].as_str().unwrap_or_default()).replace(['[', ']'], ""), s["url"].as_str().unwrap_or_default())).collect();
            reply(ui, kit, &list.join("\n"), 40.0, w - 40.0, note_ink(look), place);
        }
        "task" if !c.agents.is_empty() => crew(ui, kit, &c.agents, 40.0, w),
        "ask" if text.contains('{') && serde_json::from_str::<Value>(&text[text.find('{').expect("checked")..]).is_ok_and(|v| v.is_object()) => {
            let all: Value = serde_json::from_str(&text[text.find('{').expect("checked")..]).expect("checked");
            let side = keys(ui, all.as_object().expect("checked").keys(), sans(14.0));
            for (k, v) in all.as_object().expect("checked") {
                let v = match v {
                    Value::Bool(b) => if *b { "Yes" } else { "No" }.into(),
                    Value::Array(l) => l.iter().map(|x| x.as_str().map_or_else(|| x.to_string(), String::from)).collect::<Vec<_>>().join(", "),
                    Value::String(s) => s.clone(),
                    v => v.to_string(),
                };
                pair(ui, kit, &k.replace(['_', '-'], " "), if v.is_empty() { "None" } else { &v }, sans(14.0), side, w);
            }
        }
        "vibe_spawn" | "vibe_send" => reply(ui, kit, &if field("prompt").is_empty() { field("message") } else { field("prompt") }, 40.0, w - 40.0, note_ink(look), place),
        "advise" => reply(ui, kit, &field("note"), 40.0, w - 40.0, note_ink(look), place),
        _ => {
            // A tool without a name of its own shows what it was given.
            if !matches!(c.name, "read" | "goal" | "github") && title(c.name, false).to_lowercase() == c.name.strip_prefix("mcp__").unwrap_or(c.name).replace("__", " ").replace('_', " ").to_lowercase() {
                let side = keys(ui, c.args.as_object().into_iter().flatten().map(|x| x.0), mono(12.6));
                for (k, v) in c.args.as_object().into_iter().flatten().filter(|(k, _)| *k != "i") {
                    pair(ui, kit, k, &v.as_str().map_or_else(|| v.to_string(), String::from), mono(12.6), side, w);
                }
                ui.add_space(4.0);
            }
            output(ui, kit, c.id, &text, if c.name == "read" { language(line) } else { "" }, false, look.ink2, w, place);
        }
    }
    if let Some(r) = c.run {
        for b in convo::to_blocks(&r.result["content"]) {
            if let Block::Image { data, mime } = b {
                crate::chat::picture(ui, kit, &data, &mime, 40.0, w - 40.0);
            }
        }
    }
}
/// How wide the column of names is.
fn keys<'a>(ui: &Ui, all: impl Iterator<Item = &'a String>, font: FontId) -> f32 {
    all.map(|k| wide(ui.painter(), k, font.clone())).fold(0.0, f32::max).min(140.0) + 16.0
}
fn pair(ui: &mut Ui, kit: &Kit, name: &str, value: &str, font: FontId, side: f32, w: f32) {
    let y = ui.cursor().min + vec2(40.0, 10.0);
    cut(ui.painter(), y, name, font.clone(), kit.look.ink3, 140.0);
    let end = value.char_indices().nth(1200).map_or(value.len(), |c| c.0);
    words(ui, kit, say(&value[..end], font, 20.0, kit.look.fg, w - 40.0 - side), 40.0 + side);
    ui.add_space(4.0);
}

/// omp's `±line|text` changes and Git's unified ones.
#[allow(clippy::too_many_arguments)]
pub fn diff(ui: &mut Ui, kit: &mut Kit, id: &str, text: &str, lang: &str, left: f32, w: f32, place: Where) {
    let look = kit.look;
    let rows = changes(text);
    let key = format!("diff {id}");
    let shown = if kit.is_open(&key, false) { rows.len() } else { rows.len().min(400) };
    const LINE: f32 = 20.8;
    let tall = (shown as f32 * LINE).min(460.0);
    let (_, r) = ui.allocate_space(vec2(left + w, tall));
    if !ui.is_rect_visible(r) {
        return;
    }
    let area = Rect::from_min_size(r.min + vec2(left, 0.0), vec2(w, tall));
    let mut inner = ui.new_child(UiBuilder::new().id_salt(("diff", id)).max_rect(area));
    inner.spacing_mut().item_spacing.y = 0.0;
    let longest = rows.iter().map(|r| r.2.chars().count()).max().unwrap_or_default() as f32 * wide(ui.painter(), "0", mono(12.6)) + 90.0;
    ScrollArea::both().id_salt(("diff", id)).auto_shrink(false).max_height(tall).show_rows(&mut inner, LINE, shown, |ui, range| {
        ui.set_min_width(longest.max(w));
        for (sign, n, text) in &rows[range] {
            let (_, row) = ui.allocate_space(vec2(longest.max(w), LINE));
            let color = match sign { '+' => Some(look.token("toolDiffAdded")), '-' => Some(look.token("toolDiffRemoved")), _ => None };
            if let Some(c) = color {
                ui.painter().rect_filled(row, 0.0, c.gamma_multiply(0.11));
            }
            let y = row.center().y;
            ui.painter().text(pos2(row.min.x + 46.0, y), Align2::RIGHT_CENTER, n, mono(12.6), look.ink3);
            ui.painter().text(pos2(row.min.x + 58.0, y), Align2::CENTER_CENTER, if *sign == '@' { '⋯' } else { *sign }, mono(12.6), color.unwrap_or(look.ink3));
            let mut cell = ui.new_child(UiBuilder::new().id_salt(row.min.y as i32).max_rect(row.with_min_x(row.min.x + 70.0)));
            let set = words(&mut cell, kit, md::colour(text, lang, look, 12.6, LINE, if *sign == '@' { look.ink3 } else { look.fg }), 0.0);
            names(&cell, kit, &set, place);
        }
    });
    if shown < rows.len() {
        let (_, r) = ui.allocate_space(vec2(w, 32.0));
        if link(ui, kit, pos2(r.min.x + left, r.center().y), &format!("Show all {} lines", rows.len()), look.ink3).clicked() {
            kit.turn(&key, true);
        }
    }
}
fn changes(text: &str) -> Vec<(char, String, String)> {
    let (mut a, mut b) = (0u32, 0u32);
    let next = |n: &mut u32| if *n > 0 { *n += 1; (*n - 1).to_string() } else { String::new() };
    let mut out = vec![];
    for l in text.strip_suffix('\n').unwrap_or(text).split('\n') {
        let sign = l.chars().next().unwrap_or(' ');
        if matches!(sign, '+' | '-' | ' ')
            && let Some((n, rest)) = l.get(1..).and_then(|r| r.split_once('|'))
            && !n.trim().is_empty()
            && n.trim().bytes().all(|c| c.is_ascii_digit())
        {
            out.push((sign, n.trim().into(), rest.into()));
        } else if let Some(h) = l.strip_prefix("@@ -") {
            let first = |t: &str| t.split([',', ' ']).next().and_then(|n| n.parse().ok()).unwrap_or(0);
            a = first(h);
            b = h.split_once(" +").map_or(0, |x| first(x.1));
            out.push(('@', String::new(), h.split_once("@@").map_or("", |x| x.1).trim().into()));
        } else if ["diff ", "index ", "--- ", "+++ ", "new file", "deleted file", "similarity", "rename ", "old mode", "new mode", "\\ No"].iter().any(|s| l.starts_with(s)) {
        } else if sign == '+' {
            out.push(('+', next(&mut b), l[1..].into()));
        } else if sign == '-' {
            out.push(('-', next(&mut a), l[1..].into()));
        } else {
            a += 1;
            out.push((' ', next(&mut b), l.strip_prefix(' ').unwrap_or(l).into()));
        }
    }
    out
}

pub fn todos(ui: &mut Ui, look: &Look, phases: &[Value], left: f32, w: f32) {
    for (n, phase) in phases.iter().enumerate() {
        let name = phase["name"].as_str().unwrap_or_default();
        if n > 0 {
            ui.add_space(20.0);
        }
        if phases.len() > 1 || !matches!(name.to_lowercase().trim_end_matches('s'), "todo" | "task" | "default") {
            let (_, r) = ui.allocate_space(vec2(w, 22.0));
            cut(ui.painter(), pos2(r.min.x + left, r.center().y), name, sans(14.0), look.ink3, w - left);
        }
        for t in phase["tasks"].as_array().into_iter().flatten() {
            let (dot, size, color, font) = match t["status"].as_str().unwrap_or_default() {
                "in_progress" => (look.accent, 5.2, look.fg, mid(14.0)),
                "completed" => (look.token("success"), 4.5, look.ink3, sans(14.0)),
                "abandoned" => (look.ink3, 2.5, look.ink3, sans(14.0)),
                _ => (look.ink3, 2.5, look.ink2, sans(14.0)),
            };
            let g = ui.painter().layout_job(say(t["content"].as_str().unwrap_or_default(), font, 21.0, color, w - left - 21.0));
            let (_, r) = ui.allocate_space(vec2(w, g.size().y + 11.0));
            ui.painter().circle_filled(pos2(r.min.x + left + 4.5, r.min.y + 16.0), size, dot);
            let at = pos2(r.min.x + left + 21.0, r.min.y + 5.5);
            if t["status"] == "abandoned" {
                ui.painter().hline(at.x..=at.x + g.size().x, at.y + 11.0, Stroke::new(1.0, color));
            }
            ui.painter().galley(at, g, color);
        }
    }
}

pub fn running(a: &Value) -> bool {
    matches!(a["status"].as_str(), Some("pending" | "running" | "started"))
}
/// One row to each agent. Its dots count the steps it has taken; omp does not say how many are left.
pub fn crew(ui: &mut Ui, kit: &mut Kit, list: &[&Value], left: f32, w: f32) {
    let look = kit.look;
    for a in list {
        let live = running(a);
        let (_, r) = ui.allocate_space(vec2(w, 42.0));
        let id = a["id"].as_str().unwrap_or_default();
        let status = a["status"].as_str().unwrap_or_default();
        let hit = press(ui, r.with_min_x(r.min.x + left), ("crew", id), id);
        let bad = status.contains("fail") || status.contains("abort");
        let t = live.then(|| kit.beat());
        art::island(ui.painter(), pos2(r.min.x + left + 12.0, r.center().y), 24.0, id, if live { look.accent } else if bad { look.bad } else { look.ink2 }, t);
        let name = a["description"].as_str().filter(|d| !d.is_empty()).unwrap_or(id);
        let x = cut(ui.painter(), pos2(r.min.x + left + 36.0, r.center().y), name, mid(14.0), if hit.hovered() { look.accent_text } else { look.fg }, w * 0.4).max.x;
        let g = &a["progress"];
        let does = if live { ["currentToolIntent", "lastIntent", "currentTool"].iter().find_map(|k| g[k].as_str().filter(|t| !t.is_empty())).unwrap_or("Starting") } else if status == "completed" { "Finished" } else { status };
        cut(ui.painter(), pos2(x + 12.0, r.center().y), does, sans(12.25), look.ink3, r.max.x - x - 130.0);
        let k = if live { g["toolCount"].as_f64().unwrap_or_default().min(12.0) as f32 / 12.0 } else { 1.0 };
        dots(ui.painter(), pos2(r.max.x - 96.0, r.center().y), 96.0, k, if status == "completed" { look.token("success") } else { look.accent }, look.hair);
        if hit.clicked() {
            kit.kept.panel = Some("agents");
            kit.kept.agent = id.into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn a_line_names_a_step_shortly() {
        assert_eq!(short("read", "C:\\web\\src\\login.ts"), "login.ts");
        assert_eq!(short("grep", "next=  in  src"), "next=");
        assert_eq!(short("bash", "npm test\nnpm run build"), "npm test");
    }
    #[test]
    fn the_shells_last_word_is_left_out() {
        let read = |t: &str| EXIT.replace(t, "").to_string();
        assert_eq!(read("two failed\n\n\n[ended by exit/errexit]\n\n[exit code 1]"), "two failed");
        assert_eq!(read("48 passed\n\n\n[took 6.10s]"), "48 passed");
        assert_eq!(read("Command exited with code 2"), "");
        assert_eq!(read("[took 2s]\nthen more"), "[took 2s]\nthen more");
    }
    #[test]
    fn reads_calls_that_are_still_coming_in() {
        let raw = r#"{"path":"a\\b.ts","content":"one\n\"two"#;
        assert_eq!(arg(&Value::Null, raw, "path").unwrap(), "a\\b.ts");
        assert_eq!(partial(raw, "content").unwrap(), "one\n\"two");
        assert_eq!(summary("grep", &json!({ "pattern": "x", "path": "src" }), ""), "x  in  src");
        assert_eq!(summary("edit", &json!({ "input": "[src/a.ts#1]\n+x" }), ""), "src/a.ts");
        assert_eq!(summary("ask", &json!({ "html": "<p>Which <b>one</b>?</p>" }), ""), "Which one ?");
    }
    #[test]
    fn numbers_the_lines_of_a_change() {
        let own = changes("+12|new\n- 3|old\n  4|same");
        assert_eq!(own.iter().map(|r| (r.0, r.1.as_str())).collect::<Vec<_>>(), [('+', "12"), ('-', "3"), (' ', "4")]);
        let git = changes("diff --git a b\n--- a\n+++ b\n@@ -5,2 +7,3 @@ fn x\n same\n-old\n+new\n+more\n");
        assert_eq!(git.iter().map(|r| (r.0, r.1.as_str(), r.2.as_str())).collect::<Vec<_>>(), [('@', "", "fn x"), (' ', "7", "same"), ('-', "6", "old"), ('+', "8", "new"), ('+', "9", "more")]);
    }
    #[test]
    fn knows_a_missing_program() {
        assert!(lost("wmic", "bash: line 1: wmic: command not found") && lost("jq", "sh: 1: jq: not found") && !lost("q", "sh: jq: not found"));
        assert!(number("12") && number("1,204.5 MB") && !number("MB") && !number("a1"));
    }
}
