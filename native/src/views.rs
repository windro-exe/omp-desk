//! The commands that list or tell something, as views: what omp prints for them, with its actions beside it.
//! `src/views.json` says how each is read; the phone's page shows the same ones from the same file.
use crate::{
    composer::pill,
    desk::{Desk, Hand, View},
    form::*,
    pen::*,
};
use eframe::egui::*;
use regex_lite::Regex;
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

static VIEWS: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../../src/views.json")).expect("our own file"));
/// How the command of this name is shown, if it has a view.
pub fn of(name: &str) -> Option<&'static Value> {
    VIEWS.get(name)
}
fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v[key].as_array().into_iter().flatten()
}
fn rule(v: &Value, key: &str) -> Option<Regex> {
    v[key].as_str().map(|r| Regex::new(&format!("(?m){r}")).expect("our own rule"))
}

// ---- reading, the same as in src/views.ts ----

/// Fills in what is between braces. A piece with nothing to fill in is left out.
fn fill<'a>(pieces: impl Iterator<Item = &'a str>, f: &Value) -> Vec<String> {
    static SLOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{(\w+)\}").unwrap());
    let full = |p: &&str| SLOT.captures_iter(p).all(|c| !s(f, &c[1]).is_empty());
    pieces.filter(full).map(|p| SLOT.replace_all(p, |c: &regex_lite::Captures| s(f, &c[1]).to_string()).into_owned()).collect()
}
fn texts<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a str> {
    list(v, key).filter_map(Value::as_str)
}
/// What is typed into a form, as omp's line; nothing while something is missing.
fn line_of(form: &Value, typed: &HashMap<String, String>) -> Option<String> {
    let mut f = Map::new();
    for x in list(form, "fields") {
        let first = x["pick"][0][0].as_str().unwrap_or_default();
        let mut t = typed.get(s(x, "key")).map_or(first, |t| t.trim()).lines().map(str::trim).collect::<Vec<_>>().join(" ");
        if x["word"] == true {
            t = t.split_whitespace().collect::<Vec<_>>().join("-");
        }
        if t.is_empty() && x["may"] != true {
            return None;
        }
        if x["quote"] == true && t.contains(char::is_whitespace) {
            t = format!("\"{t}\"");
        }
        let low = t.to_lowercase();
        let web = low.starts_with("http://") || low.starts_with("https://");
        f.insert(x["as"][usize::from(!web)].as_str().unwrap_or(s(x, "key")).into(), t.into());
    }
    Some(fill(texts(form, "line"), &f.into()).join(" "))
}
fn fits(act: &Value, f: &Value) -> bool {
    act["if"].as_object().into_iter().flatten().all(|(k, l)| l.as_array().is_some_and(|l| l.iter().any(|x| x == s(f, k))))
}
/// The rows in what omp printed. `rest` is what could not be read, to be shown as it is.
fn read(p: &Value, text: &str) -> Value {
    let t = text.trim();
    let plain = |t: &str| json!({ "rows": [], "rest": t });
    if rule(p, "none").is_some_and(|r| r.is_match(t)) {
        return json!({ "rows": [], "rest": "", "none": true });
    }
    match s(p, "kind") {
        "text" | "log" => return plain(t),
        "json" => {
            let Ok(Value::Array(all)) = serde_json::from_str(t) else { return plain(t) };
            let word = |v: Value| match v {
                Value::String(s) => s,
                Value::Object(_) | Value::Array(_) | Value::Null => String::new(),
                v => v.to_string(),
            };
            let rows: Vec<Value> = all.into_iter().filter_map(|o| if let Value::Object(o) = o { Some(o.into_iter().map(|(k, v)| (k, word(v).into())).collect::<Map<_, _>>().into()) } else { None }).collect();
            return json!({ "rows": rows, "rest": "" });
        }
        _ => {}
    }
    let (row, skip) = (rule(p, "row").expect("a list has rows"), rule(p, "skip"));
    let lines: Vec<&str> = match p["split"].as_array() {
        Some(x) => Regex::new(x[0].as_str().unwrap_or_default()).expect("our own rule").find(t).map_or(t, |m| &t[m.end()..]).split(x[1].as_str().unwrap_or_default()).collect(),
        None => text.trim_end().lines().collect(),
    };
    let (mut rows, mut rest): (Vec<Map<String, Value>>, Vec<&str>) = (vec![], vec![]);
    for l in lines {
        if skip.as_ref().is_some_and(|r| r.is_match(l)) {
            continue;
        }
        if let Some(c) = row.captures(l) {
            rows.push(row.capture_names().flatten().map(|n| (n.into(), c.name(n).map_or("", |m| m.as_str().trim()).into())).collect());
        } else if let Some(last) = rows.last_mut().filter(|_| p["more"] == true) {
            let was = last.get("more").and_then(Value::as_str).unwrap_or_default();
            let more = [was, l.trim_start_matches([' ', '│', '|'])].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
            last.insert("more".into(), more.into());
        } else if !l.trim().is_empty() {
            rest.push(l);
        }
    }
    // Nothing known in it: omp words it differently now.
    let rest = if rest.is_empty() && rows.is_empty() { t.into() } else { rest.join("\n") };
    json!({ "rows": rows, "rest": rest })
}
/// What an action has to say, without the list that some print again after it.
fn answer(view: &Value, text: &str) -> String {
    let known: Vec<Regex> = list(view, "parts").flat_map(|p| [rule(p, "row"), rule(p, "skip")]).flatten().collect();
    text.lines().filter(|l| !known.iter().any(|r| r.is_match(l))).collect::<Vec<_>>().join("\n").trim().into()
}
/// A changelog, version by version.
fn versions(text: &str) -> Vec<(String, &str)> {
    let starts: Vec<usize> = text.match_indices("## ").map(|m| m.0).filter(|i| *i == 0 || text.as_bytes()[i - 1] == b'\n').collect();
    let ends = starts.iter().skip(1).copied().chain([text.len()]);
    starts.iter().zip(ends).map(|(a, b)| text[a + 3..b].split_once('\n').unwrap_or((&text[a + 3..b], ""))).map(|(n, t)| (n.replace(['[', ']'], "").trim().into(), t.trim())).collect()
}

