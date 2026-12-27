//! Settings, Instructions: the Markdown files omp takes its instructions from, and those of a project, to read and change.
use crate::{
    art,
    composer::pill,
    convo::Level,
    desk::{Desk, name_of},
    form::*,
    pen::*,
    settings::title3,
};
use eframe::egui::*;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}},
};

struct Draft {
    text: String,
    /// The time of the file it began from.
    at: Value,
    /// What was last given to the host. Once the file says the same, the draft goes on from there.
    sent: Option<String>,
}
impl Guide {
    pub fn unsaved(&self) -> bool {
        !self.drafts.is_empty()
    }
}
#[derive(Default)]
pub struct Guide {
    /// What was typed and not saved yet, by its file. It waits here while you look elsewhere.
    drafts: HashMap<String, Draft>,
    project: Arc<Mutex<Option<String>>>,
    busy: Arc<AtomicBool>,
    /// Asked for from the project: its files stand first.
    first: bool,
}

impl Guide {
    pub fn of(&mut self, cwd: String) {
        *self.project.lock().unwrap() = Some(cwd);
        self.first = true;
    }
    /// `at` is where the settings are: the list, or one file behind `instructions/`.
    pub fn page(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, at: &mut String, w: f32, tall: f32) {
        let look = kit.look;
        let recent: Vec<String> = d.recent_folders().into_iter().filter(|f| *f != d.home).collect();
        let chosen = self.project.lock().unwrap().clone();
        let cwd = chosen.or_else(|| d.now().map(|v| v.cwd.clone())).or_else(|| recent.first().cloned()).filter(|c| *c != d.home).unwrap_or_default();
        let all = match kit.get("notes", json!({ "cwd": cwd }), 10) {
            Some(Ok(l)) => l,
            other => {
                let t = other.map_or("Looking for files…".to_string(), |e| e.err().unwrap_or_default());
                words(ui, kit, say(&t, sans(14.0), 21.0, look.ink3, w), 0.0);
                return;
            }
        };
        let list = all.as_array().map_or(&[][..], |l| l);
        if let Some(n) = at.strip_prefix("instructions/").and_then(|p| list.iter().find(|n| n["path"] == p)) {
            return self.edit(ui, kit, d, &cwd, n, w, tall);
        }
        let mut list: Vec<&Value> = list.iter().collect();
        if self.first {
            list.sort_by_key(|n| n["group"] == "Everywhere" || n["group"] == "Your agents");
        }
        let mut was = "";
        for (i, n) in list.into_iter().enumerate() {
            let s = |k: &str| n[k].as_str().unwrap_or_default();
            let group = s("group");
            if group != was {
                if !was.is_empty() {
                    ui.add_space(26.0);
                }
                was = group;
                let y = ui.cursor().min.y;
                title3(ui, look, group, w);
                if group == "This project" && recent.len() > 1 {
                    let right = pos2(ui.max_rect().min.x + w, y + 9.5);
                    let hit = drop_down(ui, kit, right, "project", name_of(&cwd), "chevron-down", 260.0);
                    if hit.clicked() {
                        let choices = recent.iter().take(12).map(|f| {
                            let (to, f) = (self.project.clone(), f.clone());
                            (name_of(&f).to_string(), f == cwd, Box::new(move |_: &_, _: &mut _, _: &mut _| *to.lock().unwrap() = Some(f)) as Later)
                        });
                        crate::form::list(kit, hit.rect, choices.collect());
                    }
                    ui.add_space(8.0);
                }
            } else {
                ui.painter().hline(ui.max_rect().min.x..=ui.max_rect().min.x + w, ui.cursor().min.y, Stroke::new(1.0, look.hair));
            }
            let there = n["at"].is_u64();
            let (mark, ink) = if self.drafts.contains_key(s("path")) { ("Not saved", look.accent_text) } else if there { ("", look.ink3) } else { ("Not there yet", look.ink3) };
            let mw = wide(ui.painter(), mark, sans(12.6));
            let room = w - 34.0 - mw - 48.0;
            let text = (!s("text").is_empty()).then(|| ui.painter().layout_job(say(s("text"), sans(12.6), 18.0, look.ink3, room)));
            let below = text.as_ref().map_or(0.0, |g| g.size().y + 3.0);
            let (_, r) = ui.allocate_space(vec2(w, 38.0 + below));
            let hit = press(ui, r, ("note", i), s("name"));
            if hit.hovered() {
                ui.painter().rect_filled(r.expand2(vec2(10.0, 0.0)).shrink2(vec2(0.0, 1.0)), 12.0, look.wash);
            }
            art::icon(ui.painter(), if there { "file" } else { "file-plus" }, pos2(r.min.x + 9.0, r.center().y), 17.0, look.ink3);
            cut(ui.painter(), pos2(r.min.x + 34.0, r.min.y + 19.0), s("name"), mid(14.0), look.fg, room);
            if let Some(g) = text {
                ui.painter().galley(pos2(r.min.x + 34.0, r.min.y + 30.0), g, look.ink3);
            }
            ui.painter().text(pos2(r.max.x - 28.0, r.center().y), Align2::RIGHT_CENTER, mark, sans(12.6), ink);
            art::icon(ui.painter(), "chevron-right", pos2(r.max.x - 9.0, r.center().y), 15.0, look.ink3);
            if hit.clicked() {
                *at = format!("instructions/{}", s("path"));
                kit.forget("note ");
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn edit(&mut self, ui: &mut Ui, kit: &mut Kit, d: &Desk, cwd: &str, n: &Value, w: f32, tall: f32) {
        let look = kit.look;
        let path = n["path"].as_str().unwrap_or_default();
        let name = n["name"].as_str().unwrap_or_default();
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        cut(ui.painter(), r.min + vec2(0.0, 14.0), name, bold(24.5), look.fg, w);
        let text = n["text"].as_str().unwrap_or_default();
        if !text.is_empty() {
            words(ui, kit, say(text, sans(14.0), 21.0, look.ink3, w), 0.0);
        }
        ui.add_space(14.0);
        let args = json!({ "cwd": cwd, "path": path });
        let file = match kit.get("note", args.clone(), 3600) {
            Some(Ok(f)) => f,
            other => {
                let t = other.map_or("Reading…".to_string(), |e| e.err().unwrap_or_default());
                words(ui, kit, say(&t, sans(14.0), 21.0, look.ink3, w), 0.0);
                return;
            }
        };
        let base = file["text"].as_str().unwrap_or_default();
        if let Some(x) = self.drafts.get_mut(path) && x.sent.as_deref() == Some(base) {
            (x.at, x.sent) = (file["at"].clone(), None);
        }
        let same = |t: &str| t == base || base.is_empty() && t.trim().is_empty();
        let mut now = self.drafts.get(path).map_or_else(|| base.to_string(), |x| x.text.clone());
        let (_, r) = ui.allocate_space(vec2(w, tall));
        let id = Id::unique(("note", path));
        if typed(ui, kit, r, id, &mut now, "Nothing in it yet. Write here.", true, true).changed() {
            self.drafts.entry(path.into()).or_insert_with(|| Draft { text: String::new(), at: file["at"].clone(), sent: None }).text = now.clone();
        }
        if same(&now) {
            self.drafts.remove(path);
        }
        ui.add_space(12.0);
        let (_, r) = ui.allocate_space(vec2(w, 36.0));
        let busy = self.busy.load(Ordering::Relaxed);
        let mut x = r.max.x - wide(ui.painter(), "Save", mid(14.0)) - 32.0;
        let can = self.drafts.contains_key(path) && !busy;
        let key = can && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S));
        let hit = ui.scope(|ui| {
            if !can {
                ui.set_opacity(0.5);
            }
            pill(ui, kit, pos2(x, r.min.y), "Save", true, false).clicked()
        });
        if can {
            x -= wide(ui.painter(), "Undo changes", mid(14.0)) + 40.0;
            if pill(ui, kit, pos2(x, r.min.y), "Undo changes", false, false).clicked() {
                self.drafts.remove(path);
                kit.forget("note ");
            }
        }
        cut(ui.painter(), r.left_center(), &d.short(path), mono(12.6), look.ink3, x - r.min.x - 16.0);
        if can && (hit.inner || key) && let Some(x) = self.drafts.get_mut(path) {
            x.sent = Some(if x.text.trim().is_empty() { String::new() } else { x.text.clone() });
            let (h, known, busy) = (kit.hand.clone(), kit.kept.known.clone(), self.busy.clone());
            let what = json!({ "cwd": cwd, "path": path, "text": x.text, "at": x.at });
            let used = !text.is_empty();
            busy.store(true, Ordering::Relaxed);
            kit.hand.run(async move {
                let r = h.ask("note-save", what).await;
                busy.store(false, Ordering::Relaxed);
                let v = r?;
                let said = if v["at"].is_u64() { if used { "Saved. New sessions use it." } else { "Saved" } } else { "Emptied, so the file is in the Recycle Bin." };
                let mut all = known.lock().unwrap();
                all.iter_mut().filter(|k| k.0.starts_with("notes ")).for_each(|k| k.1.stale());
                all.entry(format!("note {args}")).or_default().value = Some(Ok(Arc::new(v)));
                drop(all);
                h.with(|d| d.toast(said, Level::Info));
                Ok(())
            });
        }
    }
}
