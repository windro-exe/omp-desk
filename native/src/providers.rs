//! Providers in the settings: who is connected, how much is left, and everything omp lets you set for one of them.
use crate::{
    art,
    composer::{self, level_name, pill, rank},
    convo::{Level, now_ms},
    desk::{Desk, Hand, SERVICE},
    form::*,
    pen::*,
    settings::{Mine, Settings, model, names, save, save_in, save_name, title3, val},
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone, PartialEq)]
enum Step {
    #[default]
    Idle,
    Busy,
    Done,
    Wrong(String),
}
#[derive(Default)]
struct Sign {
    /// The provider it is about, and which attempt: an answer to one you stopped counts for nothing.
    of: String,
    run: u32,
    step: Step,
    url: String,
}
#[derive(Default)]
struct Own {
    kind: usize,
    fields: [String; 4],
}
#[derive(Default)]
pub struct Providers {
    find: String,
    more: bool,
    models: String,
    sign: Arc<Mutex<Sign>>,
    own: Option<Own>,
    adding: Arc<Mutex<bool>>,
    removing: String,
    /// The one the setup is about.
    chosen: String,
}
struct Known {
    id: String,
    name: String,
    login: bool,
    ready: bool,
    models: Vec<Value>,
}
const POPULAR: [&str; 8] = ["anthropic", "openai-codex", "google", "openrouter", "github-copilot", "xai", "deepseek", "ollama-cloud"];
const KINDS: [[&str; 2]; 5] = [["openai", "OpenAI style"], ["anthropic", "Anthropic style"], ["ollama", "Ollama"], ["lm-studio", "LM Studio"], ["llama.cpp", "llama.cpp"]];

/// "Anthropic (Claude Pro/Max)" reads better as a name and a detail.
fn named(name: &str) -> (String, String) {
    let n = name.replace(") (", ", ");
    n.strip_suffix(')').and_then(|n| n.split_once(" (")).map_or((n.clone(), String::new()), |x| (x.0.into(), x.1.into()))
}
/// What omp's models.yml wants for a server of each kind. Without a list of models, omp asks the server for one.
fn entry_for(kind: &str, url: &str, key: &str, models: &str) -> Value {
    let list: Vec<Value> = models.split(',').map(str::trim).filter(|m| !m.is_empty()).map(|m| json!({ "id": m })).collect();
    let api = kind == "openai" || kind == "anthropic";
    let mut e = json!({ "baseUrl": url });
    if api {
        e["api"] = if kind == "openai" { "openai-completions" } else { "anthropic-messages" }.into();
    } else {
        e["type"] = kind.into();
    }
    if key.is_empty() { e["auth"] = "none".into() } else { e["apiKey"] = key.into() }
    if list.is_empty() { e["discovery"] = json!({ "type": if api { "openai-models-list" } else { kind } }) } else { e["models"] = list.into() }
    e
}
/// How much of a limit is used, 0 to 1.
pub fn spent(l: &Value) -> Option<f64> {
    let a = &l["amount"];
    a["usedFraction"].as_f64().or_else(|| Some(a["used"].as_f64()? / a["limit"].as_f64().filter(|x| *x > 0.0)?))
}
/// How much of each limit on one account is used.
pub fn limits(ui: &mut Ui, kit: &Kit, report: &Value, w: f32) {
    let look = kit.look;
    for (i, l) in report["limits"].as_array().into_iter().flatten().enumerate() {
        if i > 0 {
            ui.add_space(18.0);
        }
        let used = (spent(l).unwrap_or(0.0) * 100.0).round();
        let (_, r) = ui.allocate_space(vec2(w, 53.0));
        cut(ui.painter(), r.min + vec2(0.0, 10.0), l["label"].as_str().unwrap_or_default(), bold(14.0), look.fg, w - 90.0);
        ui.painter().text(pos2(r.max.x, r.min.y + 10.0), Align2::RIGHT_CENTER, format!("{used}% used"), sans(14.0), look.ink2);
        dots(ui.painter(), r.min + vec2(0.0, 28.0), w, (used as f32 / 100.0).min(1.0), if used > 80.0 { look.warn } else { look.accent }, look.hair);
        if let Some(at) = l["window"]["resetsAt"].as_f64() {
            let h = (at - now_ms()) / 3.6e6;
            let t = if h > 48.0 { format!("{} days", (h / 24.0).round()) } else if h > 1.0 { format!("{}h", h.round()) } else { format!("{}m", (h * 60.0).max(0.0).ceil()) };
            ui.painter().text(r.min + vec2(0.0, 45.0), Align2::LEFT_CENTER, format!("resets in {t}"), sans(12.25), look.ink3);
        }
    }
}
/// Reads everything about providers anew, and gives the models of the app back.
async fn again(h: &Hand, known: &crate::pen::Known) -> Result<usize, String> {
    let models = h.ask("models", json!({})).await?;
    let all: Vec<Value> = models.as_array().cloned().unwrap_or_default();
    let n = all.len();
    h.with(|d| d.models = all);
    known.lock().unwrap().iter_mut().filter(|k| ["signed ", "accounts ", "usage ", "services "].iter().any(|p| k.0.starts_with(p))).for_each(|k| k.1.stale());
    h.with(|_| ());
    Ok(n)
}

