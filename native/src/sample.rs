//! What a category does, in a small piece of a real chat that follows your settings.
use crate::{
    art,
    desk::Desk,
    form::{logo, wires},
    pen::*,
    settings::{Settings, chosen, key_text, names, options, raw, val, yes},
    theme,
};
use eframe::egui::{text::LayoutJob, *};

struct Scene<'a, 'k> {
    ui: &'a mut Ui,
    kit: &'a mut Kit<'k>,
    d: &'a Desk,
    hot: String,
    /// Something here shows the setting you point at, so the rest steps back.
    pointing: bool,
    met: bool,
    w: f32,
    begun: bool,
}
type Run<'a> = (&'a str, FontId, Color32);
fn job(runs: &[Run], line: f32, w: f32) -> LayoutJob {
    let mut j = LayoutJob::default();
    j.wrap.max_width = w;
    for (t, f, c) in runs {
        j.append(t, 0.0, TextFormat { font_id: f.clone(), line_height: Some(line), color: *c, ..Default::default() });
    }
    j
}
impl Scene<'_, '_> {
    /// A piece that shows the settings in `about`.
    fn part(&mut self, about: &str, draw: impl FnOnce(&mut Self)) {
        if std::mem::replace(&mut self.begun, true) {
            self.ui.add_space(16.0);
        }
        self.dim(about, draw);
    }
    fn dim(&mut self, about: &str, draw: impl FnOnce(&mut Self)) {
        let mine = !self.hot.is_empty() && about.split(' ').any(|a| a == self.hot);
        self.met |= mine;
        let id = self.ui.scope_id().with(("part", about, self.ui.cursor().min.y as i32));
        let k = self.ui.ctx().animate_bool_with_time(id, self.pointing && !mine, if self.kit.moving { 0.25 } else { 0.0 });
        let before = self.ui.opacity();
        self.ui.multiply_opacity(1.0 - 0.72 * k);
        draw(self);
        self.ui.set_opacity(before);
    }
    fn text(&mut self, runs: &[Run], line: f32) {
        let g = self.ui.painter().layout_job(job(runs, line, self.w));
        let (_, r) = self.ui.allocate_space(vec2(self.w, g.size().y));
        self.ui.painter().galley(r.min, g, Color32::WHITE);
    }
    fn say(&mut self, t: &str) {
        let c = self.kit.look.fg;
        self.text(&[(t, sans(14.0), c)], 21.0);
    }
    fn small(&mut self, t: &str) {
        let c = self.kit.look.ink3;
        self.text(&[(t, sans(12.25), c)], 18.0);
    }
    fn mine(&mut self, t: &str) {
        let look = self.kit.look;
        let g = self.ui.painter().layout_job(crate::chat::said(self.kit, t, 14.0, self.w - 28.0));
        let size = g.size() + vec2(28.0, 15.4);
        let (_, r) = self.ui.allocate_space(vec2(self.w, size.y));
        let b = Rect::from_min_size(pos2(r.max.x - size.x, r.min.y), size);
        self.ui.painter().rect_filled(b, 16.0, look.wash);
        self.ui.painter().galley(b.min + vec2(14.0, 7.7), g, look.fg);
    }
    fn code(&mut self, runs: &[(&str, Color32)]) {
        let runs: Vec<Run> = runs.iter().map(|r| (r.0, mono(12.6), r.1)).collect();
        self.text(&runs, 20.8);
    }
    fn step(&mut self, icon: &str, t: &str, file: &str, left: f32) {
        let look = self.kit.look;
        let (_, r) = self.ui.allocate_space(vec2(self.w, 21.0));
        art::icon(self.ui.painter(), icon, r.left_center() + vec2(left + 7.0, 0.0), 14.0, look.ink2);
        let e = self.ui.painter().text(r.left_center() + vec2(left + 22.0, 0.0), Align2::LEFT_CENTER, t, sans(14.0), look.ink2).max.x;
        self.ui.painter().text(pos2(e + 6.0, r.center().y), Align2::LEFT_CENTER, file, mono(12.6), look.ink2);
    }
    /// One thing omp may do: at once, or after you said yes. `mark` is a dot or an icon.
    fn gate(&mut self, about: &str, what: &str, code: &str, waits: bool, note: Option<&str>) {
        self.dim(about, |s| {
            let look = s.kit.look;
            let note = note.unwrap_or(if waits { "Waits for you" } else { "Goes ahead" });
            let nw = wide(s.ui.painter(), note, mid(14.0));
            let room = s.w - 21.0 - nw - 12.0;
            let gap = if code.is_empty() { "" } else { " " };
            let g = s.ui.painter().layout_job(job(&[(what, sans(14.0), look.fg), (gap, sans(14.0), look.fg), (code, mono(12.6), look.fg)], 21.0, room));
            let (_, r) = s.ui.allocate_space(vec2(s.w, (g.size().y + 6.0).max(38.0) + 2.0));
            let y = r.min.y + (r.height() - 2.0) / 2.0;
            let m = pos2(r.min.x + 4.5, y);
            if waits { s.ui.painter().circle_stroke(m, 4.4, Stroke::new(2.0, look.warn)) } else { s.ui.painter().circle_filled(m, 4.5, look.accent) };
            let h = g.size().y;
            s.ui.painter().galley(pos2(r.min.x + 21.0, y - h / 2.0), g, look.fg);
            s.ui.painter().text(pos2(r.max.x, y), Align2::RIGHT_CENTER, note, mid(14.0), if waits { look.warn } else { look.ink2 });
        });
    }
    fn gates(&mut self, draw: impl FnOnce(&mut Self)) {
        if std::mem::replace(&mut self.begun, true) {
            self.ui.add_space(16.0);
        }
        draw(self);
    }
    fn pop(&mut self, about: &str, title: &str, text: &str) {
        let on = yes(self.d, about);
        self.part(about, |s| {
            let look = s.kit.look;
            let (_, r) = s.ui.allocate_space(vec2(s.w, 63.0));
            if on { s.ui.painter().rect_filled(r, 16.0, look.lift2) } else { s.ui.painter().rect_stroke(r, 16.0, Stroke::new(1.0, look.hair), StrokeKind::Inside) };
            art::lettering(s.ui.painter(), pos2(r.min.x + 16.0, r.center().y - 11.0), "π", 22.0, if on { look.fg } else { look.ink3 }, 9.0);
            cut(s.ui.painter(), pos2(r.min.x + 50.0, r.center().y - 10.0), title, mid(14.0), if on { look.fg } else { look.ink3 }, s.w - 66.0);
            cut(s.ui.painter(), pos2(r.min.x + 50.0, r.center().y + 10.0), if on { text } else { "Stays quiet" }, sans(12.25), look.ink3, s.w - 66.0);
        });
    }
    /// How hard it thinks, as a field of dots.
    fn patch(&mut self) {
        let look = self.kit.look;
        let level = raw(val(self.d, "defaultThinkingLevel"));
        let at = options(self.d, "defaultThinkingLevel").iter().position(|o| o.v == level.as_str()).unwrap_or(1) as f32;
        let k = if level == "auto" { 0.65 } else { (at - 1.0) / 6.0 };
        let k = self.ui.ctx().animate_value_with_time(self.ui.scope_id().with("patch"), k, if self.kit.moving { 0.5 } else { 0.0 });
        let w = self.w.min(240.0);
        let c = w / 160.0;
        let (_, r) = self.ui.allocate_space(vec2(self.w, 30.0 * c + 6.0));
        for i in 0..104 {
            let (x, y) = ((i % 26) as f32, (i / 26) as f32);
            let size = (0.5 + 2.6 * (k * 1.2 - x / 26.0) * 1.7 + ((x as i32 * 7 + y as i32 * 13) % 5 - 2) as f32 * 0.12).clamp(0.5, 2.6);
            self.ui.painter().circle_filled(r.min + vec2(3.0 + x * 6.0, 6.0 + y * 6.0) * c, size * c, look.accent);
        }
        let t = format!("{} thinking", chosen(self.d, "defaultThinkingLevel"));
        self.small(&t);
    }
    fn line_up(&mut self, all: &[(&str, bool, String)]) {
        self.begun = true;
        for (i, (about, on, t)) in all.iter().enumerate() {
            self.dim(about, |s| {
                let look = s.kit.look;
                let g = s.ui.painter().layout_job(say(t, sans(14.0), 19.6, if *on { look.fg } else { look.ink3 }, s.w - 23.0));
                let (_, r) = s.ui.allocate_space(vec2(s.w, g.size().y + if i + 1 < all.len() { 18.0 } else { 0.0 }));
                let m = r.min + vec2(4.5, 9.0);
                if *on { s.ui.painter().circle_filled(m, 4.5, look.accent) } else { s.ui.painter().circle_stroke(m, 3.8, Stroke::new(1.5, look.ink3)) };
                if i + 1 < all.len() {
                    let mut y = m.y + 12.0;
                    while y < r.max.y {
                        s.ui.painter().circle_filled(pos2(m.x, y), 1.1, look.ink3.gamma_multiply(0.6));
                        y += 6.0;
                    }
                }
                s.ui.painter().galley(r.min + vec2(23.0, 0.0), g, look.fg);
            });
        }
    }
}

