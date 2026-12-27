//! What is drawn instead of typed: omp's lettering, session emblems, the effort moons and a few icons.
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke, pos2, vec2};
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};

type Line = Vec<Pos2>;
type Named<T> = LazyLock<HashMap<String, T>>;

/// An SVG path as lines of points, fine enough for `size` pixels to the unit.
pub fn trace(d: &str, tolerance: f64) -> Vec<Line> {
    let mut out: Vec<Line> = vec![];
    let path = kurbo::BezPath::from_svg(d).unwrap_or_default();
    kurbo::flatten(path, tolerance, |e| {
        let at = |p: kurbo::Point| pos2(p.x as f32, p.y as f32);
        match e {
            kurbo::PathEl::MoveTo(p) => out.push(vec![at(p)]),
            kurbo::PathEl::LineTo(p) => out.last_mut().into_iter().for_each(|l| l.push(at(p))),
            kurbo::PathEl::ClosePath => out.last_mut().into_iter().for_each(|l| l.push(l[0])),
            _ => {} // flattening leaves only lines
        }
    });
    out
}
fn texts(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}
/// omp's lettering and the icons are written out by `icons.mjs`.
static LETTERS: Named<(f32, Vec<Line>)> = LazyLock::new(|| {
    let all: Value = serde_json::from_str(include_str!("../assets/letters.json")).expect("our own file");
    all.as_object().expect("by sign").iter().map(|(k, v)| (k.clone(), (v[0].as_f64().unwrap_or_default() as f32, texts(v).flat_map(|d| trace(d, 0.03)).collect()))).collect()
});
static ICONS: Named<Vec<Line>> = LazyLock::new(|| {
    let all: Value = serde_json::from_str(include_str!("../assets/icons.json")).expect("our own file");
    all.as_object().expect("by name").iter().map(|(k, v)| (k.clone(), texts(v).flat_map(|d| trace(d, 0.04)).collect())).collect()
});
fn glyph(c: char) -> &'static (f32, Vec<Line>) {
    let c = c.to_lowercase().next().unwrap_or(c);
    LETTERS.get(c.encode_utf8(&mut [0; 4])).unwrap_or_else(|| &LETTERS["."])
}

/// A letter of omp's own, as lines in the 24 × 24 field the icons live in.
pub fn letter(c: char) -> Vec<Line> {
    let all = &glyph(c).1;
    let mut r = eframe::egui::Rect::NOTHING;
    all.iter().flatten().for_each(|q| r.extend_with(*q));
    let k = 18.0 / r.width().max(r.height()).max(1.0);
    all.iter().map(|l| l.iter().map(|q| pos2(12.0, 12.0) + (*q - r.center()) * k).collect()).collect()
}
pub fn outline(name: &str) -> Vec<Line> {
    ICONS.get(name).unwrap_or_else(|| &ICONS["puzzle"]).clone()
}

/// The first `k` of a line, 0 to 1.
fn part(line: &[Pos2], k: f32) -> Vec<Pos2> {
    let mut left = line.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>() * k;
    let mut out = vec![line[0]];
    for w in line.windows(2) {
        let d = w[0].distance(w[1]);
        if d >= left {
            out.push(if d > 0.0 { w[0].lerp(w[1], left / d) } else { w[1] });
            break;
        }
        left -= d;
        out.push(w[1]);
    }
    out
}

