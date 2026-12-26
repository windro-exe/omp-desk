// The ground everything stands on: a grid of dots, each as big as what happens under it. Elements register
// themselves with `ground`; dots gather round them or stay out of their way, and turn into characters where the pointer has been.
import { createEffect, onCleanup } from 'solid-js'

const VERTEX = `#version 300 es
void main(){ gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1., 0, 1); }`

const MAX = 18
const TRAIL = 14
const FRAGMENT = `#version 300 es
precision highp float;
uniform vec2 size; uniform float dpr, wave, strength, light, land, empty;
uniform vec4 letterAt; uniform vec3 trail[${TRAIL}]; uniform int trailed; uniform vec4 rings[6];
uniform vec4 box[${MAX}]; uniform vec4 trait[${MAX}]; uniform int count;
uniform vec3 low, mid, high; uniform sampler2D glyphs;
out vec4 color;

float hash(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float line(vec2 p, vec2 a, vec2 b, float ra, float rb){
  vec2 q = p - a, d = b - a; float h = clamp(dot(q, d) / dot(d, d), 0., 1.);
  return length(q - d * h) - mix(ra, rb, h);
}
float join(float a, float b, float k){ float h = max(k - abs(a - b), 0.) / k; return min(a, b) - h * h * k * .25; }
float letter(vec2 p){
  float bar = join(line(p, vec2(-.62, -.6), vec2(.92, -.6), .13, .13), line(p, vec2(-.95, -.3), vec2(-.62, -.6), .035, .13), .1);
  float left = join(line(p, vec2(-.3, -.55), vec2(-.36, .2), .115, .13), line(p, vec2(-.36, .2), vec2(-.6, .76), .13, .15), .2);
  float right = join(line(p, vec2(.36, -.55), vec2(.32, .42), .115, .13), line(p, vec2(.32, .42), vec2(.52, .76), .13, .13), .22);
  right = join(right, line(p, vec2(.52, .76), vec2(.86, .52), .12, .03), .16);
  return join(bar, min(left, right), .07);
}
float slab(vec2 p, vec4 b, float r){ vec2 q = abs(p - b.xy - b.zw * .5) - b.zw * .5 + r; return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - r; }

const float CELL = 8.;
void main(){
  vec2 at = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / dpr, cell = floor(at / CELL), p = (cell + .5) * CELL, in_ = at - p;
  float dot_ = 0., quiet = 1., bright = 0.;

  for (int i = 0; i < count; i++) {
    vec4 t = trait[i];
    float d = slab(p, box[i], t.x), out_ = max(d, 0.);
    dot_ = max(dot_, min(t.y, 1.) * land * .3 * exp(-out_ / 11.));
    bright = max(bright, exp(-out_ / 40.) * min(t.y * 2., 1.));
    quiet *= mix(1., smoothstep(0., 7., d), t.z);
  }

  float mark = 0.;
  if (letterAt.w > .001) {
    vec2 q = (p - letterAt.xy) / letterAt.z; float d = letter(q);
    mark = letterAt.w * smoothstep(.03, -.03, d);
    // Light passes over the letter from corner to corner; around it the dots die away.
    float sweep = .5 + .5 * sin(q.x * 1.7 + q.y * 2.3 - wave * 1.1);
    // "empty" is how much of it is still to come (the installer fills it); its surface swells a little.
    float full = smoothstep(.07, -.07, mix(-1.1, 1.1, empty) - q.y + .035 * sin(q.x * 5. + wave * 2.) * step(.001, empty));
    dot_ = max(dot_, mark * (.5 + .5 * sweep) * mix(.27, 1., full)); dot_ = max(dot_, letterAt.w * .3 * exp(-max(d, 0.) * 8.) * mix(.35, 1., full));
    bright = max(bright, mark * (.6 + .6 * sweep) * full); bright = max(bright, letterAt.w * exp(-max(d, 0.) * 3.) * .8 * full);
  }

  // The pointer writes: a thin run of characters behind it, which fall back into dots one by one.
  float turned = 0.;
  for (int i = 0; i + 1 < trailed; i++) {
    vec2 a = trail[i].xy, along = trail[i + 1].xy - a;
    float h = clamp(dot(p - a, along) / max(dot(along, along), 1.), 0., 1.), life = mix(trail[i].z, trail[i + 1].z, h);
    float on = step(length(p - a - along * h), 5. + 9. * life) * step(hash(cell + 7.), life * 1.5) * land;
    turned = max(turned, on); dot_ = max(dot_, on * (.35 + .5 * life)); bright = max(bright, on * life * 1.15);
  }
  for (int i = 0; i < 6; i++) {
    float t = wave - rings[i].z; if (rings[i].w <= 0. || t < 0. || t > 1.6) continue;
    // It runs along the grid, corner first, and breaks up on the way.
    vec2 q = abs(p - rings[i].xy); float g = (q.x + q.y - t * 700.) / 44.;
    float a = exp(-g * g) * min(rings[i].w, 1.2) * (1. - t / 1.6) * step(hash(cell + rings[i].z), 1.05 - t * .8) * land;
    dot_ = max(dot_, a * .5); turned += a * 1.4; bright = max(bright, a);
  }

  dot_ = clamp(dot_ * mix(quiet, 1., mark), 0., 1.);
  if (dot_ < .02) { color = vec4(0); return; }
  // A dot that has been turned shows a character instead, the heavier the more happens there.
  float turn = smoothstep(.3, .8, turned), r = CELL * .47 * sqrt(dot_);
  float round_ = smoothstep(r + .6 / dpr, r - .6 / dpr, length(in_));
  float pick_ = floor(clamp(dot_ * 1.15 + (hash(cell + floor(wave * 5.)) - .5) * .4, 0., .999) * 12.);
  vec2 g = in_ / (CELL * 1.25) + .5;
  float sign_ = textureLod(glyphs, vec2((pick_ + clamp(g.x, 0., 1.)) / 12., g.y), 0.).a;
  vec3 tone = mix(mix(low, mid, clamp(bright, 0., 1.)), high, smoothstep(.85, 1.2, bright) * .85);
  float a = mix(round_ * (.22 + .78 * dot_), sign_ * (.45 + .55 * dot_), turn) * strength * mix(1., .9, light);
  a = clamp(a, 0., 1.);
  color = vec4(tone * a, a);
}`