pub fn draw(ui: &mut Ui, kit: &mut Kit, d: &Desk, set: &mut Settings, cat: &str, w: f32) {
    let look = kit.look;
    let hot = set.hot.clone();
    let mut s = Scene { ui, kit, d, hot: hot.clone(), pointing: set.pointing, met: false, w, begun: false };
    let mode = raw(val(d, "tools.approvalMode"));
    let may_write = mode == "write" || mode == "yolo";
    let is = |k: &str| yes(d, k);
    let retry = "Make the retries back off";
    match cat {
        "keys" => {
            const ROWS: [&str; 5] = ["Esc 1 2 3 4 5 6 7 8 9 0 - =", "Tab Q W E R T Y U I O P [ ]", "A S D F G H J K L ; Enter", "Shift Z X C V B N M , . /", "Ctrl Alt Space Left Up Down Right"];
            let mem = s.ui.scope_id().with("last key");
            if let Some(k) = hot.strip_prefix("key.") {
                s.ui.data_mut(|d| d.insert_temp(mem, k.to_string()));
            }
            let id = s.ui.data(|d| d.get_temp::<String>(mem)).unwrap_or("palette".into());
            let text = key_text(&d.prefs, &id);
            let down: Vec<String> = text.to_lowercase().replace("arrow", "").split(' ').map(String::from).collect();
            s.begun = true;
            for row in ROWS {
                let keys: Vec<&str> = row.split(' ').collect();
                let grow = |k: &str| match k { "Space" => 4.0, "Left" | "Up" | "Down" | "Right" => 1.0, k if k.len() > 1 => 1.7, _ => 1.0 };
                let one = (w - 4.0 * (keys.len() - 1) as f32) / keys.iter().map(|k| grow(k)).sum::<f32>();
                let (_, r) = s.ui.allocate_space(vec2(w, 28.0));
                let mut x = r.min.x;
                for k in keys {
                    let on = down.contains(&k.to_lowercase());
                    let mut b = Rect::from_min_size(pos2(x, r.min.y), vec2(one * grow(k), 24.0));
                    x = b.max.x + 4.0;
                    if on {
                        b = b.shrink(0.8).translate(vec2(0.0, 2.0));
                    }
                    s.ui.painter().rect_filled(b, 6.0, if on { look.accent } else { look.lift2 });
                    let ink = if on { look.on_accent } else { look.ink3 };
                    match k {
                        "Space" => {}
                        "Up" => art::icon(s.ui.painter(), "arrow-up", b.center(), 11.0, ink),
                        "Down" => art::icon(s.ui.painter(), "arrow-down", b.center(), 11.0, ink),
                        "Left" => art::turned(s.ui.painter(), "arrow-up", b.center(), 11.0, ink, -std::f32::consts::FRAC_PI_2),
                        "Right" => art::turned(s.ui.painter(), "arrow-up", b.center(), 11.0, ink, std::f32::consts::FRAC_PI_2),
                        k => drop(s.ui.painter().text(b.center(), Align2::CENTER_CENTER, k, mono(9.5), ink)),
                    }
                }
            }
            s.ui.add_space(12.0);
            let name = set.entry(&format!("key.{id}")).map(|e| e.name.clone()).unwrap_or_default();
            let (_, r) = s.ui.allocate_space(vec2(w, 21.0));
            let said = if text.is_empty() { "No shortcut yet" } else { &text };
            let sw = wide(s.ui.painter(), said, sans(12.25));
            cut(s.ui.painter(), r.left_center(), &name, mid(14.0), look.fg, w - sw - 12.0);
            s.ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, said, sans(12.25), look.ink3);
        }
        "providers" => {
            let one = set.place.split_once('/').map(|x| x.1.to_string());
            let off = names(d, "disabledProviders");
            let mut all: Vec<String> = vec![];
            for m in &d.models {
                let p = m["provider"].as_str().unwrap_or_default();
                if !all.iter().any(|x| x == p) && !off.iter().any(|x| x == p) { all.push(p.into()) }
            }
            if let Some(o) = one { all = vec![o] }
            let n = all.len().min(4);
            let (_, r) = s.ui.allocate_space(vec2(w, 44.0));
            art::lettering(s.ui.painter(), pos2(r.center().x - art::lettering_width("π", 36.0) / 2.0, r.min.y + 4.0), "π", 36.0, look.fg, 9.0);
            if n == 0 {
                s.ui.add_space(8.0);
                let (_, r) = s.ui.allocate_space(vec2(w, 20.0));
                s.ui.painter().text(r.center(), Align2::CENTER_CENTER, "No provider yet", sans(12.25), look.ink3);
            } else {
                s.ui.add_space(4.0);
                let (_, r) = s.ui.allocate_space(vec2(w, w / 320.0 * 62.0 + 6.0));
                wires(s.ui.painter(), s.kit, r, n);
                let cw = w / n as f32;
                let (_, r) = s.ui.allocate_space(vec2(w, 72.0));
                for (i, p) in all.iter().take(n).enumerate() {
                    let x = r.min.x + cw * (i as f32 + 0.5);
                    logo(s.ui, s.kit, p, pos2(x, r.min.y + 20.0), 40.0, look.fg);
                    let tw = wide(s.ui.painter(), p, sans(12.25)).min(cw - 6.0);
                    cut(s.ui.painter(), pos2(x - tw / 2.0, r.min.y + 58.0), p, sans(12.25), look.ink2, cw - 6.0);
                }
                if all.len() > n {
                    let (_, r) = s.ui.allocate_space(vec2(w, 18.0));
                    s.ui.painter().text(r.center(), Align2::CENTER_CENTER, format!("and {} more", all.len() - n), sans(12.25), look.ink3);
                }
            }
            s.begun = true;
            let refresh = if val(d, "usage.refreshInterval") == "off" { "Never".into() } else { format!("Every {}", chosen(d, "usage.refreshInterval")) };
            let kept = chosen(d, "providers.cacheRetention");
            s.gates(|s| {
                let y = s.ui.cursor().min.y + 19.0;
                let bar = d.prefs.usage != "off";
                s.gate("app.usage", "Usage bar", "", false, Some(if bar { "61%" } else { "Off" }));
                if bar {
                    let x = s.ui.max_rect().min.x + w - wide(s.ui.painter(), "61%", mid(14.0)) - 76.0;
                    dots(s.ui.painter(), pos2(x, y), 64.0, 0.61, look.accent, look.hair);
                }
                s.gate("usage.refreshInterval", "Limits looked up", "", false, Some(&refresh));
                s.gate("providers.cacheRetention", "Chat kept ready", "", false, Some(&kept));
                let web = is("providers.webKeyless");
                s.gate("providers.webKeyless", "Web search without a key", "", !web, Some(if web { "Allowed" } else { "Off" }));
            });
        }
        "system" => {
            let sleepy = val(d, "power.sleepPrevention") == "off";
            let say = |k: &str, a: &str, b: &str| if is(k) { a.to_string() } else { b.to_string() };
            let early = if val(d, "update.channel") == "canary" { ", early ones too" } else { "" };
            s.line_up(&[
                ("", true, "omp starts".into()),
                ("startup.checkUpdate update.channel", is("startup.checkUpdate"), say("startup.checkUpdate", &format!("Looks for a new version{early}"), "Does not look for updates")),
                ("update.auto", is("update.auto"), say("update.auto", "Installs it in the background", "Leaves installing to you")),
                ("autoResume", is("autoResume"), say("autoResume", "Opens your last session", "Opens an empty session")),
                ("git.enabled", is("git.enabled"), say("git.enabled", "Shows the branch you are on", "Shows nothing from git")),
                ("power.sleepPrevention", !sleepy, if sleepy { "Your computer may fall asleep" } else { "Keeps your computer awake while it works" }.into()),
            ]);
        }
        "advanced" => {
            let mem = s.ui.scope_id().with("last setting");
            if d.settings[&hot].is_object() {
                s.ui.data_mut(|d| d.insert_temp(mem, hot.clone()));
            }
            let id = s.ui.data(|d| d.get_temp::<String>(mem)).unwrap_or("tools.approvalMode".into());
            let v: String = if d.settings[&id]["redacted"] == true { "saved, not shown".into() } else { raw(val(d, &id)).chars().take(160).collect() };
            let v = if v.is_empty() { "not set".into() } else { v };
            let g = s.ui.painter().layout_job(job(&[(&id, mono(12.6), look.token("syntaxKeyword")), (": ", mono(12.6), look.fg), (&v, mono(12.6), look.token("syntaxNumber"))], 20.2, w - 36.0));
            let (_, r) = s.ui.allocate_space(vec2(w, g.size().y + 66.0));
            s.ui.painter().rect_filled(r, 14.0, look.lift2);
            s.ui.painter().text(r.min + vec2(18.0, 27.0), Align2::LEFT_CENTER, "config.yml", mono(11.4), look.ink3);
            s.ui.painter().galley(r.min + vec2(18.0, 48.0), g, look.fg);
        }
        "general" => {
            s.part("", |s| s.mine(retry));
            s.part("defaultThinkingLevel", |s| s.patch());
            s.gates(|s| {
                s.gate("tools.approvalMode", "Change", "retry.ts", !may_write, None);
                s.gate("tools.approvalMode", "Run", "npm test", mode != "yolo", None);
            });
            s.part("app.theme app.size", |s| s.say("Done. Retries now wait longer each time."));
            s.pop("completion.notify", "omp is done", retry);
        }
        "appearance" => {
            s.part("", |s| s.mine("How does the cart work out its total?"));
            s.part("app.theme app.size app.sans app.density", |s| s.say("It adds up the lines, then takes off the discount. The tax comes last, so a discount lowers it too."));
            s.part("app.mono app.size", |s| s.code(&[("const", look.token("syntaxKeyword")), (" total = lines.", look.fg), ("reduce", look.token("syntaxFunction")), ("(sum, ", look.fg), ("0", look.token("syntaxNumber")), (")", look.fg)]));
            s.part("app.accent", |s| {
                let (_, r) = s.ui.allocate_space(vec2(w, 34.0));
                let bw = wide(s.ui.painter(), "Allow", mid(14.0)) + 30.8;
                let b = Rect::from_min_size(r.min + vec2(0.0, 1.0), vec2(bw, 32.0));
                s.ui.painter().rect_filled(b, 10.0, look.accent);
                s.ui.painter().text(b.center(), Align2::CENTER_CENTER, "Allow", mid(14.0), look.on_accent);
                s.ui.painter().text(pos2(b.max.x + 16.0, r.center().y), Align2::LEFT_CENTER, "cart/total.ts", sans(14.0), look.link);
                let t = s.kit.beat();
                art::island(s.ui.painter(), pos2(r.max.x - 17.0, r.center().y), 34.0, "cart", look.accent, Some(t));
            });
        }
        "chat" => {
            s.part("", |s| s.mine(retry));
            s.part("app.thinking", |s| if d.prefs.thinking == "closed" { s.small("Thought for 6 seconds") } else { s.text(&[("A fixed wait will not help: every client comes back at the same moment.", sans(14.0), look.ink3)], 21.0) });
            s.part("app.tools", |s| {
                s.step("file-search", "Read", "retry.ts", 0.0);
                let w = s.w;
                if d.prefs.tools == "open" {
                    s.ui.add_space(8.0);
                    s.code(&[("   1  export async function retry(…)", look.ink2)]);
                }
                s.ui.add_space(8.0);
                s.step("file-pen", "Changed", "retry.ts", 0.0);
                if d.prefs.tools != "closed" {
                    s.ui.add_space(8.0);
                    s.code(&[("   - wait(1000)\n", look.bad), ("   + wait(500 * 2 ** n)", look.good)]);
                }
                s.w = w;
            });
            s.part("", |s| {
                let top = s.ui.cursor().min;
                let under = s.ui.painter().add(Shape::Noop);
                let mut c = s.ui.new_child(UiBuilder::new().id_salt("box").max_rect(Rect::from_min_size(top + vec2(16.0, 14.0), vec2(w - 32.0, 400.0))));
                c.spacing_mut().item_spacing = Vec2::ZERO;
                let mut t = Scene { ui: &mut c, kit: s.kit, d, hot: hot.clone(), pointing: s.pointing, met: false, w: w - 32.0, begun: true };
                t.dim("app.predict", |s| {
                    let mut runs = vec![("Now add a", sans(14.0), look.fg)];
                    if d.prefs.predict { runs.extend([(" test for it", sans(14.0), look.ink3), ("  Tab", mono(11.5), look.ink3)]) }
                    s.text(&runs, 21.0);
                });
                t.ui.add_space(12.0);
                let key = if d.prefs.enter_sends { "Enter" } else { "Ctrl Enter" };
                let kw = wide(t.ui.painter(), key, mono(12.6));
                let said: Vec<&str> = d.prefs.segments.iter().map(|s| match s.as_str() { "model" => "Opus 5.6", "thinking" => "High", "path" => "storefront", "git" => "main", "context" => "Context 41%", "cost" => "$0.42", "speed" => "86 t/s", _ => "" }).filter(|t| !t.is_empty()).collect();
                let y = t.ui.cursor().min.y;
                t.dim("app.segments", |s| {
                    let (mut x, mut line) = (0.0, 0.0);
                    for t in said {
                        let tw = wide(s.ui.painter(), t, sans(12.25));
                        if x > 0.0 && x + tw > s.w - kw - 12.0 { (x, line) = (0.0, line + 20.0) }
                        s.ui.painter().text(pos2(top.x + 16.0 + x, y + line + 9.0), Align2::LEFT_CENTER, t, sans(12.25), look.ink3);
                        x += tw + 14.0;
                    }
                    s.ui.allocate_space(vec2(s.w, line + 18.0));
                });
                let end = t.ui.cursor().min.y;
                t.dim("app.enter", |s| { s.ui.painter().text(pos2(top.x + w - 16.0, (y + end) / 2.0), Align2::RIGHT_CENTER, key, mono(12.6), look.ink2); });
                let met = t.met;
                let r = Rect::from_min_max(top, pos2(top.x + w, end + 10.0));
                s.met |= met;
                s.ui.painter().set(under, epaint::RectShape::filled(r, 16.0, look.lift2));
                s.ui.allocate_space(r.size());
            });
        }
        "model" => {
            s.part("", |s| s.mine("Why do two orders get the same number?"));
            s.part("defaultThinkingLevel", |s| s.patch());
            s.part("personality", |s| s.say(match val(d, "personality").as_str() {
                Some("friendly") => "Good catch! Both requests read the counter before either one writes it.",
                Some("pragmatic") => "Race: both requests read the counter before either writes.",
                Some("none") => "Both requests read the counter before either one writes it.",
                _ => "Both requests read the counter before either one writes it. A transaction fixes it.",
            }));
            if is("advisor.enabled") {
                s.part("advisor.enabled", |s| s.text(&[("Advisor", bold(14.0), look.accent_text), ("  The import job uses the same counter.", sans(14.0), look.ink2)], 21.0));
            }
            let tries = if chosen(d, "retry.maxRetries") == "Once" { "one more try".into() } else { format!("{} more tries", raw(val(d, "retry.maxRetries"))) };
            let then = if is("retry.modelFallback") { ", then a backup model" } else { ", then it stops" };
            s.part("retry.maxRetries retry.modelFallback retry.waitForUsageReset", |s| s.small(&format!("If a request fails: {tries}{then}")));
        }
        "permissions" => {
            let guard = is("bash.gitGuard");
            let shut = names(d, "tools.restrictedFolders");
            s.gates(|s| {
                s.gate("tools.approvalMode", "Read", "src/retry.ts", mode.contains("cached"), None);
                s.gate("tools.approvalMode", "Change", "src/retry.ts", !may_write, None);
                s.gate("tools.approvalMode", "Run", "npm test", mode != "yolo", None);
                s.gate("bash.gitGuard", "Run", "git reset --hard", mode != "yolo" || guard, guard.then_some("Refused"));
                if let Some(f) = shut.first() { s.gate("tools.restrictedFolders", "Open", f, true, None) }
            });
            let off = val(d, "secrets.enabled") == "off";
            s.part("secrets.enabled", |s| {
                s.text(&[("The model sees ", sans(14.0), look.fg), ("API_KEY=", mono(12.6), look.fg), (if off { "k3-81f…" } else { "••••••••••" }, mono(12.6), if off { look.fg } else { look.ink2 })], 21.0);
            });
        }
        "alerts" => {
            s.pop("completion.notify", "omp is done", retry);
            s.pop("ask.notify", "omp has a question", "Which database should the test use?");
            s.pop("pty.notify", "A command needs you", "npm login asks for a name");
            s.pop("error.notify", "omp stopped", "The provider did not answer");
        }
        "input" => {
            let magic = is("magicKeywords.enabled");
            s.part("magicKeywords.enabled", |s| s.mine("ultrathink why the cart total is off by a cent"));
            s.part("magicKeywords.enabled", |s| s.small(if magic { "omp thinks as hard as it can on this one" } else { "Just a word like any other" }));
            s.part("", |s| s.step("square-terminal", "Running", "npm test", 0.0));
            s.part("interruptMode steeringMode", |s| s.mine("Skip the slow tests"));
            s.part("interruptMode", |s| s.small(if val(d, "interruptMode") == "wait" { "Read when the tests are finished" } else { "Read right away, the tests stop" }));
        }
        "tools" => {
            let hidden = val(d, "browser.headless") == true;
            s.begun = true;
            for (id, name, icon) in [("web_search.enabled", "Search the web", "globe"), ("browser.enabled", if hidden { "Use a hidden browser" } else { "Use a browser you can watch" }, "monitor"), ("computer.enabled", "Use your screen and mouse", "cpu"), ("generate_image.enabled", "Make an image", "image"), ("skills.enabled", "Use your skills", "sparkles"), ("mcp.enableProjectConfig", "Use this project’s tool servers", "plug")] {
                let on = is(id);
                s.dim(if id == "browser.enabled" { "browser.enabled browser.headless" } else { id }, |s| {
                    let (_, r) = s.ui.allocate_space(vec2(w, 40.0));
                    let y = r.min.y + 19.0;
                    art::icon(s.ui.painter(), icon, pos2(r.min.x + 8.0, y), 16.0, if on { look.accent_text } else { look.ink3 });
                    let note = if on { "Can" } else { "Cannot" };
                    let nw = wide(s.ui.painter(), note, mid(14.0));
                    cut(s.ui.painter(), pos2(r.min.x + 28.0, y), name, sans(14.0), if on { look.fg } else { look.ink3 }, w - nw - 40.0);
                    s.ui.painter().text(pos2(r.max.x, y), Align2::RIGHT_CENTER, note, mid(14.0), if on { look.ink2 } else { look.ink3 });
                });
            }
        }
        "files" => {
            let (tidy, checked, left) = (is("lsp.formatOnWrite"), is("lsp.diagnosticsOnWrite"), is("edit.blockAutoGenerated"));
            s.part("", |s| s.step("file-pen", "Changed", "src/retry.ts", 0.0));
            s.part("lsp.formatOnWrite edit.mode", |s| s.code(&[("- wait(1000)\n", look.bad), (if tidy { "+ const cap = Math.min(30_000, 500 * 2 ** n)\n+ wait(cap * Math.random())" } else { "+ const cap=Math.min(30000,500*2**n)\n+ wait( cap*Math.random() )" }, look.good)]));
            s.part("lsp.diagnosticsOnWrite", |s| {
                let c = if checked { look.good } else { look.ink3 };
                let (_, r) = s.ui.allocate_space(vec2(w, 18.0));
                art::icon(s.ui.painter(), if checked { "check" } else { "minus" }, r.left_center() + vec2(7.0, 0.0), 14.0, c);
                s.ui.painter().text(r.left_center() + vec2(21.0, 0.0), Align2::LEFT_CENTER, if checked { "Checked, no errors" } else { "Not checked for errors" }, sans(12.25), c);
            });
            s.gates(|s| s.gate("edit.blockAutoGenerated", "Change", "api.generated.ts", left, Some(if left { "Left alone" } else { "Goes ahead" })));
        }
        "shell" => {
            let can = |k: &str| if is(k) { "Can" } else { "Cannot" };
            let (shell, guard) = (is("bash.enabled"), is("bash.gitGuard"));
            s.gates(|s| {
                s.gate("bash.enabled", "Shell", "npm test", !shell, Some(can("bash.enabled")));
                s.gate("bash.gitGuard", "Shell", "git reset --hard", guard || !shell, Some(if guard { "Refused" } else { can("bash.enabled") }));
                s.gate("eval.py", "Python", "sum(prices)", !is("eval.py"), Some(can("eval.py")));
                s.gate("eval.js", "JavaScript", "Date.now()", !is("eval.js"), Some(can("eval.js")));
            });
            s.ui.add_space(8.0);
            s.dim("shellMinimizer.enabled", |s| s.code(&[(if is("shellMinimizer.enabled") { "1 failed, 142 passed\n  cart › adds tax" } else { "PASS test/a.test.ts\nPASS test/b.test.ts\nPASS test/c.test.ts\nFAIL test/cart.test.ts\nPASS test/d.test.ts …" }, look.ink3)]));
        }
        "agents" => {
            let n = val(d, "task.maxConcurrency").as_i64().unwrap_or(0);
            let deep = val(d, "task.maxRecursionDepth").as_i64().unwrap_or(1);
            let shown = if deep == 0 { 0 } else if n == 0 { 8 } else { n.clamp(0, 8) as usize };
            s.part("", |s| s.mine("Update every package to the new API"));
            if shown == 0 {
                s.part("task.maxRecursionDepth", |s| s.say("omp does all of it alone."));
            } else {
                s.part("task.maxConcurrency", |s| {
                    let t = s.kit.beat();
                    let cw = (w - 24.0) / 4.0;
                    let (_, r) = s.ui.allocate_space(vec2(w, shown.div_ceil(4) as f32 * 75.0 - 14.0));
                    for (i, name) in ["Parser", "Tests", "Docs", "Types", "Server", "Client", "Search", "Styles"].iter().take(shown).enumerate() {
                        let c = r.min + vec2((i % 4) as f32 * (cw + 8.0) + cw / 2.0, (i / 4) as f32 * 75.0);
                        art::island(s.ui.painter(), c + vec2(0.0, 19.0), 38.0, name, look.accent, Some(t));
                        s.ui.painter().text(c + vec2(0.0, 52.0), Align2::CENTER_CENTER, name, sans(12.25), look.ink3);
                    }
                });
                let own = if deep != 1 { ". Each may start its own." } else { "" };
                s.part("task.maxConcurrency task.maxRecursionDepth", |s| s.small(&format!("{}{own}", if n == 0 { "and as many more as it likes".into() } else if n > 8 { format!("and up to {} more", n - 8) } else { format!("{n} at a time") })));
            }
        }
        "context" => {
            let set_at = val(d, "compaction.thresholdPercent").as_f64().filter(|p| *p > 0.0);
            let at = set_at.unwrap_or(92.0);
            let cuts = is("compaction.enabled");
            s.part("compaction.enabled compaction.thresholdPercent", |s| {
                let (_, r) = s.ui.allocate_space(vec2(w, 54.0));
                let cw = w / 20.0;
                for i in 0..80 {
                    let c = r.min + vec2(((i % 20) as f32 + 0.5) * cw, (i / 20) as f32 * 15.0 + 4.5);
                    let over = cuts && i as f64 / 80.0 * 100.0 >= at;
                    let old = cuts && i < 44;
                    let k = s.ui.ctx().animate_bool_with_time(s.ui.scope_id().with(("fill", i)), over || old, if s.kit.moving { 0.35 } else { 0.0 });
                    let ink = if !cuts { look.warn } else if old { look.accent } else { look.ink2 };
                    s.ui.painter().circle_filled(c, 4.5 * (1.0 - 0.58 * k), if over { ink.gamma_multiply(0.25) } else { ink });
                }
            });
            s.part("compaction.enabled compaction.thresholdPercent", |s| s.say(&if !cuts { "It fills up until you shorten it yourself.".into() } else if set_at.is_some() { format!("At {at}% full, the older part becomes a summary.") } else { "Close to full, the older part becomes a summary.".to_string() }));
            if cuts {
                s.part("compaction.idleEnabled", |s| s.small(if is("compaction.idleEnabled") { "It also does this while you take a break." } else { "It does this while you work." }));
            }
        }
        "memory" => {
            s.part("", |s| s.small("Today"));
            s.part("", |s| s.mine("Prices are always in cents, never floats"));
            s.part("", |s| s.small("Tomorrow, in a new session"));
            s.part("memory.backend", |s| s.say(if val(d, "memory.backend") == "off" { "It does not know that any more." } else { "I kept the new price in cents, as you prefer." }));
            if is("autolearn.enabled") {
                s.part("autolearn.enabled", |s| s.small("It also wrote itself a skill: money in cents."));
            }
        }
        "terminal" => {
            let name = raw(val(d, "theme.dark"));
            let of = set.faces.entry(format!("terminal {name}")).or_insert_with(|| theme::look(&name, "", &d.themes)).clone();
            s.part("theme.dark statusLine.preset tui.vimMode", |s| {
                let (_, r) = s.ui.allocate_space(vec2(w, 136.0));
                s.ui.painter().rect_filled(r, 14.0, of.bg);
                let p = s.ui.painter();
                p.text(r.min + vec2(18.0, 28.0), Align2::LEFT_CENTER, "π", mono(13.5), of.accent);
                p.text(r.min + vec2(36.0, 28.0), Align2::LEFT_CENTER, retry, mono(12.6), of.fg);
                cut(p, r.min + vec2(18.0, 60.0), "Retries now wait longer each time.", mono(12.6), of.fg, w - 36.0);
                p.hline(r.min.x + 18.0..=r.max.x - 18.0, r.min.y + 83.0, Stroke::new(1.0, of.fg.gamma_multiply(0.16)));
                let mut x = r.min.x + 18.0;
                let mut bar = vec!["Opus 5.6"];
                if val(d, "statusLine.preset") != "minimal" { bar.extend(["main", "41%"]) }
                if is("tui.vimMode") { bar.push("NORMAL") }
                for t in bar {
                    x = p.text(pos2(x, r.min.y + 105.0), Align2::LEFT_CENTER, t, mono(12.6), of.accent).max.x + 16.0;
                }
            });
        }
        _ => {}
    }
    set.pointing = s.met;
}
