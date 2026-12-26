// The atlas: one land of all sessions. Every project is an island, every session a peak on it. New work stands
// higher, long sessions are broader, and sessions on the same thing are joined by a ridge. Drawn as a lattice of dots.
import type { Mood } from './line'

export type Peak = { id: string; project: string; topic: string; size: number; readonly title: string; readonly at: number; readonly mood: Mood; readonly does: string; go: () => void }
export type Place = { s: Peak; x: number; y: number; r: number; high: number }
type Pair = readonly [Place, Place]
/** 1 is now, 0 is long ago. */
export const fresh = (s: Peak) => (s.mood !== 'idle' ? 1 : 1 - Math.min(1, Math.max(0, Date.now() - s.at) / 864e5 / 50) ** 0.6)

/** What takes long to work out: where each session lies, the relief, and the moods it was made with. */
export type Made = { at: [number, number][]; relief: Float32Array<ArrayBuffer>; moods: Mood[] }
/** Where everything lies. It keeps its shape while names and news change; `tall` is for a phone. */
export function survey(sessions: Peak[], tall: boolean, made?: Made) {
	const places: Place[] = sessions.map(s => ({ s, x: 0, y: 0, r: 25 + s.size * 24, high: 0 }))
	const placeOf = new Map(places.map(p => [p.s, p]))
	const by = Map.groupBy(places, p => p.s.project)
	const projects = [...by.keys()].sort((a, b) => by.get(b)!.length - by.get(a)!.length || a.localeCompare(b))
	// One after the other, sessions on the same thing.
	const paths: Pair[] = [...Map.groupBy(places.filter(p => p.s.topic), p => p.s.topic).values()].flatMap(l => l.sort((a, b) => a.s.at - b.s.at).slice(1).map((p, i): Pair => [l[i], p]))
	const ridges = paths.filter(([a, b]) => a.s.project === b.s.project)
	const [sx, sy] = tall ? [70, 260] : [260, 110]
	const [px, py] = tall ? [0.95, 0.985] : [0.985, 0.965]
	const lands = projects.map((name, i) => {
		const mine = by.get(name)!
		const size = Math.sqrt(mine.reduce((t, p) => t + (p.r + 10) ** 2, 0)) * 1.12
		return { mine, size, x: Math.cos(i * 2.4 - 2.2) * i * sx, y: Math.sin(i * 2.4 - 2.2) * i * sy }
	})
	for (let k = 0; k < (made ? 0 : 400); k++) {
		for (const a of lands) for (const b of lands) {
			if (a === b) continue
			const [dx, dy] = [b.x - a.x || 0.1, b.y - a.y]
			const far = Math.hypot(dx, dy)
			const push = Math.max(0, a.size + b.size + 56 - far) / far / 4
			a.x -= dx * push; a.y -= dy * push; b.x += dx * push; b.y += dy * push
		}
		for (const a of lands) ((a.x *= px), (a.y *= py))
	}
	for (const l of lands) l.mine.forEach((p, i) => {
		const d = Math.sqrt((i + 0.5) / l.mine.length) * l.size * 0.9
		p.x = l.x + Math.cos(i * 2.4) * d
		p.y = l.y + Math.sin(i * 2.4) * d
	})
	for (let k = 0; k < (made ? 0 : 420); k++) {
		for (const [a, b] of ridges) {
			const [dx, dy] = [b.x - a.x, b.y - a.y]
			const far = Math.hypot(dx, dy) || 1
			const pull = ((far - a.r - b.r - 8) / far) * 0.05
			a.x += dx * pull; a.y += dy * pull; b.x -= dx * pull; b.y -= dy * pull
		}
		for (const l of lands) for (const p of l.mine) ((p.x += (l.x - p.x) * 0.012), (p.y += (l.y - p.y) * 0.016))
		for (let i = 0; i < places.length; i++) for (let j = i + 1; j < places.length; j++) {
			// Tens of millions of pairs come by here, nearly all of them far apart.
			const a = places[i]
			const b = places[j]
			const dx = b.x - a.x
			const dy = b.y - a.y
			if (dx > 230 || dx < -230 || dy > 230 || dy < -230) continue
			const need = a.r + b.r + (a.s.project === b.s.project ? 4 : 130)
			if (Math.abs(dx) > need || Math.abs(dy) > need) continue
			const far = Math.hypot(dx, dy) || 1
			if (far > need) continue
			const push = (need - far) / far / 2.4
			a.x -= dx * push; a.y -= dy * push; b.x += dx * push; b.y += dy * push
		}
	}

	made?.at.forEach(([x, y], i) => Object.assign(places[i], { x, y }))

	const edge = 230
	const [x0, x1] = [Math.min(...places.map(p => p.x)) - edge, Math.max(...places.map(p => p.x)) + edge]
	const [y0, y1] = [Math.min(...places.map(p => p.y)) - edge, Math.max(...places.map(p => p.y)) + edge]
	const bounds = { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
	const islands = projects.map(name => {
		const mine = by.get(name)!
		const [x, y] = [(Math.min(...mine.map(p => p.x)) + Math.max(...mine.map(p => p.x))) / 2, (Math.min(...mine.map(p => p.y)) + Math.max(...mine.map(p => p.y))) / 2]
		/** How far it reaches from its middle, towards any side. */
		const reach = (dx: number, dy: number) => Math.max(...mine.map(p => (p.x - x) * dx + (p.y - y) * dy + p.r)) + 26
		return { name, count: mine.length, x, y, size: Math.max(...mine.map(p => Math.hypot(p.x - x, p.y - y) + p.r)) + 26, reach }
	})
	// The relief as a picture: height (below 0 is sea), how recent, needs you, at work.
	const w = Math.round(Math.sqrt((480_000 * bounds.w) / bounds.h))
	const grid = { w, h: Math.round((w * bounds.h) / bounds.w) }
	const relief = made?.relief ?? new Float32Array(grid.w * grid.h * 4)
	const heightAt = (x: number, y: number) => {
		const [i, j] = [Math.floor(((x - x0) / bounds.w) * grid.w), Math.floor(((y - y0) / bounds.h) * grid.h)]
		return i < 0 || j < 0 || i >= grid.w || j >= grid.h ? 0 : Math.max(0, relief[(j * grid.w + i) * 4])
	}
	const baked = new Map<Place, Mood>(made?.moods.map((m, i) => [places[i], m]))
	/** Heights and colours follow what the sessions do. After the first time only the land around a change is made again. */
	function bake() {
		const changed = places.filter(p => baked.get(p) !== p.s.mood)
		const first = !baked.size
		for (const p of changed) baked.set(p, p.s.mood)
		for (const p of places) p.high = p.s.mood !== 'idle' ? 1 : 0.24 + fresh(p.s) * 0.5 + p.s.size * 0.12
		const news = new Map(places.map(p => [p, fresh(p.s)]))
		const CELL = 170
		const across = Math.ceil(bounds.w / CELL)
		const near: { p: Place[]; l: (typeof ridges)[number][] }[] = Array.from({ length: across * Math.ceil(bounds.h / CELL) }, () => ({ p: [], l: [] }))
		const reach = (ax: number, ay: number, bx: number, by: number, add: (n: (typeof near)[number]) => void) => {
			for (let j = Math.max(0, Math.floor((ay - y0) / CELL)); j <= (by - y0) / CELL && j * across < near.length; j++)
				for (let i = Math.max(0, Math.floor((ax - x0) / CELL)); i <= (bx - x0) / CELL && i < across; i++) add(near[j * across + i])
		}
		for (const p of places) reach(p.x - p.r - 170, p.y - p.r - 170, p.x + p.r + 170, p.y + p.r + 170, n => n.p.push(p))
		for (const l of ridges) reach(Math.min(l[0].x, l[1].x) - 50, Math.min(l[0].y, l[1].y) - 50, Math.max(l[0].x, l[1].x) + 50, Math.max(l[0].y, l[1].y) + 50, n => n.l.push(l))
		const step = bounds.w / grid.w
		// A session shapes the land up to here, and the ridges to its neighbours.
		const AROUND = 170 + CELL
		const parts = first ? [[x0, y0, x1, y1]] : changed.map(p => {
			const all = [p, ...ridges.flatMap(([a, b]) => (a === p ? [b] : b === p ? [a] : []))]
			return [Math.min(...all.map(q => q.x - q.r)) - AROUND, Math.min(...all.map(q => q.y - q.r)) - AROUND, Math.max(...all.map(q => q.x + q.r)) + AROUND, Math.max(...all.map(q => q.y + q.r)) + AROUND]
		})
		for (const [ax, ay, bx, by] of parts) for (let j = Math.max(0, Math.floor((ay - y0) / step)); j < Math.min(grid.h, (by - y0) / step); j++) for (let i = Math.max(0, Math.floor((ax - x0) / step)); i < Math.min(grid.w, (bx - x0) / step); i++) {
			const at = (j * grid.w + i) * 4
			relief[at + 1] = relief[at + 2] = relief[at + 3] = 0
			const [wx, wy] = [x0 + (i + 0.5) * step, y0 + (j + 0.5) * step]
			const n = near[Math.floor((wy - y0) / CELL) * across + Math.floor((wx - x0) / CELL)]
			if (!n?.p.length) { relief[at] = -1; continue }
			const x = wx + rough(wx / 90, wy / 90) * 46
			const y = wy + rough(wx / 90 + 40, wy / 90) * 46
			let [sum, peak, recent, ask, busy] = [0, 0, 0, 0, 0]
			for (const p of n.p) {
				const d = Math.hypot(x - p.x, y - p.y)
				// Too far away to be seen in the result.
				if (d > p.r * 1.2 + 180) continue
				sum += Math.exp(-(d - p.r * 1.2) / 15)
				const t = Math.hypot(wx - p.x, wy - p.y) * 0.6 + d * 0.4
				if (t > p.r * 4) continue
				const k = Math.exp(-((t / (p.r * 0.62)) ** 2))
				// A sharp top on a broad foot.
				peak = Math.max(peak, p.high * (0.62 * k + 0.38 * Math.exp(-t / (p.r * 0.3))))
				recent = Math.max(recent, news.get(p)! * Math.exp(-((t / (p.r * 1.15)) ** 2)))
				if (p.s.mood === 'ask') ask = Math.max(ask, Math.exp(-((t / (p.r * 0.72)) ** 2)))
				else if (p.s.mood !== 'idle') busy = Math.max(busy, Math.exp(-((t / (p.r * 0.72)) ** 2)))
			}
			const inland = 15 * Math.log(sum + 1e-9)
			if (inland < 0) { relief[at] = Math.max(-1, inland / 95); continue }
			for (const [a, b] of n.l) {
				const [dx, dy] = [b.x - a.x, b.y - a.y]
				const u = Math.max(0, Math.min(1, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy)))
				const d = Math.hypot(x - a.x - dx * u, y - a.y - dy * u)
				peak = Math.max(peak, (a.high * (1 - u) + b.high * u) * 0.52 * Math.exp(-((d / 13) ** 2)))
			}
			const base = Math.min(1, inland / 42)
			relief[at] = 0.02 + base * 0.13 + peak * 0.85 * Math.min(1, inland / 20) + rough(wx / 26, wy / 26) * 0.09 * base
			relief[at + 1] = recent
			relief[at + 2] = ask
			relief[at + 3] = busy
		}
	}
	const near = (s: Peak) => paths.flatMap(([a, b]) => (a.s === s ? [b.s] : b.s === s ? [a.s] : []))
	return { places, placeOf, islands, bounds, grid, relief, heightAt, bake, near, made: (): Made => ({ at: places.map(p => [p.x, p.y]), relief, moods: places.map(p => baked.get(p)!) }) }
}
export type Land = ReturnType<typeof survey>