export type Ground = { lift?: number; quiet?: number; radius?: number }
type Patch = { el: HTMLElement; want: () => Ground; now: [number, number]; gone?: boolean }
const patches = new Set<Patch>()
const rings: number[][] = []
let slot = 0
let awakeUntil = 0
let frame = 0
let resting = 0
let draw: ((t: number) => void) | undefined

/** Keeps the map drawing for a while; it stands still, and costs nothing, once nothing moves. */
export function wake(ms = 1200) {
	awakeUntil = Math.max(awakeUntil, performance.now() + ms)
	if (frame || !draw) return
	clearTimeout(resting)
	frame = requestAnimationFrame(draw)
}

/** Dots gather round an element (`lift`) or stay out of it (`quiet`).
    Only the home screen has ground: anywhere else dots would run under what you read. */
export function ground(el: HTMLElement, want: () => Ground) {
	const p: Patch = { el, want, now: [0, 0] }
	patches.add(p)
	wake(1600)
	onCleanup(() => {
		p.gone = true
		patches.delete(p)
		wake(900)
	})
}

/** On a PC, another window is in front of this one: what moves only for its looks stands still. */
export const behind = () => !document.hasFocus() && matchMedia('(hover: hover)').matches

/** Milliseconds between frames while only the ground drifts; longer behind another window. */
const slow = () => (document.hasFocus() ? 40 : 66)
const beats = new Set<(seconds: number) => void>()
/** Everything that goes on moving by itself does so in the map's own frame: one paint for all of it, at a
    slow rate while nobody touches anything. A CSS loop per island cost most of a processor core. */
export function beat(on: () => unknown, f: (seconds: number) => void, rest?: () => void) {
	createEffect(() => {
		if (!on()) return
		beats.add(f)
		wake(50)
		onCleanup(() => (beats.delete(f), rest?.()))
	})
}

export function ripple(x: number, y: number, force = 1) {
	if (!world.want.land) return
	rings[slot++ % 6] = [x, y, world.wave, force]
	wake(2200)
}
export const rippleFrom = (el: Element, force = 1) => {
	const r = el.getBoundingClientRect()
	ripple(r.x + r.width / 2, r.y + r.height / 2, force)
}

