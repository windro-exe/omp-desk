//! Controls to set something with, and pictures drawn in halftone dots.
use crate::{art, composer::switch, pen::*, theme::Look};
use eframe::egui::*;
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock, sync::Mutex};

// ---- dots ----

const FINE: usize = 4;
static LOGOS: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
    let all: Value = serde_json::from_str(include_str!("../../src/logos.json")).expect("our own file");
    let mut l: Vec<(String, String)> = all.as_object().expect("by provider").iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().into())).collect();
    // `kimi-code-global` carries the logo of `kimi`; the longest name that fits wins.
    l.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
    l
});
/// How full each of the n × n dots is. `line` draws the lines with that width, otherwise what they enclose is filled.
fn sample(shapes: &[(Vec<Vec<Pos2>>, bool)], n: usize, line: Option<f32>) -> Vec<f32> {
    let fine = n * FINE;
    let mut out = vec![0.0; n * n];
    for i in 0..fine * fine {
        let q = pos2((i % fine) as f32 + 0.5, (i / fine) as f32 + 0.5) * (24.0 / fine as f32);
        let inside = shapes.iter().any(|(lines, odd)| match line {
            Some(w) => lines.iter().any(|l| l.windows(2).any(|s| {
                let (d, e) = (s[1] - s[0], q - s[0]);
                let k = if d.length_sq() > 0.0 { (e.dot(d) / d.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
                (e - d * k).length_sq() <= w * w / 4.0
            })),
            None => {
                let mut turns = 0;
                for l in lines {
                    for (a, b) in l.iter().zip(l.iter().cycle().skip(1)) {
                        if (a.y <= q.y) != (b.y <= q.y) && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x) {
                            turns += if *odd || a.y < b.y { 1 } else { -1 };
                        }
                    }
                }
                if *odd { turns % 2 != 0 } else { turns != 0 }
            }
        });
        if inside {
            out[(i / fine) / FINE * n + (i % fine) / FINE] += 1.0 / (FINE * FINE) as f32;
        }
    }
    out
}
static DRAWN: LazyLock<Mutex<HashMap<String, std::sync::Arc<Vec<f32>>>>> = LazyLock::new(Default::default);
fn drawn(key: String, n: usize, make: impl FnOnce() -> Vec<f32>) -> std::sync::Arc<Vec<f32>> {
    DRAWN.lock().unwrap().entry(format!("{key} {n}")).or_insert_with(|| std::sync::Arc::new(make())).clone()
}
fn logo_ink(id: &str, n: usize) -> std::sync::Arc<Vec<f32>> {
    let own = LOGOS.iter().find(|(k, _)| id == k || id.strip_prefix(k.as_str()).is_some_and(|r| r.starts_with('-')));
    let key = own.map_or_else(|| format!("={}", id.chars().next().unwrap_or('.')), |l| l.0.clone());
    drawn(key, n, || match own {
        Some((_, svg)) => {
            let shapes: Vec<_> = svg.split("<path").skip(1).filter_map(|p| {
                let d = p.split_once(" d=\"")?.1.split('"').next()?;
                Some((art::trace(d, 0.05), p.contains("evenodd")))
            }).collect();
            sample(&shapes, n, None)
        }
        None => sample(&[(art::letter(id.chars().next().unwrap_or('.')), false)], n, Some(3.6)),
    })
}
/// The dots grow in from the middle, part under the pointer and close again.
fn put(ui: &Ui, kit: &mut Kit, r: Rect, ink: &[f32], n: usize, color: Color32, id: Id) {
    let born = ui.data_mut(|d| *d.get_temp_mut_or(id, kit.now));
    let grown = if kit.moving { ((kit.now - born) as f32 / 0.47).min(1.0) } else { 1.0 };
    let mouse = ui.input(|i| i.pointer.hover_pos()).filter(|q| r.expand(24.0).contains(*q) && ui.clip_rect().contains(*q));
    let near = ui.ctx().animate_bool_with_time(id.with("near"), mouse.is_some(), if kit.moving { 0.25 } else { 0.0 });
    let last = ui.data_mut(|d| {
        if let Some(q) = mouse {
            d.insert_temp(id.with("at"), q);
        }
        d.get_temp::<Pos2>(id.with("at"))
    });
    kit.alive |= grown < 1.0;
    let (cell, half) = (r.width() / n as f32, n as f32 / 2.0);
    let mut shapes = Vec::with_capacity(n * n / 2);
    for (i, a) in ink.iter().enumerate().filter(|x| *x.1 > 0.12) {
        let mut q = pos2((i % n) as f32 + 0.5, (i / n) as f32 + 0.5);
        let late = q.distance(pos2(half, half)) / n as f32;
        let mut size = (0.2 + a * 0.3) * (1.0 - (1.0 - (grown * 1.7 - late).clamp(0.0, 1.0)).powi(3));
        if let Some(m) = last.filter(|_| near > 0.01) {
            let d = q - ((m - r.min) / cell).to_pos2();
            let push = (1.0 - d.length() / (n as f32 / 3.0)).max(0.0) * near;
            q += d.normalized() * push * 1.6;
            size *= 1.0 + push * 0.5;
        }
        shapes.push(Shape::circle_filled(r.min + q.to_vec2() * cell, size * cell, color));
    }
    ui.painter().extend(shapes);
}
pub fn logo(ui: &Ui, kit: &mut Kit, id: &str, mid: Pos2, size: f32, color: Color32) {
    let n = if size < 50.0 { 17 } else { 23 };
    let r = Rect::from_center_size(mid, Vec2::splat(size));
    if ui.is_rect_visible(r) {
        put(ui, kit, r, &logo_ink(id, n), n, color, ui.scope_id().with(("logo", id, size as i32)));
    }
}
pub fn dot_icon(ui: &Ui, kit: &mut Kit, name: &str, mid: Pos2, size: f32, color: Color32) {
    let ink = drawn(format!("icon {name}"), 19, || sample(&[(art::outline(name), false)], 19, Some(2.0)));
    put(ui, kit, Rect::from_center_size(mid, Vec2::splat(size)), &ink, 19, color, ui.scope_id().with(("dot icon", name)));
}
/// From one point to several: dotted curves with a wave of light running along them.
pub fn wires(p: &Painter, kit: &mut Kit, r: Rect, to: usize) {
    let t = kit.beat();
    let k = r.width() / 320.0;
    let ends: Vec<(f32, f32)> = if to > 1 { (0..to).map(|i| ((i as f32 + 0.5) / to as f32 * 320.0, 0.0)).collect() } else { vec![(160.0, -26.0), (160.0, 26.0)] };
    let pull = if to > 1 { (0.62, 0.4) } else { (0.16, 0.84) };
    for (line, (x, bow)) in ends.into_iter().enumerate() {
        let from = 160.0 + (x - 160.0) * 0.16 + bow / 5.0;
        let (mut was, mut n) = (pos2(-99.0, -99.0), 0);
        for i in 0..=200 {
            let t1 = i as f32 / 200.0;
            let u = 1.0 - t1;
            let at = pos2(u.powi(3) * from + 3.0 * u * u * t1 * (from + bow) + 3.0 * u * t1 * t1 * (x + bow) + t1.powi(3) * (x + bow / 5.0), 3.0 + 58.0 * (3.0 * u * u * t1 * pull.0 + 3.0 * u * t1 * t1 * pull.1 + t1.powi(3)));
            if at.distance(was) < 6.6 {
                continue;
            }
            was = at;
            let c = (t - n as f32 * 0.09 - line as f32 * 0.42).rem_euclid(2.6) / 2.6;
            let lit = if t > 0.0 { (1.0 - (c - 0.12).abs() / 0.12).max(if c > 0.12 { 1.0 - (c - 0.12) / 0.22 } else { 0.0 }).clamp(0.0, 1.0) } else { 0.0 };
            p.circle_filled(r.min + at.to_vec2() * k, 1.5 * k * (1.0 + 0.7 * lit), crate::theme::blend(kit.look.ink3, kit.look.accent, lit));
            n += 1;
        }
    }
}

// ---- controls; each is told where its right end is, in the middle of its height ----

pub fn pick_width(p: &Painter, names: &[&str]) -> f32 {
    names.iter().map(|n| wide(p, n, mid(14.0)) + 22.4).sum::<f32>() + 4.0
}
/// Every answer in sight, with one plate that slides to the chosen one.
pub fn pick(ui: &Ui, kit: &mut Kit, right: Pos2, label: &str, names: &[&str], now: Option<usize>) -> Option<usize> {
    let look = kit.look;
    let w = pick_width(ui.painter(), names);
    let r = Rect::from_min_size(right - vec2(w, 18.0), vec2(w, 36.0));
    ui.painter().rect_filled(r, 11.0, look.wash);
    let id = ui.scope_id().with(("choice", label));
    let mut x = r.min.x + 2.0;
    let mut spots = vec![];
    for n in names {
        let c = Rect::from_min_size(pos2(x, r.min.y + 2.0), vec2(wide(ui.painter(), n, mid(14.0)) + 22.4, 32.0));
        x = c.max.x;
        spots.push(c);
    }
    if let Some(c) = now.map(|n| spots[n]) {
        let t = if kit.moving { 0.22 } else { 0.0 };
        let from = ui.ctx().animate_value_with_time(id.with("x"), c.min.x - r.min.x, t);
        let wide = ui.ctx().animate_value_with_time(id.with("w"), c.width(), t);
        let plate = Rect::from_min_size(pos2(r.min.x + from, c.min.y), vec2(wide, 32.0));
        ui.painter().add(epaint::Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(51) }.as_shape(plate, 9.0));
        ui.painter().rect_filled(plate, 9.0, look.lift2);
    }
    let mut done = None;
    for (i, (n, c)) in names.iter().zip(&spots).enumerate() {
        let hit = press(ui, *c, (label, i), n);
        hit.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, now == Some(i), *n));
        ui.painter().text(c.center(), Align2::CENTER_CENTER, n, mid(14.0), if now == Some(i) || hit.hovered() { look.fg } else { look.ink2 });
        if hit.clicked() && now != Some(i) {
            done = Some(i);
        }
    }
    done
}
/// Says what is chosen and opens the list.
/// A small lamp of dots that swell and turn when it is on, and its name.
pub fn lamp(ui: &Ui, kit: &Kit, r: Rect, res: &Response, name: &str, on: bool) {
    let (look, p, y) = (kit.look, ui.painter(), r.center().y);
    let k = ui.ctx().animate_bool_with_time(res.id.with("lit"), on, if kit.moving { 0.3 } else { 0.0 });
    for i in 0..9 {
        let at = emath::Rot2::from_angle(k * std::f32::consts::FRAC_PI_4) * vec2((i % 3) as f32 - 1.0, (i / 3) as f32 - 1.0) * 5.0;
        p.circle_filled(pos2(r.min.x + 17.0, y) + at, 0.95 + k * 1.3 + if res.hovered() { 0.4 } else { 0.0 }, if on { look.accent } else { look.ink3 });
    }
    p.text(pos2(r.min.x + 32.0, y), Align2::LEFT_CENTER, name, mid(14.0), if on || res.hovered() { look.fg } else { look.ink3 });
}
pub fn drop_down(ui: &Ui, kit: &Kit, right: Pos2, id: &str, text: &str, icon: &str, most: f32) -> Response {
    let look = kit.look;
    let w = (wide(ui.painter(), text, mid(14.0)) + 48.0).min(most);
    let r = Rect::from_min_size(right - vec2(w, 18.0), vec2(w, 36.0));
    let hit = press(ui, r, ("drop", id), text);
    ui.painter().rect_filled(r, 11.0, if hit.hovered() { look.glow } else { look.wash });
    cut(ui.painter(), pos2(r.min.x + 14.0, r.center().y), text, mid(14.0), look.fg, w - 46.0);
    art::icon(ui.painter(), icon, pos2(r.max.x - 18.0, r.center().y), 14.0, look.ink3);
    hit
}
/// The list of a drop-down, under it, the chosen one marked.
pub fn list(kit: &mut Kit, under: Rect, choices: Vec<(String, bool, Later)>) {
    let list = choices.into_iter().map(|(label, on, run)| Choice { icon: if on { "check" } else { "" }, label, hint: String::new(), run, apart: false, bad: false }).collect();
    kit.menu(under.left_bottom() + vec2(0.0, 4.0), list);
}
/// Stops from little to much. While it is held it only shows; the answer comes when it is let go.
pub fn steps(ui: &Ui, kit: &mut Kit, right: Pos2, label: &str, names: &[&str], now: usize, live: bool) -> Option<usize> {
    let look = kit.look;
    let id = ui.scope_id().with(("steps", label));
    let r = Rect::from_min_size(right - vec2(200.0, 2.0), vec2(200.0, 24.0));
    let hit = ui.interact(r.expand(6.0), id, Sense::click_and_drag());
    let held = ui.data(|d| d.get_temp::<usize>(id));
    let mut at = held.unwrap_or(now);
    let last = names.len() - 1;
    let mut done = None;
    if let Some(q) = hit.interact_pointer_pos().filter(|_| hit.is_pointer_button_down_on() || hit.drag_stopped() || hit.clicked()) {
        at = (((q.x - r.min.x - 9.0) / (r.width() - 18.0)).clamp(0.0, 1.0) * last as f32).round() as usize;
        if hit.drag_stopped() || hit.clicked() || live && at != now {
            ui.data_mut(|d| d.remove::<usize>(id));
            done = Some(at).filter(|a| *a != now);
        } else {
            ui.data_mut(|d| d.insert_temp(id, at));
        }
    } else if hit.has_focus() {
        ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { horizontal_arrows: true, ..Default::default() }));
        let by = ui.input(|i| i.key_pressed(Key::ArrowRight) as i32 - i.key_pressed(Key::ArrowLeft) as i32);
        let to = (now as i32 + by).clamp(0, last as i32) as usize;
        done = (to != now).then_some(to);
        ui.painter().rect_stroke(r.expand(3.0), 8.0, Stroke::new(1.5, look.accent), StrokeKind::Inside);
    }
    hit.widget_info(|| { let mut i = WidgetInfo::labeled(Role::Slider, true, label); i.value = Some(at as f64); i.current_text_value = Some(names[at].into()); i });
    ui.painter().text(pos2(right.x, r.min.y - 10.0), Align2::RIGHT_CENTER, names[at], mid(14.0), look.fg);
    // The stops stand between the ends the way the web places them: evenly, whatever their size.
    let sizes: Vec<f32> = (0..=last).map(|i| ui.ctx().animate_value_with_time(id.with(i), if i == at { 18.0 } else if i < at { 8.0 } else { 6.0 }, if kit.moving { 0.18 } else { 0.0 })).collect();
    let gap = (200.0 - sizes.iter().sum::<f32>()) / last.max(1) as f32;
    let mut x = r.min.x;
    for (i, s) in sizes.iter().enumerate() {
        ui.painter().circle_filled(pos2(x + s / 2.0, r.center().y), s / 2.0, if i <= at { look.accent } else { look.ink3.gamma_multiply(0.5) });
        x += s + gap;
    }
    done
}
pub fn toggle(ui: &Ui, kit: &mut Kit, right: Pos2, label: &str, on: bool) -> bool {
    let r = Rect::from_center_size(right - vec2(18.0, 0.0), vec2(44.0, 30.0));
    let hit = press(ui, r, ("switch", label), label);
    hit.widget_info(|| WidgetInfo::selected(Role::Switch, true, on, label));
    switch(ui, kit, r.center(), on, hit.id, 1.0);
    hit.clicked()
}
/// One line to write in. What is typed counts once you leave the field or press Enter; Escape puts back what was there.
#[allow(clippy::too_many_arguments)]
pub fn field(ui: &mut Ui, kit: &Kit, edits: &mut HashMap<String, String>, r: Rect, key: &str, value: &str, hint: &str, hide: bool, right: bool) -> Option<String> {
    let look = kit.look;
    let id = ui.scope_id().with(("field", key));
    let has = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(r, 11.0, look.wash);
    if has {
        ui.painter().rect_stroke(r, 11.0, Stroke::new(1.5, look.accent), StrokeKind::Inside);
    }
    let mut text = edits.get(key).cloned().unwrap_or_else(|| value.into());
    let mut c = ui.new_child(UiBuilder::new().id_salt(key).max_rect(r.shrink2(vec2(13.0, 0.0))).layout(Layout::left_to_right(Align::Center)));
    c.set_clip_rect(r.intersect(ui.clip_rect()));
    let edit = TextEdit::singleline(&mut text).id(id).password(hide).hint_text(RichText::new(hint).font(sans(14.0)).color(look.ink3)).font(sans(14.0)).text_color(look.fg).frame(Frame::NONE).margin(Margin::ZERO).desired_width(r.width() - 26.0).align(if right { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER });
    let res = c.add(edit);
    in_field(&c, kit, &res, hide);
    res.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, key));
    ui.memory_mut(|m| m.set_focus_lock_filter(id, EventFilter { tab: false, horizontal_arrows: true, vertical_arrows: false, escape: true }));
    if res.has_focus() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        res.surrender_focus();
        edits.remove(key);
        return None;
    }
    if res.lost_focus() {
        return edits.remove(key).filter(|t| t != value);
    }
    if res.has_focus() && text != value || edits.contains_key(key) {
        edits.insert(key.into(), text);
    }
    None
}
/// A box to write in, one line or a few.
#[allow(clippy::too_many_arguments)]
pub fn typed(ui: &mut Ui, kit: &Kit, r: Rect, id: Id, text: &mut String, hint: &str, code: bool, many: bool) -> Response {
    let look = kit.look;
    ui.painter().rect_filled(r, 11.0, look.wash);
    if ui.memory(|m| m.has_focus(id)) {
        ui.painter().rect_stroke(r, 11.0, Stroke::new(1.5, look.accent), StrokeKind::Inside);
    }
    let font = if code { mono(12.6) } else { sans(14.0) };
    let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r.shrink2(vec2(13.0, if many { 10.0 } else { 0.0 }))).layout(if many { Layout::top_down(Align::Min) } else { Layout::left_to_right(Align::Center) }));
    c.set_clip_rect(r.shrink(1.0).intersect(ui.clip_rect()));
    let edit = if many { TextEdit::multiline(text).desired_rows(3).min_size(vec2(0.0, r.height() - 20.0)) } else { TextEdit::singleline(text) };
    let edit = edit.id(id).hint_text(RichText::new(hint).font(font.clone()).color(look.ink3)).font(font).text_color(look.fg).frame(Frame::NONE).margin(Margin::ZERO).desired_width(r.width() - 26.0);
    let res = if many { ScrollArea::vertical().id_salt(id).max_height(r.height() - 20.0).show(&mut c, |ui| ui.add(edit)).inner } else { c.add(edit) };
    in_field(&c, kit, &res, false);
    res.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, hint));
    res
}
/// Short names to choose from, on as many lines as they need.
pub fn chips(ui: &mut Ui, kit: &Kit, names: &[&str], now: Option<usize>, w: f32, code: bool) -> Option<usize> {
    let look = kit.look;
    let font = if code { mono(13.0) } else { sans(13.0) };
    let from = ui.cursor().min;
    let (mut x, mut y, mut done) = (0.0, 0.0, None);
    for (i, n) in names.iter().enumerate() {
        let cw = wide(ui.painter(), n, font.clone()) + 24.0;
        if x > 0.0 && x + cw > w {
            (x, y) = (0.0, y + 34.0);
        }
        let r = Rect::from_min_size(from + vec2(x, y), vec2(cw, 32.0));
        let hit = press(ui, r, ("chip", i), n);
        hit.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, now == Some(i), *n));
        let on = now == Some(i);
        if on || hit.hovered() {
            ui.painter().rect_filled(r, 10.0, if on { look.glow } else { look.wash });
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, n, font.clone(), if on { look.accent_text } else if hit.hovered() { look.fg } else { look.ink2 });
        if hit.clicked() {
            done = Some(i);
        }
        x += cw + 2.0;
    }
    ui.allocate_space(vec2(w, y + 32.0));
    done
}
/// A place to search in, with its magnifying glass.
pub fn search(ui: &mut Ui, kit: &mut Kit, r: Rect, id: Id, text: &mut String, hint: &str) -> Response {
    let look = kit.look;
    let has = ui.memory(|m| m.has_focus(id));
    ui.painter().rect_filled(r, 14.0, look.wash);
    if has {
        ui.painter().rect_stroke(r, 14.0, Stroke::new(1.5, look.accent), StrokeKind::Inside);
    }
    art::icon(ui.painter(), "search", pos2(r.min.x + 22.0, r.center().y), 16.0, if has { look.accent_text } else { look.ink3 });
    let f = Rect::from_min_max(pos2(r.min.x + 40.0, r.center().y - 10.0), pos2(r.max.x - 32.0, r.max.y));
    let mut c = ui.new_child(UiBuilder::new().id_salt(id).max_rect(f));
    c.set_clip_rect(f.intersect(ui.clip_rect()));
    let out = crate::composer::write_in(&mut c, kit, id, text, hint, 14.0, f.width(), false);
    if !text.is_empty() {
        let shut = has && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if button(ui, kit, pos2(r.max.x - 20.0, r.center().y), 28.0, "x", "Clear search").clicked() || shut {
            text.clear();
        }
    } else if has && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        out.response.surrender_focus();
    }
    out.response.response
}
/// A theme's own colours on a small card.
pub fn swatch(p: &Painter, r: Rect, of: &Look, round: f32, chosen: Option<Color32>, line: Color32) {
    p.rect(r, round, of.bg, Stroke::new(1.0, line), StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, "Aa", mid(15.4), of.fg);
    p.circle_filled(r.max - vec2(16.5, 16.5), 4.5, of.accent);
    if let Some(c) = chosen {
        p.rect_stroke(r.expand(5.5), round + 5.0, Stroke::new(2.5, c), StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_logo_and_letter_makes_a_picture() {
        for (id, _) in LOGOS.iter() {
            let full = logo_ink(id, 17).iter().sum::<f32>() / 289.0;
            assert!((0.05..0.95).contains(&full), "{id}: {full}");
        }
        assert!(logo_ink("zz-nobody", 17).iter().sum::<f32>() > 10.0);
        // a ring: the hole stays open
        let ring = sample(&[(art::trace("M12 2A10 10 0 1 0 12 22A10 10 0 1 0 12 2ZM12 7A5 5 0 1 1 12 17A5 5 0 1 1 12 7Z", 0.05), false)], 12, None);
        assert!(ring[6 * 12 + 6] == 0.0 && ring[6 * 12 + 2] > 0.9);
    }
}
