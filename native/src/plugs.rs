//! omp's plugins and skills: what is here and what it adds, its switches and settings, and where to get more.
use crate::{
    art,
    composer::{pill, rank},
    convo::Level,
    desk::{Desk, Hand, Join},
    form::*,
    pen::*,
    settings::{raw, title3},
};
use eframe::egui::*;
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

// ---- what plugins add to the app itself (docs/plugins.md); they only ever send their own slash commands ----

#[derive(Clone, Debug, PartialEq)]
pub struct Flip {
    pub from: String,
    pub name: String,
    pub say: String,
    pub icon: String,
    pub on: String,
    pub off: String,
    pub status: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    pub from: String,
    pub name: String,
    pub icon: String,
    pub run: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub id: &'static str,
    pub from: String,
    pub label: String,
    pub icon: String,
    pub widget: String,
    pub run: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Added {
    pub switches: Vec<Flip>,
    pub buttons: Vec<Press>,
    pub panels: Vec<Pane>,
}
fn line(v: &Value, most: usize) -> String {
    strip(v.as_str().unwrap_or_default()).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}
/// A slash command on one line, or nothing.
fn slash(v: &Value) -> String {
    static LINE: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| regex_lite::Regex::new(r"^/[A-Za-z0-9_:.-]+( [^\r\n]*)?$").unwrap());
    v.as_str().filter(|t| LINE.is_match(t)).unwrap_or_default().into()
}
/// Panels are known by names that last as long as the app; there are only ever a few.
pub fn known(id: &str) -> &'static str {
    static ALL: Mutex<Vec<&'static str>> = Mutex::new(vec![]);
    let mut all = ALL.lock().unwrap();
    all.iter().copied().find(|k| *k == id).unwrap_or_else(|| {
        all.push(Box::leak(id.to_string().into_boxed_str()));
        all[all.len() - 1]
    })
}
/// Reads what `omp plugin list` and the files say. Anything half filled in is left out.
fn added_by(all: &Value) -> Added {
    let mut from: Vec<(String, &Value)> = vec![];
    for p in list(&all["npm"]).filter(|p| p["enabled"] == true) {
        from.push((p["manifest"]["name"].as_str().or(p["name"].as_str()).unwrap_or_default().into(), &p["parts"]["desk"]));
    }
    for p in list(&all["marketplace"]).filter(|p| p["entries"][0]["enabled"] != false) {
        from.push((split(p["id"].as_str().unwrap_or_default()).0.into(), &p["parts"]["desk"]));
    }
    from.push(("Your own".into(), &all["desk"]));
    let mut a = Added::default();
    for (from, desk) in from {
        let of = |k: &str| desk[k].as_array().into_iter().flatten().take(8);
        a.switches.extend(of("switches").map(|x| Flip { from: from.clone(), name: line(&x["name"], 24), say: line(&x["say"], 120), icon: line(&x["icon"], 40), on: slash(&x["on"]), off: slash(&x["off"]), status: line(&x["status"], 80) }).filter(|f| ![&f.name, &f.on, &f.off, &f.status].iter().any(|t| t.is_empty())));
        a.buttons.extend(of("buttons").map(|x| Press { from: from.clone(), name: line(&x["name"], 40), icon: line(&x["icon"], 40), run: slash(&x["run"]) }).filter(|b| !b.name.is_empty() && !b.run.is_empty()));
        a.panels.extend(of("panels").map(|x| { let label = line(&x["name"], 24); Pane { id: known(&format!("add:{from}/{label}")), from: from.clone(), label, icon: line(&x["icon"], 40), widget: line(&x["widget"], 80), run: slash(&x["run"]) } }).filter(|p| !p.label.is_empty() && !p.widget.is_empty()));
    }
    a
}
pub fn added(kit: &mut Kit) -> Arc<Added> {
    let Some(Ok(all)) = kit.get("plugins", json!({ "cwd": null }), 1800) else { return Arc::default() };
    let same = kit.kept.added.as_ref().is_some_and(|(of, _)| Arc::ptr_eq(of, &all));
    if !same {
        kit.kept.added = Some((all.clone(), Arc::new(added_by(&all))));
    }
    kit.kept.added.as_ref().map(|a| a.1.clone()).unwrap_or_default()
}
/// The panel of a plugin: text, or one JSON object on a line for a bar, a pair or a button.
pub fn pane(ui: &mut Ui, kit: &mut Kit, v: &crate::desk::View, of: &Pane, w: f32, place: Where) {
    let look = kit.look;
    let send = |kit: &Kit, line: String| {
        let (h, id) = (kit.hand.clone(), v.id.clone());
        kit.hand.run(async move { h.prompt(&id, &line, vec![], None).await });
    };
    let lines = v.widgets.get(&of.widget).filter(|l| !l.is_empty());
    if lines.is_none() {
        words(ui, kit, say(&format!("{} has nothing to show in this session yet.", of.from), sans(14.0), 21.0, look.ink3, w), 0.0);
    }
    let mut text = String::new();
    let flush = |ui: &mut Ui, kit: &mut Kit, text: &mut String| {
        if !text.trim().is_empty() {
            reply(ui, kit, text, 0.0, w, crate::card::note_ink(look), place);
            ui.add_space(12.0);
        }
        text.clear();
    };
    for l in lines.into_iter().flatten() {
        let o: Value = if l.starts_with('{') { serde_json::from_str(l).unwrap_or_default() } else { Value::Null };
        if let Some(k) = o["bar"].as_f64() {
            flush(ui, kit, &mut text);
            let k = k.clamp(0.0, 1.0);
            let note = Some(line(&o["note"], 40)).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("{}%", (k * 100.0).round()));
            let (_, r) = ui.allocate_space(vec2(w, 40.0));
            ui.painter().text(pos2(r.max.x, r.min.y + 11.0), Align2::RIGHT_CENTER, &note, sans(12.25), look.ink3);
            cut(ui.painter(), r.min + vec2(0.0, 11.0), &line(&o["label"], 80), sans(14.0), look.fg, w - 100.0);
            dots(ui.painter(), r.min + vec2(0.0, 27.0), w, k as f32, look.accent, look.hair);
        } else if let Some(row) = o["row"].as_array() {
            flush(ui, kit, &mut text);
            let (_, r) = ui.allocate_space(vec2(w, 30.0));
            let at = |i: usize| row.get(i).map_or(String::new(), |x| line(&json!(raw(x)), 200));
            let e = cut(ui.painter(), r.left_center(), &at(0), mid(14.0), look.fg, w * 0.6).max.x;
            let t = at(1);
            let tw = wide(ui.painter(), &t, sans(14.0)).min(r.max.x - e - 12.0);
            cut(ui.painter(), pos2(r.max.x - tw, r.center().y), &t, sans(14.0), look.ink2, tw + 1.0);
        } else if let run = slash(&o["button"]) && !run.is_empty() {
            flush(ui, kit, &mut text);
            let (_, r) = ui.allocate_space(vec2(w, 44.0));
            let t = Some(line(&o["label"], 40)).filter(|t| !t.is_empty()).unwrap_or_else(|| run.clone());
            if pill(ui, kit, r.min + vec2(0.0, 4.0), &t, false, false).clicked() {
                send(kit, run);
            }
        } else {
            text.push_str(&strip(l));
            text.push('\n');
        }
    }
    flush(ui, kit, &mut text);
    if !of.run.is_empty() {
        let (_, r) = ui.allocate_space(vec2(w, 34.0));
        if link(ui, kit, r.left_center(), "Refresh", look.accent_text).clicked() {
            send(kit, of.run.clone());
        }
    }
}