/** What the map should be; it eases towards this. */
export const world = {
	wave: 0,
	alive: 0,
	motion: true,
	want: { strength: 1, land: 1, letter: 0, lx: 0, ly: 0, ls: 100 },
	now: { strength: 0, land: 0, letter: 0, lx: 0, ly: 0, ls: 100 },
	settled: false,
	/** Until then (as performance.now) the start screen's letter and lake wait for what is on its way to them. */
	hold: 0,
	letterEl: undefined as HTMLElement | undefined,
	fps: 0,
}

const toRgb = (c: string) => {
	const x = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
	x.fillStyle = c
	x.fillRect(0, 0, 1, 1)
	return [...x.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v / 255)
}

export function startWorld(canvas: HTMLCanvasElement) {
	const gl = canvas.getContext('webgl2', { alpha: true, antialias: false, powerPreference: 'low-power' })
	if (!gl) return () => {}
	const program = gl.createProgram()!
	for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const s = gl.createShader(type)!
		gl.shaderSource(s, source)
		gl.compileShader(s)
		if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s))
		gl.attachShader(program, s)
	}
	gl.linkProgram(program)
	gl.useProgram(program)
	const at = new Map<string, WebGLUniformLocation | null>()
	const u = (n: string) => at.get(n) ?? (at.set(n, gl.getUniformLocation(program, n)), at.get(n)!)

	// The characters dots turn into, light to heavy.
	const sheet = Object.assign(document.createElement('canvas'), { width: 12 * 40, height: 40 })
	const ink = sheet.getContext('2d')!
	Object.assign(ink, { font: '600 40px ui-monospace, Consolas, monospace', textAlign: 'center', textBaseline: 'middle', fillStyle: '#fff' })
	;[...'.:-=+*/<{%#π'].forEach((c, i) => ink.fillText(c, i * 40 + 20, 22))
	gl.bindTexture(gl.TEXTURE_2D, gl.createTexture())
	gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, sheet)
	gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)

	const colours = { low: [0, 0, 0], mid: [0, 0, 0], high: [0, 0, 0], light: 0 }
	const recolour = () => {
		const css = getComputedStyle(document.documentElement)
		const pick = (n: string) => toRgb(css.getPropertyValue(n))
		Object.assign(colours, { low: pick('--fg'), mid: pick('--accent'), high: pick('--peak'), light: css.colorScheme === 'light' ? 1 : 0 })
		wake(400)
	}
	const pointer = { x: -999, y: -999, tx: -999, ty: -999 }
	const trail: [number, number, number][] = []
	const LIFE = 0.85
	let moved = 0
	const move = (e: PointerEvent) => {
		if (e.pointerType === 'touch') return
		// After a rest the writing starts where the pointer is now.
		if (!trail.length && e.timeStamp - moved > 300) Object.assign(pointer, { x: e.clientX, y: e.clientY })
		moved = e.timeStamp
		Object.assign(pointer, { tx: e.clientX, ty: e.clientY })
		wake(1100)
	}

	let dpr = 1
	const size = () => {
		dpr = Math.min(devicePixelRatio || 1, 1.5)
		// An empty surface as large as the window still costs memory and is laid over everything.
		canvas.width = blank ? 1 : innerWidth * dpr
		canvas.height = blank ? 1 : innerHeight * dpr
		gl.viewport(0, 0, canvas.width, canvas.height)
	}
	const fit = () => (size(), wake(400))
	const boxes = new Float32Array(MAX * 4)
	const traits = new Float32Array(MAX * 4)
	const ringData = new Float32Array(24)
	const trailData = new Float32Array(TRAIL * 3)
	let last = 0
	let count = 0
	let since = 0
	let blank = false
	let dt = 0
	const ease = (a: number, b: number, rate: number) => (world.motion ? a + (b - a) * (1 - Math.exp(-dt * rate)) : b)

	draw = t => {
		frame = 0
		if (document.hidden) return
		const awake = t < awakeUntil || (world.motion && (world.alive > 0 || beats.size > 0))
		// Nobody is touching anything and only the ground drifts: a slow rate looks the same.
		// Without ground on screen there is nothing to hurry for.
		const hurry = () => performance.now() < awakeUntil && performance.now() > world.hold && !(blank && !world.want.land && !world.want.letter)
		if (t - last < (hurry() ? 7 : slow() - 14)) return void (frame = requestAnimationFrame(draw!))
		if (world.motion) for (const f of beats) f(t / 1000)
		dt = Math.min((t - last) / 1000, 0.05)
		last = t
		count++
		if (t - since > 1000) ((world.fps = count), (count = 0), (since = t))
		const calm = !world.motion
		if (!calm) world.wave += dt
		const { want, now } = world
		if (world.letterEl?.isConnected) {
			const r = world.letterEl.getBoundingClientRect()
			Object.assign(want, { lx: r.x + r.width / 2, ly: r.y + r.height / 2, ls: r.height / 2 })
			if (now.letter < 0.01 || !world.settled) Object.assign(now, { lx: want.lx, ly: want.ly, ls: want.ls })
		}
		world.settled = true
		for (const k of ['strength', 'land', 'letter'] as const) now[k] = ease(now[k], k === 'letter' && performance.now() < world.hold ? 0 : want[k], k === 'letter' ? 4 : 3.2)
		for (const k of ['lx', 'ly', 'ls'] as const) now[k] = ease(now[k], want[k], 14)
		pointer.x = ease(pointer.x, pointer.tx, 22)
		pointer.y = ease(pointer.y, pointer.ty, 22)
		while (trail.length && world.wave - trail.at(-1)![2] > LIFE) trail.pop()
		if (!calm && (!trail[0] || Math.hypot(pointer.x - trail[0][0], pointer.y - trail[0][1]) > 10) && Math.hypot(pointer.x - pointer.tx, pointer.y - pointer.ty) > 0.5) (trail.unshift([pointer.x, pointer.y, world.wave]), (trail.length = Math.min(trail.length, TRAIL)))

		const bare = now.land < 0.005 && now.letter < 0.005
		if (bare !== blank) ((blank = bare), size())
		if (!blank && (t < awakeUntil || !behind())) paint(now)
		if (hurry()) frame = requestAnimationFrame(draw!)
		else if (awake) resting = window.setTimeout(() => (frame = requestAnimationFrame(draw!)), slow() - 8)
	}
	const paint = (now: typeof world.now) => {
		let n = 0
		for (const p of patches) {
			if (n === MAX) break
			const r = p.el.getBoundingClientRect()
			if (!r.width || r.bottom < -200 || r.top > innerHeight + 200 || r.right < -200 || r.left > innerWidth + 200) continue
			const g = p.want()
			p.now = [ease(p.now[0], g.lift ?? 0, 6), ease(p.now[1], g.quiet ?? 1, 8)]
			boxes.set([r.x, r.y, r.width, r.height], n * 4)
			traits.set([g.radius ?? 14, p.now[0], p.now[1], 0], n * 4)
			n++
		}
		ringData.fill(0)
		rings.forEach((r, i) => ringData.set(r, i * 4))
		gl.uniform2f(u('size'), canvas.width, canvas.height)
		gl.uniform1f(u('dpr'), dpr)
		gl.uniform1f(u('wave'), world.wave)
		gl.uniform1f(u('strength'), now.strength)
		gl.uniform1f(u('land'), now.land)
		gl.uniform1f(u('light'), colours.light)
		gl.uniform4f(u('letterAt'), now.lx, now.ly, now.ls, now.letter)
		trail.forEach(([x, y, at], i) => trailData.set([x, y, Math.max(0, 1 - (world.wave - at) / LIFE)], i * 3))
		gl.uniform3fv(u('trail'), trailData)
		gl.uniform1i(u('trailed'), trail.length)
		gl.uniform4fv(u('rings'), ringData)
		gl.uniform4fv(u('box'), boxes)
		gl.uniform4fv(u('trait'), traits)
		gl.uniform1i(u('count'), n)
		for (const k of ['low', 'mid', 'high'] as const) gl.uniform3fv(u(k), colours[k])
		gl.drawArrays(gl.TRIANGLES, 0, 3)
	}
	const show = () => {
		document.documentElement.toggleAttribute('data-behind', behind())
		if (!document.hidden) wake(600)
	}
	show()
	addEventListener('focus', show)
	addEventListener('blur', show)
	fit()
	recolour()
	addEventListener('resize', fit)
	addEventListener('pointermove', move, { passive: true })
	addEventListener('scroll', () => wake(300), { capture: true, passive: true })
	document.addEventListener('visibilitychange', show)
	return recolour
}