/// Commands whose own screen says more than their print.
const SCREENS: [&str; 20] = ["model", "switch", "effort", "context", "usage", "compact", "goal", "loop", "todo", "plugins", "marketplace", "plan", "fast", "slow", "advisor", "add-dir", "remove-dir", "omfg", "tan", "schedule"];
/// The view a typed line opens, and what it already says there: a complaint goes to where its rule is written.
pub fn opens(line: &str) -> Option<(&str, &str)> {
    let said = line.trim().strip_prefix("/omfg").filter(|t| t.starts_with(char::is_whitespace)).map(str::trim).filter(|t| *t != "stop");
    said.map(|t| ("omfg", t)).or_else(|| looks_at(line).map(|n| (n, "")))
}
/// A rule as omp writes its file: its name, what it is about, its rows and its text. Nothing while it is still on the way.
#[allow(clippy::type_complexity)]
pub fn rule_of(text: &str) -> Option<(String, String, Vec<(&'static str, Vec<String>)>, String)> {
    let (top, body) = text.trim().strip_prefix("---\n")?.split_once("\n---")?;
    let get = |key: &str| -> Vec<String> {
        let Some(v) = top.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':')).map(str::trim) else { return vec![] };
        match serde_json::from_str(v) {
            Ok(Value::Array(l)) => l.iter().map(|x| x.as_str().map_or(x.to_string(), String::from)).collect(),
            Ok(Value::String(s)) => vec![s],
            _ => vec![v.into()],
        }
    };
    let one = |key: &str| get(key).into_iter().next().unwrap_or_default();
    let rows = [("Pattern", [get("condition"), get("astCondition")].concat()), ("Question", get("question")), ("Watches", get("scope"))];
    Some((one("name"), one("description"), rows.into_iter().filter(|r| !r.1.is_empty()).collect(), body.trim().into()))
}
/// The command that a typed line only wants to look at; with anything to do in it, omp gets the line.
pub fn looks_at(line: &str) -> Option<&str> {
    let mut parts = line.trim().strip_prefix('/').filter(|l| !l.contains('\n'))?.split_whitespace();
    let (name, sub) = (parts.next()?, parts.next());
    if parts.next().is_some() || !line.trim()[1..].starts_with(name) {
        return None;
    }
    let looks = if SCREENS.contains(&name) { sub.is_none() } else { texts(of(name)?, "opens").any(|x| x == sub.unwrap_or_default().to_lowercase()) };
    looks.then_some(name)
}

// ---- asking ----

