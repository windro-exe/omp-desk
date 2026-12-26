//! The start screen's ground: the lake, and omp's letter in dots above it. The shaders are the app's own, read from
//! `src/lake.ts` and `src/world.ts` at build time; what moves is worked out here as it is there.
use eframe::egui::{Pos2, Rect};
use eframe::glow::{self, HasContext};
use std::collections::VecDeque;

const LAKE: &str = include_str!("../../src/lake.ts");
const WORLD: &str = include_str!("../../src/world.ts");
const TRAIL: usize = 14;

/// The template literal `name` of a source file, as desktop OpenGL reads it.
pub fn shader(file: &str, name: &str) -> String {
    let start = file.find(&format!("const {name} = `")).unwrap_or_else(|| panic!("no shader {name}")) + name.len() + 10;
    let body = &file[start..];
    let mut out = body[..body.find('`').expect("closed")].to_string();
    if out.starts_with("${SHARED}") {
        out = out.replacen("${SHARED}", &shader(file, "SHARED"), 1);
    }
    for (a, b) in [("#version 300 es", "#version 330 core"), ("${TRAIL}", "14"), ("${MAX}", "18"), ("${NX}", "700"), ("${NX / 2}", "350"), ("${NY / 2}", "200"), ("${HIGH}", "96"), ("${LINE}", "24")] {
        out = out.replace(a, b);
    }
    out
}

pub struct Program(pub glow::Program);
impl Program {
    pub fn new(gl: &glow::Context, vertex: &str, fragment: &str) -> Self {
        unsafe {
            let p = gl.create_program().expect("program");
            for (kind, source) in [(glow::VERTEX_SHADER, vertex), (glow::FRAGMENT_SHADER, fragment)] {
                let s = gl.create_shader(kind).expect("shader");
                gl.shader_source(s, source);
                gl.compile_shader(s);
                assert!(gl.get_shader_compile_status(s), "{}", gl.get_shader_info_log(s));
                gl.attach_shader(p, s);
                gl.delete_shader(s);
            }
            gl.link_program(p);
            Self(p)
        }
    }
    pub fn f(&self, gl: &glow::Context, name: &str, v: &[f32]) {
        unsafe {
            let at = gl.get_uniform_location(self.0, name);
            match v {
                [a] => gl.uniform_1_f32(at.as_ref(), *a),
                [a, b] => gl.uniform_2_f32(at.as_ref(), *a, *b),
                [a, b, c] => gl.uniform_3_f32(at.as_ref(), *a, *b, *c),
                [a, b, c, d] => gl.uniform_4_f32(at.as_ref(), *a, *b, *c, *d),
                _ => unreachable!(),
            }
        }
    }
}

