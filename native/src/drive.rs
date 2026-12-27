//! Only in test builds: plays a script of clicks and keys into the window and saves pictures of it.
//! `OMP_DESK_DRIVE=<file>`, one step a line: size w h, move x y, click x y, right x y, drag x y x2 y2, wheel x y dy, type …, key Ctrl+Enter, open n, set {…}, drop path, wait ms, shot file, quit.
use crate::desk::Hand;
use eframe::egui::*;
use serde_json::Value;
use std::time::{Duration, Instant};

#[derive(Debug)]
struct Dropped(std::path::PathBuf);
impl DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}
#[derive(Default)]
pub struct Drive {
    steps: std::collections::VecDeque<String>,
    until: Option<Instant>,
    at: Pos2,
}
impl Drive {
    pub fn new() -> Option<Self> {
        let text = std::fs::read_to_string(std::env::var_os("OMP_DESK_DRIVE")?).ok()?;
        Some(Self { steps: text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).map(String::from).collect(), ..Self::default() })
    }
    pub fn feed(&mut self, ctx: &Context, raw: &mut RawInput, hand: &Hand) {
        raw.focused = true;
        raw.events.retain(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerGone | Event::WindowFocused(_)));
        // Done: the app is left to its own pace, so what it costs can be measured.
        if self.steps.is_empty() && self.until.is_none_or(|u| u <= Instant::now()) {
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(18));
        ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        if self.until.is_some_and(|u| u > Instant::now()) {
            return;
        }
        let Some(step) = self.steps.pop_front() else { return };
        let mut wait = 40;
        let (what, rest) = step.split_once(' ').unwrap_or((&step, ""));
        let n: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        let button = |pos, button, pressed| Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE };
        match what {
            "size" => {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(n[0], n[1])));
                wait = 400;
            }
            "move" => self.at = pos2(n[0], n[1]),
            "click" | "right" => {
                self.at = pos2(n[0], n[1]);
                self.steps.push_front(format!("up {what}"));
                raw.events.push(Event::PointerMoved(self.at));
                raw.events.push(button(self.at, if what == "right" { PointerButton::Secondary } else { PointerButton::Primary }, true));
            }
            "up" => {
                raw.events.push(button(self.at, if rest == "right" { PointerButton::Secondary } else { PointerButton::Primary }, false));
                wait = 120;
            }
            "drag" => {
                self.at = pos2(n[0], n[1]);
                raw.events.push(Event::PointerMoved(self.at));
                raw.events.push(button(self.at, PointerButton::Primary, true));
                self.steps.push_front("up".into());
                (1..=8).rev().for_each(|i| self.steps.push_front(format!("move {} {}", n[0] + (n[2] - n[0]) * i as f32 / 8.0, n[1] + (n[3] - n[1]) * i as f32 / 8.0)));
            }
            "wheel" => {
                self.at = pos2(n[0], n[1]);
                raw.events.push(Event::PointerMoved(self.at));
                raw.events.push(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, n[2]), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
                wait = 400;
            }
            // One click of a real wheel.
            "notch" => {
                self.at = pos2(n[0], n[1]);
                raw.events.push(Event::MouseWheel { unit: MouseWheelUnit::Line, delta: vec2(0.0, n[2]), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::NONE });
            }
            "type" => raw.events.push(Event::Text(rest.replace("\\n", "\n"))),
            "key" => {
                let mut m = Modifiers::NONE;
                let mut key = None;
                for k in rest.split('+') {
                    match k {
                        "Ctrl" => m |= Modifiers::CTRL | Modifiers::COMMAND,
                        "Shift" => m |= Modifiers::SHIFT,
                        "Alt" => m |= Modifiers::ALT,
                        k => key = Key::from_name(k),
                    }
                }
                let key = key.expect("a key egui knows");
                raw.events.push(Event::ModifiersChanged(m));
                for pressed in [true, false] {
                    raw.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: m });
                }
            }
            "open" => {
                let mut d = hand.desk.lock().unwrap();
                let s = d.sessions.get(n[0] as usize).cloned();
                if let Some(s) = s { hand.open_session(&mut d, Some(&s.path), &s.cwd, None) }
                wait = 700;
            }
            "set" => {
                let v: Value = serde_json::from_str(rest).expect("the step holds JSON");
                hand.desk.lock().unwrap().pretend(&v);
            }
            "drop" => raw.dropped_files.push(std::sync::Arc::new(Dropped(rest.into()))),
            "wait" => wait = n[0] as u64,
            "shot" => {
                let file = rest.to_string();
                ctx.request_screenshot(move |i| {
                    let bytes: Vec<u8> = i.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
                    image::save_buffer(file, &bytes, i.resolution()[0] as u32, i.resolution()[1] as u32, image::ColorType::Rgb8).expect("the picture is written");
                });
                wait = 250;
            }
            // Built for use, a panic ends the program at once.
            "panic" => {
                let _ = std::panic::catch_unwind(|| panic!("a crash on purpose of `your words`"));
                std::process::abort()
            }
            // SAFETY: none; this is a fault on purpose.
            "fault" => unsafe { std::ptr::without_provenance_mut::<u8>(8).write_volatile(1) },
            "quit" => ctx.send_viewport_cmd(ViewportCommand::Close),
            _ => eprintln!("unknown step: {step}"),
        }
        if !matches!(what, "up") {
            raw.events.push(Event::PointerMoved(self.at));
        }
        self.until = Some(Instant::now() + Duration::from_millis(wait));
    }
}