/// One line at a time: what omp prints goes to whoever asked last.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
async fn ask(h: &Hand, id: &str, line: &str) -> Result<String, String> {
    let _turn = TURN.lock().await;
    let r = h.run_command(id, line).await;
    let said = h.with(|d| d.capture.take()).map_or(String::new(), |c| strip(&c.lines.join("\n")));
    r.map(|_| said)
}

#[derive(Default)]
struct Doing {
    at: String,
    said: Option<(String, String)>,
    /// The form that was sent went through.
    sent: bool,
    shut: bool,
}
/// What is typed and chosen in the open view.
#[derive(Default)]
pub struct State {
    typed: HashMap<String, String>,
    tab: usize,
    sure: String,
    find: String,
    open: bool,
    doing: Arc<Mutex<Doing>>,
}

/// Runs a line and says, where it was asked for, what came of it.
fn run(kit: &Kit, st: &State, view: &'static Value, id: &str, key: &str, line: String, at: &str, shut: Option<&'static str>) {
    let mut now = st.doing.lock().unwrap();
    if !now.at.is_empty() {
        return;
    }
    *now = Doing { at: at.into(), ..Doing::default() };
    let (h, known, doing, id, key, at) = (kit.hand.clone(), kit.kept.known.clone(), st.doing.clone(), id.to_string(), key.to_string(), at.to_string());
    kit.hand.run(async move {
        let r = ask(&h, &id, &line).await;
        if let Some(t) = known.lock().unwrap().get_mut(&key) {
            t.stale();
        }
        *doing.lock().unwrap() = Doing { said: r.as_ref().ok().map(|t| (at, answer(view, t))), sent: r.is_ok(), shut: shut.is_some_and(|s| r.as_ref().is_ok_and(|t| t.contains(s))), ..Doing::default() };
        h.with(|_| ());
        r.map(drop)
    });
}

