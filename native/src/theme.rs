//! Resolves an omp theme file into the colours the app draws with. The twin of `src/theme.ts`.
use eframe::egui::Color32;
use serde_json::Value;
use std::{collections::HashMap, sync::LazyLock};

type Rgb = [u8; 3];
static BUILTIN: LazyLock<Vec<Value>> = LazyLock::new(|| serde_json::from_str(include_str!("../../src/themes.json")).expect("our own file"));
/// The app's own look: neutral grey, and blue only where something is live or chosen.
static GREY: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/grey.json")).expect("our own file"));

/// xterm 256-colour index.
fn indexed(n: u64) -> Rgb {
    const CUBE: Rgb6 = [0, 95, 135, 175, 215, 255];
    const BASE: [u32; 16] = [0x000000, 0xcc0000, 0x4e9a06, 0xc4a000, 0x3465a4, 0x75507b, 0x06989a, 0xd3d7cf, 0x555753, 0xef2929, 0x8ae234, 0xfce94f, 0x729fcf, 0xad7fa8, 0x34e2e2, 0xeeeeec];
    match n.min(255) as usize {
        n @ 0..16 => {
            let [_, r, g, b] = BASE[n].to_be_bytes();
            [r, g, b]
        }
        n @ 232.. => [(8 + (n - 232) * 10) as u8; 3],
        n => [CUBE[(n - 16) / 36], CUBE[(n - 16) / 6 % 6], CUBE[(n - 16) % 6]],
    }
}
type Rgb6 = [u8; 6];

