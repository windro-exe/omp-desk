//! What omp does beside the conversation: a side agent, a rule or a clean-up, prompts for later, a pause, and a talk.
use crate::{
    art,
    composer::{pill, quietly},
    convo::now_ms,
    desk::{Desk, Hand, Live, View},
    form::*,
    pages::Sheets,
    pen::*,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::f32::consts::TAU;

/// Takes a line and hands it to one of omp's commands.
pub struct Give {
    pub name: &'static str,
    pub icon: &'static str,
    pub title: &'static str,
    pub text: &'static str,
    hint: &'static str,
    go: &'static str,
    empty: bool,
    tests: bool,
}
pub const GIVE: [Give; 5] = [
    Give { name: "tan", icon: "git-fork", title: "Send off a side agent", text: "It knows this conversation, works on its own and reports back. You go on here.", hint: "What should it do?", go: "Send it off", empty: false, tests: false },
    Give { name: "omfg", icon: "scale", title: "Write a rule", text: "Say roughly what omp keeps doing wrong. It writes the full rule, tries it on this conversation and asks you before it saves.", hint: "Stop writing comments that repeat the code", go: "Write the rule", empty: false, tests: false },
    Give { name: "cleanse", icon: "brush-cleaning", title: "Clean up", text: "Runs the project’s own checkers, then sends agents to fix what they find.", hint: "Leave empty to pick a checker, or say what to look for", go: "Start", empty: true, tests: true },
    Give { name: "guided-goal", icon: "target", title: "Find the goal together", text: "omp asks you a few questions, then sets the goal and works until it is met.", hint: "Roughly, what should be true at the end?", go: "Start the talk", empty: true, tests: false },
    Give { name: "ratchet", icon: "gauge", title: "Improve an AI flow", text: "omp builds a measure for one of your AI flows, then improves the flow against it without you.", hint: "Which flow, and what should get better?", go: "Start", empty: true, tests: false },
];

/// How far the clock on the wall is from UTC here, in ms.
fn offset() -> i64 {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Time::*;
        // SAFETY: the structure is plain numbers and is only written to.
        let mut z: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
        let kind = unsafe { GetTimeZoneInformation(&mut z) };
        let more = match kind { 2 => z.DaylightBias, 1 => z.StandardBias, _ => 0 };
        -((z.Bias + more) as i64) * 60_000
    }
    #[cfg(not(windows))]
    0 // shortcut: UTC outside Windows, read the zone once omp desk ships elsewhere.
}
fn told_at(at: f64, now: f64, offset: i64) -> String {
    let (at, now) = (at as i64 + offset, now as i64 + offset);
    let (day, m) = (at.div_euclid(86_400_000), at.rem_euclid(86_400_000) / 60_000);
    let days = (now.div_euclid(86_400_000) - day).abs();
    if days > 6 {
        let date = crate::log::stamp(std::time::UNIX_EPOCH + std::time::Duration::from_millis(at.max(0) as u64));
        let month = date[5..7].parse::<usize>().map_or(0, |m| m - 1);
        return format!("{} {} {:02}:{:02}", &date[8..10], &"JanFebMarAprMayJunJulAugSepOctNovDec"[month * 3..month * 3 + 3], m / 60, m % 60);
    }
    let on = if days == 0 { "" } else { ["Thu ", "Fri ", "Sat ", "Sun ", "Mon ", "Tue ", "Wed "][day.rem_euclid(7) as usize] };
    format!("{on}{:02}:{:02}", m / 60, m % 60)
}
pub fn clock(at: f64) -> String {
    told_at(at, now_ms(), offset())
}
fn span(ms: f64) -> String {
    let m = (ms / 6e4).floor();
    if m >= 60.0 { format!("{} h {} min", (m / 60.0).floor(), m % 60.0) } else if m >= 1.0 { format!("{m} min") } else { format!("{} s", (ms / 1000.0).round().max(0.0)) }
}

const WHEN: [[&str; 2]; 5] = [["30m", "In 30 minutes"], ["1h", "In an hour"], ["3h", "In 3 hours"], ["reset", "When my limit resets"], ["", "At…"]];