struct Page<'a> {
    view: &'static Value,
    id: &'a str,
    key: String,
    place: Where<'a>,
    w: f32,
}
impl Page<'_> {
    fn word<'t>(&self, t: &'t str) -> &'t str
    where
        Self: 't,
    {
        self.view["words"][t].as_str().unwrap_or(t)
    }
    fn plain(&self, ui: &mut Ui, kit: &mut Kit, text: &str, left: f32) {
        let ink = crate::card::note_ink(kit.look);
        reply(ui, kit, &crate::convo::as_printed(text), left, self.w - left * 2.0, ink, self.place);
    }
    fn quiet(&self, ui: &mut Ui, kit: &Kit, text: &str) {
        words(ui, kit, say(text, sans(14.0), 21.0, kit.look.ink3, self.w), 0.0);
    }
    fn said(&self, ui: &mut Ui, kit: &mut Kit, st: &State, at: &str) {
        let text = {
            let d = st.doing.lock().unwrap();
            if d.at == at { "Working…".into() } else { d.said.as_ref().filter(|x| x.0 == at).map_or(String::new(), |x| x.1.clone()) }
        };
        if text.is_empty() {
            return;
        }
        ui.add_space(8.0);
        let (from, plate) = (ui.cursor().min, ui.painter().add(Shape::Noop));
        ui.add_space(8.0);
        self.plain(ui, kit, &text, 12.0);
        ui.add_space(8.0);
        ui.painter().set(plate, epaint::RectShape::filled(Rect::from_min_max(from, pos2(from.x + self.w, ui.cursor().min.y)), 11.0, kit.look.wash));
    }
    /// The actions of a row, or of the whole view.
    fn acts(&self, ui: &mut Ui, kit: &mut Kit, st: &mut State, acts: &[&'static Value], f: &Value, at: &str) {
        let from = ui.cursor().min;
        let (mut x, mut y) = (0.0, 0.0);
        for a in acts {
            let key = format!("{at} {}", s(a, "label"));
            let asks = st.sure == key;
            let text = if asks { s(a, "sure") } else { s(a, "label") };
            let bw = wide(ui.painter(), text, mid(14.0)) + 32.0;
            if x > 0.0 && x + bw > self.w {
                (x, y) = (0.0, y + 42.0);
            }
            let hit = pill(ui, kit, from + vec2(x, y), text, false, asks);
            x += bw + 6.0;
            if hit.clicked() {
                if a["sure"].is_string() && !asks {
                    st.sure = key;
                } else {
                    st.sure.clear();
                    run(kit, st, self.view, self.id, &self.key, fill([s(a, "line")].into_iter(), f).concat(), at, a["shut"].as_str());
                }
            } else if asks && ui.input(|i| i.pointer.any_pressed()) && !hit.hovered() {
                st.sure.clear();
            }
        }
        ui.allocate_space(vec2(self.w, y + 36.0));
    }
    fn row(&self, ui: &mut Ui, kit: &mut Kit, st: &mut State, p: &'static Value, f: &Value) {
        let look = kit.look;
        let name = fill([p["name"].as_str().unwrap_or("{name}")].into_iter(), f).concat();
        let at = format!("{} {name}", s(p, "load"));
        let (switch, stops) = (&p["switch"], texts(&p["steps"]["by"], s(f, "name")).collect::<Vec<_>>());
        let w = self.w - if !stops.is_empty() { 216.0 } else if switch.is_object() { 60.0 } else { 0.0 };
        let top = ui.cursor().min;
        if !stops.is_empty() {
            ui.add_space(11.0);
        }
        let title = words(ui, kit, say(self.word(&name), mid(14.0), 21.0, look.fg, w), 0.0);
        let tags: Vec<String> = fill(texts(p, "tags"), f).iter().map(|t| self.word(t.trim_start_matches('(').trim_end_matches(')')).to_string()).collect();
        let long: f32 = tags.iter().map(|t| wide(ui.painter(), t, sans(12.25)) + 22.0).sum();
        let (mut x, mut y) = (title.galley.size().x + 10.0, title.at.y + 10.5);
        if title.galley.rows.len() > 1 || x + long > w {
            (x, y) = (0.0, ui.cursor().min.y + 13.0);
            if !tags.is_empty() {
                ui.add_space(27.0);
            }
        }
        for t in &tags {
            let r = Rect::from_min_size(pos2(top.x + x, y - 11.0), vec2(wide(ui.painter(), t, sans(12.25)) + 16.0, 22.0));
            ui.painter().rect_filled(r, 7.0, look.wash);
            ui.painter().text(r.center(), Align2::CENTER_CENTER, t, sans(12.25), look.ink2);
            x += r.width() + 6.0;
        }
        let note = fill(texts(p, "note"), f).join(" · ");
        if !note.is_empty() {
            ui.add_space(2.0);
            words(ui, kit, say(&note, sans(14.0), 20.0, look.ink3, w), 0.0);
        }
        if switch.is_object() {
            let on = s(f, s(switch, "field")) == s(switch, "is");
            let y = (top.y + ui.cursor().min.y) / 2.0;
            if toggle(ui, kit, pos2(top.x + self.w, y), &name, on) {
                run(kit, st, self.view, self.id, &self.key, fill([s(switch, if on { "off" } else { "on" })].into_iter(), f).concat(), &at, None);
            }
        }
        if !stops.is_empty() {
            let now = if s(f, "value") == "provider default" { "default" } else { s(f, "value") };
            let mut all = stops;
            if !all.contains(&now) {
                all.push(now);
                all[1..].sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse().unwrap_or(0.0)));
            }
            let names: Vec<&str> = all.iter().map(|t| if *t == "default" { "Default" } else { *t }).collect();
            let i = all.iter().position(|t| *t == now).unwrap_or(0);
            if let Some(to) = steps(ui, kit, pos2(top.x + self.w, top.y + 22.0), &name, &names, i, false) {
                let mut f = f.clone();
                f["value"] = all[to].into();
                run(kit, st, self.view, self.id, &self.key, fill([s(&p["steps"], "line")].into_iter(), &f).concat(), &at, None);
            }
            ui.add_space(14.0);
        }
        let acts: Vec<&'static Value> = list(p, "acts").filter(|a| fits(a, f)).collect();
        if !acts.is_empty() {
            ui.add_space(8.0);
            self.acts(ui, kit, st, &acts, f, &at);
        }
        self.said(ui, kit, st, &at);
        ui.add_space(20.0);
    }
    fn part(&self, ui: &mut Ui, kit: &mut Kit, st: &mut State, p: &'static Value, got: &Value) {
        let look = kit.look;
        if got["none"] == true {
            if p["empty"].is_string() {
                self.quiet(ui, kit, s(p, "empty"));
                ui.add_space(20.0);
            }
            return;
        }
        if p["title"].is_string() {
            self.quiet(ui, kit, s(p, "title"));
            ui.add_space(8.0);
        }
        let rows = || list(got, "rows");
        match s(p, "kind") {
            "facts" => {
                let left = rows().map(|f| wide(ui.painter(), self.word(s(f, "name")), sans(14.0))).fold(0.0, f32::max) + 20.0;
                for f in rows() {
                    let set = words(ui, kit, say(s(f, "value"), sans(14.0), 21.0, look.fg, self.w - left), left);
                    ui.painter().text(pos2(set.at.x - left, set.at.y + 10.5), Align2::LEFT_CENTER, self.word(s(f, "name")), sans(14.0), look.ink3);
                    ui.add_space(8.0);
                }
                ui.add_space(12.0);
            }
            "names" => {
                if rows().count() > 24 {
                    let (_, r) = ui.allocate_space(vec2(self.w, 40.0));
                    search(ui, kit, r, Id::unique("find a tool"), &mut st.find, "Find a tool");
                    ui.add_space(16.0);
                }
                let q = st.find.trim().to_lowercase();
                let mut seen: Vec<&str> = vec![];
                for g in list(p, "groups") {
                    // What is on in one way is not listed as off as well.
                    let names: Vec<&str> = rows().filter(|f| f["on"] == g[0]).map(|f| s(f, "name")).filter(|n| !seen.contains(n)).collect();
                    seen.extend(&names);
                    let names: Vec<&str> = names.into_iter().filter(|n| n.to_lowercase().contains(&q)).collect();
                    if names.is_empty() {
                        continue;
                    }
                    self.quiet(ui, kit, &format!("{}  {}", g[1].as_str().unwrap_or_default(), names.len()));
                    ui.add_space(8.0);
                    let from = ui.cursor().min;
                    let (mut x, mut y) = (0.0, 0.0);
                    for n in names {
                        let cw = wide(ui.painter(), n, mono(12.6)) + 20.0;
                        if x > 0.0 && x + cw > self.w {
                            (x, y) = (0.0, y + 34.0);
                        }
                        let r = Rect::from_min_size(from + vec2(x, y), vec2(cw, 28.0));
                        ui.painter().rect_filled(r, 8.0, look.wash);
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, n, mono(12.6), look.fg);
                        x += cw + 6.0;
                    }
                    ui.allocate_space(vec2(self.w, y + 28.0));
                    ui.add_space(18.0);
                }
            }
            "log" => {
                for (i, (name, text)) in versions(s(got, "rest")).into_iter().enumerate() {
                    let key = format!("version {name}");
                    let open = kit.is_open(&key, i == 0);
                    let (_, r) = ui.allocate_space(vec2(self.w, 36.0));
                    let hit = press(ui, r, ("version", i), &name);
                    arrow(ui, pos2(r.min.x + 7.0, r.center().y), open, hit.id, look.ink3);
                    ui.painter().text(pos2(r.min.x + 24.0, r.center().y), Align2::LEFT_CENTER, &name, mid(14.0), look.fg);
                    if hit.clicked() {
                        kit.turn(&key, !open);
                    }
                    if open {
                        let ink = crate::card::note_ink(look);
                        reply(ui, kit, text, 0.0, self.w, ink, self.place);
                        ui.add_space(12.0);
                    }
                }
            }
            kind => {
                for (i, f) in rows().enumerate() {
                    ui.push_id((s(p, "load"), i), |ui| self.row(ui, kit, st, p, f));
                }
                let rest = s(got, "rest");
                if !rest.is_empty() {
                    self.plain(ui, kit, rest, 0.0);
                    ui.add_space(20.0);
                } else if kind == "text" {
                    self.quiet(ui, kit, "omp printed nothing.");
                    ui.add_space(20.0);
                }
            }
        }
    }
    fn form(&self, ui: &mut Ui, kit: &mut Kit, st: &mut State, form: &'static Value) {
        let (title, verb) = (s(form, "title"), s(form, "verb"));
        let fields: Vec<&Value> = list(form, "fields").collect();
        let one = fields.len() == 1;
        if !one && !st.open {
            let (_, r) = ui.allocate_space(vec2(self.w, 36.0));
            st.open = pill(ui, kit, r.min, title, false, false).clicked();
            return self.said(ui, kit, st, title);
        }
        self.quiet(ui, kit, title);
        ui.add_space(8.0);
        let line = line_of(form, &st.typed);
        let bw = wide(ui.painter(), verb, mid(14.0)) + 32.0;
        let (mut go, mut last) = (false, Rect::NOTHING);
        for x in fields {
            let key = s(x, "key");
            let (_, r) = ui.allocate_space(vec2(self.w, 40.0));
            last = r;
            if let Some(all) = x["pick"].as_array() {
                let names: Vec<&str> = all.iter().map(|o| o[1].as_str().unwrap_or_default()).collect();
                let now = st.typed.get(key).and_then(|t| all.iter().position(|o| o[0] == t.as_str())).unwrap_or(0);
                let right = pos2(r.min.x + pick_width(ui.painter(), &names), r.center().y);
                if let Some(i) = pick(ui, kit, right, title, &names, Some(now)) {
                    st.typed.insert(key.into(), all[i][0].as_str().unwrap_or_default().into());
                }
            } else {
                let r = if one { r.with_max_x(r.max.x - bw - 8.0) } else { r };
                let res = typed(ui, kit, r, Id::unique(("view field", title, key)), st.typed.entry(key.into()).or_default(), s(x, "hint"), false, false);
                go |= res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            ui.add_space(8.0);
        }
        let at = if one { pos2(last.max.x - bw, last.min.y + 2.0) } else { ui.allocate_space(vec2(self.w, 36.0)).1.min };
        go |= pill(ui, kit, at, verb, line.is_some(), false).clicked();
        if let Some(l) = line.filter(|_| go) {
            run(kit, st, self.view, self.id, &self.key, l, title, None);
        }
        self.said(ui, kit, st, title);
    }
}

