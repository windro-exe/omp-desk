// The lake behind the start screen, printed in halftone dots. omp's letter is its moon, and it answers to what is chosen:
// see MOODS. The picture is worked out once per dot (a small texture), then the dots are drawn, so even a full window costs little.
// It lies under the sidebar too, and dissolves there.
import { behind, world } from './world'

const COMMON = `#version 300 es
precision highp float;
uniform vec2 size; uniform float cell, t, hz; uniform vec3 letterAt; uniform vec4 rings[6]; uniform vec4 boats[5]; uniform vec4 calm;
uniform vec2 joined[8]; uniform float still, chart, tower, glow, moon, side;
out vec4 color;
float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f * f * (3. - 2. * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + 1.), f.x), f.y); }
float fbm(vec2 p){ return noise(p) * .53 + noise(p * 2.1 + 3.) * .28 + noise(p * 4.3 + 9.) * .19; }
float line(vec2 p, vec2 a, vec2 b, float ra, float rb){ vec2 q = p - a, d = b - a; float h = clamp(dot(q, d) / dot(d, d), 0., 1.); return length(q - d * h) - mix(ra, rb, h); }
float letter(vec2 p){
  float bar = min(line(p, vec2(-.62, -.6), vec2(.92, -.6), .13, .13), line(p, vec2(-.95, -.3), vec2(-.62, -.6), .035, .13));
  float left = min(line(p, vec2(-.3, -.55), vec2(-.36, .2), .115, .13), line(p, vec2(-.36, .2), vec2(-.6, .76), .13, .15));
  float right = min(line(p, vec2(.36, -.55), vec2(.32, .42), .115, .13), line(p, vec2(.32, .42), vec2(.52, .76), .13, .13));
  return min(bar, min(left, min(right, line(p, vec2(.52, .76), vec2(.86, .52), .12, .03))));
}
/** Rings that run outwards where someone touched. */
float ripples(vec2 p, float flat_){ float a = 0.;
  for (int i = 0; i < 6; i++) { float s = t - rings[i].z; if (rings[i].w <= 0. || s < 0. || s > 3.2) continue;
    float d = length((p - rings[i].xy) * vec2(1., flat_)), f = s * 105.;
    a += (exp(-pow((d - f) / 9., 2.)) + .55 * exp(-pow((d - f * .62) / 8., 2.))) * (1. - s / 3.2) * rings[i].w; }
  return a; }
`
const END = `
void main(){
  vec2 p = vec2(gl_FragCoord.x, size.y / cell - gl_FragCoord.y) * cell;
  vec2 v = picture(p);
  float d = length((p - letterAt.xy) / letterAt.z / vec2(1.3, 1.12));
  v.x *= mix(CLEAR, 1., smoothstep(.75, 1.35, d));
  // One soft shade behind everything that is read or pressed.
  vec2 e = abs(p - calm.xy - calm.zw * .5) - calm.zw * .5 + 60.;
  v.x *= mix(.1, 1., smoothstep(0., 1., (length(max(e, 0.)) + min(max(e.x, e.y), 0.)) / 130.));
  // Dots shrink towards the edges, and far under the sidebar.
  float in_ = side > 0. ? smoothstep(-.25, 1.5, p.x / side) : smoothstep(-30., 50., p.x);
  v.x *= mix(in_ * in_ * .5, 1., side > 0. ? smoothstep(side * .9, side + 130., p.x) : 1.) * smoothstep(-20., 60., size.x - p.x) * smoothstep(-10., 110., p.y);
  color = vec4(clamp(v, 0., 1.), 0, 1);
}`

