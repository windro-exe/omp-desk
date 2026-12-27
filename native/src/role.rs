//! Main agents of your own: choosing one for a session, and the dialog where one is written.
use crate::{
    art,
    composer::{level_name, models, pill},
    convo::Level,
    desk::{Desk, Hand, View},
    form::*,
    pen::*,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::sync::Arc;

const LIST: &str = "main-agents";
/// What an agent may use when it should only look around.
const LOOK: &str = "read, grep, glob";

/// What is being written. It outlives its dialog, so a press beside it loses nothing.
#[derive(Clone, PartialEq)]
pub struct Draft {
    was: String,
    of: Value,
    first: Value,
    own_tools: bool,
    picking: bool,
    find: String,
    sure: bool,
    /// The dialog this one was opened from.
    back: Option<&'static str>,
}
impl Draft {
    pub fn unsaved(&self) -> bool {
        self.of != self.first
    }
}
pub enum Act {
    /// Empty for omp's own way.
    Use(String),
    /// Empty for a new one.
    Edit(String),
}

pub fn all(kit: &mut Kit) -> Option<Said> {
    kit.get(LIST, json!({}), 10)
}
fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}
/// The model and the effort an agent asks for, empty where it asks for none.
pub fn brings(kit: &mut Kit, name: &str) -> [String; 2] {
    let list = all(kit).and_then(Result::ok);
    let it = list.as_ref().and_then(|l| l.as_array()?.iter().find(|a| a["name"] == name));
    ["model", "effort"].map(|k| it.map_or(String::new(), |a| text(a, k).into()))
}
/// The agent a session is on, as omp says it.
pub fn now(v: &View) -> Option<String> {
    v.status.get(LIST).and_then(|t| strip(t).trim().strip_prefix("agent: ").map(String::from)).filter(|t| !t.is_empty())
}
/// A session that began before there were agents has no such command, and would send the line to the model.
pub async fn switch(h: &Hand, id: &str, name: &str) -> Result<(), String> {
    h.ensure(id).await?;
    let knows = h.with(|d| d.view_mut(id).is_some_and(|v| v.commands.iter().any(|c| c["name"] == "agent")));
    if !knows {
        return Err("This session began before omp knew your agents. Start a new one to use them.".into());
    }
    h.quietly(id, &format!("/agent {}", if name.is_empty() { "off" } else { name })).await.map(drop)
}
pub fn open(kit: &mut Kit, name: &str, back: Option<&'static str>) {
    // What was typed and not saved is still there.
    if kit.kept.role.as_ref().is_none_or(|r| r.was != name || !r.unsaved()) {
        let known = match all(kit) { Some(Ok(l)) => l.as_array().into_iter().flatten().find(|a| a["name"] == name).cloned(), _ => None };
        let of = known.unwrap_or_else(|| json!({ "name": "", "description": "", "model": "", "effort": "", "tools": "", "skills": "", "deny": "", "text": "" }));
        let own_tools = !["", LOOK].contains(&text(&of, "tools"));
        kit.kept.role = Some(Draft { was: name.into(), first: of.clone(), of, own_tools, picking: false, find: String::new(), sure: false, back });
    }
    if let Some(r) = &mut kit.kept.role {
        (r.back, r.sure) = (back, false);
    }
    kit.kept.sheet = Some("agent");
}