/// The view of a command. True when it shuts.
pub fn page(ui: &mut Ui, kit: &mut Kit, d: &Desk, v: &View, view: &'static Value, st: &mut State, fresh: bool, w: f32) -> bool {
    let look = kit.look;
    let parts: Vec<&'static Value> = list(view, "parts").collect();
    let me = Page { view, id: &v.id, key: format!("view {} {}", s(view, "title"), v.id), place: Where { cwd: &v.cwd, view: &v.id, explorer: &d.explorer, git: &v.git }, w };
    head(ui, kit, s(view, "title"), s(view, "text"), w);
    if fresh {
        kit.forget(&me.key);
    }
    {
        let mut now = st.doing.lock().unwrap();
        if std::mem::take(&mut now.sent) && now.said.as_ref().is_some_and(|x| list(view, "forms").any(|f| f["title"] == x.0)) {
            (st.open, st.typed) = (false, HashMap::new());
        }
        if now.shut {
            return true;
        }
    }
    let every = view["every"].as_u64();
    if let Some(n) = every {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(n));
    }
    let (h, id) = (kit.hand.clone(), v.id.clone());
    let told = kit.fetch(me.key.clone(), every.unwrap_or(u64::MAX), async move {
        let mut all = Map::new();
        for p in list(view, "parts") {
            let text = ask(&h, &id, s(p, "load")).await?;
            let off = rule(view, "off").is_some_and(|r| r.is_match(&text));
            let mut got = read(p, &text);
            got["off"] = off.into();
            all.insert(s(p, "load").into(), got);
        }
        Ok(all.into())
    });
    let told = match told {
        Some(Ok(t)) => t,
        wait => {
            me.quiet(ui, kit, wait.and_then(Result::err).as_deref().unwrap_or("Asking omp…"));
            return false;
        }
    };
    if parts.iter().any(|p| told[s(p, "load")]["off"] == true) {
        words(ui, kit, say("This is switched off in omp's settings.", sans(14.0), 21.0, look.fg, w), 0.0);
        ui.add_space(12.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        if pill(ui, kit, r.min, "Open its setting", false, false).clicked() {
            (kit.kept.wanted, kit.kept.go) = (Some((String::new(), s(view, "find").into())), Some("settings"));
            return true;
        }
        return false;
    }
    let tabs: Vec<&str> = parts.iter().map(|p| s(p, "tab")).filter(|t| !t.is_empty()).collect();
    if tabs.is_empty() {
        for p in &parts {
            me.part(ui, kit, st, p, &told[s(p, "load")]);
        }
    } else {
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        if let Some(i) = pick(ui, kit, pos2(r.min.x + pick_width(ui.painter(), &tabs), r.center().y), "part", &tabs, Some(st.tab)) {
            st.tab = i;
        }
        ui.add_space(16.0);
        me.part(ui, kit, st, parts[st.tab], &told[s(parts[st.tab], "load")]);
    }
    let has = |a: &&Value| a["needs"].as_u64().is_none_or(|i| told[s(parts[i as usize], "load")]["rows"].as_array().is_some_and(|r| !r.is_empty()));
    let acts: Vec<&'static Value> = list(view, "acts").filter(has).collect();
    if !acts.is_empty() {
        me.acts(ui, kit, st, &acts, &Value::Null, "view");
        me.said(ui, kit, st, "view");
        ui.add_space(20.0);
    }
    for f in list(view, "forms") {
        me.form(ui, kit, st, f);
        ui.add_space(20.0);
    }
    if view["restart"] == true {
        let y = words(ui, kit, say(s(view, "hint"), sans(14.0), 21.0, look.ink3, w), 0.0);
        let at = pos2(y.at.x + y.galley.size().x + 8.0, y.at.y + 10.5);
        if link(ui, kit, at, "Restart it now", look.accent_text).clicked() && !v.busy() {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { h.restart(&id).await });
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The phone's page is tested with the same cases.
    #[test]
    fn reads_what_omp_prints() {
        let all: Vec<Value> = serde_json::from_str(include_str!("../../test/views.json")).unwrap();
        for c in &all {
            assert_eq!(read(&of(s(c, "view")).unwrap()["parts"][c["part"].as_u64().unwrap_or(0) as usize], s(c, "text")), c["want"], "{}", c["name"]);
        }
    }
    #[test]
    fn a_form_becomes_one_line() {
        let line = |view: &str, f: &[(&str, &str)]| line_of(&of(view).unwrap()["forms"][0], &f.iter().map(|x| (x.0.into(), x.1.into())).collect());
        assert_eq!(line("mcp", &[("name", "my docs"), ("at", "https://a.b/mcp")]).unwrap(), "/mcp add my-docs --scope user --url https://a.b/mcp");
        assert_eq!(line("mcp", &[("name", "x"), ("at", "npx -y srv"), ("scope", "project")]).unwrap(), "/mcp add x --scope project -- npx -y srv");
        assert_eq!(line("mcp", &[("name", "x"), ("at", " ")]), None);
        assert_eq!(line("ssh", &[("name", "b"), ("host", "h"), ("key", "C:\\my keys\\id")]).unwrap(), "/ssh add b --host h --key \"C:\\my keys\\id\" --scope user");
    }
    #[test]
    fn a_complaint_goes_to_where_its_rule_is_written() {
        assert_eq!((opens("/omfg"), opens("/omfg stop saying\nsorry ")), (Some(("omfg", "")), Some(("omfg", "stop saying\nsorry"))));
        for l in ["/omfg stop", "/omfgs x", "omfg x"] {
            assert_eq!(opens(l), None, "{l}");
        }
        let (name, about, rows, body) = rule_of("---\nname: no-any\ndescription: \"Never use \\\"any\\\"\"\ncondition: [\": any\", \"\\\\bas any\"]\nscope: \"text\"\n---\n\nUse `unknown`.").unwrap();
        assert_eq!((&*name, &*about, &*body), ("no-any", "Never use \"any\"", "Use `unknown`."));
        assert_eq!(rows, [("Pattern", vec![": any".to_string(), "\\bas any".into()]), ("Watches", vec!["text".into()])]);
        assert_eq!(rule_of("{ \"name\": \"no-a"), None);
    }
    #[test]
    fn only_a_line_that_looks_opens_a_view() {
        for (l, n) in [("/mcp", "mcp"), ("/mcp list", "mcp"), ("/usage", "usage"), ("/session info ", "session")] {
            assert_eq!(looks_at(l), Some(n), "{l}");
        }
        for l in ["/mcp add x", "/mcp test x", "/session delete", "/usage reset", "/plan on", "/nope", "mcp", "/ mcp", "/tools\nx", "/"] {
            assert_eq!(looks_at(l), None, "{l}");
        }
    }
    #[test]
    fn an_answer_comes_without_the_list_after_it() {
        assert_eq!(answer(of("dirs").unwrap(), "Added C:\\x.\nWorkspace directories:\n  C:\\a (working directory)\n  C:\\x"), "Added C:\\x.");
        assert_eq!(versions("## [1.2] - 2026\n\n### Added\n- a\n\n## [1.1]"), [("1.2 - 2026".to_string(), "### Added\n- a"), ("1.1".to_string(), "")]);
    }
}