/// Every provider omp knows how to sign in to.
fn signed(kit: &mut Kit) -> Option<Said> {
    let h = kit.hand.clone();
    kit.fetch("signed ".into(), 600, async move {
        h.service().await?;
        Ok(h.rpc(SERVICE, "get_login_providers", json!({})).await?["providers"].clone())
    })
}
/// How far signing in to `id` has come, and the page it waits for.
fn state(d: &Desk, p: &Providers, id: &str) -> (Step, String) {
    let mut g = p.sign.lock().unwrap();
    if g.of != id && g.step != Step::Busy {
        *g = Sign { of: id.into(), run: g.run + 1, ..Default::default() };
    }
    if let Some(a) = d.view(SERVICE).and_then(|v| v.asks.first()).filter(|a| a["method"] == "open_url") {
        g.url = a["url"].as_str().unwrap_or_default().into();
    }
    (if g.of == id { g.step.clone() } else { Step::Idle }, g.url.clone())
}
/// Providers to choose from. Gives back the one that was pressed.
fn tiles(ui: &mut Ui, kit: &mut Kit, show: &[&Known], w: f32) -> Option<String> {
    let look = kit.look;
    let mut chosen = None;
    let cols = (((w + 6.0) / 196.0) as usize).max(1);
    let cw = (w - (cols - 1) as f32 * 6.0) / cols as f32;
    for row in show.chunks(cols) {
        let laid: Vec<_> = row.iter().map(|k| {
            let (name, more) = named(&k.name);
            let a = ui.painter().layout_job(say(&name, mid(14.0), 18.9, look.fg, cw - 70.0));
            let b = (!more.is_empty()).then(|| ui.painter().layout_job(say(&more, sans(12.25), 16.5, look.ink3, cw - 70.0)));
            (a, b)
        }).collect();
        let tall = laid.iter().map(|l| l.0.size().y + l.1.as_ref().map_or(0.0, |b| b.size().y) + 18.0).fold(58.0, f32::max);
        let (_, r) = ui.allocate_space(vec2(w, tall + 6.0));
        for (i, (k, (a, b))) in row.iter().zip(laid).enumerate() {
            let c = Rect::from_min_size(r.min + vec2(i as f32 * (cw + 6.0), 0.0), vec2(cw, tall));
            let hit = press(ui, c, ("add", &k.id), &k.name);
            ui.painter().rect_filled(c, 14.0, if hit.hovered() { look.lift2 } else { look.lift });
            logo(ui, kit, &k.id, pos2(c.min.x + 29.0, c.center().y), 30.0, if hit.hovered() { look.accent } else { look.ink2 });
            let h = a.size().y;
            let y = c.center().y - (h + b.as_ref().map_or(0.0, |b| b.size().y)) / 2.0;
            ui.painter().galley(pos2(c.min.x + 56.0, y), a, look.fg);
            if let Some(b) = b {
                ui.painter().galley(pos2(c.min.x + 56.0, y + h), b, look.ink3);
            }
            if hit.clicked() {
                chosen = Some(k.id.clone());
            }
        }
    }
    chosen
}
/// What omp asks for while it signs in, and how it went.
#[allow(clippy::too_many_arguments)]
fn signing(ui: &mut Ui, kit: &mut Kit, d: &Desk, p: &mut Providers, k: &Known, step: &Step, url: &str, w: f32) {
    let (look, id) = (kit.look, &k.id);
    match step {
        Step::Busy => {
            ui.add_space(6.0);
            let v = d.view(SERVICE);
            if let Some((v, a)) = v.and_then(|v| Some((v, v.asks.first()?))) {
                let top = ui.cursor().min;
                let mut c = ui.new_child(UiBuilder::new().id_salt("sign in").max_rect(Rect::from_min_size(top, vec2(w, 4000.0))));
                composer::ask(&mut c, kit, v, a, w, true);
                let tall = c.min_rect().height();
                ui.allocate_space(vec2(w, tall));
            } else {
                let (_, r) = ui.allocate_space(vec2(w, 100.0));
                ui.painter().rect_filled(r, 18.0, look.lift);
                let t = kit.beat();
                logo(ui, kit, &id, r.min + vec2(34.0, 32.0), 28.0, look.accent.gamma_multiply(0.7 + 0.3 * (t * 4.0).sin()));
                let now = v.map_or("", |v| &v.activity);
                cut(ui.painter(), r.min + vec2(62.0, 32.0), if !now.is_empty() { now } else if url.is_empty() { "Getting ready…" } else { "Waiting for you to finish in the browser…" }, sans(14.0), look.ink2, w - 80.0);
                let mut x = r.min.x + 20.0;
                if !url.is_empty() {
                    let b = pill(ui, kit, pos2(x, r.min.y + 54.0), "Open the page again", false, false);
                    x = b.rect.max.x + 8.0;
                    if b.clicked() {
                        crate::pen::ask(kit.hand, "browse", json!({ "url": url }));
                    }
                }
                if pill(ui, kit, pos2(x, r.min.y + 54.0), "Cancel", false, false).clicked() {
                    give_up(kit, p);
                }
            }
        }
        Step::Done | Step::Wrong(_) => {
            let n = k.models.len();
            let (icon, c, t) = if let Step::Wrong(e) = step { ("circle-alert", look.bad, e.clone()) } else { ("check", look.good, format!("Signed in.{}", if n > 0 { format!(" {n} models are ready.") } else { String::new() })) };
            let top = ui.cursor().min;
            art::icon(ui.painter(), icon, top + vec2(8.0, 18.5), 16.0, c);
            ui.add_space(8.0);
            words(ui, kit, say(&t, sans(14.0), 21.0, c, w - 26.0), 26.0);
            ui.add_space(8.0);
        }
        Step::Idle => {}
    }
}
/// The first provider, for the setup: the best known, or one by name, and signing in to it right there.
pub fn first(ui: &mut Ui, kit: &mut Kit, d: &Desk, p: &mut Providers, w: f32) {
    let look = kit.look;
    let list = match signed(kit) {
        Some(Ok(v)) => v,
        r => {
            let (t, c) = match &r { Some(Err(e)) => (e.as_str(), look.bad), _ => ("Asking omp…", look.ink3) };
            let g = ui.painter().layout_job(say(t, sans(14.0), 21.0, c, w));
            let (_, r) = ui.allocate_space(vec2(w, g.size().y.max(60.0)));
            ui.painter().galley(r.center() - g.size() / 2.0, g, c);
            return;
        }
    };
    let all: Vec<Known> = list.as_array().into_iter().flatten().filter(|k| k["available"] == true).map(|k| {
        let id = k["id"].as_str().unwrap_or_default();
        Known { id: id.into(), name: k["name"].as_str().unwrap_or(id).into(), login: true, ready: false, models: vec![] }
    }).collect();
    if let Some(k) = all.iter().find(|k| k.id == p.chosen) {
        let (step, url) = state(d, p, &k.id);
        let (name, detail) = named(&k.name);
        let (_, r) = ui.allocate_space(vec2(w, 52.0));
        let ink = if step == Step::Busy { look.accent.gamma_multiply(0.7 + 0.3 * (kit.beat() * 4.0).sin()) } else { look.fg };
        logo(ui, kit, &k.id, pos2(r.min.x + 20.0, r.min.y + 20.0), 40.0, ink);
        cut(ui.painter(), pos2(r.min.x + 54.0, r.min.y + if detail.is_empty() { 20.0 } else { 11.0 }), &name, bold(16.8), look.fg, w - 240.0);
        cut(ui.painter(), pos2(r.min.x + 54.0, r.min.y + 31.0), &detail, sans(12.6), look.ink3, w - 240.0);
        let t = "Other providers";
        if link(ui, kit, pos2(r.max.x - wide(ui.painter(), t, sans(14.0)), r.min.y + 20.0), t, look.ink2).clicked() {
            p.chosen.clear();
            if step == Step::Busy {
                give_up(kit, p);
            }
            return;
        }
        if matches!(step, Step::Idle | Step::Wrong(_)) && step != Step::Idle {
            let (_, r) = ui.allocate_space(vec2(w, 40.0));
            if pill(ui, kit, r.min, "Try again", true, false).clicked() {
                sign_in(kit, p, &k.id);
            }
        }
        // The one thing that is asked comes with its own buttons.
        let id = k.id.clone();
        signing(ui, kit, d, p, k, &step, &url, w);
        if step == Step::Busy && p.sign.lock().unwrap().step == Step::Idle && p.chosen == id {
            p.chosen.clear();
        }
        return;
    }
    let (_, r) = ui.allocate_space(vec2(w, 42.0));
    let sw = w.min(300.0);
    search(ui, kit, Rect::from_center_size(r.center(), vec2(sw, 40.0)), Id::unique("setup providers"), &mut p.find, &format!("Search {} providers", all.len()));
    ui.add_space(10.0);
    let left: Vec<&Known> = all.iter().collect();
    let q = p.find.trim();
    let show: Vec<&Known> = if q.is_empty() { POPULAR.iter().filter_map(|id| left.iter().find(|k| k.id == *id).copied()).collect() } else { rank(&left, q, |k| format!("{} {}", k.name, k.id)) };
    if show.is_empty() {
        let (_, r) = ui.allocate_space(vec2(w, 60.0));
        ui.painter().text(r.center(), Align2::CENTER_CENTER, "No provider goes by that name.", sans(14.0), look.ink3);
    }
    if let Some(id) = tiles(ui, kit, &show, w) {
        sign_in(kit, p, &id);
        p.chosen = id;
    }
}