/// omp itself, your agents, and a place for a new one, two beside each other.
pub fn choose(ui: &mut Ui, kit: &mut Kit, now: &str, w: f32, tall: f32) -> Option<Act> {
    let look = kit.look;
    let list = match all(kit) {
        Some(Ok(l)) => l,
        Some(Err(e)) => {
            words(ui, kit, say(&e, sans(14.0), 21.0, look.bad, w), 0.0);
            return None;
        }
        None => Arc::new(json!([])),
    };
    let mut tiles: Vec<(&str, &str, &str)> = vec![("", "omp", "Its own role and style")];
    tiles.extend(list.as_array().into_iter().flatten().map(|a| {
        let name = text(a, "name");
        (name, name, Some(text(a, "description")).filter(|t| !t.is_empty()).unwrap_or_else(|| text(a, "text").lines().next().unwrap_or_default()))
    }));
    let (made, mut done) = (tiles.len(), None);
    tiles.push(("", "New agent", "Your own instructions, tools and model"));
    let rows = tiles.len().div_ceil(2);
    ScrollArea::vertical().id_salt("agents").max_height((rows as f32 * 56.0).min(tall)).auto_shrink(false).show_rows(ui, 56.0, rows, |ui, range| {
        for n in range {
            let (_, r) = ui.allocate_space(vec2(w, 56.0));
            for (i, (key, name, about)) in tiles.iter().enumerate().skip(n * 2).take(2) {
                let c = Rect::from_min_size(r.min + vec2((i % 2) as f32 * (w / 2.0 + 3.0), 0.0), vec2(w / 2.0 - 3.0, 52.0));
                let (new, on) = (i == made, i < made && *key == now);
                let hit = press(ui, c, ("agent", i), name);
                if !new {
                    hit.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *name));
                }
                if on || hit.hovered() {
                    ui.painter().rect_filled(c, 14.0, if on { look.glow } else { look.wash });
                }
                let (y, mid_x) = (c.center().y, c.min.x + 21.0);
                let ink = if on { look.accent } else { look.ink2 };
                match i {
                    0 => art::pi_dots(ui.painter(), pos2(mid_x - 11.9, y - 8.5), ink),
                    _ => art::icon(ui.painter(), if new { "plus" } else { "user-round" }, pos2(mid_x, y), 17.0, ink),
                }
                let mine = i > 0 && !new;
                let room = c.width() - if mine { 92.0 } else { 56.0 };
                cut(ui.painter(), pos2(c.min.x + 42.0, y - 10.0), name, mid(14.0), if on { look.accent_text } else { look.fg }, room);
                cut(ui.painter(), pos2(c.min.x + 42.0, y + 9.0), about, sans(12.25), look.ink3, room);
                // Its own button lies over the tile, so it takes the press.
                if mine && button(ui, kit, pos2(c.max.x - 24.0, y), 34.0, "pencil", &format!("Edit {name}")).clicked() {
                    done = Some(Act::Edit(key.to_string()));
                } else if hit.clicked() {
                    done = Some(if new { Act::Edit(String::new()) } else { Act::Use(key.to_string()) });
                }
            }
        }
    });
    done
}
/// The same for a session that is open.
pub fn of_session(ui: &mut Ui, kit: &mut Kit, v: &View, w: f32, tall: f32, back: Option<&'static str>) {
    let is = now(v).unwrap_or_default();
    match choose(ui, kit, &is, w, tall) {
        Some(Act::Use(name)) if name != is => {
            let (h, id) = (kit.hand.clone(), v.id.clone());
            kit.hand.run(async move { switch(&h, &id, &name).await });
        }
        Some(Act::Edit(name)) => open(kit, &name, back),
        _ => {}
    }
}