const LAKE = `
#define CLEAR .35
float ridge(float x, float k){ return fbm(vec2(x * (1.5 + k * 1.1) + k * 13.7, k * 5.)); }
vec2 land(vec2 q, float stars){
  float moonY = (hz - letterAt.y) / size.y, moonX = (letterAt.x - size.x * .5) / size.y;
  float far = length((q - vec2(moonX, moonY)) * vec2(1., 1.1));
  float l = .02 + ((.12 + .34 * glow) * exp(-far * (7.6 - 3. * glow)) + (.02 + .07 * glow) * exp(-far * 2.)) * moon, b = exp(-far * 4.5);
  vec2 c = floor(q * size.y / cell);
  float h = hash(c + 31.);
  if (stars > 0. && h > .984) l = max(l, (.2 + .75 * hash(c + 5.)) * (.62 + .38 * sin(t * (.5 + h * 2.) + h * 900.)));
  // A plan: stars that belong together are joined, one after the other.
  if (chart > 0.) for (int i = 0; i < 7; i++) {
    if (i == 3) continue;
    float on = clamp(chart * 7.6 - float(i), 0., 1.); if (on <= 0.) break;
    vec2 A = joined[i], B = joined[i + 1]; float w = cell / size.y, e = line(q, A, mix(A, B, on), 0., 0.);
    if (e < w * .55 && length(q - A) > w * 2.6 && length(q - B) > w * 2.6) { l = max(l, .3); b = .8; }
    if (min(length(q - A), on > .98 ? length(q - B) : 9.) < w * 1.35) { l = .95; b = .75; }
  }
  // A goal: the lighthouse on the shore, its beam going round.
  vec2 lamp = vec2(size.x / size.y * .33, .235), o = q - lamp;
  if (tower > 0.) { float a = t * .55; vec2 dir = vec2(cos(a), .13 * sin(a)); float len = length(o), al = dot(o / max(len, .001), normalize(dir)), side = dot(o / max(len, .001), -normalize(dir));
    float ray = smoothstep(.988, .9995, al) * (.3 + .7 * abs(cos(a))) + .4 * smoothstep(.992, 1., side); ray *= exp(-len * 2.1) * tower; if (ray > .02) { l = max(l, ray * .85); b = max(b, .8); } }
  float open = smoothstep(.02, .62, abs(q.x - moonX));
  for (int i = 0; i < 3; i++) {
    float k = float(i), amp = (.36 - k * .095) * (.3 + .7 * open), x = q.x + float(i) * 1.7;
    float top = ridge(x, k) * amp + .012;
    if (i == 2) { float w = x * 46.; top = top * .72 + (.012 + .026 * hash(vec2(floor(w), 3.))) * (1. - abs(fract(w) - .5) * 2.); }
    if (q.y > top) continue;
    float deep = top - q.y, slope = (ridge(x + .012, k) - ridge(x - .012, k)) * amp / .024;
    float facing = clamp(.5 - slope * sign(q.x - moonX) * -.9, .08, 1.);
    float rock = fbm(vec2(x * 15. + deep * 8., deep * 30. + x * 6.));
    l = i == 2 ? .035 + .1 * exp(-deep * 60.) : (.09 - k * .02) + (.75 - k * .22) * facing * exp(-deep * (15. + k * 9.)) * (.35 + rock) + smoothstep(.5, .75, rock) * .18 * facing;
    b = (i == 2 ? .1 : .32) * facing * exp(-far * 1.4);
  }
  if (tower > 0. && q.y < (lamp.y + .03) * tower) {
    float h = q.y / lamp.y, w = .0125 + .0085 * (1. - h);
    if (abs(o.x) < w && h < .9) { l = (fract(h * 3.2) < .5 ? .95 : .4) * (.74 - .26 * o.x / w); b = 0.; }
    else if (h < .1 && abs(o.x) < .062 - h * .32) { l = .16 + .3 * noise(q * 190.); b = 0.; }
    else if (abs(o.x) < .017 && h >= .9 && h < .945) { l = .7; b = 0.; }
    else if (length(o) < .0165) { l = 1.; b = 1.; }
  }
  float mist = fbm(vec2(q.x * 2.4 - t * .035, q.y * 9. + 4.)) * exp(-q.y * 20.);
  return vec2(max(l, mist * .5), b);
}
vec2 sail(vec2 p, float turn){
  // The boat, in its own lengths: hull, mast, two sails, a lamp.
  p.x *= turn; vec2 v = vec2(-1.);
  if (p.y > -.02 && p.y < .2 && abs(p.x) < .46 + p.y * .7) v = vec2(.62, .1);
  if (p.y > .26 && p.x > .03 && p.x < (1.5 - p.y) * .46) v = vec2(.9 - p.x * .5, 0.);
  if (p.y > .32 && p.x < -.04 && p.x > -(1.25 - p.y) * .36) v = vec2(.66, 0.);
  if (length(p - vec2(-.44, .36)) < .11) v = vec2(1., 1.);
  return v;
}
vec2 picture(vec2 p){
  vec2 q = vec2((p.x - size.x * .5) / size.y, (hz - p.y) / size.y);
  vec2 v;
  if (q.y >= 0.) {
    v = land(q, 1.);
  } else {
    float d = -q.y, wide = d / .5;
    // Bands of water, fine at the far shore and broad close by.
    float near = d / (.12 + d), run = noise(vec2(q.x * 5., near * 46. - t * .55)), fine = noise(vec2(q.x * 11. + 5., near * 96. - t * .8)), rip = ripples(p, 2.6);
    run = mix(run, .62, still * .93);
    float push = ((run - .5) * (.004 + .04 * wide) + (fine - .5) * (.004 + .016 * wide)) * (1. - still) + rip * .02;
    v = land(vec2(q.x + push, d * 1.02 + rip * .01), 0.) * vec2(.62, 1.);
    // The letter shines in the water: whole at the far shore, foreshortened, and loosened into dots as it comes closer.
    vec2 m = vec2(p.x + push * size.y, hz - d * size.y * 1.42);
    float g = letter((m - letterAt.xy) / letterAt.z), deep = clamp((hz - m.y) / (hz - letterAt.y + letterAt.z), 0., 1.), soft = .035 + .2 * deep * deep * (1. - still), strip = mix(.7 + .3 * smoothstep(.2, .6, run), 1., still) * (1. - .42 * deep);
    float shine = smoothstep(soft, -soft * .8, g) * moon;
    v = mix(v, vec2(strip * (.72 + .2 * glow) + .3 * smoothstep(.72, .9, fine) * (1. - deep), 1.), shine);
    // A glow round it, as wide as the water is rough.
    float aura = exp(-max(g, 0.) * (5. - 2.4 * deep)) * (.1 + .16 * glow) * (.85 + .3 * run) * (1. - .6 * deep) * moon; if (aura > v.x) v = vec2(aura, 1.);
    float path = exp(-pow((p.x - letterAt.x) / size.y / (.12 + .3 * wide), 2.)) * smoothstep(.78 - .26 * glow, .88, run) * (.75 - .35 * wide) * (.35 + .75 * glow) * moon * (1. - still);
    if (path > v.x) v = vec2(path, .9);
    v.x += .022 + rip * .55; v.y = max(v.y, min(rip, .8));
  }
  for (int i = 0; i < 5; i++) {
    vec4 B = boats[i]; if (B.z < 4.) continue; vec2 o = (p - B.xy) / B.z; o.y = -o.y;
    if (abs(o.x) > 1.1 || abs(o.y) > 1.6) continue;
    vec2 w = sail(vec2(o.x + (o.y < 0. ? (noise(vec2(p.x * .02, p.y * .2 - t)) - .5) * .25 * (1. - still) : 0.), abs(o.y)), B.w);
    if (w.x > 0.) v = o.y > -.02 ? w : mix(v, w * vec2(.5, 1.), .8);
  }
  return v;
}`