// ---- the page ----

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
/// `name@marketplace`, at the last sign: a name may start with one.
fn split(id: &str) -> (&str, &str) {
    id.rsplit_once('@').unwrap_or((id, ""))
}
#[derive(Clone, Default, Debug)]
struct Plugin {
    id: String,
    name: String,
    from: String,
    version: String,
    text: String,
    on: bool,
    path: String,
    parts: Value,
    extensions: usize,
    scope: Option<String>,
    features: Map<String, Value>,
    picked: Vec<String>,
    settings: bool,
}
/// omp's two kinds of plugin, npm packages and marketplace bundles, as one list.
fn installed(all: &Value) -> Vec<Plugin> {
    let text = |a: &Value, b: &Value| a.as_str().or(b.as_str()).unwrap_or_default().to_string();
    let npm = list(&all["npm"]).map(|p| {
        let m = &p["manifest"];
        let features = m["features"].as_object().cloned().unwrap_or_default();
        let picked = p["enabledFeatures"].as_array().map(|l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_else(|| features.iter().filter(|f| f.1["default"] == true).map(|f| f.0.clone()).collect());
        Plugin { id: s(p, "name").into(), name: text(&m["name"], &p["name"]), from: "Package".into(), version: s(p, "version").into(), text: text(&m["description"], &p["parts"]["about"]), on: p["enabled"] == true, path: s(p, "path").into(), parts: p["parts"].clone(), extensions: list(&m["extensions"]).count(), scope: None, features, picked, settings: m["settings"].as_object().is_some_and(|s| !s.is_empty()) }
    });
    let market = list(&all["marketplace"]).map(|p| {
        let id = s(p, "id");
        let (name, from) = split(id);
        let offer = list(&all["sources"]).find(|s| s["name"] == from).and_then(|s| list(&s["plugins"]).find(|x| x["name"] == name)).unwrap_or(&Value::Null);
        let e = &p["entries"][0];
        Plugin { id: id.into(), name: name.into(), from: from.into(), version: s(e, "version").into(), text: text(&p["parts"]["about"], &offer["description"]), on: e["enabled"] != false, path: s(e, "installPath").into(), parts: p["parts"].clone(), scope: p["scope"].as_str().map(String::from), ..Plugin::default() }
    });
    let mut l: Vec<Plugin> = npm.chain(market).collect();
    l.sort_by_key(|p| p.name.to_lowercase());
    l
}
/// omp forgets the defaults when one feature is switched, and ignores an empty list, so the whole choice is always sent.
fn feature_args(id: &str, features: &Map<String, Value>, picked: &[String], name: &str, on: bool) -> Vec<String> {
    let mut next: Vec<String> = picked.iter().filter(|f| *f != name).cloned().collect();
    if on {
        next.push(name.into());
    }
    let (how, what) = if next.is_empty() { ("--disable", features.keys().cloned().collect::<Vec<_>>().join(",")) } else { ("--set", next.join(",")) };
    vec!["features".into(), id.into(), how.into(), what]
}
async fn omp(h: &Hand, op: &str, cwd: &Value, args: &[String]) -> Result<String, String> {
    static LEAD: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| regex_lite::Regex::new(r"^\W*(Failed to [^:]*: )?(Error: )?").unwrap());
    let r = h.ask(op, json!({ "cwd": cwd, "args": args })).await.map_err(|e| LEAD.replace(&strip(&e), "").into_owned())?;
    Ok(r.as_str().map_or_else(|| r.to_string(), String::from))
}