const hash = (x: number, y: number) => {
	const n = Math.sin(x * 127.1 + y * 311.7) * 43758.5453
	return n - Math.floor(n)
}
const noise = (x: number, y: number) => {
	const [i, j] = [Math.floor(x), Math.floor(y)]
	const [u, v] = [(x - i) ** 2 * (3 - 2 * (x - i)), (y - j) ** 2 * (3 - 2 * (y - j))]
	return (hash(i, j) * (1 - u) + hash(i + 1, j) * u) * (1 - v) + (hash(i, j + 1) * (1 - u) + hash(i + 1, j + 1) * u) * v
}
const rough = (x: number, y: number) => noise(x, y) * 0.55 + noise(x * 2.1 + 7, y * 2.1) * 0.29 + noise(x * 4.3, y * 4.3 + 3) * 0.16 - 0.5

export const HIGH = 96
export const FOCAL = 1150
export const cam = { x: 0, y: 0, z: 0.6, yaw: 0, tilt: 0 }
export type Cam = typeof cam
export const size = { w: 1, h: 1 }
const middle = (c = cam) => size.h * (0.5 + 0.06 * Math.sin(c.tilt))

/** Land to screen; `k` is how large a unit appears there. */
export function toScreen(x: number, y: number, h = 0, c = cam) {
	const [cy, sy, ct, st] = [Math.cos(c.yaw), Math.sin(c.yaw), Math.cos(c.tilt), Math.sin(c.tilt)]
	const [dx, dy] = [x - c.x, y - c.y]
	const [u, v] = [dx * cy + dy * sy, -dx * sy + dy * cy]
	const deep = FOCAL / c.z - (v * st + h * ct)
	const k = FOCAL / Math.max(deep, 1)
	return { x: size.w / 2 + u * k, y: middle(c) + (v * ct - h * st) * k, k, deep }
}
export function toLand(sx: number, sy: number, c = cam) {
	const [cy, sy_, ct, st] = [Math.cos(c.yaw), Math.sin(c.yaw), Math.cos(c.tilt), Math.sin(c.tilt)]
	const [a, b, far] = [(sx - size.w / 2) / FOCAL, (sy - middle(c)) / FOCAL, FOCAL / c.z]
	const v = (b * far) / Math.max(0.12, ct + b * st)
	const u = a * (far - v * st)
	return { x: c.x + u * cy - v * sy_, y: c.y + u * sy_ + v * cy }
}
/** Is something higher between this place and the eye? */
export function hidden(land: Land, x: number, y: number, h: number) {
	if (cam.tilt < 0.3) return false
	const [dx, dy] = [-Math.sin(cam.yaw), Math.cos(cam.yaw)]
	const rise = Math.cos(cam.tilt) / Math.sin(cam.tilt)
	for (let d = 14; d < 260; d += 9) if (land.heightAt(x + dx * d, y + dy * d) * HIGH > h + d * rise + 3) return true
	return false
}