const VERTEX = `#version 300 es
void main(){ gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1., 0, 1); }`
const POINT_V = `#version 300 es
in vec4 a; uniform vec2 size; uniform float cell; out vec2 v;
void main(){ gl_Position = vec4(a.x / size.x * 2. - 1., 1. - a.y / size.y * 2., 0, 1); gl_PointSize = max(1.6, a.z / cell); v = vec2(a.w, .2); }`
const POINT_F = `#version 300 es
precision highp float; in vec2 v; out vec4 color;
void main(){ float d = length(gl_PointCoord - .5) * 2.; float l = v.x * smoothstep(1.15, .35, d); color = vec4(l, v.y * l, 0, 1); }`
const DOTS = `#version 300 es
precision highp float; uniform sampler2D picture; uniform vec2 size; uniform float cell, dpr, show; uniform vec2 from; uniform vec3 low, mid, high; out vec4 color;
void main(){
  vec2 at = vec2(gl_FragCoord.x / dpr, size.y - gl_FragCoord.y / dpr);
  vec2 c = floor(at / cell); ivec2 n = textureSize(picture, 0); vec2 v = texelFetch(picture, ivec2(int(c.x), n.y - 1 - int(c.y)), 0).xy;
  // It opens from the letter outwards, dot by dot, and closes the same way.
  float open = smoothstep(0., .55, show * 1.75 - length(((c + .5) * cell - from) / size.y) * .9);
  float l = v.x * (show >= 1. ? 1. : open); if (l < .018) { color = vec4(0); return; }
  float r = cell * .5 * pow(l, .46), a = smoothstep(r + .5 / dpr, r - .5 / dpr, length(at - (c + .5) * cell)) * (.16 + .84 * pow(l, .8));
  vec3 tone = mix(mix(low, mid, smoothstep(.12, .6, v.y)), high, smoothstep(.72, 1., l) * smoothstep(.4, .9, v.y) * .8);
  color = vec4(tone * a, a);
}`