const WIDE: f32 = 4.6;
fn words(text: &str, size: f32) -> impl Iterator<Item = (f32, Vec<(f32, char)>)> + '_ {
    let k = size / 28.5;
    text.split(' ').map(move |w| {
        let mut x = 0.0;
        let letters = w.chars().map(|c| {
            let here = x + WIDE / 2.0;
            x += glyph(c).0 + WIDE + 1.1;
            (here, c)
        }).collect();
        ((x - 0.3) * k, letters)
    })
}
pub fn lettering_width(text: &str, size: f32) -> f32 {
    words(text, size).map(|(w, _)| w + 11.5).sum::<f32>() - 11.5
}
/// omp's own lettering, written by hand: `age` is how long ago it began.
pub fn lettering(p: &Painter, at: Pos2, text: &str, size: f32, color: Color32, age: f32) {
    let k = size / 28.5;
    let (mut x, mut n) = (at.x, 0);
    let stroke = Stroke::new(1.7 * k, color);
    for (width, letters) in words(text, size) {
        for (dx, c) in letters {
            let done = ((age - n as f32 * 0.034) / 0.95).clamp(0.0, 1.0);
            n += 1;
            if done <= 0.0 {
                continue;
            }
            let done = 1.0 - (1.0 - done).powi(4);
            for d in &glyph(c).1 {
                let line: Vec<Pos2> = part(d, done).iter().map(|q| pos2(x + (dx + 0.4 + q.x) * k, at.y + (q.y + 19.0) * k)).collect();
                for end in [line[0], line[line.len() - 1]] {
                    p.circle_filled(end, stroke.width / 2.0, color);
                }
                p.add(Shape::line(line, stroke));
            }
        }
        x += width + 11.5;
    }
}

/// Every session has its own round of dots, grown from its name.
pub fn island(p: &Painter, mid: Pos2, size: f32, seed: &str, color: Color32, busy: Option<f32>) {
    let mut h = seed.encode_utf16().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619));
    let mut r = || {
        h = (h ^ (h >> 15)).wrapping_mul(2246822507);
        h = (h ^ (h >> 13)).wrapping_mul(3266489909);
        h ^= h >> 16;
        h as f32 / 4294967296.0
    };
    let (a, b, c, d) = (r() * 6.28, r() * 6.28, 1.6 + r() * 2.0, r() * 6.28);
    let n = if size < 32.0 { 5 } else if size < 70.0 { 7 } else { 11 };
    for i in 0..n * n {
        let [x, y] = [i % n, i / n].map(|v| (v as f32 + 0.5) / n as f32 * 2.0 - 1.0);
        let far = x.hypot(y);
        if far >= 1.02 {
            continue;
        }
        let big = 0.5 + 0.28 * ((x * a.cos() + y * a.sin()) * c + b).sin() + 0.28 * ((x * d.cos() - y * d.sin()) * 3.4 + a).sin();
        let swell = busy.map_or(1.0, |t| 0.78 + 0.3 * (t * 4.0 - far * 3.0).sin());
        p.circle_filled(mid + vec2(x, y) * size / 2.0, big.clamp(0.34, 1.0) * swell * size / n as f32 * 0.47, color);
    }
}

/// A small moon in halftone, lit as far as `k` says: 0 is new, 1 is full.
pub fn moon(p: &Painter, mid: Pos2, size: f32, k: f32, dark: Color32, light: Color32) {
    waxing(p, mid, size, k, (k, 0.0), dark, light);
}
/// The same, and what comes next, up to `next.0`, glows as strongly as `next.1` says.
pub fn waxing(p: &Painter, mid: Pos2, size: f32, k: f32, next: (f32, f32), dark: Color32, light: Color32) {
    for i in 0..49 {
        let [x, y] = [i % 7, i / 7].map(|v| (v as f32 - 3.0) / 3.1);
        if x.hypot(y) > 1.08 {
            continue;
        }
        let upto = |k: f32| x > (1.0 - 2.0 * k) * (1.1 - y * y).max(0.0).sqrt() - 1e-3;
        let at = mid + vec2((i % 7) as f32 - 3.0, (i / 7) as f32 - 3.0) * size / 7.0;
        let lit = if upto(k) { 1.0 } else if upto(next.0) { next.1 } else { 0.0 };
        if lit < 1.0 {
            p.circle_filled(at, 0.19 * size / 7.0, dark);
        }
        if lit > 0.0 {
            p.circle_filled(at, (0.19 + 0.28 * lit) * size / 7.0, light.gamma_multiply(lit));
        }
    }
}

