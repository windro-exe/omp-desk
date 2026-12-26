//! From a conversation to the start screen: each line of text shoots up and stays in the sky as a star. The twin of `src/crossing.ts`.
use crate::sky::{Program, shader};
use eframe::{egui::{epaint::ClippedShape, *}, glow::{self, HasContext}};
use std::{collections::HashMap, sync::{Arc, Mutex}};

/// Seconds: the lake opens, the words and buttons come up, and the last star has faded.
pub const LAKE: f64 = 0.75;
pub const DESK: f64 = 0.8;
const END: f64 = 3.0;
const SWEEP: f64 = 0.46;
/// Size of a dot's cell while it is still part of a word, and how much height counts as one line of text.
const FINE: f32 = 2.5;
const LINE: f32 = 24.0;
const SOURCE: &str = include_str!("../../src/crossing.ts");

type Gpu = Arc<Mutex<Option<(Program, glow::VertexArray, glow::Buffer, usize)>>>;
#[derive(Default)]
pub struct Cross {
    began: f64,
    /// The conversation as it was last drawn; it stays until the dots have taken it over.
    old: Vec<ClippedShape>,
    from: Pos2,
    far: f32,
    dots: Arc<Vec<f32>>,
    gpu: Gpu,
    run: usize,
}
struct Dot {
    at: Pos2,
    r: f32,
    c: Color32,
}
/// The words, printed small: each cell is one dot, as heavy as the ink under it.
fn dots(ctx: &Context, shapes: &[ClippedShape], stage: Rect) -> Vec<Dot> {
    let atlas = ctx.fonts(|f| f.image());
    let mut out = vec![];
    fn texts<'a>(s: &'a Shape, clip: Rect, out: &mut Vec<(&'a epaint::TextShape, Rect)>) {
        match s {
            Shape::Text(t) => out.push((t, clip)),
            Shape::Vec(l) => l.iter().for_each(|s| texts(s, clip, out)),
            _ => {}
        }
    }
    let mut all = vec![];
    shapes.iter().for_each(|s| texts(&s.shape, s.clip_rect.intersect(stage), &mut all));
    for (t, clip) in all {
        for row in &t.galley.rows {
            let v = &row.visuals;
            // Four corners to a letter: top left first, bottom right last.
            for g in v.mesh.vertices.get(v.glyph_vertex_range.clone()).unwrap_or_default().chunks_exact(4) {
                let r = Rect::from_min_max(g[0].pos, g[3].pos).translate(t.pos.to_vec2() + row.pos.to_vec2());
                let uv = Rect::from_min_max(g[0].uv, g[3].uv);
                if !r.is_positive() || !clip.intersects(r) {
                    continue;
                }
                let own = g[0].color;
                let c = t.override_text_color.unwrap_or(if own == Color32::PLACEHOLDER { t.fallback_color } else { own });
                let (w, h) = (uv.width(), uv.height());
                let [i0, i1] = [r.min.x, r.max.x].map(|v| (v / FINE).floor() as i32);
                let [j0, j1] = [r.min.y, r.max.y].map(|v| (v / FINE).floor() as i32);
                for j in j0..=j1 {
                    for i in i0..=i1 {
                        let cell = Rect::from_min_size(pos2(i as f32, j as f32) * FINE, Vec2::splat(FINE));
                        if !clip.contains(cell.center()) {
                            continue;
                        }
                        // The share of the cell that is ink, from four looks at the letter.
                        let k = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().map(|(a, b)| {
                            let q = (cell.lerp_inside(vec2(*a, *b)) - r.min) / r.size();
                            if !(0.0..1.0).contains(&q.x) || !(0.0..1.0).contains(&q.y) {
                                return 0.0;
                            }
                            let (x, y) = ((uv.min.x + q.x * w) as usize, (uv.min.y + q.y * h) as usize);
                            atlas.pixels().get(y * atlas.width() + x).map_or(0.0, |p| p.a() as f32 / 255.0)
                        }).sum::<f32>() / 4.0 * c.a() as f32 / 255.0;
                        if k > 0.14 {
                            out.push(Dot { at: cell.center(), r: FINE * 0.56 * (k * 1.25).min(1.0).sqrt(), c });
                        }
                    }
                }
            }
        }
    }
    // shortcut: beyond 16000 dots only every other one flies; raise it if big screens look thin.
    let every = out.len().div_ceil(16_000).max(1);
    out.into_iter().step_by(every).collect()
}
impl Cross {
    /// Call it in the frame that still showed the conversation. `letter` is where the great π will stand.
    /// The message box is left out: it travels.
    pub fn start(&mut self, ctx: &Context, stage: Rect, letter: Rect, dock: Rect, now: f64) {
        let kept: Vec<ClippedShape> = ctx.graphics(|g| g.get(LayerId::background()).map(|l| l.all_entries().filter(|s| {
            let b = s.shape.visual_bounding_rect();
            !matches!(s.shape, Shape::Callback(_) | Shape::Noop) && b.min.x >= stage.min.x - 1.0 && b.min.y > 36.0 && b.intersects(s.clip_rect) && !dock.contains(b.center())
        }).cloned().collect())).unwrap_or_default();
        self.from = ctx.pointer_latest_pos().filter(|_| ctx.input(|i| i.pointer.any_released())).unwrap_or(pos2(stage.center().x, stage.max.y));
        let f = self.from;
        self.far = (f.x - stage.min.x).max(stage.max.x - f.x).hypot((f.y - stage.min.y).max(stage.max.y - f.y));
        let dots = dots(ctx, &kept, stage);
        let mut seed = (now * 1e6) as u32 | 1;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        // One star for each line of text, anywhere in the sky but on the letter or close to another star.
        let mut lines: HashMap<i32, (f32, f32, Pos2)> = HashMap::new();
        let (mid, s) = (letter.center(), letter.height() / 2.0);
        for d in &dots {
            let n = (d.at.y / LINE).floor() as i32;
            if let Some(l) = lines.get_mut(&n) {
                (l.0, l.1) = (l.0.min(d.at.x), l.1.max(d.at.x));
                continue;
            }
            let mut p = Pos2::ZERO;
            for _ in 0..40 {
                p = pos2(stage.min.x + 20.0 + random() * (stage.width() - 40.0), 56.0 + random() * (mid.y + s * 0.7 - 56.0));
                if ((p.x - mid.x).abs() > s * 1.15 || (p.y - mid.y).abs() > s * 0.95) && lines.values().all(|l| l.2.distance(p) > 34.0) {
                    break;
                }
            }
            lines.insert(n, (d.at.x, d.at.x, p));
        }
        let data = dots.iter().flat_map(|d| {
            let k = random();
            let l = &lines[&((d.at.y / LINE).floor() as i32)];
            let c = [d.c.r(), d.c.g(), d.c.b()].map(|v| v as f32 / 255.0);
            [d.at.x, d.at.y, d.r, d.at.distance(f) / (self.far + 40.0) * SWEEP as f32 + k * 0.05, c[0], c[1], c[2], k, l.2.x, l.2.y, (l.0 + l.1) / 2.0, (d.at.x - l.0) / (l.1 - l.0).max(1.0)]
        }).collect();
        (self.began, self.old, self.dots) = (now, kept, Arc::new(data));
        self.run += 1;
    }
    pub fn stop(&mut self) {
        (self.old, self.dots) = (vec![], Arc::default());
    }
    /// What is left of the conversation, under the start screen.
    pub fn under(&mut self, ui: &Ui, stage: Rect, look: &crate::theme::Look, now: f64) {
        let t = now - self.began;
        if self.old.is_empty() {
            return;
        }
        let p = ui.painter().with_clip_rect(stage);
        if t < SWEEP {
            p.rect_filled(stage, 0.0, look.bg);
            for s in &self.old {
                p.with_clip_rect(s.clip_rect.intersect(stage)).add(s.shape.clone());
            }
            p.circle_filled(self.from, (self.far + 40.0) * (t / SWEEP) as f32, look.bg);
        } else {
            self.old.clear();
        }
    }
    /// The dots, over the start screen.
    pub fn over(&mut self, ui: &Ui, look: &crate::theme::Look, now: f64) {
        let t = now - self.began;
        if self.dots.is_empty() {
            return;
        }
        if t > END {
            return self.stop();
        }
        let (dots, gpu, run) = (self.dots.clone(), self.gpu.clone(), self.run);
        let window = ui.ctx().content_rect();
        let dpr = ui.ctx().pixels_per_point();
        let [accent, peak] = [look.accent, look.peak].map(|c| [c.r(), c.g(), c.b()].map(|v| v as f32 / 255.0));
        ui.painter().add(PaintCallback {
            rect: window,
            callback: Arc::new(eframe::egui_glow::CallbackFn::new(move |_, painter| {
                let gl = painter.gl();
                let mut gpu = gpu.lock().unwrap();
                // SAFETY: plain OpenGL on the window's own context, which is current while it paints.
                unsafe {
                    let (program, array, buffer, made) = gpu.get_or_insert_with(|| (Program::new(gl, &shader(SOURCE, "VERTEX"), &shader(SOURCE, "FRAGMENT")), gl.create_vertex_array().expect("array"), gl.create_buffer().expect("buffer"), 0));
                    gl.bind_vertex_array(Some(*array));
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(*buffer));
                    if *made != run {
                        *made = run;
                        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, dots.align_to::<u8>().1, glow::STATIC_DRAW);
                        for (i, name) in ["from", "tint", "to"].iter().enumerate() {
                            if let Some(at) = gl.get_attrib_location(program.0, name) {
                                gl.enable_vertex_attrib_array(at);
                                gl.vertex_attrib_pointer_f32(at, 4, glow::FLOAT, false, 48, i as i32 * 16);
                            }
                        }
                    }
                    gl.use_program(Some(program.0));
                    program.f(gl, "size", &[window.width(), window.height()]);
                    program.f(gl, "dpr", &[dpr]);
                    program.f(gl, "T", &[t.max(0.0) as f32]);
                    program.f(gl, "accent", &accent);
                    program.f(gl, "peak", &peak);
                    gl.enable(glow::PROGRAM_POINT_SIZE);
                    gl.enable(glow::BLEND);
                    gl.blend_equation(glow::FUNC_ADD);
                    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                    gl.draw_arrays(glow::POINTS, 0, dots.len() as i32 / 12);
                    gl.disable(glow::PROGRAM_POINT_SIZE);
                    gl.bind_vertex_array(None);
                }
            })),
        });
    }
}