pub fn page(ui: &mut Ui, kit: &mut Kit, d: &Desk, s: &mut Settings, w: f32, mine: &Mine, hot: &mut String) {
    let look = kit.look;
    let mut p = std::mem::take(&mut s.providers);
    let signed = signed(kit);
    let own = kit.get("services", json!({}), 600);
    let own: Vec<Value> = own.and_then(Result::ok).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    let usage = kit.get("usage", json!({}), 300).and_then(Result::ok).unwrap_or_default();
    let reports: Vec<Value> = usage["reports"].as_array().cloned().unwrap_or_default();
    let off = names(d, "disabledProviders");
    let of = |id: &str| d.models.iter().filter(|m| m["provider"] == id).cloned().collect::<Vec<_>>();
    let mut all: Vec<Known> = signed.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.as_array()).into_iter().flatten().map(|k| {
        let id = k["id"].as_str().unwrap_or_default();
        let models = of(id);
        Known { id: id.into(), name: k["name"].as_str().unwrap_or(id).into(), login: k["available"] == true, ready: k["authenticated"] == true || !models.is_empty(), models }
    }).collect();
    // A server of your own stays in sight while it gives no models.
    for id in d.models.iter().filter_map(|m| m["provider"].as_str()).chain(own.iter().filter_map(|o| o["id"].as_str())) {
        if !all.iter().any(|k| k.id == id) {
            all.push(Known { id: id.into(), name: id.into(), login: false, ready: true, models: of(id) });
        }
    }
    let at = s.place.split_once('/').map(|x| x.1.to_string());
    if let Some(k) = at.and_then(|a| all.iter().position(|k| k.id == a)).map(|i| all.swap_remove(i)) {
        one(ui, kit, d, s, &mut p, &k, own.iter().any(|o| o["id"] == k.id.as_str()), &reports, off.contains(&k.id), w, mine, hot);
        s.providers = p;
        return;
    }
    if s.place.contains('/') {
        // It is not there (any more), such as a server that was just taken out.
        let (_, r) = ui.allocate_space(vec2(w, 32.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, if signed.is_none() { "Asking omp…" } else { "This provider is not there any more." }, sans(14.0), look.ink3);
        s.providers = p;
        return;
    }

    title3(ui, look, "Connected", w);
    let ready: Vec<&Known> = all.iter().filter(|k| k.ready || off.contains(&k.id)).collect();
    if ready.is_empty() {
        let t = match &signed { None => "Asking omp…", Some(Err(e)) => e, _ => "Nobody yet. Pick one below to get your first models." };
        words(ui, kit, say(t, sans(14.0), 21.0, look.ink3, w), 0.0);
        ui.add_space(12.0);
    }
    for (i, k) in ready.iter().enumerate() {
        let (_, r) = ui.allocate_space(vec2(w, 64.0));
        if i + 1 < ready.len() {
            ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, look.hair));
        }
        let shut = off.contains(&k.id);
        let y = r.center().y;
        let b = r.with_max_x(r.max.x - 58.0);
        let hit = press(ui, b, ("open", &k.id), &k.name);
        let ink = if shut { look.ink3 } else { look.fg };
        logo(ui, kit, &k.id, pos2(r.min.x + 18.0, y), 36.0, ink);
        let push = ui.ctx().animate_bool_with_time(hit.id.with("push"), hit.hovered(), 0.2);
        art::icon(ui.painter(), "chevron-right", pos2(b.max.x - 12.0 + push * 3.0, y), 16.0, if hit.hovered() { look.fg } else { look.ink3 });
        let mut right = b.max.x - 34.0;
        let used = reports.iter().filter(|r| r["provider"] == k.id.as_str()).flat_map(|r| r["limits"].as_array().into_iter().flatten()).filter_map(spent).fold(None, |a: Option<f64>, x| Some(a.map_or(x, |a| a.max(x))));
        if let Some(u) = used {
            let t = format!("{}% used", (u * 100.0).round());
            let c = if u > 0.8 { look.warn } else { look.accent };
            right = ui.painter().text(pos2(right, y), Align2::RIGHT_CENTER, t, sans(12.25), look.ink3).min.x - 10.0;
            if w > 520.0 {
                dots(ui.painter(), pos2(right - 64.0, y), 64.0, u as f32, c, look.glow);
                right -= 78.0;
            }
        }
        let (name, detail) = named(&k.name);
        cut(ui.painter(), pos2(r.min.x + 50.0, y - 10.0), &name, mid(14.0), ink, right - r.min.x - 60.0);
        let here = own.iter().find(|o| o["id"] == k.id.as_str());
        let n = k.models.len();
        let state = if shut { "Switched off".into() } else if n > 0 { format!("{n} model{}", if n > 1 { "s" } else { "" }) } else if here.is_some() { "No models yet".into() } else { "Signed in".into() };
        let url = here.and_then(|o| o["url"].as_str()).map_or(String::new(), |u| format!(", {}", u.trim_start_matches("https://").trim_start_matches("http://")));
        let text = format!("{}{state}{url}", if detail.is_empty() { String::new() } else { format!("{detail}, ") });
        cut(ui.painter(), pos2(r.min.x + 50.0, y + 10.0), &text, sans(12.25), look.ink3, right - r.min.x - 60.0);
        if hit.clicked() {
            s.place = format!("providers/{}", k.id);
            p.models.clear();
        }
        if toggle(ui, kit, pos2(r.max.x, y), &format!("Use {}", k.name), !shut) {
            save_name(kit.hand, d, "disabledProviders", &k.id, !shut);
        }
    }
    ui.add_space(34.0);

    let (_, r) = ui.allocate_space(vec2(w, 42.0));
    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Add a provider", mid(12.6), look.ink3);
    let n = all.iter().filter(|k| k.login).count();
    let sw = 230.0f32.min(w * 0.6);
    search(ui, kit, Rect::from_min_max(pos2(r.max.x - sw, r.min.y), r.max), Id::unique("search providers"), &mut p.find, &if n == 0 { "Search providers".into() } else { format!("Search {n} providers") });
    ui.add_space(6.0);
    let left: Vec<&Known> = all.iter().filter(|k| k.login && !k.ready && !off.contains(&k.id)).collect();
    let q = p.find.trim().to_string();
    let show: Vec<&Known> = if !q.is_empty() {
        rank(&left, &q, |k| format!("{} {}", k.name, k.id))
    } else if p.more {
        let mut l = left.clone();
        l.sort_by_key(|k| k.name.to_lowercase());
        l
    } else {
        POPULAR.iter().filter_map(|id| left.iter().find(|k| k.id == *id).copied()).collect()
    };
    if show.is_empty() && !q.is_empty() {
        words(ui, kit, say(&format!("No provider matches “{q}”. A server of your own goes below."), sans(14.0), 21.0, look.ink3, w), 0.0);
        ui.add_space(12.0);
    }
    if let Some(id) = tiles(ui, kit, &show, w) {
        s.place = format!("providers/{id}");
        p.models.clear();
    }
    if q.is_empty() && all.len() > POPULAR.len() {
        let (_, r) = ui.allocate_space(vec2(w, 38.0));
        if link(ui, kit, r.left_center(), if p.more { "Show the best known" } else { "Show all of them" }, look.accent_text).clicked() {
            p.more = !p.more;
        }
    }
    ui.add_space(34.0);
    server(ui, kit, &mut p, w);
    ui.add_space(34.0);
    s.providers = p;
}

