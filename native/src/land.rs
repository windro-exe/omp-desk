//! The land of the map: every project an island, every session a peak on it, laid out and turned into a relief.
//! The twin of the first half of `src/atlas.ts`; the shaders are read from there.
use crate::sky::{Program, shader};
use eframe::glow::{self, HasContext};
use std::{
    collections::HashMap,
    f64::consts::PI,
    sync::Arc,
};

const ATLAS: &str = include_str!("../../src/atlas.ts");
pub const HIGH: f64 = 96.0;
const FOCAL: f64 = 1150.0;
const NX: i32 = 700;
const NY: i32 = 400;
/// Words keep the dots away in cells of this size.
pub const CELL: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mood {
    Idle,
    Done,
    Busy,
    Ask,
}
/// What the land is made from.
#[derive(Clone, Debug)]
pub struct Seed {
    pub id: String,
    pub project: String,
    pub topic: String,
    pub size: f64,
    pub at: f64,
    pub mood: Mood,
}
/// 1 is now, 0 is long ago.
pub fn fresh(mood: Mood, at: f64, now: f64) -> f64 {
    if mood != Mood::Idle { 1.0 } else { 1.0 - ((now - at).max(0.0) / 864e5 / 50.0).min(1.0).powf(0.6) }
}
#[derive(Clone)]
pub struct Place {
    pub s: Seed,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub high: f64,
}
#[derive(Clone)]
pub struct Isle {
    pub name: String,
    pub count: usize,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    mine: Vec<(f64, f64, f64)>,
}
impl Isle {
    /// How far it reaches from its middle, towards any side.
    pub fn reach(&self, dx: f64, dy: f64) -> f64 {
        self.mine.iter().map(|(x, y, r)| (x - self.x) * dx + (y - self.y) * dy + r).fold(f64::MIN, f64::max) + 26.0
    }
}
#[derive(Clone)]
pub struct Land {
    pub places: Vec<Place>,
    pub index: HashMap<String, usize>,
    pub islands: Vec<Isle>,
    paths: Vec<(usize, usize)>,
    /// Left, top, width, height.
    pub bounds: [f64; 4],
    pub grid: (usize, usize),
    /// Height (below 0 is sea), how recent, needs you, at work.
    pub relief: Vec<f32>,
    pub tall: bool,
}

fn hash(x: f64, y: f64) -> f64 {
    let n = (x * 127.1 + y * 311.7).sin() * 43758.5453;
    n - n.floor()
}
fn noise(x: f64, y: f64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let [u, v] = [x - i, y - j].map(|t| t * t * (3.0 - 2.0 * t));
    (hash(i, j) * (1.0 - u) + hash(i + 1.0, j) * u) * (1.0 - v) + (hash(i, j + 1.0) * (1.0 - u) + hash(i + 1.0, j + 1.0) * u) * v
}
fn rough(x: f64, y: f64) -> f64 {
    noise(x, y) * 0.55 + noise(x * 2.1 + 7.0, y * 2.1) * 0.29 + noise(x * 4.3, y * 4.3 + 3.0) * 0.16 - 0.5
}
fn span(v: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    v.fold((f64::MAX, f64::MIN), |a, (lo, hi)| (a.0.min(lo), a.1.max(hi)))
}