const rnd = (a: number, b: number) => a + Math.random() * (b - a)
type Speck = { x: number; y: number; vx: number; vy: number; r: number; l: number; life: number }
/** What the lake does for each mode; anything else is one boat on open water. */
const MOODS: Record<string, { boats?: number; still?: number; chart?: number; tower?: number }> = {
	goal: { tower: 1 },
	plan: { chart: 1 },
	vibe: { boats: 4 },
	precise: { still: 1 },
}

/** Compiling costs a tenth of a second, so the canvas and its programs are made once and used every time. */
function make() {
	const canvas = document.createElement('canvas')
	canvas.className = 'st-lake'
	canvas.setAttribute('aria-hidden', 'true')
	const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, powerPreference: 'low-power' })
	if (!gl) return
	const build = (vs: string, fs: string) => {
		const p = gl.createProgram()!
		for (const [type, source] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
			const s = gl.createShader(type)!
			gl.shaderSource(s, source)
			gl.compileShader(s)
			if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error('lake', gl.getShaderInfoLog(s))
			gl.attachShader(p, s)
		}
		gl.linkProgram(p)
		return { p, u: (n: string) => gl.getUniformLocation(p, n) }
	}
	const pic = build(VERTEX, COMMON + LAKE + END)
	const pts = build(POINT_V, POINT_F)
	const out = build(VERTEX, DOTS)
	const tex = gl.createTexture()
	const fbo = gl.createFramebuffer()
	const buffer = gl.createBuffer()
	const empty = gl.createVertexArray()
	const specksAt = gl.createVertexArray()
	gl.bindVertexArray(specksAt)
	gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
	const loc = gl.getAttribLocation(pts.p, 'a')
	gl.enableVertexAttribArray(loc)
	gl.vertexAttribPointer(loc, 4, gl.FLOAT, false, 0, 0)
	return { canvas, gl, pic, pts, out, tex, fbo, buffer, empty, specksAt }
}
let kept: ReturnType<typeof make>
let finish = () => {}

/** `mood` is the mode and what goes with it: an advisor is one more boat, a loop sends them round the moon's light, fast and slow set their pace.
 * `glow` is how bright the moon is, 0 to 1. The picture goes on for a moment after `stop`, while the view tilts away from the lake. */