/// A server of your own, by its address.
fn server(ui: &mut Ui, kit: &mut Kit, p: &mut Providers, w: f32) {
    let look = kit.look;
    title3(ui, look, "A server of your own", w);
    let Some(mut o) = p.own.take() else {
        words(ui, kit, say("omp finds Ollama, LM Studio and llama.cpp on this computer by itself. Anything else, such as a server in your network or a company gateway, needs its address.", sans(14.0), 21.0, look.ink3, w.min(520.0)), 0.0);
        let (_, r) = ui.allocate_space(vec2(w, 34.0));
        if link(ui, kit, r.left_center(), "Add its address", look.accent_text).clicked() {
            p.own = Some(Own::default());
        }
        return;
    };
    ui.add_space(6.0);
    let w = w.min(520.0);
    let names: Vec<&str> = KINDS.iter().map(|k| k[1]).collect();
    // Five names seldom fit on one line; those that do not stand on the next.
    let half = if pick_width(ui.painter(), &names) > w { 2 } else { 5 };
    for (n, part) in [&names[..half], &names[half..]].into_iter().enumerate().filter(|x| !x.1.is_empty()) {
        let (_, r) = ui.allocate_space(vec2(w, 40.0));
        let from = n * half;
        let cw = pick_width(ui.painter(), part);
        if let Some(i) = pick(ui, kit, pos2(r.min.x + cw, r.min.y + 18.0), &format!("Kind of server {n}"), part, o.kind.checked_sub(from).filter(|k| *k < part.len())) {
            o.kind = from + i;
        }
    }
    let mut send = false;
    for (i, (label, hint, more)) in [("Name", "home-server", ""), ("Address", "http://192.168.1.20:8000/v1", ""), ("Key", "Leave empty if it needs none", "Saved as plain text in omp’s models.yml. The name of an environment variable works too."), ("Models", "Leave empty to ask the server", "Names with commas between them.")].into_iter().enumerate() {
        ui.add_space(12.0);
        let (_, r) = ui.allocate_space(vec2(w, 66.0));
        ui.painter().text(r.min + vec2(0.0, 10.0), Align2::LEFT_CENTER, label, mid(14.0), look.fg);
        let f = Rect::from_min_max(r.min + vec2(0.0, 26.0), r.max);
        let res = typed(ui, kit, f, Id::unique(("server", i)), &mut o.fields[i], hint, false, false);
        send |= res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if !more.is_empty() {
            ui.add_space(4.0);
            words(ui, kit, say(more, sans(12.25), 17.8, look.ink3, w), 0.0);
        }
    }
    ui.add_space(16.0);
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    let busy = *p.adding.lock().unwrap();
    let go = pill(ui, kit, r.min, if busy { "Looking for models…" } else { "Add server" }, true, false);
    let no = pill(ui, kit, pos2(go.rect.max.x + 8.0, r.min.y), "Cancel", false, false);
    if (go.clicked() || send) && !busy {
        let [name, url, key, models] = o.fields.each_ref().map(|t| t.trim().to_string());
        let mut id: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        while id.contains("--") {
            id = id.replace("--", "-");
        }
        let id = id.trim_matches('-').to_string();
        if id.is_empty() || !url::Url::parse(&url).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some()) {
            let t = if id.is_empty() { "Give it a name" } else { "Enter the whole address, such as http://192.168.1.20:8000/v1" };
            kit.later(move |_, d, _| d.toast(t, Level::Warning));
        } else {
            *p.adding.lock().unwrap() = true;
            let entry = entry_for(KINDS[o.kind][0], &url, &key, &models);
            let (h, known, adding) = (kit.hand.clone(), kit.kept.known.clone(), p.adding.clone());
            kit.hand.run(async move {
                let r = async {
                    h.ask("service-add", json!({ "name": id, "entry": entry })).await?;
                    again(&h, &known).await
                }.await;
                *adding.lock().unwrap() = false;
                r?;
                h.with(|d| {
                    let n = d.models.iter().filter(|m| m["provider"] == id.as_str()).count();
                    match n {
                        0 => d.toast("Added, but it gave no models yet. Is it running?", Level::Warning),
                        n => d.toast(format!("Added, with {n} model{}", if n > 1 { "s" } else { "" }), Level::Info),
                    }
                });
                Ok(())
            });
            return;
        }
    }
    if !no.clicked() {
        p.own = Some(o);
    }
}