const NX = 700
const NY = 400
const SHARED = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform ivec2 base; uniform float gap, half_, grow, focal, far, wave, dpr, tilt; uniform vec2 eye, screen, turn, lean; uniform float mid_;
uniform vec4 area; uniform sampler2D land, mask;
uniform vec4 live[8]; uniform vec3 spot;
float hgt(vec2 p){ return max(textureLod(land, (p - area.xy) / area.zw, 0.).r, 0.); }
vec4 look(vec2 p, float h, out float deep){
  vec2 d = p - eye; float u = d.x * turn.x + d.y * turn.y, v = -d.x * turn.y + d.y * turn.x;
  deep = far - (v * lean.y + h * lean.x);
  float x = u * focal, y = (v * lean.x - h * lean.y) * focal + (mid_ - screen.y * .5) * deep;
  return vec4(x / (screen.x * .5), -y / (screen.y * .5), (deep / (far * 5.) * 2. - 1.) * deep, deep);
}`
const POINTS = `${SHARED}
uniform vec3 inkLow, inkHigh, accent, warm; out vec4 tone;
void main(){
  ivec2 id = ivec2(gl_VertexID % ${NX}, gl_VertexID / ${NX}) - ivec2(${NX / 2}, ${NY / 2}) + base;
  vec2 p = vec2(id) * gap; bool odd = ((id.x | id.y) & 1) == 1;
  vec2 uv = (p - area.xy) / area.zw; bool on = all(greaterThan(uv, vec2(0))) && all(lessThan(uv, vec2(1)));
  vec4 f = on ? textureLod(land, uv, 0.) : vec4(-1, 0, 0, 0);
  float h = max(f.r, 0.), s = 0., b = 0.; vec3 tint = vec3(0); float hue = 0.;
    // From far away the land is smoother: one dot stands for all the ground around it.
    vec2 e = vec2(max(2.6, gap * 2.1), 0); vec4 n = vec4(hgt(p + e.xy), hgt(p - e.xy), hgt(p + e.yx), hgt(p - e.yx));
    vec2 g = vec2(n.x - n.y, n.z - n.w) / (2. * e.x) * ${HIGH}.; float plain = smoothstep(3., 9., gap);
    if (tilt < .5) h = mix(h, (n.x + n.y + n.z + n.w) * .25, plain * .7);
    if (f.r > 0.) {
      // Light comes from the upper left; contour lines keep the same height all the way round.
      float shade = dot(normalize(vec3(-g * 1.5, 1.)), normalize(vec3(-.62, -.62, .55)));
      float steps = 9., line_ = abs(fract(h * steps) - .5) , steep = length(g) / ${HIGH}. * steps;
      float contour = (1. - smoothstep(.55, 1.15, (.5 - line_) / max(steep * gap * (odd ? 1. : 1.4), .02))) * smoothstep(.1, .2, h);
      float lit = clamp(shade * (1.5 + plain) - .3 - plain * .45, 0., 1.); s = .1 + .74 * mix(clamp(shade, 0., 1.), lit, 1. - tilt) + .16 * h; s = mix(s, max(s * 1.12, .62), contour * mix(.75 - .6 * plain, .15, tilt));
      b = .12 + .5 * clamp(shade, 0., 1.) * (.45 + .75 * f.g) + .42 * h * (.35 + f.g) + contour * .14 * (1. - tilt);
      s = mix(s, .08 + 1.15 * pow(h, 1.35) + .22 * lit * h, plain * (1. - tilt)); b = mix(b, .12 + h * (.5 + .6 * f.g), plain * (1. - tilt));
      float shore = 1. - smoothstep(.02, .06, h); s = mix(s, .85, shore * mix(1., .5, tilt)); b = mix(b, .8, shore * mix(.8, .4, tilt));
      hue = max(f.b, f.a); tint = f.b > f.a ? warm : accent; hue = smoothstep(.16, .7, hue);
    } else {
      // The water is shallow at the coast and goes dark from there.
      float w = min(-f.r, 1.); s = .24 * pow(1. - w, 2.2); b = .1 + .3 * (1. - w);
      if ((id.x & 7) == 0 && (id.y & 7) == 0) { s = max(s, .2); b = max(b, .16); }
    }
    for (int i = 0; i < 8; i++) {
      if (live[i].z == 0.) continue;
      float d = length(p - live[i].xy), at = mod(wave * 34. + float(i) * 47., 190.), k = exp(-pow((d - at) / 7., 2.)) * (1. - at / 190.);
      s = max(s, k * .8); b = max(b, k); if (k > hue) { hue = k; tint = live[i].z > 1.5 ? warm : accent; }
    }
    float near_ = spot.z * exp(-pow(length(p - spot.xy) / 30., 2.)); s = min(1., s + near_ * .35); if (near_ > hue) { hue = near_; tint = accent; }
  float deep, z = h * ${HIGH}. * grow; vec4 at = look(p, z + 1., deep);
  gl_Position = at;
  vec2 q = at.xy / at.w; 
  s *= (1. - textureLod(mask, vec2(q.x * .5 + .5, .5 - q.y * .5), 0.).r) * clamp(grow * 1.6 - .6 * float((id.x * 7 + id.y * 13) & 15) / 15., 0., 1.);
  // The far side goes under in the dark.
  float fog = 1. - smoothstep(1.25, 2.3, deep / far) * tilt;
  float px = gap * focal / deep, wide = (odd ? .94 * half_ : mix(1.88, .94, half_)) * px * sqrt(clamp(s, 0., 1.));
  if (deep < far * .12 || s < .012 || wide < .25 || abs(q.x) > 1.05 || abs(q.y) > 1.08) { gl_Position = vec4(2, 2, 2, 1); gl_PointSize = 1.; return; }
  gl_PointSize = max(wide * dpr + 1.2, 1.5);
  float faint = min(1., wide * dpr / 1.3);
  tone = vec4(mix(mix(inkLow, inkHigh, clamp(b, 0., 1.)), tint, clamp(hue, 0., 1.) * .95), fog * faint * (.4 + .6 * clamp(b + hue, 0., 1.)));
}`
const DOT = `#version 300 es
precision highp float; in vec4 tone; out vec4 color;
void main(){ float d = length(gl_PointCoord - .5) * 2., w = fwidth(d); float a = smoothstep(1., 1. - w * 1.5, d) * tone.a; if (a < .02) discard; color = vec4(tone.rgb * a, a); }`
const SKIN = `${SHARED}
void main(){ ivec2 id = ivec2(gl_VertexID % ${NX}, gl_VertexID / ${NX}) - ivec2(${NX / 2}, ${NY / 2}) + base; vec2 p = vec2(id) * gap; float deep; gl_Position = look(p, hgt(p) * ${HIGH}. * grow - 1.5, deep); }`
const NONE = `#version 300 es
precision mediump float; out vec4 color; void main(){ color = vec4(0); }`

/** Where words stand on the screen; the dots keep away from them. */
export const CELL = 6
type Mask = { w: number; h: number; now: Float32Array; want: Float32Array; bytes: Uint8Array }
export const mask: Mask = { w: 0, h: 0, now: new Float32Array(), want: new Float32Array(), bytes: new Uint8Array() }

export function startDots(canvas: HTMLCanvasElement) {
	const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: true })
	if (!gl) return
	const make = (v: string, f: string) => {
		const p = gl.createProgram()!
		for (const [type, src] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]] as const) {
			const s = gl.createShader(type)!
			gl.shaderSource(s, src)
			gl.compileShader(s)
			if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s))
			gl.attachShader(p, s)
		}
		gl.linkProgram(p)
		const at = new Map<string, WebGLUniformLocation | null>()
		return { p, u: (n: string) => (at.has(n) ? at.get(n)! : (at.set(n, gl.getUniformLocation(p, n)), at.get(n)!)) }
	}
	const [points, skin] = [make(POINTS, DOT), make(SKIN, NONE)]
	const texture = (unit: number) => {
		gl.activeTexture(gl.TEXTURE0 + unit)
		gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
		for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v)
	}
	texture(0)
	texture(1)
	gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
	// The skin under the dots hides what lies behind a mountain; half as fine as the dots.
	const faces: number[] = []
	for (let j = 0; j + 2 < NY; j += 2) for (let i = 0; i + 2 < NX; i += 2) {
		const a = j * NX + i
		faces.push(a, a + 2, a + 2 * NX, a + 2, a + 2 * NX + 2, a + 2 * NX)
	}
	gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer())
	gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint32Array(faces), gl.STATIC_DRAW)
	gl.enable(gl.BLEND)
	gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
	const css = getComputedStyle(document.documentElement)
	const rgb = (name: string) => {
		const x = document.createElement('canvas').getContext('2d')!
		x.fillStyle = css.getPropertyValue(name)
		x.fillRect(0, 0, 1, 1)
		return [...x.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v / 255)
	}
	const ground = rgb('--bg')
	const ink = { inkLow: rgb('--fg').map((v, i) => ground[i] + (v - ground[i]) * 0.36), inkHigh: rgb('--fg'), accent: rgb('--accent'), warm: rgb('--warning') }
	const beacons = new Float32Array(32)
	let bounds = { x: 0, y: 0, w: 1, h: 1 }
	let dpr = 1
	return {
		/** A new land, or new heights on the same one. */
		lay(land: Land) {
			bounds = land.bounds
			gl.activeTexture(gl.TEXTURE0)
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, land.grid.w, land.grid.h, 0, gl.RGBA, gl.FLOAT, land.relief)
			beacons.fill(0)
			land.places.filter(p => p.s.mood === 'ask' || p.s.mood === 'busy').slice(0, 8).forEach((p, i) => beacons.set([p.x, p.y, p.s.mood === 'ask' ? 2 : 1, 0], i * 4))
		},
		/** Browsers keep only a few of these alive. */
		end: () => gl.getExtension('WEBGL_lose_context')?.loseContext(),
		fit() {
			dpr = Math.min(devicePixelRatio || 1, 2)
			canvas.width = Math.round(size.w * dpr)
			canvas.height = Math.round(size.h * dpr)
			gl.viewport(0, 0, canvas.width, canvas.height)
			mask.w = Math.ceil(size.w / CELL)
			mask.h = Math.ceil(size.h / CELL)
			mask.now = new Float32Array(mask.w * mask.h)
			mask.want = new Float32Array(mask.w * mask.h)
			mask.bytes = new Uint8Array(mask.w * mask.h)
		},
		draw(o: { wave: number; grow: number; spot: [number, number, number] }) {
			// The lattice doubles its spacing whenever its dots would come closer than this.
			const want = (cam.tilt > 0.1 ? 3.6 : 2.6) / cam.z
			const gap = 2 ** Math.ceil(Math.log2(want))
			const half = Math.max(0, Math.min(1, gap / want - 1))
			gl.activeTexture(gl.TEXTURE1)
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, mask.w, mask.h, 0, gl.RED, gl.UNSIGNED_BYTE, mask.bytes)
			gl.depthMask(true)
			gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
			// Leaning back, more of the land lies beyond the middle than before it.
			const ahead = cam.tilt * 0.2 * NY * gap
			const base = [Math.round((cam.x + Math.sin(cam.yaw) * ahead) / gap / 8) * 8, Math.round((cam.y - Math.cos(cam.yaw) * ahead) / gap / 8) * 8]
			const flat = cam.tilt < 0.02
			for (const { p, u } of flat ? [points] : [skin, points]) {
				gl.useProgram(p)
				gl.uniform2i(u('base'), base[0], base[1])
				for (const [k, v] of Object.entries({ gap, half_: half, grow: o.grow, focal: FOCAL, far: FOCAL / cam.z, wave: o.wave, dpr, tilt: Math.min(1, cam.tilt), mid_: middle() })) gl.uniform1f(u(k), v)
				gl.uniform2f(u('eye'), cam.x, cam.y)
				gl.uniform2f(u('screen'), size.w, size.h)
				gl.uniform2f(u('turn'), Math.cos(cam.yaw), Math.sin(cam.yaw))
				gl.uniform2f(u('lean'), Math.cos(cam.tilt), Math.sin(cam.tilt))
				gl.uniform4f(u('area'), bounds.x, bounds.y, bounds.w, bounds.h)
				gl.uniform1i(u('land'), 0)
				gl.uniform1i(u('mask'), 1)
				if (p === skin.p) {
					gl.enable(gl.DEPTH_TEST)
					gl.colorMask(false, false, false, false)
					gl.drawElements(gl.TRIANGLES, faces.length, gl.UNSIGNED_INT, 0)
					gl.colorMask(true, true, true, true)
					continue
				}
				gl.depthMask(false)
				if (flat) gl.disable(gl.DEPTH_TEST)
				gl.uniform4fv(u('live'), beacons)
				gl.uniform3f(u('spot'), ...o.spot)
				for (const [k, v] of Object.entries(ink)) gl.uniform3fv(u(k), v)
				gl.drawArrays(gl.POINTS, 0, NX * NY)
			}
		},
	}
}