/// An icon by its Lucide name; the plug-in piece for one the app does not carry.
pub fn icon(p: &Painter, name: &str, mid: Pos2, size: f32, color: Color32) {
    turned(p, name, mid, size, color, 0.0);
}
/// `turn` in radians, for arrows that swing round.
pub fn turned(p: &Painter, name: &str, mid: Pos2, size: f32, color: Color32, turn: f32) {
    let (k, rot) = (size / 24.0, eframe::emath::Rot2::from_angle(turn));
    let stroke = Stroke::new((1.7 * k).max(1.0), color);
    for l in ICONS.get(name).unwrap_or_else(|| &ICONS["puzzle"]) {
        let l: Line = l.iter().map(|q| mid + rot * vec2(q.x - 12.0, q.y - 12.0) * k).collect();
        if l.len() > 1 && l[0].distance(l[l.len() - 1]) < 0.01 {
            p.add(Shape::closed_line(l, stroke));
        } else {
            for end in [l[0], l[l.len() - 1]] {
                p.circle_filled(end, stroke.width / 2.0, color);
            }
            p.add(Shape::line(l, stroke));
        }
    }
}

/// A picture of dots, one text for each row, from its upper left corner.
fn dotted(p: &Painter, at: Pos2, rows: &[&str], gap: f32, size: f32, color: Color32) {
    for (y, row) in rows.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|c| c.1 == b'1') {
            p.circle_filled(at + vec2(x as f32 + 0.5, y as f32 + 0.5) * gap, size, color);
        }
    }
}
pub const TICK: &[&str] = &["00001", "00010", "10100", "01000"];
pub const CROSS: &[&str] = &["1001", "0110", "0110", "1001"];
pub const ASKS: &[&str] = &["0110", "1001", "0010", "0100", "0000", "0100"];
pub const PI: &[&str] = &["1111111", "0100100", "0100100", "0100100", "0100110"];
/// Something to look out for, round `mid`.
pub fn mind(p: &Painter, mid: Pos2, color: Color32) {
    let rows = ["1", "1", "1", "0", "1"];
    dotted(p, mid - vec2(1.0, 5.0) * 1.6, &rows, 3.2, 1.5, color);
}
/// Passed or failed, round `mid`.
pub fn tick(p: &Painter, mid: Pos2, good: bool, color: Color32) {
    let rows = if good { TICK } else { CROSS };
    dotted(p, mid - vec2(rows[0].len() as f32, rows.len() as f32) * 1.4, rows, 2.8, 1.3, color);
}
/// What kind of work a step was, in dots. While it goes on, `t` lets them swell one after the other.
pub fn work(p: &Painter, mid: Pos2, name: &str, color: Color32, t: Option<f32>) {
    let rows = match name {
        "failed" => ["10001", "01010", "00100", "01010", "10001"],
        "read" => ["11111", "00000", "11110", "00000", "11100"],
        "bash" | "eval" => ["10000", "01000", "00100", "01000", "10011"],
        "edit" | "ast_edit" | "write" => ["00011", "00111", "01110", "11100", "11000"],
        "grep" | "ast_grep" | "glob" | "find" | "web_search" => ["01100", "10010", "10010", "01100", "00011"],
        "thought" => ["01110", "10001", "10001", "10001", "01110"],
        _ => ["00100", "01110", "11111", "01110", "00100"],
    };
    for (y, row) in rows.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|c| c.1 == b'1') {
            let k = t.map_or(1.0, |t| 0.61 + 0.39 * (t * 5.2 - (x + y) as f32 * 0.37).cos());
            p.circle_filled(mid + (vec2(x as f32, y as f32) - vec2(2.0, 2.0)) * 3.0, 1.28, color.gamma_multiply(k));
        }
    }
}
/// omp's mark in dots: it waits for your answer.
pub fn pi_dots(p: &Painter, at: Pos2, color: Color32) {
    dotted(p, at, PI, 3.4, 1.35, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_icon_and_letter_can_be_drawn() {
        assert!(ICONS.len() > 90 && ICONS.values().all(|l| !l.is_empty()));
        assert!(LETTERS.len() > 40 && LETTERS.values().all(|l| !l.1.is_empty()));
        let round = trace("M10 -5A5 5 0 1 0 0 -5A5 5 0 1 0 10 -5", 0.03);
        assert!(round[0].iter().all(|q| ((*q - pos2(5.0, -5.0)).length() - 5.0).abs() < 0.05));
    }
}