#[allow(clippy::too_many_arguments)]
fn one(ui: &mut Ui, kit: &mut Kit, d: &Desk, s: &mut Settings, p: &mut Providers, k: &Known, own: bool, reports: &[Value], shut: bool, w: f32, mine: &Mine, hot: &mut String) {
    let look = kit.look;
    let id = k.id.clone();
    let (name, detail) = named(&k.name);
    let (step, url) = state(d, p, &id);
    let (_, r) = ui.allocate_space(vec2(w, 92.0));
    let y = r.min.y + 32.0;
    let glow = if step == Step::Busy { let t = kit.beat(); look.accent.gamma_multiply(0.7 + 0.3 * (t * 4.0).sin()) } else if shut { look.ink3 } else { look.fg };
    logo(ui, kit, &id, pos2(r.min.x + 32.0, y), 64.0, glow);
    cut(ui.painter(), pos2(r.min.x + 82.0, y - 12.0), &name, bold(22.4), look.fg, w - 140.0);
    let state = if shut { "Switched off. omp does not use it." } else if k.ready { "Connected" } else { "Not connected yet" };
    cut(ui.painter(), pos2(r.min.x + 82.0, y + 14.0), &if detail.is_empty() { state.into() } else { format!("{detail}. {state}") }, sans(14.0), look.ink3, w - 140.0);
    if (k.ready || shut) && toggle(ui, kit, pos2(r.max.x, y), &format!("Use {}", k.name), !shut) {
        save_name(kit.hand, d, "disabledProviders", &id, !shut);
    }

    if k.login {
        let (_, r) = ui.allocate_space(vec2(w, 42.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, if k.ready { "Accounts" } else { "Sign in" }, mid(12.6), look.ink3);
        if step != Step::Busy {
            let t = if k.ready { "Add account" } else { "Sign in or add a key" };
            let bw = wide(ui.painter(), t, mid(14.0)) + 32.0;
            if pill(ui, kit, pos2(r.max.x - bw, r.min.y + 3.0), t, !k.ready, false).clicked() {
                sign_in(kit, p, &id);
            }
        }
        if !k.ready && step == Step::Idle {
            words(ui, kit, say("omp asks for what this provider needs: a sign-in in your browser, or a key. Keys go straight to omp and are never shown again.", sans(14.0), 21.0, look.ink3, w.min(520.0)), 0.0);
        }
        signing(ui, kit, d, p, k, &step, &url, w);
        if k.ready {
            let (h, x) = (kit.hand.clone(), id.clone());
            let accounts = kit.fetch(format!("accounts {id}"), 600, async move {
                h.service().await?;
                Ok(h.rpc(SERVICE, "get_logout_accounts", json!({ "providerId": x })).await?["accounts"].clone())
            });
            let list: Vec<Value> = accounts.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.as_array()).cloned().unwrap_or_default();
            if list.is_empty() {
                let (_, r) = ui.allocate_space(vec2(w, 45.0));
                cut(ui.painter(), r.left_center(), if accounts.is_none() { "Reading your accounts…" } else { "Set up outside omp, for example by an environment variable." }, sans(14.0), look.ink3, w);
            }
            for (i, a) in list.iter().enumerate() {
                let (_, r) = ui.allocate_space(vec2(w, 64.0));
                if i + 1 < list.len() {
                    ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, look.hair));
                }
                let y = r.center().y;
                art::icon(ui.painter(), if a["type"] == "oauth" { "user-round" } else { "key-round" }, pos2(r.min.x + 8.5, y), 17.0, look.ink3);
                let t = a["connection"]["disconnectLabel"].as_str().unwrap_or("Sign out");
                let bw = wide(ui.painter(), t, mid(14.0)) + 32.0;
                cut(ui.painter(), pos2(r.min.x + 32.0, y - 10.0), a["label"].as_str().unwrap_or_default(), mid(14.0), look.fg, w - bw - 50.0);
                cut(ui.painter(), pos2(r.min.x + 32.0, y + 10.0), a["detail"].as_str().unwrap_or_default(), sans(12.25), look.ink3, w - bw - 50.0);
                if ui.push_id(i, |ui| pill(ui, kit, pos2(r.max.x - bw, y - 18.0), t, false, true)).inner.clicked() {
                    let (h, known, args) = (kit.hand.clone(), kit.kept.known.clone(), json!({ "providerId": a["provider"], "credentialId": a["credentialId"] }));
                    kit.hand.run(async move {
                        let r = h.rpc(SERVICE, "logout", args).await?;
                        let t = r["remainingSource"].as_str().map_or("Signed out".into(), |s| format!("Signed out. Still signed in through {s}."));
                        h.with(|d| d.toast(t, Level::Info));
                        again(&h, &known).await
                    });
                }
            }
        }
        ui.add_space(34.0);
    }

    let mine_reports: Vec<&Value> = reports.iter().filter(|r| r["provider"] == id.as_str()).collect();
    if !mine_reports.is_empty() {
        title3(ui, look, "Limits", w);
        ui.add_space(6.0);
        for r in mine_reports {
            limits(ui, kit, r, w);
            ui.add_space(14.0);
        }
        ui.add_space(20.0);
    }

    if !k.models.is_empty() {
        let n = k.models.len();
        let (_, r) = ui.allocate_space(vec2(w, 42.0));
        ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Models", mid(12.6), look.ink3);
        if n > 8 {
            search(ui, kit, Rect::from_min_max(pos2(r.max.x - 230.0f32.min(w * 0.6), r.min.y), r.max), Id::unique("search models"), &mut p.models, &format!("Search {n} models"));
        }
        let shown = rank(&k.models, &p.models, |m| format!("{} {}", m["name"].as_str().unwrap_or_default(), m["id"].as_str().unwrap_or_default()));
        if shown.is_empty() {
            let (_, r) = ui.allocate_space(vec2(w, 45.0));
            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "No model matches.", sans(14.0), look.ink3);
        }
        ScrollArea::vertical().id_salt("models of one").max_height(460.0).auto_shrink([false, true]).show_rows(ui, 64.0, shown.len(), |ui, range| for i in range {
            model_row(ui, kit, d, &shown[i], w - 6.0, i + 1 < shown.len());
        });
        ui.add_space(34.0);
    }

    if k.ready {
        title3(ui, look, "How omp uses it", w);
        let order = names(d, "modelProviderOrder");
        let first = order.first() == Some(&id);
        let (_, r) = ui.allocate_space(vec2(w, 66.0));
        two(ui, kit, r, "Try it first", "When several providers have the same model.", w - 60.0);
        if toggle(ui, kit, r.right_center(), "Try it first", first) {
            let mut l = order;
            l.retain(|x| *x != id);
            if !first {
                l.insert(0, id.clone());
            }
            save(kit.hand, "modelProviderOrder", json!(l));
        }
        ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, look.hair));
        let (_, r) = ui.allocate_space(vec2(w, 66.0));
        two(ui, kit, r, "Requests at once", "Fewer keeps you under a strict limit.", w - 140.0);
        let now = val(d, "providers.maxInFlightRequests")[&id].as_i64().unwrap_or(0);
        let t = if now == 0 { "No limit".into() } else { now.to_string() };
        let hit = drop_down(ui, kit, r.right_center(), "at once", &t, "chevron-down", 220.0);
        if hit.clicked() {
            let l = [0, 1, 2, 4, 8, 16, 32].map(|n: i64| {
                let id = id.clone();
                (if n == 0 { "No limit".into() } else { n.to_string() }, n == now, Box::new(move |h: &Hand, d: &mut Desk, _: &mut Kept| save_in(h, d, "providers.maxInFlightRequests", &id, json!(n))) as Later)
            });
            list(kit, hit.rect, l.into());
        }
        for e in s.special(&id) {
            ui.painter().hline(ui.max_rect().min.x..=ui.max_rect().min.x + w, ui.cursor().min.y - 0.5, Stroke::new(1.0, look.hair));
            s.row(ui, kit, d, &e, w, false, mine, hot);
        }
        ui.add_space(20.0);
    }
    if own {
        let (_, r) = ui.allocate_space(vec2(w, 40.0));
        let sure = p.removing == id;
        if pill(ui, kit, r.min, if sure { "Yes, remove it" } else { "Remove this server" }, false, true).clicked() {
            if sure {
                p.removing.clear();
                s.place = "providers".into();
                let (h, known) = (kit.hand.clone(), kit.kept.known.clone());
                kit.hand.run(async move {
                    h.ask("service-remove", json!({ "name": id })).await?;
                    again(&h, &known).await
                });
            } else {
                p.removing = id;
            }
        }
    }
}
fn two(ui: &Ui, kit: &Kit, r: Rect, name: &str, text: &str, w: f32) {
    cut(ui.painter(), r.left_center() - vec2(0.0, 10.0), name, mid(14.0), kit.look.fg, w);
    cut(ui.painter(), r.left_center() + vec2(0.0, 11.0), text, sans(12.25), kit.look.ink3, w);
}
fn model_row(ui: &mut Ui, kit: &mut Kit, d: &Desk, m: &Value, w: f32, more: bool) {
    let look = kit.look;
    let (_, r) = ui.allocate_space(vec2(w, 64.0));
    if more {
        ui.painter().hline(r.x_range(), r.max.y - 0.5, Stroke::new(1.0, look.hair));
    }
    let name = m["name"].as_str().unwrap_or_default();
    let selector = m["selector"].as_str().unwrap_or_default().to_string();
    let roles = crate::settings::roles();
    let has = |role: &str| val(d, "modelRoles")[role].as_str().is_some_and(|s| model(d, s).is_some_and(|x| x["selector"] == selector.as_str()));
    let now: Vec<&str> = roles.iter().filter(|r| has(r.0)).map(|r| r.1).collect();
    let t = if now.is_empty() { "Use for…".into() } else { now.join(", ") };
    let hit = drop_down(ui, kit, r.right_center(), &selector, &t, "chevron-down", 190.0);
    let room = hit.rect.min.x - r.min.x - 16.0;
    cut(ui.painter(), r.left_center() - vec2(0.0, 10.0), name, mid(14.0), look.fg, room);
    let mut facts: Vec<String> = vec![];
    if let Some(n) = m["contextWindow"].as_f64() { facts.push(format!("{} tokens", compact(n).replace(".0", ""))) }
    facts.push(cost(m));
    if let Some(l) = m["thinking"].as_array().and_then(|t| t.last()?.as_str()) { facts.push(format!("thinks up to {}", level_name(l).to_lowercase())) }
    if m["input"].as_array().is_some_and(|i| i.iter().any(|x| x == "image")) { facts.push("sees images".into()) }
    cut(ui.painter(), r.left_center() + vec2(0.0, 10.0), &facts.join(", "), sans(12.25), look.ink3, room);
    if hit.clicked() {
        let l = roles.iter().map(|&(role, name)| {
            let to = selector.clone();
            (name.to_string(), has(role), Box::new(move |h: &Hand, d: &mut Desk, _: &mut Kept| save_in(h, d, "modelRoles", role, json!(to))) as Later)
        }).collect();
        list(kit, hit.rect, l);
    }
}
fn cost(m: &Value) -> String {
    let n = |k: &str| m["cost"][k].as_f64();
    let usd = |x: f64| if x == x.round() { format!("${x}") } else { format!("${x:.2}") };
    match (n("input"), n("output")) {
        (Some(a), Some(b)) if a + b > 0.0 => format!("{} in, {} out", usd(a), usd(b)),
        (Some(_), Some(_)) => "No price per token".into(),
        _ => "Not known".into(),
    }
}
/// Stops signing in. omp starts anew, as it cannot be told to forget a question.
fn give_up(kit: &Kit, p: &Providers) {
    {
        let mut g = p.sign.lock().unwrap();
        g.run += 1;
        g.step = Step::Idle;
    }
    let h = kit.hand.clone();
    kit.hand.run(async move {
        h.close_view(SERVICE).await?;
        h.service().await
    });
}
fn sign_in(kit: &mut Kit, p: &mut Providers, id: &str) {
    let run = {
        let mut g = p.sign.lock().unwrap();
        *g = Sign { of: id.into(), run: g.run + 1, step: Step::Busy, url: String::new() };
        g.run
    };
    let (h, known, sign, id) = (kit.hand.clone(), kit.kept.known.clone(), p.sign.clone(), id.to_string());
    kit.hand.run(async move {
        let r = async {
            h.service().await?;
            h.rpc(SERVICE, "login", json!({ "providerId": id })).await?;
            again(&h, &known).await
        }.await;
        {
            let mut g = sign.lock().unwrap();
            if g.run == run {
                g.step = match r { Ok(_) => Step::Done, Err(e) => Step::Wrong(e) };
            }
        }
        h.with(|d| if let Some(v) = d.view_mut(SERVICE) { v.asks.clear(); v.activity.clear() });
        Ok(())
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_servers_and_limits() {
        assert_eq!(named("Anthropic (Claude Pro/Max)"), ("Anthropic".into(), "Claude Pro/Max".into()));
        assert_eq!(named("xAI"), ("xAI".into(), String::new()));
        let e = entry_for("openai", "http://a/v1", "", "");
        assert_eq!(e, json!({ "baseUrl": "http://a/v1", "api": "openai-completions", "auth": "none", "discovery": { "type": "openai-models-list" } }));
        assert_eq!(entry_for("ollama", "http://a", "K", "x, y")["models"], json!([{ "id": "x" }, { "id": "y" }]));
        assert_eq!(spent(&json!({ "amount": { "used": 5, "limit": 20 } })), Some(0.25));
        assert_eq!(spent(&json!({ "amount": { "used": 5 } })), None);
    }
}