#[derive(Default)]
struct Doing {
    /// What is being changed; one thing at a time, since omp keeps all of this in shared files.
    busy: String,
    changed: bool,
    checks: Option<Value>,
    /// The registry's answer, and to which words.
    found: Option<(String, Vec<Value>)>,
    /// A skill brings programs: it wants a second yes.
    scripts: bool,
    shut: bool,
    done: bool,
}
#[derive(Default)]
pub struct Plugs {
    find: String,
    open: String,
    removing: String,
    source: String,
    edits: HashMap<String, String>,
    doing: Arc<Mutex<Doing>>,
}
struct Card<'a> {
    name: &'a str,
    text: &'a str,
    note: String,
    on: bool,
    busy: bool,
}
/// Each as its emblem: dots drawn from its name.
fn cards(ui: &mut Ui, kit: &mut Kit, all: &[Card], w: f32) -> Option<usize> {
    let look = kit.look;
    let w = w + 24.0;
    let cols = (((w + 12.0) / 230.0) as usize).max(1);
    let cw = (w - (cols - 1) as f32 * 12.0) / cols as f32;
    let mut done = None;
    for (n, row) in all.chunks(cols).enumerate() {
        let laid: Vec<_> = row.iter().map(|c| {
            let few = |t: &str, font: FontId, line: f32, color, rows| {
                let mut j = say(t, font, line, color, cw - 24.0);
                j.wrap.max_rows = rows;
                ui.painter().layout_job(j)
            };
            (few(c.name, bold(15.4), 21.0, look.fg, 2), few(c.text, sans(12.25), 18.4, look.ink3, 3))
        }).collect();
        let tall = row.iter().zip(&laid).map(|(c, l)| 80.0 + l.0.size().y + l.1.size().y + if c.note.is_empty() { 0.0 } else { 22.0 }).fold(0.0, f32::max);
        let (_, r) = ui.allocate_space(vec2(w - 24.0, tall + 12.0));
        if !ui.is_rect_visible(r) {
            continue;
        }
        for (i, (c, (a, b))) in row.iter().zip(laid).enumerate() {
            let q = Rect::from_min_size(r.min + vec2(-12.0 + i as f32 * (cw + 12.0), 0.0), vec2(cw, tall));
            let hit = press(ui, q, ("card", n * cols + i), c.name);
            if hit.hovered() {
                ui.painter().rect_filled(q, 20.0, look.wash);
            }
            let t = c.busy.then(|| kit.beat());
            art::island(ui.painter(), q.min + vec2(34.0, 34.0), 44.0, c.name, if c.busy { look.accent } else if c.on { look.fg } else { look.ink3 }, t);
            let y = q.min.y + 68.0;
            let (ah, bh) = (a.size().y, b.size().y);
            ui.painter().galley(pos2(q.min.x + 12.0, y), a, look.fg);
            ui.painter().galley(pos2(q.min.x + 12.0, y + ah), b, look.ink3);
            if !c.note.is_empty() {
                ui.painter().text(pos2(q.min.x + 12.0, y + ah + bh + 13.0), Align2::LEFT_CENTER, &c.note, sans(12.25), look.ink2);
            }
            if hit.clicked() {
                done = Some(n * cols + i);
            }
        }
    }
    done
}
/// The top of a plugin's or a skill's own dialog.
fn emblem(ui: &mut Ui, kit: &mut Kit, name: &str, small: &str, text: &str, busy: bool, on: bool, w: f32) {
    let look = kit.look;
    let size = if w > 480.0 { 104.0 } else { 72.0 };
    let x = size + 28.0;
    let p = ui.painter();
    let a = p.layout_job(say(name, bold(21.0), 27.3, look.fg, w - x - 40.0));
    let b = p.layout_job(say(small, sans(12.25), 18.4, look.ink3, w - x));
    let c = p.layout_job(say(text, sans(14.0), 21.0, look.ink2, w - x));
    let tall = a.size().y + b.size().y + if text.is_empty() { 0.0 } else { 10.0 + c.size().y };
    let (_, r) = ui.allocate_space(vec2(w, tall.max(size)));
    let t = busy.then(|| kit.beat());
    art::island(ui.painter(), r.min + Vec2::splat(size / 2.0), size, name, if busy { look.accent } else if on { look.good } else { look.fg }, t);
    let mut y = r.min.y + (r.height() - tall) / 2.0;
    for (g, space) in [(a, 0.0), (b, 10.0), (c, 0.0)] {
        let h = g.size().y;
        ui.painter().galley(pos2(r.min.x + x, y), g, look.fg);
        y += h + space;
    }
    ui.add_space(20.0);
}
fn setting(ui: &mut Ui, kit: &Kit, name: &str, text: &str, w: f32, right: f32) -> Rect {
    let look = kit.look;
    let g = (!text.is_empty()).then(|| pretty(ui.painter(), text, sans(12.25), 17.8, look.ink3, w - right - 24.0));
    let more = g.as_ref().map_or(0.0, |g| g.size().y);
    let (_, r) = ui.allocate_space(vec2(w, (more + 33.0).max(48.0)));
    let y = r.center().y - (21.0 + more) / 2.0;
    ui.painter().text(pos2(r.min.x, y + 10.5), Align2::LEFT_CENTER, name, sans(14.0), look.fg);
    if let Some(g) = g {
        ui.painter().galley(pos2(r.min.x, y + 21.0), g, look.ink3);
    }
    r
}