struct Gpu {
    pic: Program,
    points: Program,
    out: Program,
    dots: Program,
    tex: glow::Texture,
    glyphs: glow::Texture,
    fbo: glow::Framebuffer,
    empty: glow::VertexArray,
    specks: glow::VertexArray,
    buffer: glow::Buffer,
    size: (i32, i32),
}
impl Gpu {
    fn new(gl: &glow::Context) -> Self {
        unsafe {
            let vertex = shader(LAKE, "VERTEX");
            let near = |t| {
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                for k in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::NEAREST as i32);
                }
            };
            let points = Program::new(gl, &shader(LAKE, "POINT_V"), &shader(LAKE, "POINT_F"));
            let (tex, glyphs) = (gl.create_texture().expect("texture"), gl.create_texture().expect("texture"));
            near(tex);
            gl.bind_texture(glow::TEXTURE_2D, Some(glyphs));
            // The characters dots turn into, light to heavy: 12 cells of 40 by 40, coverage only.
            let sheet: Vec<u8> = include_bytes!("../assets/glyphs.raw").iter().flat_map(|a| [255, 255, 255, *a]).collect();
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, 480, 40, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&sheet)));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            let (specks, buffer) = (gl.create_vertex_array().expect("array"), gl.create_buffer().expect("buffer"));
            gl.bind_vertex_array(Some(specks));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(buffer));
            let at = gl.get_attrib_location(points.0, "a").expect("a");
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_f32(at, 4, glow::FLOAT, false, 0, 0);
            Self {
                pic: Program::new(gl, &vertex, &(shader(LAKE, "COMMON") + &shader(LAKE, "LAKE") + &shader(LAKE, "END"))),
                points,
                out: Program::new(gl, &vertex, &shader(LAKE, "DOTS")),
                dots: Program::new(gl, &shader(WORLD, "VERTEX"), &shader(WORLD, "FRAGMENT")),
                tex,
                glyphs,
                fbo: gl.create_framebuffer().expect("framebuffer"),
                empty: gl.create_vertex_array().expect("array"),
                specks,
                buffer,
                size: (0, 0),
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Ship {
    x: f32,
    y: f32,
    to: f32,
    side: f32,
    big: f32,
}
struct Speck {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
}

/// Draws it over the whole window, under everything that comes later.
pub fn show(ui: &eframe::egui::Ui, sky: &std::sync::Arc<std::sync::Mutex<Sky>>, window: Rect) {
    let (sky, dpr) = (sky.clone(), ui.ctx().pixels_per_point());
    ui.painter().add(eframe::egui::PaintCallback {
        rect: window,
        callback: std::sync::Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
            let v = info.viewport_in_pixels();
            sky.lock().unwrap().paint(painter.gl(), [v.left_px, v.from_bottom_px, v.width_px, v.height_px], dpr);
        })),
    });
}
/// What the start screen shows right now; everything in points.
pub struct Scene<'a> {
    pub window: Rect,
    pub side: f32,
    pub letter: Rect,
    pub desk: Rect,
    pub mode: &'a str,
    pub switches: &'a [&'static str],
    pub glow: f32,
    pub pointer: Option<Pos2>,
}

pub struct Sky {
    gpu: Option<Gpu>,
    pub colours: [[f32; 3]; 3],
    /// How much of the letter is there, 0 to 1. Only the installer has less than all of it.
    pub level: f32,
    size: (f32, f32),
    side: f32,
    letter: [f32; 3],
    calm: [f32; 4],
    t: f32,
    hz: f32,
    orbit: f32,
    made: bool,
    left: bool,
    show: f32,
    still: f32,
    chart: f32,
    tower: f32,
    glow: f32,
    tilt: f32,
    ink: f32,
    rings: [f32; 24],
    slot: usize,
    ships: [Ship; 5],
    boats: [f32; 20],
    specks: Vec<Speck>,
    mouse: (Pos2, f32),
    trail: VecDeque<[f32; 3]>,
    pen: Pos2,
    seed: u32,
}

const NOWHERE: Pos2 = Pos2::new(-999.0, -999.0);