impl Land {
    /// Where everything lies. `tall` is for a narrow window.
    pub fn new(seeds: Vec<Seed>, tall: bool, now: f64) -> Self {
        let mut places: Vec<Place> = seeds.into_iter().map(|s| Place { r: 25.0 + s.size * 24.0, s, x: 0.0, y: 0.0, high: 0.0 }).collect();
        let mut by: HashMap<String, Vec<usize>> = HashMap::new();
        let mut topics: Vec<(String, Vec<usize>)> = vec![];
        for (i, p) in places.iter().enumerate() {
            by.entry(p.s.project.clone()).or_default().push(i);
            if !p.s.topic.is_empty() {
                match topics.iter_mut().find(|t| t.0 == p.s.topic) {
                    Some(t) => t.1.push(i),
                    None => topics.push((p.s.topic.clone(), vec![i])),
                }
            }
        }
        let mut projects: Vec<String> = by.keys().cloned().collect();
        projects.sort_by(|a, b| by[b].len().cmp(&by[a].len()).then_with(|| a.to_lowercase().cmp(&b.to_lowercase())).then_with(|| a.cmp(b)));
        // One after the other, sessions on the same thing.
        let mut paths = vec![];
        for (_, mut l) in topics {
            l.sort_by(|a, b| places[*a].s.at.total_cmp(&places[*b].s.at));
            paths.extend(l.windows(2).map(|w| (w[0], w[1])));
        }
        let ridges: Vec<(usize, usize)> = paths.iter().copied().filter(|(a, b)| places[*a].s.project == places[*b].s.project).collect();
        let ((sx, sy), (px, py)) = if tall { ((70.0, 260.0), (0.95, 0.985)) } else { ((260.0, 110.0), (0.985, 0.965)) };
        // Middle and size of each island.
        let mut lands: Vec<(f64, f64, f64)> = projects.iter().enumerate().map(|(i, name)| {
            let size = by[name].iter().map(|p| (places[*p].r + 10.0).powi(2)).sum::<f64>().sqrt() * 1.12;
            let i = i as f64;
            ((i * 2.4 - 2.2).cos() * i * sx, (i * 2.4 - 2.2).sin() * i * sy, size)
        }).collect();
        for _ in 0..400 {
            for a in 0..lands.len() {
                for b in 0..lands.len() {
                    if a == b {
                        continue;
                    }
                    let mut dx = lands[b].0 - lands[a].0;
                    if dx == 0.0 {
                        dx = 0.1;
                    }
                    let dy = lands[b].1 - lands[a].1;
                    let far = dx.hypot(dy);
                    let push = (lands[a].2 + lands[b].2 + 56.0 - far).max(0.0) / far / 4.0;
                    lands[a].0 -= dx * push;
                    lands[a].1 -= dy * push;
                    lands[b].0 += dx * push;
                    lands[b].1 += dy * push;
                }
            }
            for l in &mut lands {
                l.0 *= px;
                l.1 *= py;
            }
        }
        for (l, name) in lands.iter().zip(&projects) {
            let mine = &by[name];
            for (i, p) in mine.iter().enumerate() {
                let d = ((i as f64 + 0.5) / mine.len() as f64).sqrt() * l.2 * 0.9;
                (places[*p].x, places[*p].y) = (l.0 + (i as f64 * 2.4).cos() * d, l.1 + (i as f64 * 2.4).sin() * d);
            }
        }
        // A number for each project: comparing names millions of times is slow.
        let of: Vec<usize> = places.iter().map(|p| projects.iter().position(|n| *n == p.s.project).expect("its project")).collect();
        for _ in 0..420 {
            for (a, b) in &ridges {
                let (dx, dy) = (places[*b].x - places[*a].x, places[*b].y - places[*a].y);
                let far = dx.hypot(dy).max(1e-9);
                let pull = (far - places[*a].r - places[*b].r - 8.0) / far * 0.05;
                places[*a].x += dx * pull;
                places[*a].y += dy * pull;
                places[*b].x -= dx * pull;
                places[*b].y -= dy * pull;
            }
            for (p, l) in places.iter_mut().zip(&of) {
                p.x += (lands[*l].0 - p.x) * 0.012;
                p.y += (lands[*l].1 - p.y) * 0.016;
            }
            for i in 0..places.len() {
                for j in i + 1..places.len() {
                    let (dx, dy) = (places[j].x - places[i].x, places[j].y - places[i].y);
                    let need = places[i].r + places[j].r + if of[i] == of[j] { 4.0 } else { 130.0 };
                    if dx.abs() > need || dy.abs() > need {
                        continue;
                    }
                    let far = dx.hypot(dy).max(1e-9);
                    if far > need {
                        continue;
                    }
                    let push = (need - far) / far / 2.4;
                    places[i].x -= dx * push;
                    places[i].y -= dy * push;
                    places[j].x += dx * push;
                    places[j].y += dy * push;
                }
            }
        }
        let edge = 230.0;
        let ((x0, x1), (y0, y1)) = (span(places.iter().map(|p| (p.x, p.x))), span(places.iter().map(|p| (p.y, p.y))));
        let bounds = [x0 - edge, y0 - edge, x1 - x0 + 2.0 * edge, y1 - y0 + 2.0 * edge];
        let islands = projects.iter().map(|name| {
            let mine: Vec<(f64, f64, f64)> = by[name].iter().map(|i| (places[*i].x, places[*i].y, places[*i].r)).collect();
            let ((a, b), (c, d)) = (span(mine.iter().map(|p| (p.0, p.0))), span(mine.iter().map(|p| (p.1, p.1))));
            let (x, y) = ((a + b) / 2.0, (c + d) / 2.0);
            Isle { name: name.clone(), count: mine.len(), x, y, size: mine.iter().map(|p| (p.0 - x).hypot(p.1 - y) + p.2).fold(0.0, f64::max) + 26.0, mine }
        }).collect();
        let w = (480_000.0 * bounds[2] / bounds[3]).sqrt().round();
        let grid = (w as usize, (w * bounds[3] / bounds[2]).round() as usize);
        let index = places.iter().enumerate().map(|(i, p)| (p.s.id.clone(), i)).collect();
        let mut l = Self { places, index, islands, paths, bounds, grid, relief: vec![0.0; grid.0 * grid.1 * 4], tall };
        let all = [l.bounds[0], l.bounds[1], l.bounds[0] + l.bounds[2], l.bounds[1] + l.bounds[3]];
        l.bake(&[all], now);
        l
    }
    /// The same land after some sessions did something: only what lies round them is made again.
    pub fn renew(&mut self, moods: &[Mood], now: f64) {
        let mut parts = vec![];
        for (i, m) in moods.iter().enumerate() {
            if self.places[i].s.mood == *m {
                continue;
            }
            self.places[i].s.mood = *m;
            let round = self.paths.iter().filter_map(|(a, b)| if *a == i { Some(*b) } else if *b == i { Some(*a) } else { None }).filter(|j| self.places[*j].s.project == self.places[i].s.project);
            let all: Vec<&Place> = [i].into_iter().chain(round).map(|j| &self.places[j]).collect();
            // A session shapes the land up to here, and the ridges to its neighbours.
            let around = 340.0;
            let ((x0, x1), (y0, y1)) = (span(all.iter().map(|p| (p.x - p.r, p.x + p.r))), span(all.iter().map(|p| (p.y - p.r, p.y + p.r))));
            parts.push([x0 - around, y0 - around, x1 + around, y1 + around]);
        }
        self.bake(&parts, now);
    }
    fn bake(&mut self, parts: &[[f64; 4]], now: f64) {
        for p in &mut self.places {
            p.high = if p.s.mood != Mood::Idle { 1.0 } else { 0.24 + fresh(p.s.mood, p.s.at, now) * 0.5 + p.s.size * 0.12 };
        }
        let news: Vec<f64> = self.places.iter().map(|p| fresh(p.s.mood, p.s.at, now)).collect();
        const NEAR: f64 = 170.0;
        let [x0, y0, bw, bh] = self.bounds;
        let (across, down) = ((bw / NEAR).ceil() as usize, (bh / NEAR).ceil() as usize);
        let mut near: Vec<(Vec<usize>, Vec<(usize, usize)>)> = vec![Default::default(); across * down];
        let cells = |ax: f64, ay: f64, bx: f64, by: f64| {
            let (i0, i1) = (((ax - x0) / NEAR).floor().max(0.0) as usize, ((bx - x0) / NEAR).max(0.0) as usize);
            let (j0, j1) = (((ay - y0) / NEAR).floor().max(0.0) as usize, ((by - y0) / NEAR).max(0.0) as usize);
            (j0..=j1.min(down - 1)).flat_map(move |j| (i0..=i1.min(across - 1)).map(move |i| j * across + i))
        };
        for (i, p) in self.places.iter().enumerate() {
            let k = p.r + 170.0;
            cells(p.x - k, p.y - k, p.x + k, p.y + k).for_each(|c| near[c].0.push(i));
        }
        for (a, b) in self.paths.iter().copied() {
            let (p, q) = (&self.places[a], &self.places[b]);
            if p.s.project == q.s.project {
                cells(p.x.min(q.x) - 50.0, p.y.min(q.y) - 50.0, p.x.max(q.x) + 50.0, p.y.max(q.y) + 50.0).for_each(|c| near[c].1.push((a, b)));
            }
        }
        let step = bw / self.grid.0 as f64;
        for [ax, ay, bx, by] in parts {
            let (j0, j1) = (((ay - y0) / step).floor().max(0.0) as usize, self.grid.1.min(((by - y0) / step).ceil().max(0.0) as usize));
            let (i0, i1) = (((ax - x0) / step).floor().max(0.0) as usize, self.grid.0.min(((bx - x0) / step).ceil().max(0.0) as usize));
            for j in j0..j1 {
                for i in i0..i1 {
                    let at = (j * self.grid.0 + i) * 4;
                    let (wx, wy) = (x0 + (i as f64 + 0.5) * step, y0 + (j as f64 + 0.5) * step);
                    let n = near.get((((wy - y0) / NEAR) as usize) * across + (((wx - x0) / NEAR) as usize).min(across - 1)).filter(|n| !n.0.is_empty());
                    let point = n.map_or([-1.0, 0.0, 0.0, 0.0], |n| self.point(n, &news, wx, wy));
                    self.relief[at..at + 4].copy_from_slice(&point.map(|v| v as f32));
                }
            }
        }
    }
    fn point(&self, near: &(Vec<usize>, Vec<(usize, usize)>), news: &[f64], wx: f64, wy: f64) -> [f64; 4] {
        let (x, y) = (wx + rough(wx / 90.0, wy / 90.0) * 46.0, wy + rough(wx / 90.0 + 40.0, wy / 90.0) * 46.0);
        let bell = |v: f64| (-v * v).exp();
        let (mut sum, mut peak, mut recent, mut ask, mut busy) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for i in &near.0 {
            let p = &self.places[*i];
            let d = (x - p.x).hypot(y - p.y);
            // Too far away to be seen in the result.
            if d > p.r * 1.2 + 180.0 {
                continue;
            }
            sum += (-(d - p.r * 1.2) / 15.0).exp();
            let t = (wx - p.x).hypot(wy - p.y) * 0.6 + d * 0.4;
            if t > p.r * 4.0 {
                continue;
            }
            // A sharp top on a broad foot.
            peak = peak.max(p.high * (0.62 * bell(t / (p.r * 0.62)) + 0.38 * (-t / (p.r * 0.3)).exp()));
            recent = recent.max(news[*i] * bell(t / (p.r * 1.15)));
            match p.s.mood {
                Mood::Ask => ask = ask.max(bell(t / (p.r * 0.72))),
                Mood::Idle => {}
                _ => busy = busy.max(bell(t / (p.r * 0.72))),
            }
        }
        let inland = 15.0 * (sum + 1e-9).ln();
        if inland < 0.0 {
            return [(inland / 95.0).max(-1.0), 0.0, 0.0, 0.0];
        }
        for (a, b) in &near.1 {
            let (a, b) = (&self.places[*a], &self.places[*b]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let u = (((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let d = (x - a.x - dx * u).hypot(y - a.y - dy * u);
            peak = peak.max((a.high * (1.0 - u) + b.high * u) * 0.52 * bell(d / 13.0));
        }
        let base = (inland / 42.0).min(1.0);
        [0.02 + base * 0.13 + peak * 0.85 * (inland / 20.0).min(1.0) + rough(wx / 26.0, wy / 26.0) * 0.09 * base, recent, ask, busy]
    }
    pub fn height(&self, x: f64, y: f64) -> f64 {
        let ([x0, y0, w, h], (gw, gh)) = (self.bounds, self.grid);
        let (i, j) = (((x - x0) / w * gw as f64).floor(), ((y - y0) / h * gh as f64).floor());
        if i < 0.0 || j < 0.0 || i >= gw as f64 || j >= gh as f64 { 0.0 } else { self.relief[(j as usize * gw + i as usize) * 4].max(0.0) as f64 }
    }
    /// The sessions on the same thing.
    pub fn near(&self, i: usize) -> Vec<usize> {
        self.paths.iter().filter_map(|(a, b)| if *a == i { Some(*b) } else if *b == i { Some(*a) } else { None }).collect()
    }
}

/// Where you look from. All of it can move, so the numbers stand together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub tilt: f64,
}
/// The view of the land in a window of this size.
#[derive(Clone, Copy)]
pub struct View {
    pub cam: Cam,
    pub w: f64,
    pub h: f64,
}
/// A point on the screen, how large a unit is there.
#[derive(Clone, Copy)]
pub struct On {
    pub x: f64,
    pub y: f64,
    pub k: f64,
}
impl View {
    fn middle(&self) -> f64 {
        self.h * (0.5 + 0.06 * self.cam.tilt.sin())
    }
    pub fn screen(&self, x: f64, y: f64, h: f64) -> On {
        let c = self.cam;
        let ((sy, cy), (st, ct)) = (c.yaw.sin_cos(), c.tilt.sin_cos());
        let (dx, dy) = (x - c.x, y - c.y);
        let (u, v) = (dx * cy + dy * sy, -dx * sy + dy * cy);
        let k = FOCAL / (FOCAL / c.z - (v * st + h * ct)).max(1.0);
        On { x: self.w / 2.0 + u * k, y: self.middle() + (v * ct - h * st) * k, k }
    }
    pub fn land(&self, sx: f64, sy: f64) -> (f64, f64) {
        let c = self.cam;
        let ((sn, cy), (st, ct)) = (c.yaw.sin_cos(), c.tilt.sin_cos());
        let (a, b, far) = ((sx - self.w / 2.0) / FOCAL, (sy - self.middle()) / FOCAL, FOCAL / c.z);
        let v = b * far / (ct + b * st).max(0.12);
        let u = a * (far - v * st);
        (c.x + u * cy - v * sn, c.y + u * sn + v * cy)
    }
    /// Is something higher between this place and the eye?
    pub fn hidden(&self, land: &Land, x: f64, y: f64, h: f64) -> bool {
        if self.cam.tilt < 0.3 {
            return false;
        }
        let (dx, dy) = (-self.cam.yaw.sin(), self.cam.yaw.cos());
        let rise = 1.0 / self.cam.tilt.tan();
        (0..28).map(|i| 14.0 + i as f64 * 9.0).any(|d| land.height(x + dx * d, y + dy * d) * HIGH > h + d * rise + 3.0)
    }
}
/// The short way round to an angle.
pub fn turn_to(from: f64, to: f64) -> f64 {
    from + (to - from + PI).rem_euclid(2.0 * PI) - PI
}

/// What one drawing of the land needs.
pub struct Shot {
    pub land: Arc<Land>,
    pub made: u64,
    pub view: View,
    pub wave: f32,
    pub grow: f32,
    pub spot: [f32; 3],
    pub mask: (i32, i32, Vec<u8>),
    /// Background, letters, accent, warning.
    pub colours: [[f32; 3]; 4],
    pub dpr: f32,
}
pub struct Dots {
    points: Program,
    skin: Program,
    land: glow::Texture,
    mask: glow::Texture,
    faces: glow::VertexArray,
    count: i32,
    empty: glow::VertexArray,
    made: u64,
}
impl Dots {
    pub fn new(gl: &glow::Context) -> Self {
        unsafe {
            let texture = || {
                let t = gl.create_texture().expect("texture");
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32);
                }
                t
            };
            // The skin under the dots hides what lies behind a mountain; half as fine as the dots.
            let faces: Vec<u8> = (0..(NY - 1) / 2).flat_map(|j| (0..(NX - 1) / 2).flat_map(move |i| {
                let a = (j * NX + i) * 2;
                [a, a + 2, a + 2 * NX, a + 2, a + 2 * NX + 2, a + 2 * NX]
            })).flat_map(i32::to_ne_bytes).collect();
            let (array, buffer) = (gl.create_vertex_array().expect("array"), gl.create_buffer().expect("buffer"));
            gl.bind_vertex_array(Some(array));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(buffer));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &faces, glow::STATIC_DRAW);
            gl.bind_vertex_array(None);
            Self {
                points: Program::new(gl, &shader(ATLAS, "POINTS"), &shader(ATLAS, "DOT")),
                skin: Program::new(gl, &shader(ATLAS, "SKIN"), &shader(ATLAS, "NONE")),
                land: texture(),
                mask: texture(),
                faces: array,
                count: (faces.len() / 4) as i32,
                empty: gl.create_vertex_array().expect("array"),
                made: 0,
            }
        }
    }
    pub fn paint(&mut self, gl: &glow::Context, s: &Shot) {
        let (c, tilt) = (s.view.cam, s.view.cam.tilt);
        // The lattice doubles its spacing whenever its dots would come closer than this.
        let want = if tilt > 0.1 { 3.6 } else { 2.6 } / c.z;
        let gap = 2f64.powf(want.log2().ceil());
        let half = (gap / want - 1.0).clamp(0.0, 1.0);
        // Leaning back, more of the land lies beyond the middle than before it.
        let ahead = tilt * 0.2 * NY as f64 * gap;
        let base = [(c.x + c.yaw.sin() * ahead) / gap / 8.0, (c.y - c.yaw.cos() * ahead) / gap / 8.0].map(|v| v.round() as i32 * 8);
        let flat = tilt < 0.02;
        let live: Vec<f32> = s.land.places.iter().filter(|p| matches!(p.s.mood, Mood::Ask | Mood::Busy)).take(8).flat_map(|p| [p.x as f32, p.y as f32, if p.s.mood == Mood::Ask { 2.0 } else { 1.0 }, 0.0]).chain(std::iter::repeat(0.0)).take(32).collect();
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.mask));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::R8 as i32, s.mask.0, s.mask.1, 0, glow::RED, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(&s.mask.2)));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.land));
            if self.made != s.made {
                self.made = s.made;
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA16F as i32, s.land.grid.0 as i32, s.land.grid.1 as i32, 0, glow::RGBA, glow::FLOAT, glow::PixelUnpackData::Slice(Some(s.land.relief.align_to::<u8>().1)));
            }
            gl.enable(glow::PROGRAM_POINT_SIZE);
            gl.enable(glow::BLEND);
            gl.blend_equation(glow::FUNC_ADD);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(true);
            gl.clear(glow::DEPTH_BUFFER_BIT);
            let far = FOCAL / c.z;
            for p in [&self.skin, &self.points].into_iter().skip(flat as usize) {
                gl.use_program(Some(p.0));
                let whole = |name: &str, v: i32| gl.uniform_1_i32(gl.get_uniform_location(p.0, name).as_ref(), v);
                gl.uniform_2_i32(gl.get_uniform_location(p.0, "base").as_ref(), base[0], base[1]);
                for (k, v) in [("gap", gap), ("half_", half), ("grow", s.grow as f64), ("focal", FOCAL), ("far", far), ("wave", s.wave as f64), ("dpr", s.dpr as f64), ("tilt", tilt.min(1.0)), ("mid_", s.view.middle())] {
                    p.f(gl, k, &[v as f32]);
                }
                p.f(gl, "eye", &[c.x as f32, c.y as f32]);
                p.f(gl, "screen", &[s.view.w as f32, s.view.h as f32]);
                p.f(gl, "turn", &[c.yaw.cos() as f32, c.yaw.sin() as f32]);
                p.f(gl, "lean", &[tilt.cos() as f32, tilt.sin() as f32]);
                p.f(gl, "area", &s.land.bounds.map(|v| v as f32));
                whole("land", 0);
                whole("mask", 1);
                if p.0 == self.skin.0 {
                    gl.enable(glow::DEPTH_TEST);
                    gl.color_mask(false, false, false, false);
                    gl.bind_vertex_array(Some(self.faces));
                    gl.draw_elements(glow::TRIANGLES, self.count, glow::UNSIGNED_INT, 0);
                    gl.color_mask(true, true, true, true);
                    continue;
                }
                gl.depth_mask(false);
                if flat {
                    gl.disable(glow::DEPTH_TEST);
                }
                gl.uniform_4_f32_slice(gl.get_uniform_location(p.0, "live").as_ref(), &live);
                p.f(gl, "spot", &s.spot);
                let [bg, fg, accent, warm] = s.colours;
                p.f(gl, "inkLow", &[0, 1, 2].map(|i| bg[i] + (fg[i] - bg[i]) * 0.36));
                p.f(gl, "inkHigh", &fg);
                p.f(gl, "accent", &accent);
                p.f(gl, "warm", &warm);
                gl.bind_vertex_array(Some(self.empty));
                gl.draw_arrays(glow::POINTS, 0, NX * NY);
            }
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::PROGRAM_POINT_SIZE);
            gl.depth_mask(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn seed(i: usize, project: &str, topic: &str) -> Seed {
        Seed { id: format!("s{i}"), project: project.into(), topic: topic.into(), size: 0.4, at: 0.0, mood: Mood::Idle }
    }
    #[test]
    fn peaks_stand_apart_and_rise_when_they_work() {
        let seeds = (0..9).map(|i| seed(i, if i < 6 { "a" } else { "b" }, if i < 3 { "OMP-1" } else { "" })).collect();
        let mut l = Land::new(seeds, false, 1e12);
        for (i, p) in l.places.iter().enumerate() {
            for q in &l.places[i + 1..] {
                assert!((p.x - q.x).hypot(p.y - q.y) > (p.r + q.r) * 0.8);
            }
        }
        assert_eq!((l.islands.len(), l.islands[0].count, l.near(1).len(), l.near(8).len()), (2, 6, 2, 0));
        let (x, y) = (l.places[8].x, l.places[8].y);
        let before = l.height(x, y);
        let mut moods = vec![Mood::Idle; 9];
        moods[8] = Mood::Busy;
        l.renew(&moods, 1e12);
        assert!(before > 0.1 && l.height(x, y) > before + 0.2);
        assert_eq!(l.height(-1e9, 0.0), 0.0);
    }
    #[test]
    fn the_screen_and_the_land_agree() {
        for (yaw, tilt) in [(0.0, 0.0), (0.24, 0.88), (-2.0, 1.2)] {
            let v = View { cam: Cam { x: 40.0, y: -90.0, z: 0.7, yaw, tilt }, w: 1100.0, h: 800.0 };
            let (x, y) = v.land(300.0, 500.0);
            let s = v.screen(x, y, 0.0);
            assert!((s.x - 300.0).abs() < 0.01 && (s.y - 500.0).abs() < 0.01, "{yaw} {tilt}: {} {}", s.x, s.y);
        }
        assert!((turn_to(3.0, -3.0) - 3.283).abs() < 0.01);
    }
    #[test]
    fn finds_the_shaders() {
        for name in ["POINTS", "DOT", "SKIN", "NONE"] {
            assert!(!shader(ATLAS, name).contains("${"), "{name}");
        }
    }
}