impl Plugs {
    /// `then` is told whether it worked, while the state of the page is held.
    fn run(&self, kit: &Kit, cwd: &Value, id: &str, args: Vec<String>, said: &str, then: impl FnOnce(&mut Doing) + Send + 'static) {
        {
            let mut g = self.doing.lock().unwrap();
            if !g.busy.is_empty() {
                return;
            }
            g.busy = id.into();
        }
        let (h, known, doing, cwd, said) = (kit.hand.clone(), kit.kept.known.clone(), self.doing.clone(), cwd.clone(), said.to_string());
        kit.hand.run(async move {
            let r = omp(&h, "plugin", &cwd, &args).await;
            let all = h.ask("plugins", json!({ "cwd": cwd })).await;
            {
                let mut k = known.lock().unwrap();
                k.iter_mut().filter(|k| k.0.starts_with("plugin")).for_each(|k| k.1.stale());
                k.entry(format!("plugins {}", json!({ "cwd": cwd }))).or_default().value = Some(all.map(Arc::new));
            }
            {
                let mut g = doing.lock().unwrap();
                g.busy.clear();
                if r.is_ok() {
                    g.changed |= args[0] != "marketplace";
                    then(&mut g);
                }
            }
            h.with(|d| if r.is_ok() && !said.is_empty() { d.toast(said, Level::Info) });
            r.map(drop)
        });
    }
    pub fn page(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, r: Rect) {
        let look = kit.look;
        let cwd = d.now().map_or(Value::Null, |v| json!(v.cwd));
        if kit.kept.shelf.is_empty() {
            kit.kept.shelf = "installed";
        }
        let told = kit.get("plugins", json!({ "cwd": cwd }), 600);
        let all = told.as_ref().and_then(|t| t.as_ref().ok()).cloned().unwrap_or_default();
        let mine = installed(&all);
        let offers: Vec<(String, &str, &Value)> = list(&all["sources"]).flat_map(|m| list(&m["plugins"]).map(move |p| (format!("{}@{}", s(p, "name"), s(m, "name")), s(m, "name"), p))).collect();
        let (busy, changed) = {
            let mut g = self.doing.lock().unwrap();
            if std::mem::take(&mut g.shut) {
                self.open.clear();
            }
            if std::mem::take(&mut g.done) {
                self.source.clear();
                kit.kept.shelf = "installed";
            }
            (g.busy.clone(), g.changed)
        };

        let pad = (r.width() * 0.045).clamp(18.0, 64.0);
        let w = (r.width() - pad * 2.0).min(1120.0);
        let x = r.center().x - w / 2.0;
        let y = r.min.y + 88.0;
        art::lettering(ui.painter(), pos2(x, y - 21.0), "plugins", 42.0, look.fg, 9.0);
        const TABS: [&str; 4] = ["installed", "browse", "skills", "sources"];
        let first = if mine.is_empty() { "Installed".into() } else { format!("Installed {}", mine.len()) };
        let names = [first.as_str(), "Browse", "Skills", "Add your own"];
        let left = x + art::lettering_width("plugins", 42.0) + 36.0 + pick_width(ui.painter(), &names);
        // In a narrow window the search goes under the title.
        let below = x + w - left < 200.0;
        let shelf = kit.kept.shelf;
        if let Some(i) = pick(ui, kit, pos2(left, y), "Show", &names, TABS.iter().position(|t| *t == shelf)) {
            kit.kept.shelf = TABS[i];
            self.find.clear();
        }
        if shelf != "sources" {
            let f = if below { Rect::from_min_size(pos2(x, y + 32.0), vec2(w.min(420.0), 42.0)) } else { Rect::from_min_max(pos2((left + 28.0).max(x + w - 420.0), y - 21.0), pos2(x + w, y + 21.0)) };
            let hint = match shelf { "browse" => format!("Search {} plugins", offers.len()), "skills" => "Search skills".into(), _ => "Search installed".into() };
            search(ui, kit, f, Id::unique("search plugins"), &mut self.find, &hint);
        }
        let area = Rect::from_min_max(pos2(x - 14.0, y + if below { 88.0 } else { 44.0 }), pos2(x + w + 20.0, r.max.y));
        let mut c = ui.new_child(UiBuilder::new().id_salt(("plugins", shelf)).max_rect(area));
        c.spacing_mut().item_spacing = Vec2::ZERO;
        ScrollArea::vertical().id_salt(("plugins", shelf)).auto_shrink(false).show(&mut c, |ui| {
            let from = ui.cursor().min + vec2(14.0, 6.0);
            let mut c = ui.new_child(UiBuilder::new().id_salt("in").max_rect(Rect::from_min_size(from, vec2(w, 90_000.0))));
            let ui_all = ui;
            let ui = &mut c;
            if changed {
                let (_, r) = ui.allocate_space(vec2(w, 56.0));
                let e = ui.painter().text(pos2(r.min.x, r.min.y + 18.0), Align2::LEFT_CENTER, "Sessions already open keep the old plugins.", sans(14.0), look.ink2).max.x;
                if let Some(v) = d.now().filter(|v| v.tab.is_some() && !v.busy())
                    && pill(ui, kit, pos2(e + 16.0, r.min.y), "Restart this session", false, false).clicked()
                {
                    let (h, id) = (kit.hand.clone(), v.id.clone());
                    self.doing.lock().unwrap().changed = false;
                    kit.kept.go = Some("");
                    kit.hand.run(async move { h.restart(&id).await });
                }
            }
            let empty = |ui: &mut Ui, kit: &Kit, t: &str| drop(words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0));
            match (shelf, &told) {
                ("skills", _) => self.skills(ui, kit, &cwd, w),
                (_, Some(Err(e))) => empty(ui, kit, e),
                (_, None) => empty(ui, kit, "Reading your plugins…"),
                ("browse", _) => {
                    let found = rank(&offers, &self.find, |p| format!("{} {} {}", s(p.2, "name"), s(p.2, "category"), s(p.2, "description")));
                    if found.is_empty() {
                        empty(ui, kit, if offers.is_empty() { "No marketplace added yet. Add one under “Add your own”." } else { "No plugin matches." });
                    }
                    let l: Vec<Card> = found.iter().take(60).map(|p| {
                        let have = mine.iter().any(|m| m.id == p.0);
                        Card { name: s(p.2, "name"), text: s(p.2, "description"), on: have, note: if have { "Installed".into() } else { String::new() }, busy: busy == p.0 }
                    }).collect();
                    if let Some(i) = cards(ui, kit, &l, w) {
                        self.open = found[i].0.clone();
                        self.removing.clear();
                    }
                    if found.len() > 60 {
                        empty(ui, kit, &format!("{} more. Search to narrow the list.", found.len() - 60));
                    }
                }
                ("sources", _) => self.sources(ui, kit, d, &cwd, &all, &busy, w),
                _ => {
                    let shown = rank(&mine, &self.find, |p| format!("{} {} {}", p.name, p.id, p.text));
                    if shown.is_empty() {
                        empty(ui, kit, if self.find.is_empty() { "Nothing installed yet. Browse has the marketplaces you added." } else { "No plugin matches." });
                    }
                    let l: Vec<Card> = shown.iter().map(|p| Card { name: &p.name, text: if p.text.is_empty() { &p.id } else { &p.text }, on: p.on, note: if p.on { String::new() } else { "Off".into() }, busy: busy == p.id }).collect();
                    if let Some(i) = cards(ui, kit, &l, w) {
                        self.open = shown[i].id.clone();
                        self.removing.clear();
                    }
                }
            }
            ui.add_space(40.0);
            empty(ui, kit, "A plugin runs on this computer with your permissions. Install only what you trust.");
            ui.add_space(64.0);
            let tall = ui.min_rect().height();
            ui_all.allocate_space(vec2(w, tall));
        });