impl Sky {
    pub fn new(colours: [[f32; 3]; 3]) -> Self {
        Self {
            gpu: None, colours, level: 1.0, size: (0.0, 0.0), side: 0.0, letter: [0.0, 0.0, 100.0], calm: [0.0; 4], t: 37.0, hz: 0.0, orbit: 0.0, made: false, left: false,
            show: 0.0, still: 0.0, chart: 0.0, tower: 0.0, glow: 0.5, tilt: 1.0, ink: 0.0, rings: [0.0; 24], slot: 0,
            ships: [Ship { side: -1.0, ..Default::default() }; 5], boats: [0.0; 20], specks: vec![], mouse: (NOWHERE, -99.0), trail: VecDeque::new(), pen: NOWHERE, seed: 0x9e37_79b9,
        }
    }
    fn random(&mut self, a: f32, b: f32) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        a + (b - a) * (self.seed as f32 / u32::MAX as f32)
    }
    /// The view comes back down to the lake.
    pub fn open(&mut self) {
        (self.left, self.made, self.show, self.tilt, self.ink) = (false, false, 0.0, 1.0, 0.0);
        self.specks.clear();
    }
    /// A session starts: the view tilts up and the picture closes.
    pub fn leave(&mut self) {
        self.left = true;
    }
    /// Not shown yet: without motion the picture stands there at once.
    pub fn fresh(&self) -> bool {
        self.show < 1.0
    }
    pub fn stirred(&self) -> bool {
        self.show < 1.0 || self.left || !self.made || self.t - self.mouse.1 < 1.5
    }
    pub fn gone(&self) -> bool {
        self.left && self.show <= 0.0
    }
    fn ring(&mut self, x: f32, y: f32, force: f32) {
        let i = (self.slot % 6) * 4;
        self.rings[i..i + 4].copy_from_slice(&[x, y, self.t, force]);
        self.slot += 1;
    }
    fn star(&mut self, x: f32, y: f32) {
        self.specks.push(Speck { x, y, vx: if x > self.size.0 / 2.0 { -620.0 } else { 620.0 }, vy: 210.0, life: 0.75 });
    }
    pub fn press(&mut self, at: Pos2) {
        if at.y > self.hz { self.ring(at.x, at.y, 1.0) } else { self.star(at.x, at.y) }
    }

    /// Moves everything on by `dt` seconds.
    pub fn step(&mut self, dt: f32, s: &Scene) {
        let (w, h) = (s.window.width(), s.window.height());
        if (w - self.size.0).abs() > 2.0 || (h - self.size.1).abs() > 60.0 {
            self.made = false;
        }
        (self.size, self.side) = ((w, h), s.side);
        self.letter = [s.letter.center().x, s.letter.center().y, s.letter.height() / 2.0];
        self.calm = [s.desk.min.x, s.desk.min.y, s.desk.width(), s.desk.height()];
        let made = self.made;
        self.t += dt;
        let t = self.t;
        self.show = if self.left { (self.show - dt * 1.25).max(0.0) } else { (self.show + dt * 1.1).min(1.0) };
        let [lx, ly, ls] = self.letter;
        self.hz = ly + ls * 1.18;
        let hz = self.hz;
        let has = |id: &str| s.switches.contains(&id);
        let round = has("loop");
        let many = if s.mode == "vibe" { 4 } else { 1 } + has("advisor") as usize;
        let rush = if has("fast") { 2.2 } else if has("slow") { 0.4 } else { 1.0 };
        let to = |now: &mut f32, v: f32, speed: f32| *now += (v - *now) * if made { 1.0 - (-dt * speed).exp() } else { 1.0 };
        to(&mut self.still, (s.mode == "precise") as u8 as f32, 1.8);
        // Lines are drawn at an even pace, so it can be followed.
        self.chart = if s.mode == "plan" { (self.chart + dt * 0.75).min(1.0) } else { (self.chart - dt * 3.0).max(0.0) };
        to(&mut self.tower, (s.mode == "goal") as u8 as f32, 3.0);
        to(&mut self.glow, s.glow, 3.0);
        self.tilt += (self.left as u8 as f32 - self.tilt) * if made { 1.0 - (-dt * if self.left { 4.2f32 } else { 3.4 }).exp() } else { 0.0 };
        self.ink += (!self.left as u8 as f32 - self.ink) * (1.0 - (-dt * 4.0).exp());
        self.orbit += dt * 0.5 * rush;

        if let Some(p) = s.pointer
            && p != self.mouse.0
        {
            if p.y > hz && p.distance(self.mouse.0) > 3.0 && self.random(0.0, 1.0) < 0.09 {
                self.ring(p.x, p.y, 0.35);
            }
            if self.trail.is_empty() && t - self.mouse.1 > 0.3 {
                self.pen = p;
            }
            self.mouse = (p, t);
        }
        // The pointer writes: a thin run of characters that fall back into dots.
        self.pen += (self.mouse.0 - self.pen) * (1.0 - (-dt * 22.0).exp());
        self.trail.retain(|p| t - p[2] <= 0.85);
        if self.pen.distance(self.mouse.0) > 0.5 && self.trail.front().is_none_or(|p| self.pen.distance(Pos2::new(p[0], p[1])) > 10.0) {
            self.trail.push_front([self.pen.x, self.pen.y, t]);
            self.trail.truncate(TRAIL);
        }

        let guided = t - self.mouse.1 < 6.0 && self.mouse.0.y > hz - 30.0;
        let deep = (h - hz).min(h * 0.44);
        for k in 0..5 {
            if !made {
                self.ships[k] = Ship { x: w * 0.8 + k as f32 * 60.0, to: w * 0.72, side: -1.0, ..self.ships[k] };
            }
            let (lead, mut o, i) = (self.ships[0], self.ships[k], k as f32);
            let (mut far, mut pace) = (0.3, 13.0);
            if round {
                // Again and again round the light of the letter.
                let a = self.orbit - i * 0.5;
                o.to = lx + a.cos() * (w * 0.3).min(300.0);
                (far, pace) = (0.42 + a.sin() * 0.24, 130.0);
            } else if k > 0 {
                o.to = lead.x - lead.side.signum() * [0.0, 105.0, -95.0, 215.0, -190.0][k] * (w / 900.0).min(1.0);
                (far, pace) = ([0.0, 0.13, 0.5, 0.3, 0.16][k], 90.0);
            } else if guided {
                (o.to, pace) = (self.mouse.0.x, 62.0);
            } else if (o.to - o.x).abs() < 6.0 {
                o.to = self.random(self.side + (w - self.side) * 0.12, self.side + (w - self.side) * 0.88);
            }
            let by = o.to - o.x;
            if k > 0 && !round {
                o.side += (lead.side - o.side) * (dt * 1.4).min(1.0);
            } else if by.abs() > 8.0 {
                o.side += (by.signum() - o.side) * (dt * 1.6).min(1.0);
            }
            let speed = (by / 90.0).clamp(-1.0, 1.0) * pace * rush;
            o.x += speed * dt;
            if speed.abs() > 30.0 && k < 2 && o.big > 0.5 && self.random(0.0, 1.0) < dt * 2.0 {
                self.ring(o.x - o.side.signum() * 20.0, o.y + 4.0, 0.26);
            }
            o.y += (hz + deep * far + (t * 0.8 + i * 2.0).sin() * 1.6 - o.y) * if made { (dt * 2.0).min(1.0) } else { 1.0 };
            o.big += ((k < many) as u8 as f32 - o.big) * (dt * (1.2 + i * 0.5) * 1.6).min(1.0);
            self.ships[k] = o;
        }
        let mut order = self.ships;
        order.sort_by(|a, b| a.y.total_cmp(&b.y));
        for (i, o) in order.iter().enumerate() {
            let turn = if o.side.abs() < 0.25 { 0.25 * if o.side < 0.0 { -1.0 } else { 1.0 } } else { o.side };
            let big = (h * 0.04).max(26.0) * (0.72 + 0.75 * ((o.y - hz) / deep).max(0.0)) * o.big;
            self.boats[i * 4..i * 4 + 4].copy_from_slice(&[o.x, o.y + self.tilt * h * 0.75, big, 1.0 / turn]);
        }
        if self.random(0.0, 1.0) < dt * 0.09 {
            let (x, y) = (self.random(self.side + 60.0, w * 0.95), self.random(20.0, hz * 0.4));
            self.star(x, y);
        }
        for s in &mut self.specks {
            s.life -= dt;
            s.x += s.vx * dt;
            s.y += s.vy * dt;
        }
        self.specks.retain(|s| s.life > 0.0);
        self.made = true;
    }

    /// Draws over the whole window; the interface goes on top.
    pub fn paint(&mut self, gl: &glow::Context, view: [i32; 4], dpr: f32) {
        let g = self.gpu.get_or_insert_with(|| Gpu::new(gl));
        let (w, h) = self.size;
        let cell = 6.0;
        let (cols, rows) = ((w / cell).ceil() as i32, (h / cell).ceil() as i32);
        let covered = [cols as f32 * cell, rows as f32 * cell];
        let [lx, ly, ls] = self.letter;
        let fall = self.tilt * h * 0.75;
        unsafe {
            gl.disable(glow::SCISSOR_TEST);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(g.tex));
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(g.fbo));
            if g.size != (cols, rows) {
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, cols, rows, 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(g.tex), 0);
                g.size = (cols, rows);
            }
            // The picture, worked out once per dot.
            gl.viewport(0, 0, cols, rows);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(g.empty));
            gl.use_program(Some(g.pic.0));
            let p = &g.pic;
            p.f(gl, "size", &covered);
            for (k, v) in [("side", self.side), ("cell", cell), ("t", self.t), ("hz", self.hz + fall), ("moon", (1.0 - self.tilt * 1.4).max(0.0) * (0.12 + 0.88 * self.level)), ("still", self.still), ("chart", self.chart), ("tower", self.tower), ("glow", self.glow)] {
                p.f(gl, k, &[v]);
            }
            p.f(gl, "letterAt", &[lx, ly + fall, ls]);
            p.f(gl, "calm", &self.calm);
            let wide = 0.62f32.min(w / h * 0.43);
            let stars: Vec<f32> = [[-0.98, 0.7], [-0.78, 0.86], [-0.62, 0.62], [-0.42, 0.79], [0.42, 0.62], [0.6, 0.83], [0.78, 0.66], [0.98, 0.84]].iter().flat_map(|[x, y]| [x * wide, y * self.hz / h]).collect();
            gl.uniform_2_f32_slice(gl.get_uniform_location(p.0, "joined").as_ref(), &stars);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p.0, "rings").as_ref(), &self.rings);
            gl.uniform_4_f32_slice(gl.get_uniform_location(p.0, "boats").as_ref(), &self.boats);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            if !self.specks.is_empty() {
                gl.enable(glow::BLEND);
                gl.enable(glow::PROGRAM_POINT_SIZE);
                gl.blend_equation(glow::MAX);
                gl.use_program(Some(g.points.0));
                g.points.f(gl, "size", &covered);
                g.points.f(gl, "cell", &[cell]);
                let data: Vec<u8> = self.specks.iter().flat_map(|s| [s.x, s.y, 13.0, s.life.min(1.0)]).flat_map(f32::to_ne_bytes).collect();
                gl.bind_vertex_array(Some(g.specks));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(g.buffer));
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &data, glow::STREAM_DRAW);
                gl.draw_arrays(glow::POINTS, 0, self.specks.len() as i32);
                gl.disable(glow::PROGRAM_POINT_SIZE);
            }
            // Its dots, then the letter's.
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(view[0], view[1], view[2], view[3]);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(Some(g.empty));
            gl.use_program(Some(g.out.0));
            for (k, c) in ["low", "mid", "high"].iter().zip(self.colours) {
                g.out.f(gl, k, &c);
            }
            g.out.f(gl, "size", &[view[2] as f32 / dpr, view[3] as f32 / dpr]);
            g.out.f(gl, "from", &[lx, ly]);
            for (k, v) in [("cell", cell), ("dpr", dpr), ("show", self.show)] {
                g.out.f(gl, k, &[v]);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.use_program(Some(g.dots.0));
            gl.bind_texture(glow::TEXTURE_2D, Some(g.glyphs));
            let d = &g.dots;
            for (k, c) in ["low", "mid", "high"].iter().zip(self.colours) {
                d.f(gl, k, &c);
            }
            d.f(gl, "size", &[view[2] as f32, view[3] as f32]);
            for (k, v) in [("dpr", dpr), ("wave", self.t), ("strength", 1.0), ("light", 0.0), ("land", self.ink), ("empty", 1.0 - self.level)] {
                d.f(gl, k, &[v]);
            }
            d.f(gl, "letterAt", &[lx, ly, ls, self.ink]);
            let mut trail = [0.0; TRAIL * 3];
            for (i, p) in self.trail.iter().enumerate() {
                trail[i * 3..i * 3 + 3].copy_from_slice(&[p[0], p[1], (1.0 - (self.t - p[2]) / 0.85).max(0.0)]);
            }
            gl.uniform_3_f32_slice(gl.get_uniform_location(d.0, "trail").as_ref(), &trail);
            gl.uniform_1_i32(gl.get_uniform_location(d.0, "trailed").as_ref(), self.trail.len() as i32);
            gl.uniform_1_i32(gl.get_uniform_location(d.0, "count").as_ref(), 0);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_every_shader() {
        for (file, name) in [(LAKE, "VERTEX"), (LAKE, "COMMON"), (LAKE, "LAKE"), (LAKE, "END"), (LAKE, "POINT_V"), (LAKE, "POINT_F"), (LAKE, "DOTS"), (WORLD, "VERTEX"), (WORLD, "FRAGMENT")] {
            let s = shader(file, name);
            assert!(s.len() > 50 && !s.contains("${"), "{name}");
        }
    }
}