pub fn hex(t: &str) -> Option<Rgb> {
    let h = t.strip_prefix('#').filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let n = |s: &str| u8::from_str_radix(s, 16).ok();
    match h.len() {
        6 => Some([n(&h[..2])?, n(&h[2..4])?, n(&h[4..])?]),
        3 => Some([n(&h[..1])? * 17, n(&h[1..2])? * 17, n(&h[2..])? * 17]),
        _ => None,
    }
}
fn linear(c: u8) -> f64 {
    let c = c as f64 / 255.0;
    if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
}
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
fn mix(a: Rgb, b: Rgb, k: f64) -> Rgb {
    std::array::from_fn(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * k).round() as u8)
}
/// The colour itself where it reads well on `on`, else the nearest one towards black or white that does (WCAG AA).
pub fn legible(c: Rgb, on: Rgb, light: bool) -> Rgb {
    let end = if light { [0; 3] } else { [255; 3] };
    (0..25).map(|i| mix(c, end, i as f64 * 0.04)).find(|to| contrast(*to, on) >= 4.7).unwrap_or(end)
}
/// As CSS mixes in oklab.
/// What a see-through colour looks like on `bg`.
pub fn over(bg: Color32, c: Color32) -> Color32 {
    let k = 1.0 - c.a() as f32 / 255.0;
    let mix = |b: u8, c: u8| (b as f32 * k + c as f32).round().min(255.0) as u8;
    Color32::from_rgb(mix(bg.r(), c.r()), mix(bg.g(), c.g()), mix(bg.b(), c.b()))
}
pub fn blend(a: Color32, b: Color32, k: f32) -> Color32 {
    let lab = |c: Color32| {
        let [r, g, b] = [c.r(), c.g(), c.b()].map(|v| linear(v) as f32);
        let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
        let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
        let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
        [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
    };
    let (x, y) = (lab(a), lab(b));
    let [l, m, s]: [f32; 3] = std::array::from_fn(|i| x[i] + (y[i] - x[i]) * k);
    let (p, q, r) = ((l + 0.396_337_78 * m + 0.215_803_76 * s).powi(3), (l - 0.105_561_346 * m - 0.063_854_17 * s).powi(3), (l - 0.089_484_18 * m - 1.291_485_5 * s).powi(3));
    let out = |v: f32| ((if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(
        out(4.076_741_7 * p - 3.307_711_6 * q + 0.230_969_94 * r),
        out(-1.268_438 * p + 2.609_757_4 * q - 0.341_319_4 * r),
        out(-0.004_196_086_3 * p - 0.703_418_6 * q + 1.707_614_7 * r),
    )
}

/// Every colour the app draws with.
#[derive(Clone)]
pub struct Look {
    pub name: String,
    pub light: bool,
    pub bg: Color32,
    pub fg: Color32,
    pub ink2: Color32,
    pub ink3: Color32,
    pub hair: Color32,
    pub lift: Color32,
    pub lift2: Color32,
    pub wash: Color32,
    pub glow: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub on_accent: Color32,
    pub peak: Color32,
    pub warn: Color32,
    pub bad: Color32,
    pub good: Color32,
    pub link: Color32,
    tokens: HashMap<String, Color32>,
}
impl Look {
    /// A colour by omp's own name for it, such as `syntaxKeyword`.
    pub fn token(&self, name: &str) -> Color32 {
        self.tokens.get(name).copied().unwrap_or(self.fg)
    }
}

/// The app's own theme, those in omp's folder, and those omp comes with; one of the user's hides one of the same name.
pub fn all(mine: &[Value]) -> impl Iterator<Item = &Value> {
    let theirs = BUILTIN.iter().filter(|t| !mine.iter().any(|m| m["name"] == t["name"]));
    std::iter::once(&*GREY).chain(mine).chain(theirs)
}
pub fn look(name: &str, accent: &str, mine: &[Value]) -> Look {
    let t = all(mine).find(|t| t["name"] == name).unwrap_or(&GREY);
    fn value(t: &Value, v: &Value, depth: u8) -> Option<Rgb> {
        match v {
            Value::Number(n) => n.as_u64().map(indexed),
            Value::String(s) if !s.is_empty() && depth < 9 => hex(s).or_else(|| value(t, &t["vars"][s], depth + 1)),
            _ => None,
        }
    }
    let get = |v: &Value| value(t, v, 0);
    let (c, term) = (&t["colors"], &t["terminal"]);
    let guess = get(&c["userMessageBg"]).or(get(&c["statusLineBg"])).unwrap_or([0x16, 0x18, 0x1d]);
    let bg = get(&term["background"]).unwrap_or(if luminance(guess) > 0.4 { [0xfb, 0xfb, 0xfa] } else { [0x13, 0x15, 0x19] });
    let light = luminance(bg) > 0.4;
    let fg = get(&term["foreground"]).unwrap_or(if light { [0x23, 0x26, 0x2d] } else { [0xe4, 0xe7, 0xec] });
    let chosen = hex(accent);
    let a = chosen.or(get(&c["accent"])).unwrap_or(fg);
    // Panels are the hardest ground text stands on.
    let on = mix(bg, fg, 0.11);
    let read = |c: Rgb| legible(c, on, light);
    let to = |c: Rgb| Color32::from_rgb(c[0], c[1], c[2]);
    let text = |k: &str| {
        let starts = ["success", "warning", "error", "syntax", "mdHeading", "mdLink", "mdCode", "mdQuote", "toolDiff", "customMessageLabel", "userMessageText", "thinking", "bashMode", "pythonMode"];
        starts.iter().any(|s| k.starts_with(s)) && !k.ends_with("Border") && !k.ends_with("Url")
    };
    let mut tokens: HashMap<String, Color32> = HashMap::new();
    for (k, v) in c.as_object().into_iter().flatten() {
        let v = if k == "mdLink" { chosen.or(get(v)) } else { get(v) };
        let v = v.unwrap_or(if k.ends_with("Bg") { bg } else { fg });
        tokens.insert(k.clone(), to(if text(k) { read(v) } else { v }));
    }
    let extra = |k: &str, or: Color32, tokens: &mut HashMap<String, Color32>| *tokens.entry(k.into()).or_insert(or);
    let xhigh = tokens.get("thinkingXhigh").copied().unwrap_or(to(a));
    extra("thinkingMax", xhigh, &mut tokens);
    extra("btwMode", to(a), &mut tokens);
    let (cbg, cfg, ca) = (to(bg), to(read(fg)), to(a));
    let named = |k: &str| tokens.get(k).copied().unwrap_or(cfg);
    Look {
        name: t["name"].as_str().unwrap_or("grey").into(),
        light,
        bg: cbg,
        fg: cfg,
        ink2: to(read(mix(bg, fg, if light { 0.9 } else { 0.8 }))),
        ink3: to(read(mix(bg, fg, if light { 0.78 } else { 0.67 }))),
        hair: blend(cbg, cfg, 0.14),
        lift: blend(cbg, cfg, 0.06),
        lift2: blend(cbg, cfg, 0.11),
        wash: cfg.gamma_multiply(0.07),
        glow: cfg.gamma_multiply(0.11),
        accent: ca,
        accent_text: to(read(a)),
        // Whichever of black and white reads better on the accent.
        on_accent: if luminance(a) > 0.18 { Color32::from_rgb(0x0b, 0x0d, 0x10) } else { Color32::WHITE },
        peak: blend(ca, cfg, if light { 0.35 } else { 0.52 }),
        warn: named("warning"),
        bad: named("error"),
        good: named("toolDiffAdded"),
        link: named("mdLink"),
        tokens,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_theme_can_be_read() {
        let names: Vec<String> = all(&[]).map(|t| t["name"].as_str().unwrap().to_string()).collect();
        assert!(names.len() > 20 && names[0] == "grey");
        for n in names {
            let l = look(&n, "#8b6feb", &[]);
            let rgb = |c: Color32| [c.r(), c.g(), c.b()];
            for (what, c) in [("fg", l.fg), ("ink2", l.ink2), ("ink3", l.ink3), ("accent", l.accent_text), ("warning", l.warn), ("error", l.bad), ("link", l.link)] {
                assert!(contrast(rgb(c), rgb(l.lift2)) >= 4.3, "{n}: {what}");
            }
        }
    }
    #[test]
    fn a_theme_of_your_own_takes_the_place_of_one_with_its_name() {
        let mine = [serde_json::json!({ "name": "grey2", "vars": { "a": "#f00" }, "colors": { "accent": "a", "error": 9 }, "terminal": { "background": "#fff" } })];
        let l = look("grey2", "", &mine);
        assert!(l.light && l.accent == Color32::from_rgb(255, 0, 0));
        assert_eq!(look("no such theme", "", &mine).name, "grey");
    }
}