        if self.open.is_empty() || shelf == "skills" {
            return;
        }
        let id = self.open.clone();
        let shut = if let Some(p) = mine.iter().find(|p| p.id == id) {
            sheet(ui, kit, "plugin", 600.0, |ui, kit, w| self.one(ui, kit, d, &cwd, p, &busy, w))
        } else if let Some((_, from, o)) = offers.iter().find(|o| o.0 == id) {
            sheet(ui, kit, "plugin", 600.0, |ui, kit, w| {
                let small = [s(o, "category"), from].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" from ");
                emblem(ui, kit, s(o, "name"), &small, s(o, "description"), busy == id, false, w);
                let (_, r) = ui.allocate_space(vec2(w, 36.0));
                if pill(ui, kit, r.min, if busy == id { "Installing…" } else { "Install" }, true, false).clicked() {
                    self.run(kit, &cwd, &id, vec!["install".into(), id.clone()], &format!("{} is installed", s(o, "name")), |_| {});
                }
            })
        } else {
            true
        };
        if shut {
            self.open.clear();
            self.edits.clear();
        }
    }

    /// One plugin that is installed.
    #[allow(clippy::too_many_arguments)]
    fn one(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, cwd: &Value, p: &Plugin, busy: &str, w: f32) {
        let look = kit.look;
        let from = if p.scope.as_deref() == Some("project") { format!("{}, this project only", p.from) } else { p.from.clone() };
        emblem(ui, kit, &p.name, &if p.version.is_empty() { from } else { format!("{} from {from}", p.version) }, &p.text, busy == p.id, p.on, w);
        let scope = |mut a: Vec<String>| {
            a.extend(p.scope.iter().flat_map(|s| ["--scope".into(), s.clone()]));
            a
        };
        let r = setting(ui, kit, "Use this plugin", "", w, 60.0);
        if toggle(ui, kit, r.right_center(), &format!("Use {}", p.name), p.on) {
            self.run(kit, cwd, &p.id, scope(vec![if p.on { "disable" } else { "enable" }.into(), p.id.clone()]), "", |_| {});
        }
        let names = |v: &Value, lead: &str| list(v).filter_map(|x| x.as_str().map(|x| format!("{lead}{x}"))).collect::<Vec<_>>();
        let desk: Vec<String> = ["switches", "buttons", "panels"].iter().flat_map(|k| list(&p.parts["desk"][*k])).map(|x| line(&x["name"], 40)).collect();
        for (icon, label, tags) in [("book-open", "Skills", names(&p.parts["skills"], "")), ("command", "Commands", names(&p.parts["commands"], "/")), ("bot", "Agents", names(&p.parts["agents"], "")), ("plug", "MCP servers", names(&p.parts["servers"], "")), ("panel-left", "In this app", desk)] {
            if tags.is_empty() {
                continue;
            }
            let top = ui.cursor().min + vec2(0.0, 8.0);
            art::icon(ui.painter(), icon, top + vec2(7.0, 11.0), 14.0, look.ink3);
            ui.painter().text(top + vec2(22.0, 11.0), Align2::LEFT_CENTER, label, sans(14.0), look.ink3);
            let (mut x, mut y) = (142.0, 0.0);
            for t in &tags {
                let tw = (wide(ui.painter(), t, mono(12.25)) + 14.0).min(w - 142.0);
                if x + tw > w {
                    (x, y) = (142.0, y + 27.0);
                }
                let q = Rect::from_min_size(top + vec2(x, y), vec2(tw, 21.0));
                ui.painter().rect_filled(q, 6.0, look.wash);
                cut(ui.painter(), q.left_center() + vec2(7.0, 0.0), t, mono(12.25), look.ink2, tw - 13.0);
                x += tw + 6.0;
            }
            ui.allocate_space(vec2(w, y + 29.0));
        }
        if p.extensions > 0 {
            let (_, r) = ui.allocate_space(vec2(w, 30.0));
            art::icon(ui.painter(), "puzzle", r.left_center() + vec2(7.0, 4.0), 14.0, look.ink3);
            ui.painter().text(r.left_center() + vec2(22.0, 4.0), Align2::LEFT_CENTER, "Extension", sans(14.0), look.ink3);
            cut(ui.painter(), r.left_center() + vec2(142.0, 4.0), "Runs inside omp, and can add commands, tools and status.", sans(14.0), look.ink2, w - 142.0);
        }
        if !p.features.is_empty() {
            ui.add_space(20.0);
            title3(ui, look, "Features", w);
            for (name, f) in &p.features {
                let on = p.picked.contains(name);
                let r = setting(ui, kit, name, s(f, "description"), w, 60.0);
                if toggle(ui, kit, r.right_center(), name, on) {
                    self.run(kit, cwd, &p.id, feature_args(&p.id, &p.features, &p.picked, name, !on), "", |_| {});
                }
            }
        }
        if p.settings {
            ui.add_space(20.0);
            title3(ui, look, "Settings", w);
            self.settings(ui, kit, cwd, &p.id, w);
        }
        ui.add_space(20.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let a = pill(ui, kit, r.min, &format!("Open in {}", if d.explorer.is_empty() { "the file manager" } else { &d.explorer }), false, false);
        if a.clicked() {
            crate::pen::ask(kit.hand, "reveal", json!({ "path": p.path }));
        }
        let b = pill(ui, kit, pos2(a.rect.max.x + 6.0, r.min.y), "Update", false, false);
        if b.clicked() {
            self.run(kit, cwd, &p.id, vec!["upgrade".into(), p.id.clone()], &format!("{} is up to date", p.name), |_| {});
        }
        let sure = self.removing == p.id;
        if pill(ui, kit, pos2(b.rect.max.x + 6.0, r.min.y), if sure { "Yes, remove it" } else { "Remove" }, false, true).clicked() {
            if sure {
                self.run(kit, cwd, &p.id, scope(vec!["uninstall".into(), p.id.clone()]), "Removed", |g| g.shut = true);
            } else {
                self.removing = p.id.clone();
            }
        }
    }
    fn settings(&mut self, ui: &mut Ui, kit: &mut Kit, cwd: &Value, id: &str, w: f32) {
        let look = kit.look;
        let data = match kit.get("plugin-settings", json!({ "cwd": cwd, "name": id }), 300) {
            None => return,
            Some(Err(e)) => return drop(words(ui, kit, say(&e, sans(14.0), 21.0, look.ink3, w), 0.0)),
            Some(Ok(v)) => v,
        };
        let config = |kit: &Kit, args: Vec<String>| {
            let (h, known, cwd) = (kit.hand.clone(), kit.kept.known.clone(), cwd.clone());
            kit.hand.run(async move {
                let r = omp(&h, "plugin", &cwd, &args).await;
                known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with("plugin-settings")).for_each(|k| k.1.stale());
                h.with(|_| ());
                r
            });
        };
        let put = |key: &str, v: &str| ["config", "set", id, key, "--", v].map(String::from).to_vec();
        let clear = |key: &str| ["config", "delete", id, key].map(String::from).to_vec();
        for (key, x) in data["schema"].as_object().into_iter().flatten() {
            let saved = data["settings"].get(key);
            let now = saved.unwrap_or(&x["default"]);
            let r = setting(ui, kit, key, s(x, "description"), w, 260.0);
            if saved.is_some() && button(ui, kit, pos2(r.max.x - 14.0, r.center().y), 28.0, "rotate-ccw", "Back to the plugin's default").clicked() {
                config(kit, clear(key));
            }
            let right = pos2(r.max.x - 34.0, r.center().y);
            match s(x, "type") {
                "boolean" => {
                    if toggle(ui, kit, right, key, *now == true) {
                        config(kit, put(key, if *now == true { "false" } else { "true" }));
                    }
                }
                "enum" => {
                    let hit = drop_down(ui, kit, right, key, now.as_str().unwrap_or("Not set"), "chevron-down", 220.0);
                    if hit.clicked() {
                        let (h, known, cwd) = (kit.hand.clone(), kit.kept.known.clone(), cwd.clone());
                        let l = list(&x["values"]).filter_map(Value::as_str).map(|v| {
                            let (h, known, cwd, args) = (h.clone(), known.clone(), cwd.clone(), put(key, v));
                            (v.to_string(), now == v, Box::new(move |_: &Hand, _: &mut Desk, _: &mut Kept| {
                                let me = h.clone();
                                h.run(async move {
                                    let r = omp(&me, "plugin", &cwd, &args).await;
                                    known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with("plugin-settings")).for_each(|k| k.1.stale());
                                    me.with(|_| ());
                                    r
                                });
                            }) as Later)
                        }).collect();
                        crate::form::list(kit, hit.rect, l);
                    }
                }
                kind => {
                    let secret = x["secret"] == true;
                    let hint = if secret && saved.is_some_and(Value::is_null) { "Saved, not shown".into() } else { x["env"].as_str().map_or("Not set".into(), |e| format!("Or set {e}")) };
                    let f = Rect::from_center_size(pos2(right.x - 110.0, right.y), vec2(220.0, 38.0));
                    let was = if secret || now.is_null() { String::new() } else { raw(now) };
                    if let Some(t) = field(ui, kit, &mut self.edits, f, key, &was, &hint, secret, false) {
                        if t.is_empty() {
                            config(kit, clear(key));
                        } else if kind == "number" && t.trim().parse::<f64>().is_err() {
                            let t = format!("{key} takes a number");
                            kit.later(move |_, d, _| d.toast(t, Level::Warning));
                        } else {
                            config(kit, put(key, t.trim()));
                        }
                    }
                }
            }
        }
    }
    /// Packages and marketplaces by their address, and whether all is well.
    #[allow(clippy::too_many_arguments)]
    fn sources(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, cwd: &Value, all: &Value, busy: &str, w: f32) {
        let look = kit.look;
        words(ui, kit, say("Package, GitHub repository or folder", sans(14.0), 21.0, look.ink2, w), 0.0);
        ui.add_space(8.0);
        let (_, r) = ui.allocate_space(vec2(w.min(560.0), 40.0));
        typed(ui, kit, r, Id::unique("source"), &mut self.source, r"@scope/name, github:user/repo or C:\path", false, false);
        ui.add_space(12.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let what = self.source.trim().to_string();
        let a = pill(ui, kit, r.min, if busy == "new" { "Adding…" } else { "Install plugin" }, true, false);
        if a.clicked() && !what.is_empty() {
            self.run(kit, cwd, "new", vec!["install".into(), what.clone()], "Installed", |g| g.done = true);
        }
        if pill(ui, kit, pos2(a.rect.max.x + 6.0, r.min.y), "Add as marketplace", false, false).clicked() && !what.is_empty() {
            self.run(kit, cwd, "new", vec!["marketplace".into(), "add".into(), what], "Marketplace added", |_| {});
            self.source.clear();
        }
        ui.add_space(36.0);
        title3(ui, look, "Marketplaces", w);
        if list(&all["sources"]).next().is_none() {
            words(ui, kit, say("None yet.", sans(14.0), 21.0, look.ink3, w), 0.0);
        }
        for m in list(&all["sources"]) {
            let name = s(m, "name");
            let (_, r) = ui.allocate_space(vec2(w, 60.0));
            art::icon(ui.painter(), "globe", r.left_center() + vec2(8.0, 0.0), 16.0, look.ink3);
            let sure = self.removing == name;
            let t = if sure { "Yes, remove it" } else { "Remove" };
            let mut x = r.max.x - wide(ui.painter(), t, mid(14.0)) - 32.0;
            let args = |what: &str| vec!["marketplace".to_string(), what.into(), name.into()];
            if ui.push_id(name, |ui| pill(ui, kit, pos2(x, r.center().y - 18.0), t, false, true)).inner.clicked() {
                if sure { self.run(kit, cwd, name, args("remove"), "", |_| {}) } else { self.removing = name.into() }
            }
            x -= wide(ui.painter(), "Refresh", mid(14.0)) + 38.0;
            if ui.push_id(name, |ui| pill(ui, kit, pos2(x, r.center().y - 18.0), if busy == name { "…" } else { "Refresh" }, false, false)).inner.clicked() {
                self.run(kit, cwd, name, args("update"), "List refreshed", |_| {});
            }
            cut(ui.painter(), r.left_center() + vec2(32.0, -10.0), name, mid(14.0), look.fg, x - r.min.x - 44.0);
            let at = crate::side::when(s(m, "updated"));
            let t = format!("{} plugins, updated {}, {}", list(&m["plugins"]).count(), crate::side::ago(at), d.short(s(m, "from")));
            cut(ui.painter(), r.left_center() + vec2(32.0, 11.0), &t, sans(14.0), look.ink3, x - r.min.x - 44.0);
        }
        ui.add_space(36.0);
        title3(ui, look, "Health", w);
        let checks = self.doing.lock().unwrap().checks.clone();
        let Some(checks) = checks else {
            let (_, r) = ui.allocate_space(vec2(w, 36.0));
            if pill(ui, kit, r.min, "Check for problems", false, false).clicked() {
                let (h, doing, cwd) = (kit.hand.clone(), self.doing.clone(), cwd.clone());
                kit.hand.run(async move {
                    let t = omp(&h, "plugin", &cwd, &["doctor".into(), "--json".into()]).await?;
                    doing.lock().unwrap().checks = Some(serde_json::from_str(&t).map_err(|e| e.to_string())?);
                    h.with(|_| ());
                    Ok(())
                });
            }
            return;
        };
        for c in list(&checks) {
            let ok = c["status"] == "ok";
            let top = ui.cursor().min;
            art::icon(ui.painter(), if ok { "check" } else { "triangle-alert" }, top + vec2(7.0, 10.5), 14.0, if ok { look.good } else { look.warn });
            words(ui, kit, say(&format!("{}: {}", s(c, "name").trim_start_matches("plugin:").replace('_', " "), s(c, "message")), sans(14.0), 21.0, look.fg, w - 24.0), 24.0);
            ui.add_space(8.0);
        }
    }

    /// The skills omp can use here, and the registry to get more from.
    fn skills(&mut self, ui: &mut Ui, kit: &mut Kit, cwd: &Value, w: f32) {
        let look = kit.look;
        let empty = |ui: &mut Ui, kit: &Kit, t: &str| drop(words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0));
        let (h, c) = (kit.hand.clone(), cwd.clone());
        let mine = kit.fetch(format!("skills {cwd}"), 600, async move {
            let t = omp(&h, "skill", &c, &["list".into(), "--json".into()]).await?;
            serde_json::from_str::<Value>(&t).map(|v| v["skills"].clone()).map_err(|e| e.to_string())
        });
        let all: Vec<&Value> = mine.as_ref().and_then(|m| m.as_ref().ok()).map(|v| list(v).collect()).unwrap_or_default();
        let shown = rank(&all, &self.find, |x| format!("{} {}", s(x, "name"), s(x, "description")));
        if shown.is_empty() {
            let t = match &mine { None => "Reading your skills…", Some(Err(e)) => e, _ if self.find.trim().is_empty() => "No skills yet.", _ => "None of your skills matches." };
            empty(ui, kit, t);
        }
        let l: Vec<Card> = shown.iter().map(|x| Card { name: s(x, "name"), text: s(x, "description"), on: true, note: if x["hide"] == true { "Hidden from omp".into() } else { String::new() }, busy: false }).collect();
        let mut open: Option<String> = None;
        if let Some(i) = cards(ui, kit, &l, w) {
            open = Some(format!("mine {}", l[i].name));
        }
        let (busy, found, scripts) = {
            let mut g = self.doing.lock().unwrap();
            if std::mem::take(&mut g.shut) {
                self.open.clear();
            }
            (!g.busy.is_empty(), g.found.clone(), g.scripts)
        };
        let q = self.find.trim().to_string();
        let spec = |x: &Value| match x["scope"].as_str() { Some(k) => format!("@{}/{}", k.trim_start_matches('@'), s(x, "name")), None => s(x, "name").into() };
        let hits: Vec<Value> = found.as_ref().filter(|f| f.0 == q).map(|f| f.1.clone()).unwrap_or_default();
        if !q.is_empty() {
            ui.add_space(20.0);
            if found.as_ref().is_none_or(|f| f.0 != q) {
                let (_, r) = ui.allocate_space(vec2(w, 40.0));
                if pill(ui, kit, r.min, &if busy { "Looking…".into() } else { format!("Look for “{q}” in omp’s registry") }, false, false).clicked() && !busy {
                    self.doing.lock().unwrap().busy = "registry".into();
                    let (h, doing, cwd) = (kit.hand.clone(), self.doing.clone(), cwd.clone());
                    kit.hand.run(async move {
                        let r = omp(&h, "skill", &cwd, &["search".into(), q.clone(), "--json".into()]).await;
                        let hits = r.and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()));
                        let mut g = doing.lock().unwrap();
                        g.busy.clear();
                        let hits = hits?;
                        g.found = Some((q, hits["hits"].as_array().cloned().unwrap_or_default()));
                        drop(g);
                        h.with(|_| ());
                        Ok(())
                    });
                }
            } else {
                title3(ui, look, "From omp’s registry", w);
                if hits.is_empty() {
                    empty(ui, kit, &format!("The registry has nothing for “{q}”."));
                }
                let l: Vec<Card> = hits.iter().map(|x| Card { name: s(x, "name"), text: s(x, "description"), on: true, note: if x["deprecated"].is_string() { "No longer kept up".into() } else { format!("{} a week", compact(x["weeklyDownloads"].as_f64().unwrap_or(0.0))) }, busy: false }).collect();
                if let Some(i) = ui.push_id("registry", |ui| cards(ui, kit, &l, w)).inner {
                    open = Some(format!("hit {}", spec(&hits[i])));
                }
            }
        }
        if let Some(o) = open {
            self.open = o;
            self.doing.lock().unwrap().scripts = false;
        }
        let (kind, name) = self.open.split_once(' ').map_or(("", String::new()), |x| (x.0, x.1.to_string()));
        let own = kind == "mine";
        let Some(x) = (if own { all.iter().find(|x| s(x, "name") == name).map(|x| (*x).clone()) } else { hits.iter().find(|x| spec(x) == name).cloned() }) else { return };
        let shut = sheet(ui, kit, "skill", 600.0, |ui, kit, w| {
            let small = if own {
                let (at, reach) = s(&x, "source").split_once(':').unwrap_or((s(&x, "source"), ""));
                format!("From {}{}", if at == "native" { "omp" } else { at }, if reach == "project" { ", this project" } else { "" })
            } else { format!("{} by {}", s(&x, "version"), s(&x["publisher"], "username")) };
            emblem(ui, kit, s(&x, "name"), &small, s(&x, "description"), busy, true, w);
            if scripts {
                words(ui, kit, say("This skill brings programs that run on this computer. Install it only if you trust who made it.", sans(14.0), 21.0, look.warn, w), 0.0);
                ui.add_space(16.0);
            }
            let (_, r) = ui.allocate_space(vec2(w, 36.0));
            if !own {
                if pill(ui, kit, r.min, if busy { "Installing…" } else if scripts { "Yes, install it" } else { "Install" }, true, false).clicked() {
                    let mut args = vec!["install".to_string(), "-g".into()];
                    args.extend(scripts.then(|| "-y".into()));
                    args.push(spec(&x));
                    self.skill(kit, cwd, args, "Installed", scripts);
                }
                return;
            }
            let mut left = r.min.x;
            let name = s(&x, "name").to_string();
            if cwd.is_string() {
                let b = pill(ui, kit, r.min, "Use it now", true, false);
                left = b.rect.max.x + 6.0;
                if b.clicked() {
                    let line = format!("/skill:{name} ");
                    self.open.clear();
                    kit.later(move |_, d, k| {
                        d.editor = Some((d.current.clone(), line, Join::Before));
                        k.go = Some("");
                    });
                }
            }
            let b = pill(ui, kit, pos2(left, r.min.y), "Open its folder", false, false);
            if b.clicked() {
                crate::pen::ask(kit.hand, "reveal", json!({ "path": x["baseDir"] }));
            }
            if s(&x, "source").starts_with("skillshare") && pill(ui, kit, pos2(b.rect.max.x + 6.0, r.min.y), "Remove", false, true).clicked() {
                self.skill(kit, cwd, vec!["uninstall".into(), "-g".into(), name], "Removed", true);
            }
        });
        if shut {
            self.open.clear();
        }
    }
    fn skill(&self, kit: &Kit, cwd: &Value, args: Vec<String>, said: &'static str, sure: bool) {
        {
            let mut g = self.doing.lock().unwrap();
            if !g.busy.is_empty() {
                return;
            }
            g.busy = "skill".into();
        }
        let (h, known, doing, cwd) = (kit.hand.clone(), kit.kept.known.clone(), self.doing.clone(), cwd.clone());
        kit.hand.run(async move {
            let r = omp(&h, "skill", &cwd, &args).await;
            // omp wants a yes before it takes a skill that brings programs along.
            let asks = r.as_ref().is_err_and(|e| !sure && (e.contains("--yes") || e.to_lowercase().contains("script")));
            {
                let mut g = doing.lock().unwrap();
                g.busy.clear();
                g.scripts |= asks;
                g.shut = r.is_ok();
            }
            known.lock().unwrap().iter_mut().filter(|k| k.0.starts_with("skills ")).for_each(|k| k.1.stale());
            h.with(|d| if r.is_ok() { d.toast(said, Level::Info) });
            if asks { Ok(()) } else { r.map(drop) }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_plugins_and_what_they_add() {
        let raw = json!({
            "npm": [{ "name": "@a/b", "version": "1", "enabled": true, "path": "p", "parts": { "desk": { "switches": [{ "name": "Night", "on": "/night on", "off": "/night off", "status": "night" }, { "name": "Half", "on": "/x" }], "buttons": [{ "name": "Go", "run": "rm -rf" }, { "name": "Go", "run": "/go now" }], "panels": [{ "name": "Board", "widget": "board" }] } }, "manifest": { "features": { "x": { "default": true }, "y": {} } } }],
            "marketplace": [{ "id": "zed@shop", "scope": "user", "parts": {}, "entries": [{ "version": "2", "installPath": "q", "enabled": false }] }],
            "sources": [{ "name": "shop", "plugins": [{ "name": "zed", "description": "Fast" }] }],
        });
        let a = added_by(&raw);
        assert_eq!((a.switches.len(), a.buttons.len(), a.panels[0].id, a.buttons[0].run.as_str()), (1, 1, "add:@a/b/Board", "/go now"));
        let l = installed(&raw);
        assert_eq!((l[0].name.as_str(), &l[0].picked, l[0].on), ("@a/b", &vec!["x".to_string()], true));
        assert_eq!((l[1].name.as_str(), l[1].from.as_str(), l[1].text.as_str(), l[1].on), ("zed", "shop", "Fast", false));
        assert_eq!(feature_args("p", &l[0].features, &l[0].picked, "x", false), ["features", "p", "--disable", "x,y"]);
        assert_eq!(feature_args("p", &l[0].features, &l[0].picked, "y", true), ["features", "p", "--set", "x,y"]);
    }
}