export function lake(home: HTMLElement, mood: () => string[], glow: () => number) {
	// One that is still tilting away makes room.
	finish()
	if (!kept || kept.gl.isContextLost()) kept = make()
	if (!kept) return () => {}
	const { canvas, gl, pic, pts, out, tex, fbo, buffer, empty, specksAt } = kept
	document.querySelector('.world')!.before(canvas)

	let [W, H, cell, dpr, cols, rows] = [0, 0, 6, 1, 0, 0]
	const rings = new Float32Array(6 * 4)
	const boats = new Float32Array(5 * 4)
	const now = { still: 0, chart: 0, tower: 0, glow: 0.5, tilt: world.motion ? 1 : 0 }
	let left = false
	let slot = 0
	let t = rnd(20, 60)
	const specks: Speck[] = []
	const mouse = { x: -999, y: -999, vx: 0, vy: 0, seen: -99 }
	const ring = (x: number, y: number, force = 1) => rings.set([x, y, t, force], (slot++ % 6) * 4)
	const letter = () => ({ x: world.now.lx - canvas.offsetLeft, y: world.now.ly - canvas.offsetTop, s: world.now.ls })
	let hz = 0
	let orbit = 0
	let made = false
	let side = 0

	const ships = Array.from({ length: 5 }, (_, i) => ({ x: 0, y: 0, to: 0, side: -1, big: 0, i }))
	/** Where the stars of the plan stand, left and right of the letter, in heights of the window. */
	const stars = () => {
		const wide = Math.min(0.62, (W / H) * 0.43)
		return [[-0.98, 0.7], [-0.78, 0.86], [-0.62, 0.62], [-0.42, 0.79], [0.42, 0.62], [0.6, 0.83], [0.78, 0.66], [0.98, 0.84]].flatMap(([x, y]) => [x * wide, (y * hz) / H])
	}
	const step = (dt: number) => {
		const l = letter()
		hz = l.y + l.s * 1.18
		const [mode, ...also] = mood()
		const m = MOODS[mode] ?? {}
		const round = also.includes('loop')
		const many = (m.boats ?? 1) + +also.includes('advisor')
		const rush = also.includes('fast') ? 2.2 : also.includes('slow') ? 0.4 : 1
		const to = (k: 'still' | 'chart' | 'tower' | 'glow' | 'tilt', v: number, speed: number) => (now[k] += (v - now[k]) * (made && world.motion ? 1 - Math.exp(-dt * speed) : 1))
		to('still', m.still ?? 0, 1.8)
		// Lines are drawn at an even pace, so it can be followed.
		now.chart = !world.motion ? (m.chart ?? 0) : m.chart ? Math.min(1, now.chart + dt * 0.75) : Math.max(0, now.chart - dt * 3)
		if (now.tower < 0.02 && !m.tower) now.tower = 0
		to('tower', m.tower ?? 0, 3)
		to('glow', glow(), 3)
		if (made || !world.motion) to('tilt', left ? 1 : 0, left ? 4.2 : 3.4)
		orbit += dt * 0.5 * rush
		const guided = t - mouse.seen < 6 && mouse.y > hz - 30
		const deep = Math.min(H - hz, H * 0.44)
		ships.forEach(s => {
			if (!made) Object.assign(s, { x: W * 0.8 + s.i * 60, to: W * 0.72 })
			const [lead, k] = [ships[0], s.i]
			let far = 0.3
			let pace = 13
			if (round) {
				// Again and again round the light of the letter.
				const a = orbit - k * 0.5
				s.to = l.x + Math.cos(a) * Math.min(W * 0.3, 300)
				far = 0.42 + Math.sin(a) * 0.24
				pace = 130
			} else if (k) {
				s.to = lead.x - Math.sign(lead.side) * [0, 105, -95, 215, -190][k] * Math.min(1, W / 900) * (many === 2 ? 1.05 : 1)
				far = [0, 0.13, 0.5, 0.3, 0.16][k]
				pace = 90
			} else if (guided) (s.to = mouse.x, pace = 62)
			else if (Math.abs(s.to - s.x) < 6) s.to = rnd(side + (W - side) * 0.12, side + (W - side) * 0.88)
			const by = s.to - s.x
			if (k && !round) s.side += (lead.side - s.side) * Math.min(1, dt * 1.4)
			else if (Math.abs(by) > 8) s.side += (Math.sign(by) - s.side) * Math.min(1, dt * 1.6)
			const speed = Math.max(-1, Math.min(1, by / 90)) * pace * rush
			s.x += speed * dt
			if (Math.abs(speed) > 30 && k < 2 && s.big > 0.5 && Math.random() < dt * 2) ring(s.x - Math.sign(s.side) * 20, s.y + 4, 0.26)
			s.y += (hz + deep * far + Math.sin(t * 0.8 + k * 2) * 1.6 - s.y) * (made ? Math.min(1, dt * 2) : 1)
			const on = k < many ? 1 : 0
			s.big += (on - s.big) * (world.motion ? Math.min(1, dt * (1.2 + k * 0.5) * 1.6) : 1)
		})
		;[...ships].sort((a, b) => a.y - b.y).forEach((s, i) => {
			const turn = Math.abs(s.side) < 0.25 ? 0.25 * (s.side < 0 ? -1 : 1) : s.side
			boats.set([s.x, s.y + now.tilt * H * 0.75, Math.max(26, H * 0.04) * (0.72 + 0.75 * Math.max(0, (s.y - hz) / deep)) * s.big, 1 / turn], i * 4)
		})
		if (Math.random() < dt * 0.09) star(rnd(side + 60, W * 0.95), rnd(20, hz * 0.4))
	}
	const star = (x: number, y: number) => specks.push({ x, y, vx: x > W / 2 ? -620 : 620, vy: 210, r: 13, l: 1, life: 0.75 })

	const move = (dt: number) => {
		for (let i = specks.length - 1; i >= 0; i--) {
			const s = specks[i]
			s.life -= dt
			s.x += s.vx * dt
			s.y += s.vy * dt
			if (s.life <= 0) specks.splice(i, 1)
		}
	}

	const tone = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
	const rgb = (n: string) => { tone.fillStyle = getComputedStyle(document.documentElement).getPropertyValue(n); tone.fillRect(0, 0, 1, 1); return [...tone.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v / 255) as [number, number, number] }
	let colours = [rgb('--fg'), rgb('--accent'), rgb('--peak')]
	const looks = new MutationObserver(() => { colours = [rgb('--fg'), rgb('--accent'), rgb('--peak')]; if (!world.motion || (show === 1 && !frame)) setTimeout(render, 400) })
	looks.observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'data-light'] })

	const calm = new Float32Array(4)
	const fit = () => {
		const at = home.getBoundingClientRect()
		// The whole width of the window; `side` is what the session list takes of it.
		const r = { x: 0, y: at.y, width: at.right, height: at.height }
		side = at.x
		dpr = Math.min(devicePixelRatio || 1, 2)
		if (!r.width || left) return
		const again = Math.abs(r.width - W) > 2 || Math.abs(r.height - H) > 60
		;[W, H] = [r.width, r.height]
		cell = W < 600 ? 5 : 6
		Object.assign(canvas.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${W}px`, height: `${H}px` })
		Object.assign(canvas, { width: Math.round(W * dpr), height: Math.round(H * dpr) })
		;[cols, rows] = [Math.ceil(W / cell), Math.ceil(H / cell)]
		gl.bindTexture(gl.TEXTURE_2D, tex)
		gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, cols, rows, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST)
		gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST)
		gl.bindFramebuffer(gl.FRAMEBUFFER, fbo)
		gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0)
		if (again) made = false
		if (!world.motion || (show === 1 && !frame)) setTimeout(render, 60)
	}
	let show = world.motion ? 0 : 1
	let last = 0
	let frame = 0
	const render = () => {
		if (!W || gl.isContextLost()) return
		if (!made) (step(0), made = true)
		const l = letter()
		const size = [cols * cell, rows * cell] as const
		const r = home.querySelector('.st-desk')?.getBoundingClientRect()
		if (r) calm.set([r.x - canvas.offsetLeft, r.y - canvas.offsetTop, r.width, r.height])
		gl.bindFramebuffer(gl.FRAMEBUFFER, fbo)
		gl.viewport(0, 0, cols, rows)
		gl.disable(gl.BLEND)
		gl.bindVertexArray(empty)
		gl.useProgram(pic.p)
		gl.uniform2f(pic.u('size'), ...size)
		gl.uniform1f(pic.u('side'), side)
		gl.uniform1f(pic.u('cell'), cell)
		gl.uniform1f(pic.u('t'), t)
		gl.uniform1f(pic.u('hz'), hz + now.tilt * H * 0.75)
		gl.uniform3f(pic.u('letterAt'), l.x, l.y + now.tilt * H * 0.75, l.s)
		gl.uniform1f(pic.u('moon'), Math.max(0, 1 - now.tilt * 1.4))
		gl.uniform2fv(pic.u('joined'), stars())
		for (const k of ['still', 'chart', 'tower', 'glow'] as const) gl.uniform1f(pic.u(k), now[k])
		gl.uniform4fv(pic.u('rings'), rings)
		gl.uniform4fv(pic.u('boats'), boats)
		gl.uniform4fv(pic.u('calm'), calm)
		gl.drawArrays(gl.TRIANGLES, 0, 3)
		if (specks.length) {
			gl.enable(gl.BLEND)
			gl.blendEquation(gl.MAX)
			gl.useProgram(pts.p)
			gl.uniform2f(pts.u('size'), ...size)
			gl.uniform1f(pts.u('cell'), cell)
			gl.bindVertexArray(specksAt)
			gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
			gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(specks.flatMap(s => [s.x, s.y, s.r, s.l * Math.min(1, s.life)])), gl.DYNAMIC_DRAW)
			gl.drawArrays(gl.POINTS, 0, specks.length)
			gl.disable(gl.BLEND)
		}
		gl.bindFramebuffer(gl.FRAMEBUFFER, null)
		gl.viewport(0, 0, canvas.width, canvas.height)
		gl.bindVertexArray(empty)
		gl.useProgram(out.p)
		gl.bindTexture(gl.TEXTURE_2D, tex)
		gl.uniform2f(out.u('size'), canvas.width / dpr, canvas.height / dpr)
		gl.uniform1f(out.u('cell'), cell)
		gl.uniform1f(out.u('dpr'), dpr)
		gl.uniform1f(out.u('show'), show)
		gl.uniform2f(out.u('from'), l.x, l.y)
		;(['low', 'mid', 'high'] as const).forEach((n, i) => gl.uniform3f(out.u(n), ...colours[i]))
		gl.drawArrays(gl.TRIANGLES, 0, 3)
	}
	const seen = new ResizeObserver(fit)
	seen.observe(home)
	addEventListener('resize', fit)
	fit()

	let rest = 0
	const loop = (now: number) => {
		frame = 0
		// Behind another window the finished picture stands still; one that tilts away goes on to its end.
		if (behind() && made && show === 1 && !left) return
		// Sixty a second while something happens on it, half of that while it only drifts. The wait is a timer:
		// asking for every frame of a fast screen kept the whole window drawing.
		const hurry = show < 1 || left || t - mouse.seen < 1.5 || !made
		rest = window.setTimeout(go, Math.max(0, (hurry ? 15 : 31) - 8))
		if (!world.motion || now < world.hold) return
		const dt = Math.min(0.06, (now - last) / 1000)
		last = now
		t += dt
		show = left ? Math.max(0, show - dt * 1.25) : Math.min(1, show + dt * 1.1)
		if (left && !show) return end()
		step(dt)
		made = true
		move(dt)
		mouse.vx *= 0.86
		mouse.vy *= 0.86
		render()
	}
	const go = () => (clearTimeout(rest), (frame ||= requestAnimationFrame(loop)))
	addEventListener('focus', go)
	go()

	const at = (e: PointerEvent) => [e.clientX - canvas.offsetLeft, e.clientY - canvas.offsetTop] as const
	let was = 0
	const pointer = (e: PointerEvent) => {
		const [x, y] = at(e)
		const dt = Math.max(8, e.timeStamp - was) / 1000
		if (dt < 0.2) (mouse.vx += ((x - mouse.x) / dt - mouse.vx) * 0.4, mouse.vy += ((y - mouse.y) / dt - mouse.vy) * 0.4)
		was = e.timeStamp
		if (y > hz && Math.hypot(x - mouse.x, y - mouse.y) > 3 && Math.random() < 0.09) ring(x, y, 0.35)
		Object.assign(mouse, { x, y, seen: t })
	}
	const press = (e: PointerEvent) => {
		if ((e.target as Element).closest('button, textarea, .st-box, .st-moons')) return
		const [x, y] = at(e)
		if (y > hz) ring(x, y)
		else star(x, y)
	}
	home.addEventListener('pointermove', pointer)
	home.addEventListener('pointerdown', press)
	const end = () => {
		clearTimeout(rest)
		cancelAnimationFrame(frame)
		removeEventListener('focus', go)
		canvas.remove()
		canvas.width = canvas.height = 1 // gives the memory back
		finish = () => {}
	}
	finish = end
	/** `away`: a session starts, so the view tilts up from the lake first. */
	return (away: boolean) => {
		seen.disconnect()
		looks.disconnect()
		removeEventListener('resize', fit)
		if (away && world.motion) ((left = true), go())
		else end()
	}
}