/// True once the dialog is to shut.
pub fn page(ui: &mut Ui, kit: &mut Kit, d: &Desk, over: &Arc<std::sync::Mutex<bool>>, w: f32) {
    let look = kit.look;
    let Some(mut r) = kit.kept.role.take() else { return };
    head(ui, kit, if r.was.is_empty() { "New agent" } else { &r.was }, "Your instructions replace omp’s own role and style. Its tools and rules of work stay.", w);
    // A name over a field, at the left or the right half, or over both.
    let part = |ui: &mut Ui, kit: &Kit, of: &mut Value, at: Rect, key: &str, name: &str, more: &str, hint: &str| {
        let end = cut(ui.painter(), pos2(at.min.x, at.min.y + 10.0), name, mid(14.0), look.fg, at.width()).max.x;
        cut(ui.painter(), pos2(end + 10.0, at.min.y + 10.0), more, sans(12.25), look.ink3, at.max.x - end - 10.0);
        let mut t = text(of, key).to_string();
        if typed(ui, kit, Rect::from_min_max(at.min + vec2(0.0, 27.0), at.max), Id::unique(("agent", key)), &mut t, hint, false, at.height() > 70.0).changed() {
            of[key] = json!(t);
        }
    };
    let halves = |ui: &mut Ui| {
        let (_, b) = ui.allocate_space(vec2(w, 67.0));
        let (mut left, mut right) = (b, b);
        (left.max.x, right.min.x) = (b.center().x - 6.0, b.center().x + 6.0);
        (left, right)
    };
    let (a, b) = halves(ui);
    part(ui, kit, &mut r.of, a, "name", "Name", "", "planner");
    part(ui, kit, &mut r.of, b, "description", "What it is for", "", "Plans a change, never edits");
    ui.add_space(14.0);
    let (_, b) = ui.allocate_space(vec2(w, 173.0));
    part(ui, kit, &mut r.of, b, "text", "Instructions", "", "You are a planner. Read the code first, then write a short plan. Do not edit files.");
    ui.add_space(16.0);

    let model = text(&r.of, "model").to_string();
    let known = d.models.iter().find(|m| m["selector"] == model.as_str());
    let (_, b) = ui.allocate_space(vec2(w, 40.0));
    ui.painter().text(b.left_center(), Align2::LEFT_CENTER, "Model", mid(14.0), look.fg);
    let shown = if model.is_empty() { "As in the session" } else { known.map_or(model.as_str(), |m| text(m, "name")) };
    if drop_down(ui, kit, b.right_center(), "agent model", shown, if r.picking { "chevron-down" } else { "chevron-right" }, w * 0.6).clicked() {
        r.picking = !r.picking;
        r.find.clear();
    }
    if r.picking {
        if let Some(m) = models(ui, kit, d, &mut r.find, w, 190.0, |m| m["selector"] == model.as_str()) {
            (r.of["model"], r.picking) = (m["selector"].clone(), false);
        }
        ui.add_space(6.0);
        let (_, b) = ui.allocate_space(vec2(w, 36.0));
        if pill(ui, kit, b.min, "As in the session", false, false).clicked() {
            (r.of["model"], r.picking) = (json!(""), false);
        }
        ui.add_space(6.0);
    }
    ui.add_space(8.0);

    let mut levels: Vec<&str> = match known.and_then(|m| m["thinking"].as_array()) {
        Some(l) => l.iter().filter_map(Value::as_str).filter(|l| !["auto", "off"].contains(l)).collect(),
        None => vec!["low", "medium", "high", "xhigh"],
    };
    levels.splice(0..0, ["", "auto", "off"]);
    let names: Vec<&str> = levels.iter().map(|l| if l.is_empty() { "As in the session" } else { level_name(l) }).collect();
    let from = ui.cursor().min;
    ui.painter().text(from + vec2(0.0, 16.0), Align2::LEFT_CENTER, "Effort", mid(14.0), look.fg);
    // The chips end where the other controls do, on more lines if there are many.
    let need = names.iter().map(|n| wide(ui.painter(), n, sans(13.0)) + 26.0).sum::<f32>().min(w - 60.0);
    let mut c = ui.new_child(UiBuilder::new().id_salt("effort").max_rect(Rect::from_min_size(from + vec2(w - need, 0.0), vec2(need, 200.0))));
    let done = chips(&mut c, kit, &names, levels.iter().position(|l| *l == text(&r.of, "effort")), need, false);
    ui.allocate_space(vec2(w, c.min_rect().height().max(32.0)));
    if let Some(i) = done {
        r.of["effort"] = json!(levels[i]);
    }
    ui.add_space(8.0);

    let (_, b) = ui.allocate_space(vec2(w, 40.0));
    ui.painter().text(b.left_center(), Align2::LEFT_CENTER, "Tools", mid(14.0), look.fg);
    let at = if r.own_tools { 2 } else if text(&r.of, "tools") == LOOK { 1 } else { 0 };
    if let Some(i) = pick(ui, kit, b.right_center(), "Tools", &["All", "Only look", "Chosen"], Some(at)) {
        r.own_tools = i == 2;
        if i < 2 {
            r.of["tools"] = json!(["", LOOK][i]);
        }
    }
    if r.own_tools {
        let (_, b) = ui.allocate_space(vec2(w, 46.0));
        let mut t = text(&r.of, "tools").to_string();
        if typed(ui, kit, Rect::from_min_max(b.min + vec2(0.0, 6.0), b.max), Id::unique("agent tools"), &mut t, "omp’s names of them, such as read, grep, bash", false, false).changed() {
            r.of["tools"] = json!(t);
        }
    }
    ui.add_space(12.0);
    let (a, b) = halves(ui);
    part(ui, kit, &mut r.of, a, "skills", "Skills", "Empty is all, “none” is none", "Names, with commas");
    part(ui, kit, &mut r.of, b, "deny", "Commands it may not run", "* is anything", "git push*, rm *");
    ui.add_space(20.0);

    let (_, b) = ui.allocate_space(vec2(w, 36.0));
    let ready = !text(&r.of, "name").trim().is_empty() && !text(&r.of, "text").trim().is_empty() && (!r.own_tools || !text(&r.of, "tools").trim().is_empty());
    let save = ui.scope(|ui| {
        if !ready {
            ui.multiply_opacity(0.45);
        }
        pill(ui, kit, b.min, "Save", true, false)
    }).inner;
    // Sessions on this agent take what changed, or leave one that is gone.
    let done = |kit: &Kit, op: &'static str, ask: Value, was: String, to: String| {
        let (h, over, known) = (kit.hand.clone(), over.clone(), kit.kept.known.clone());
        kit.hand.run(async move {
            let new = h.ask(op, ask).await?;
            known.lock().unwrap().entry(format!("{LIST} {}", json!({}))).or_default().value = Some(Ok(Arc::new(new)));
            *over.lock().unwrap() = true;
            let on: Vec<String> = h.with(|d| {
                d.toast(if to.is_empty() { format!("{was} is in the Recycle Bin") } else { format!("Saved {to}") }, Level::Info);
                d.views.iter().filter(|v| !was.is_empty() && now(v).as_deref() == Some(&*was)).map(|v| v.id.clone()).collect()
            });
            for id in on {
                switch(&h, &id, &to).await?;
            }
            Ok(())
        });
    };
    if ready && save.clicked() {
        let mut ask = r.of.clone();
        ask["was"] = json!(r.was);
        done(kit, "main-agent-save", ask, r.was.clone(), text(&r.of, "name").trim().into());
    }
    let mut x = save.rect.max.x + 6.0;
    if r.unsaved() {
        let undo = pill(ui, kit, pos2(x, b.min.y), "Discard", false, false);
        x = undo.rect.max.x + 6.0;
        if undo.clicked() {
            r.of = r.first.clone();
            *over.lock().unwrap() = true;
        }
    }
    if !r.was.is_empty() {
        let t = if r.sure { "Yes, delete it" } else { "Delete" };
        let bin = pill(ui, kit, pos2(x, b.min.y), t, false, true);
        if bin.clicked() {
            if r.sure {
                done(kit, "main-agent-remove", json!({ "name": r.was }), r.was.clone(), String::new());
            }
            r.sure = !r.sure;
        }
    }
    kit.kept.role = Some(r);
}
/// After a save there is nothing left to come back to.
pub fn shut(kit: &mut Kit, saved: bool) {
    let back = kit.kept.role.as_ref().and_then(|r| r.back);
    if saved {
        kit.kept.role = None;
    }
    kit.kept.sheet = back;
}
