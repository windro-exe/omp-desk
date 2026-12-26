//! The wheel. A notch is a push: the page speeds up, runs on and comes to rest, drawn anew with every picture of the screen.
//! egui's own smoothing starts at full speed and a notch moves it only 40 px, which looks like steps.
use eframe::egui::*;

const NOTCH: f32 = 90.0;

#[derive(Default)]
pub struct Glide {
    left: Vec2,
    speed: Vec2,
    /// Half the pull of the spring that brings the page to its place.
    pull: f32,
    keys: Modifiers,
    at: Option<std::time::Instant>,
}
impl Glide {
    /// Takes the notches out of what came in and puts in what the page moves until the next picture.
    pub fn feed(&mut self, raw: &mut RawInput, moving: bool) {
        raw.events.retain(|e| match e {
            // With Ctrl the wheel zooms.
            Event::MouseWheel { unit: MouseWheelUnit::Line, delta, modifiers, .. } if !modifiers.command && !modifiers.ctrl => {
                self.push(*delta, *modifiers);
                false
            }
            _ => true,
        });
        if self.left == Vec2::ZERO {
            return;
        }
        let now = std::time::Instant::now();
        let dt = self.at.map_or(0.006, |t| (now - t).as_secs_f32().min(0.05));
        self.at = Some(now);
        let by = if moving { self.step(dt) } else { std::mem::take(&mut self.left) };
        if self.left == Vec2::ZERO {
            (self.speed, self.at) = (Vec2::ZERO, None);
        }
        // egui smooths steps of 8 px and more once again.
        let n = (by.length() / 7.5).ceil().max(1.0);
        for _ in 0..n as usize {
            raw.events.push(Event::MouseWheel { unit: MouseWheelUnit::Point, delta: by / n, phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: self.keys });
        }
    }
    pub fn runs(&self) -> bool {
        self.left != Vec2::ZERO
    }
    fn push(&mut self, notches: Vec2, keys: Modifiers) {
        // Turning back stops what is still on its way.
        if self.left.dot(notches) < 0.0 {
            (self.left, self.speed) = (Vec2::ZERO, Vec2::ZERO);
        }
        self.left += notches * NOTCH;
        self.keys = keys;
        // A touchpad sends parts of a notch and is smooth by itself.
        self.pull = if notches.x.fract() == 0.0 && notches.y.fract() == 0.0 { 19.0 } else { 45.0 };
    }
    /// A spring that never swings past its end. How far it moved comes back.
    fn step(&mut self, dt: f32) -> Vec2 {
        let (was, w) = (self.left, self.pull);
        let c = self.speed + was * w;
        let fall = (-w * dt).exp();
        self.left = (was + c * dt) * fall;
        self.speed = (self.speed - c * w * dt) * fall;
        if self.left.length() < 0.3 && self.speed.length() < 12.0 {
            self.left = Vec2::ZERO;
        }
        was - self.left
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_notch_goes_all_its_way_at_any_pace_and_never_back() {
        for hz in [30.0, 60.0, 165.0] {
            let mut g = Glide::default();
            g.push(vec2(0.0, -1.0), Modifiers::NONE);
            let (mut sum, mut steps) = (0.0, vec![]);
            while g.left != Vec2::ZERO {
                let y = g.step(1.0 / hz).y;
                assert!(y <= 0.0);
                sum += y;
                steps.push(y);
            }
            assert!((sum + NOTCH).abs() < 0.01, "{hz}: {sum}");
            assert!((steps.len() as f32) < hz * 0.6, "{hz}: {} pictures", steps.len());
            // It gathers speed first.
            assert!(hz < 100.0 || steps[0] > steps[4]);
        }
        let mut g = Glide::default();
        g.push(vec2(0.0, -3.0), Modifiers::NONE);
        g.step(0.01);
        g.push(vec2(0.0, 1.0), Modifiers::NONE);
        assert_eq!(g.left.y, NOTCH);
    }
}
