//! Settings, Logs: what happened here, newest first, and a report to hand on.
use crate::{beside, composer::pill, convo::Level, pen::*, side};
use eframe::egui::*;
use serde_json::json;

pub fn page(ui: &mut Ui, kit: &mut Kit, w: f32) {
    let look = kit.look;
    let all = match kit.get("log", json!({}), 10) {
        Some(Ok(v)) => v,
        other => {
            let t = other.map_or("Reading the log…".to_string(), |e| e.err().unwrap_or_default());
            words(ui, kit, say(&t, sans(14.0), 21.0, look.ink3, w), 0.0);
            return;
        }
    };
    let s = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let lines: Vec<[String; 3]> = all["lines"].as_array().into_iter().flatten().map(|l| [s(&l[0]), s(&l[1]), s(&l[2])]).collect();
    let about = s(&all["about"]);
    words(ui, kit, say(&about, mono(12.6), 19.0, look.ink2, w), 0.0);
    ui.add_space(14.0);
    let (_, r) = ui.allocate_space(vec2(w, 36.0));
    if pill(ui, kit, r.min, "Copy report", true, false).clicked() {
        let text = format!("{about}\n\n{}\n", lines.iter().map(|l| l.join(" ")).collect::<Vec<_>>().join("\n"));
        kit.later(move |_, d, k| {
            k.clip = Some(text);
            d.toast("Copied. Look through it before you post it anywhere.", Level::Info);
        });
    }
    let x = r.min.x + wide(ui.painter(), "Copy report", mid(14.0)) + 40.0;
    if pill(ui, kit, pos2(x, r.min.y), "Show the file", false, false).clicked() {
        ask(kit.hand, "reveal", json!({ "path": all["path"] }));
    }
    ui.add_space(12.0);
    words(ui, kit, say("It names folders, versions and errors. Your messages, the contents of files, and keys are never in it.", sans(12.6), 18.0, look.ink3, w), 0.0);
    ui.add_space(18.0);
    if lines.is_empty() {
        words(ui, kit, say("Nothing written down yet.", sans(14.0), 21.0, look.ink3, w), 0.0);
    }
    for [at, level, text] in lines.iter().rev() {
        let ink = match level.as_str() { "crash" => look.bad, "warn" => look.warn, _ => look.ink3 };
        let g = ui.painter().layout_job(say(text, sans(14.0), 21.0, if level == "info" { look.ink2 } else { look.fg }, w - 124.0));
        let (_, r) = ui.allocate_space(vec2(w, g.size().y + 14.0));
        if !ui.is_rect_visible(r) {
            continue;
        }
        ui.painter().circle_filled(pos2(r.min.x + 4.0, r.min.y + 17.5), if level == "info" { 2.0 } else { 3.5 }, ink);
        ui.painter().text(pos2(r.min.x + 18.0, r.min.y + 17.5), Align2::LEFT_CENTER, beside::clock(side::when(at)), mono(12.6), look.ink3);
        ui.painter().galley(pos2(r.min.x + 124.0, r.min.y + 7.0), g, look.fg);
        if let Some(q) = kit.asked(ui, r) {
            kit.menu(q, vec![copying("Copy line", format!("{at} {level} {text}"))]);
        }
    }
}