/// The dialog of one of `GIVE`.
pub fn giving(ui: &mut Ui, kit: &mut Kit, v: &View, g: &Give, s: &mut Sheets, w: f32) {
    head(ui, kit, g.title, g.text, w);
    let (_, r) = ui.allocate_space(vec2(w, 92.0));
    let id = Id::unique("give");
    if s.fresh || ui.memory(|m| m.focused().is_none()) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let enter = ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
    typed(ui, kit, r, id, &mut s.text, g.hint, false, true);
    ui.add_space(16.0);
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    if g.tests {
        if toggle(ui, kit, pos2(r.min.x + 36.0, r.center().y), "Run the tests too", s.tests) {
            s.tests = !s.tests;
        }
        ui.painter().text(pos2(r.min.x + 48.0, r.center().y), Align2::LEFT_CENTER, "Run the tests too", sans(14.0), kit.look.ink2);
    }
    let bw = wide(ui.painter(), g.go, mid(14.0)) + 32.0;
    let can = g.empty || !s.text.trim().is_empty();
    ui.scope(|ui| {
        if !can {
            ui.set_opacity(0.5);
        }
        if (pill(ui, kit, pos2(r.max.x - bw, r.min.y), g.go, true, false).clicked() || enter) && can {
            let line = [format!("/{}", g.name).as_str(), s.text.trim(), if s.tests { "--tests" } else { "" }].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
            quietly(kit.hand, &v.id, &line);
            kit.kept.sheet = None;
        }
    });
}
/// Whether omp's first question is about the rule it writes.
pub fn rule_asks(v: &View) -> bool {
    v.told()["rule"].is_object() && v.asks.first().and_then(|a| a["title"].as_str()).is_some_and(|t| t.contains("TTSR rule") || t == "Validation")
}
/// A rough complaint, the rule omp makes of it as it is written, and where to keep it.
pub fn rule(ui: &mut Ui, kit: &mut Kit, v: &View, s: &mut Sheets, w: f32) {
    let look = kit.look;
    let run = v.told()["rule"].clone();
    let going = run.is_object();
    let mut send = false;
    if s.fresh {
        let text = kit.kept.chosen.take().and_then(|c| c["text"].as_str().map(String::from)).filter(|t| !t.is_empty());
        send = text.is_some() && !going;
        s.text = text.or_else(|| run["about"].as_str().map(String::from)).unwrap_or_default();
    }
    if going {
        (s.sent, s.had) = (false, true);
    } else if std::mem::take(&mut s.had) && !std::mem::take(&mut s.again) {
        // It is gone once the rule is saved or thrown away.
        kit.kept.sheet = None;
        return;
    }
    if std::mem::take(&mut *s.over.lock().unwrap()) {
        s.sent = false;
    }
    let g = &GIVE[1];
    if !going && !s.sent && !send {
        head(ui, kit, g.title, g.text, w);
        let (_, r) = ui.allocate_space(vec2(w, 92.0));
        let id = Id::unique("give");
        if s.fresh || ui.memory(|m| m.focused().is_none()) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let enter = ui.memory(|m| m.has_focus(id)) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        typed(ui, kit, r, id, &mut s.text, g.hint, false, true);
        ui.add_space(16.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let can = !s.text.trim().is_empty();
        let bw = wide(ui.painter(), g.go, mid(14.0)) + 32.0;
        send = ui.scope(|ui| {
            if !can {
                ui.set_opacity(0.5);
            }
            (pill(ui, kit, pos2(r.max.x - bw, r.min.y), g.go, true, false).clicked() || enter) && can
        }).inner;
    } else {
        head(ui, kit, g.title, s.text.trim(), w);
        let lines: Vec<&str> = run["lines"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let end = run["end"].as_str();
        let (_, r) = ui.allocate_space(vec2(w, 28.0));
        let t = end.is_none().then(|| kit.beat());
        art::island(ui.painter(), r.left_center() + vec2(14.0, 0.0), 28.0, "omfg", match end { None => look.accent, Some("error") => look.bad, _ => look.ink3 }, t);
        cut(ui.painter(), r.left_center() + vec2(40.0, 0.0), lines.first().unwrap_or(&"Starting…"), sans(14.0), look.ink2, w - 40.0);
        ui.add_space(16.0);
        // Of a run that is over, the last line only names its end.
        let draft = lines.get(1..lines.len().saturating_sub(end.is_some() as usize).max(1)).unwrap_or_default().join("\n");
        if let Some((name, about, rows, body)) = crate::views::rule_of(&draft) {
            let label = |ui: &mut Ui, t: &str| drop(ui.painter().text(ui.cursor().min + vec2(0.0, 10.0), Align2::LEFT_CENTER, t, sans(14.0), look.ink3));
            label(ui, "Rule");
            words(ui, kit, say(&name, mid(14.0), 21.0, look.fg, w - 110.0), 110.0);
            words(ui, kit, say(&about, sans(14.0), 21.0, look.ink2, w - 110.0), 110.0);
            for (of, list) in rows {
                ui.add_space(12.0);
                label(ui, of);
                for x in list {
                    words(ui, kit, say(&x, if of == "Question" { sans(14.0) } else { mono(12.6) }, 21.0, look.fg, w - 110.0), 110.0);
                }
            }
            ui.add_space(12.0);
            label(ui, "Tells omp");
            words(ui, kit, say(&body, sans(14.0), 21.0, look.fg, w - 110.0), 110.0);
        } else if !draft.is_empty() {
            let g = ui.painter().layout_job(say(&draft, mono(12.25), 19.6, look.ink2, w - 28.0));
            let (_, r) = ui.allocate_space(vec2(w, g.size().y.min(196.0) + 24.0));
            ui.painter().rect_filled(r, 12.0, look.wash);
            // The end is what is new.
            let r = r.shrink2(vec2(14.0, 12.0));
            ui.painter().with_clip_rect(r.intersect(ui.clip_rect())).galley(pos2(r.min.x, r.max.y - g.size().y), g, look.ink2);
        }
        ui.add_space(20.0);
        if let Some(a) = v.asks.first().filter(|_| rule_asks(v)) {
            let r = Rect::from_min_size(ui.cursor().min - vec2(20.0, 0.0), vec2(w + 40.0, 4000.0));
            // Escape shuts the window and leaves the rule waiting, so only a field to write in takes the keys.
            ui.scope_builder(UiBuilder::new().max_rect(r), |ui| crate::composer::ask(ui, kit, v, a, w + 40.0, a["method"] == "input"));
        } else {
            let (_, r) = ui.allocate_space(vec2(w, 36.0));
            let first = pill(ui, kit, r.min, if end.is_some() { "Try again" } else { "Stop" }, end.is_some(), false);
            let done = end.is_some() && pill(ui, kit, pos2(first.rect.max.x + 6.0, r.min.y), "Done", false, false).clicked();
            if going && (first.clicked() || done) {
                s.again = !done;
                quietly(kit.hand, &v.id, "/omfg stop");
            }
        }
    }
    if send {
        s.sent = true;
        let (h, id, line, over) = (kit.hand.clone(), v.id.clone(), format!("/omfg {}", s.text.trim()), s.over.clone());
        kit.hand.run(async move {
            let r = h.quietly(&id, &line).await;
            // omp says at once that it began, or why it cannot.
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
            *over.lock().unwrap() = true;
            h.with(|_| ());
            r
        });
    }
}
/// Prompts that omp sends by itself at their time.
pub fn later(ui: &mut Ui, kit: &mut Kit, v: &View, s: &mut Sheets, w: f32) {
    let look = kit.look;
    head(ui, kit, "Send later", "omp sends it here at that time, as long as this session is open.", w);
    let (_, r) = ui.allocate_space(vec2(w, 92.0));
    let id = Id::unique("give");
    if s.fresh || ui.memory(|m| m.focused().is_none()) {
        ui.memory_mut(|m| m.request_focus(id));
        s.at = 1;
    }
    typed(ui, kit, r, id, &mut s.text, "Run the full test suite and fix what fails", false, true);
    ui.add_space(14.0);
    let names = WHEN.map(|x| x[1]);
    if let Some(i) = chips(ui, kit, &names, Some(s.at), w, false) {
        s.at = i;
    }
    let own = WHEN[s.at][0].is_empty();
    if own {
        ui.add_space(8.0);
        let (_, r) = ui.allocate_space(vec2(130.0, 40.0));
        typed(ui, kit, r, Id::unique("at"), &mut s.args, "17:30", false, false);
    }
    ui.add_space(16.0);
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    let time = s.args.trim();
    let right = time.split_once(':').is_some_and(|(h, m)| h.parse::<u8>().is_ok_and(|h| h < 24) && m.len() == 2 && m.parse::<u8>().is_ok_and(|m| m < 60));
    let can = !s.text.trim().is_empty() && (!own || right);
    let bw = wide(ui.painter(), "Send later", mid(14.0)) + 32.0;
    if own && !right && !time.is_empty() {
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Write the time as 17:30.", sans(12.25), look.warn);
    }
    ui.scope(|ui| {
        if !can {
            ui.set_opacity(0.5);
        }
        if pill(ui, kit, pos2(r.max.x - bw, r.min.y), "Send later", true, false).clicked() && can {
            quietly(kit.hand, &v.id, &format!("/schedule {} {}", if own { time } else { WHEN[s.at][0] }, s.text.trim().replace('\n', " ")));
            s.text.clear();
        }
    });
    let told = v.told();
    for (i, x) in told["schedule"].as_array().into_iter().flatten().enumerate() {
        if i == 0 {
            ui.add_space(12.0);
        }
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, clock(x["dueAt"].as_f64().unwrap_or(0.0)), sans(14.0), look.accent_text);
        cut(ui.painter(), r.left_center() + vec2(96.0, 0.0), x["text"].as_str().unwrap_or_default(), sans(14.0), look.fg, w - 140.0);
        if ui.push_id(i, |ui| button(ui, kit, pos2(r.max.x - 16.0, r.center().y), 32.0, "x", "Don’t send")).inner.clicked() {
            quietly(kit.hand, &v.id, &format!("/schedule cancel {}", crate::settings::raw(&x["id"])));
        }
    }
}

/// Starts to talk, or ends it.
pub fn talk(h: &Hand, d: &mut Desk, id: &str) {
    let Some(v) = d.view_mut(id) else { return };
    let (h, id, ends) = (h.clone(), id.to_string(), v.live.is_some());
    if !ends {
        v.live = Some(Live { phase: "connecting".into(), ..Live::default() });
    }
    let me = h.clone();
    h.run(async move {
        let r = me.command(&id, if ends { "live_stop" } else { "live_start" }, json!({})).await;
        if r.is_err() && !ends {
            me.with(|d| if let Some(v) = d.view_mut(&id) { v.live = None });
        }
        r
    });
}

/// Everything of this kind that goes on now, above the message box. Gives back where it starts.
pub fn strips(ui: &mut Ui, kit: &mut Kit, v: &View, mut top: f32, x: f32, w: f32) -> f32 {
    let look = kit.look;
    let told = v.told();
    let now = now_ms();
    let mut bar = |ui: &mut Ui, kit: &mut Kit, name: &str, text: &str, small: String, does: &str| {
        top -= 40.0;
        let y = top + 20.0;
        let end = ui.painter().text(pos2(x + 14.0, y), Align2::LEFT_CENTER, name, mid(14.0), look.accent_text).max.x;
        let dw = wide(ui.painter(), does, sans(14.0));
        let hit = link(ui, kit, pos2(x + w - 14.0 - dw, y), does, look.accent_text);
        let sx = ui.painter().text(pos2(x + w - 30.0 - dw, y), Align2::RIGHT_CENTER, small, sans(12.25), look.ink3).min.x;
        cut(ui.painter(), pos2(end + 12.0, y), text, sans(14.0), look.ink2, sx - end - 26.0);
        // The time goes on.
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(1));
        hit.clicked()
    };
    let list: Vec<&Value> = told["schedule"].as_array().into_iter().flatten().collect();
    if let Some(s) = list.iter().min_by(|a, b| a["dueAt"].as_f64().unwrap_or(0.0).total_cmp(&b["dueAt"].as_f64().unwrap_or(0.0))) {
        let more = if list.len() > 1 { format!("All {}", list.len()) } else { "Change".into() };
        if bar(ui, kit, "Later", s["text"].as_str().unwrap_or_default(), format!("in {}", span(s["dueAt"].as_f64().unwrap_or(0.0) - now)), &more) {
            kit.kept.sheet = Some("schedule");
        }
    }
    if let Some(at) = told["paused"].as_f64()
        && bar(ui, kit, "Paused", "Every agent waits at its next step. Nothing is lost.", span(now - at), "Resume")
    {
        quietly(kit.hand, &v.id, "/pause");
    }
    for (key, name, says) in [("rule", "omfg", "Writing a rule"), ("clean", "cleanse", "Cleaning up")] {
        if told[key].is_object() {
            top -= 8.0;
            top -= crate::composer::stand(ui, kit, key, top, x, w, |ui, kit| going(ui, kit, v, &told[key], name, says, w));
        }
    }
    if let Some(l) = &v.live {
        top -= 8.0;
        top -= crate::composer::stand(ui, kit, "talk", top, x, w, |ui, kit| speaking(ui, kit, v, l, w));
    }
    top
}
/// How a run of /cleanse or /omfg goes, from omp's own panel.
fn going(ui: &mut Ui, kit: &mut Kit, v: &View, run: &Value, name: &str, says: &str, w: f32) {
    let look = kit.look;
    let at = ui.max_rect().min;
    // The rule itself has its own window.
    let most = if name == "omfg" { 1 } else { usize::MAX };
    let words_of = |k: &str, by: &str| run[k].as_array().into_iter().flatten().filter_map(Value::as_str).take(most).collect::<Vec<_>>().join(by);
    let over = run["end"].as_str();
    let p = ui.painter();
    let plate = p.add(Shape::Noop);
    let inner = w - 72.0 - if name == "omfg" { 110.0 } else { 62.0 };
    let lines = words_of("lines", "\n");
    let g = (!lines.is_empty()).then(|| p.layout_job(say(&lines, mono(12.25), 19.6, look.ink2, inner)));
    let busy = words_of("busy", ", ");
    let part = run["part"].as_f64().filter(|_| over.is_none());
    let seen = g.as_ref().map_or(0.0, |g| g.size().y.min(118.0) + 4.0);
    let tall = (36.0 + seen + if busy.is_empty() { 0.0 } else { 22.0 } + if part.is_some() { 14.0 } else { 0.0 } + 12.0).max(68.0);
    let r = Rect::from_min_size(at, vec2(w, tall));
    p.set(plate, epaint::RectShape::filled(r, 16.0, look.lift));
    let c = match over { None => look.accent, Some("success") => look.good, Some("error") => look.bad, _ => look.ink3 };
    let t = over.is_none().then(|| kit.beat());
    art::island(ui.painter(), at + vec2(36.0, 34.0), 44.0, name, c, t);
    let x = at.x + 72.0;
    let e = ui.painter().text(pos2(x, at.y + 24.0), Align2::LEFT_CENTER, says, mid(14.0), look.fg).max.x;
    cut(ui.painter(), pos2(e + 10.0, at.y + 24.0), run["about"].as_str().unwrap_or_default(), sans(14.0), look.ink3, x + inner - e - 10.0);
    let mut y = at.y + 38.0;
    if let Some(g) = g {
        // The end of a long report is what is new.
        let seen = seen - 4.0;
        ui.painter().with_clip_rect(Rect::from_min_size(pos2(x, y), vec2(inner, seen))).galley(pos2(x, y + seen - g.size().y), g, look.ink2);
        y += seen + 4.0;
    }
    if !busy.is_empty() {
        cut(ui.painter(), pos2(x, y + 10.0), &busy, sans(12.25), look.accent_text, inner);
        y += 22.0;
    }
    if let Some(k) = part {
        dots(ui.painter(), pos2(x, y + 4.0), inner, k as f32, look.accent, look.hair);
    }
    let does = if over.is_some() { "Done" } else { "Stop" };
    let dw = wide(ui.painter(), does, sans(14.0));
    if link(ui, kit, pos2(r.max.x - 18.0 - dw, at.y + 24.0), does, look.accent_text).clicked() {
        quietly(kit.hand, &v.id, &format!("/{name} stop"));
    }
    if name == "omfg" && link(ui, kit, pos2(r.max.x - 32.0 - dw - wide(ui.painter(), "Open", sans(14.0)), at.y + 24.0), "Open", look.accent_text).clicked() {
        kit.kept.sheet = Some("omfg");
    }
    ui.allocate_space(r.size());
}
/// Rings of dots that swell with the voice: yours from the rim inwards, omp's from the middle out.
fn voice(ui: &Ui, kit: &mut Kit, mid: Pos2, input: f32, output: f32) {
    let t = kit.beat();
    let ease = |k: &str, to: f32| ui.ctx().animate_value_with_time(Id::unique(("voice", k)), to.max(0.0).sqrt(), 0.12);
    let (mine, its) = (ease("in", input), ease("out", output));
    for ring in 0..7 {
        let far = ring as f32 / 6.0;
        let (a, b) = (mine * far, its * (1.0 - far * 0.7));
        let c = if b > a { kit.look.accent } else { kit.look.fg }.gamma_multiply((0.28 + a + b).min(1.0));
        let n = if ring == 0 { 1 } else { ring * 6 };
        for i in 0..n {
            let q = i as f32 / n as f32 * TAU + ring as f32 * 0.26;
            let push = a.max(b) * (0.6 + 0.4 * (t * 7.0 + i as f32 * 1.7 + ring as f32 * 2.1).sin());
            ui.painter().circle_filled(mid + vec2(q.cos(), q.sin()) * far * 39.0, 0.9 + push * 4.0, c);
        }
    }
}
fn speaking(ui: &mut Ui, kit: &mut Kit, v: &View, l: &Live, w: f32) {
    let look = kit.look;
    let r = Rect::from_min_size(ui.max_rect().min, vec2(w, 112.0));
    ui.painter().rect_filled(r, 16.0, look.lift);
    voice(ui, kit, r.min + vec2(58.0, 56.0), l.input, l.output);
    let x = r.min.x + 116.0;
    let end = r.max.x - 14.0 - wide(ui.painter(), "End", mid(14.0)) - 32.0;
    let room = end - 50.0 - x;
    let phase = match l.phase.as_str() { "connecting" => "Connecting…", "listening" => "Listening", "working" => "Working on it", "speaking" => "Speaking", "muted" => "You are muted", "error" => "Something went wrong", p => p };
    ui.painter().text(pos2(x, r.min.y + 26.0), Align2::LEFT_CENTER, phase, mid(14.0), look.fg);
    if l.said.is_empty() {
        let g = ui.painter().layout_job(say("Speak as you would to a colleague. omp answers aloud and works in this session.", sans(14.0), 20.3, look.ink2, room));
        ui.painter().galley(pos2(x, r.min.y + 40.0), g, look.ink2);
    }
    for (i, s) in l.said.iter().skip(l.said.len().saturating_sub(2)).enumerate() {
        cut(ui.painter(), pos2(x, r.min.y + 52.0 + i as f32 * 24.0), &s.text.replace('\n', " "), sans(14.0), if s.role == "user" { look.ink3 } else { look.ink2 }, room);
    }
    let muted = l.phase == "muted";
    let say = |kind: &'static str, args: Value| {
        let (h, id) = (kit.hand.clone(), v.id.clone());
        kit.hand.run(async move { h.rpc(&id, kind, args).await });
    };
    if button(ui, kit, pos2(end - 26.0, r.center().y), 36.0, if muted { "mic-off" } else { "mic" }, if muted { "Unmute" } else { "Mute" }).clicked() {
        say("live_mute", json!({ "muted": !muted }));
    }
    if pill(ui, kit, pos2(end, r.center().y - 18.0), "End", false, false).clicked() {
        say("live_stop", json!({}));
    }
    ui.allocate_space(r.size());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        // 2026-12-26 is a Saturday.
        let at = 1_798_243_200_000.0;
        assert_eq!(told_at(at + 17.5 * 36e5, at, 0), "17:30");
        assert_eq!(told_at(at + 25.0 * 36e5, at, 0), "Sun 01:00");
        assert_eq!(told_at(at + 23.0 * 36e5, at + 20.0 * 36e5, 7_200_000), "Sun 01:00");
        assert_eq!([500.0, 61e3, 3.7e6].map(span), ["1 s", "1 min", "1 h 1 min"]);
    }
}
