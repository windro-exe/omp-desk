// From a conversation to the start screen: each line of text shoots up and stays in the sky as a star.
import { EASE } from './motion'
import { wake, world } from './world'

/** Seconds: the lake opens, the words and buttons come up, and the last star has faded. */
const [LAKE, DESK, END] = [0.75, 0.8, 3]
const SWEEP = 0.46
/** Size of a dot's cell while it is still part of a word. */
const FINE = 2.5
/** How much height counts as one line of text. */
const LINE = 24

const VERTEX = `#version 300 es
in vec4 from; in vec4 tint; in vec4 to; uniform vec2 size; uniform float T, dpr; uniform vec3 accent, peak; out vec4 v; out vec2 shape;
float out3(float x){ x = 1. - clamp(x, 0., 1.); return 1. - x * x * x; }
float both(float x){ x = clamp(x, 0., 1.); return x * x * x * (x * (x * 6. - 15.) + 10.); }
void main(){
  float seed = tint.a, t = T - from.w, r = from.z, a = step(0., t); vec2 p = from.xy; vec3 c = tint.rgb;
  // A line of text draws together, shoots up one dot after the other, and stays in the sky as one star.
  float pull = both(t / .34), s = t - .24 - to.w * .2, e = out3(s / .8); vec2 start = vec2(mix(p.x, to.z, pull * .9), mix(p.y, (floor(p.y / ${LINE}.) + .5) * ${LINE}., pull));
  vec2 bend = vec2(to.x, start.y); p = s > 0. ? mix(mix(start, bend, e), mix(bend, to.xy, e), e) : start;
  float there = smoothstep(.93, 1., e); c = mix(c, mix(accent, peak, there), min(1., max(0., s) * 5.));
  r = mix(mix(r, 1.25, pull), to.w < .012 ? 2.4 : 0., there); a *= (1. - smoothstep(2., 2.9, T)) * mix(1., .75, pull);
  a = clamp(a, 0., 1.); if (a <= 0. || r <= 0.) { gl_Position = vec4(9); gl_PointSize = 1.; return; }
  gl_Position = vec4(p / size * vec2(2, -2) + vec2(-1, 1), 0, 1); float rays = to.w < .012 ? there * (8. + 5. * sin(T * 6. + to.x)) : 0.; gl_PointSize = (r + 1. + rays) * 2. * dpr; v = vec4(c, a); shape = vec2(r, rays);
}`
const FRAGMENT = `#version 300 es
precision highp float; in vec4 v; in vec2 shape; uniform float dpr; out vec4 color;
void main(){
  float r = shape.x; vec2 q = abs(gl_PointCoord - .5) * 2. * (r + 1. + shape.y); float a = smoothstep(r + .5 / dpr, r - .5 / dpr, length(q));
  // Four thin rays that end in a point.
  if (shape.y > 1.) { vec2 l = clamp(1. - q / (r + shape.y), 0., 1.), k = l * smoothstep(1.3 * l + .3, vec2(0), q.yx); a = max(a, max(k.x, k.y) * .85); }
  a *= v.a; color = vec4(v.rgb * a, a);
}`

type Word = { text: string; x: number; y: number; w: number; font: string; colour: string }
/** Every word that can be seen, where it stands. */
function wordsOf(chats: Element) {
	const words: Word[] = []
	for (const area of chats.querySelectorAll('.chat-name, .transcript')) {
		const clip = area.getBoundingClientRect()
		const seen = (r: DOMRect) => r.width && r.bottom > clip.top && r.top < clip.bottom && r.right > clip.left && r.left < clip.right
		const walk = document.createTreeWalker(area, NodeFilter.SHOW_TEXT)
		const range = document.createRange()
		for (let n = walk.nextNode() as Text | null; n && words.length < 1600; n = walk.nextNode() as Text | null) {
			if (!n.data.trim()) continue
			range.selectNodeContents(n)
			if (!seen(range.getBoundingClientRect())) continue
			const css = getComputedStyle(n.parentElement!)
			for (const m of n.data.matchAll(/\S+/g)) {
				range.setStart(n, m.index)
				range.setEnd(n, m.index + m[0].length)
				const r = range.getClientRects()[0]
				if (r && seen(r)) words.push({ text: m[0], x: r.x, y: r.y + r.height / 2, w: r.width, font: `${css.fontWeight} ${css.fontSize} ${css.fontFamily}`, colour: css.color })
			}
		}
	}
	return words
}

/** The words, printed small: each pixel is one dot, as heavy as the ink under it. */
function dotsOf(words: Word[]) {
	const [w, h] = [Math.ceil(innerWidth / FINE), Math.ceil(innerHeight / FINE)]
	const ink = Object.assign(document.createElement('canvas'), { width: w, height: h }).getContext('2d', { willReadFrequently: true })!
	ink.scale(1 / FINE, 1 / FINE)
	ink.textBaseline = 'middle'
	for (const { text, x, y, w, font, colour } of words) (Object.assign(ink, { font, fillStyle: colour }), ink.fillText(text, x, y, w))
	const { data } = ink.getImageData(0, 0, w, h)
	const dots: { x: number; y: number; r: number; c: number[] }[] = []
	for (let i = 0; i < w * h; i++) {
		const k = data[i * 4 + 3] / 255
		if (k > 0.14) dots.push({ x: ((i % w) + 0.5) * FINE, y: (Math.floor(i / w) + 0.5) * FINE, r: FINE * 0.56 * Math.sqrt(Math.min(1, k * 1.25)), c: [data[i * 4] / 255, data[i * 4 + 1] / 255, data[i * 4 + 2] / 255] })
	}
	// shortcut: beyond 16000 dots only every other one flies; raise it if big screens look thin.
	const every = Math.ceil(dots.length / 16000)
	return every > 1 ? dots.filter((_, i) => i % every === 0) : dots
}

function make() {
	const canvas = document.createElement('canvas')
	canvas.className = 'crossing-dots'
	canvas.ariaHidden = 'true'
	const gl = canvas.getContext('webgl2', { alpha: true, antialias: false })
	if (!gl) return
	const p = gl.createProgram()!
	for (const [type, source] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]] as const) {
		const s = gl.createShader(type)!
		gl.shaderSource(s, source)
		gl.compileShader(s)
		gl.attachShader(p, s)
	}
	;['from', 'tint', 'to'].forEach((n, i) => gl.bindAttribLocation(p, i, n))
	gl.linkProgram(p)
	return { canvas, gl, p }
}
let kept: ReturnType<typeof make>
/** Compiling takes a tenth of a second: call this in a quiet moment, before it is needed. */
export function warm() {
	if (!world.motion || kept || !(kept = make())) return
	const { gl, p } = kept
	// It compiles by itself; the first dot drawn would wait for that, so an unseen one is drawn once it is done.
	setTimeout(() => (gl.useProgram(p), gl.drawArrays(gl.POINTS, 0, 1)), 1200)
}

let stop = () => {}
/** Call it just before the start screen is opened: it looks at the conversation now and takes over in the next frame. */
export function cross(e?: MouseEvent) {
	const chats = document.querySelector<HTMLElement>('.stage > .chats')
	if (!chats || !world.motion) return
	stop()
	if (!kept || kept.gl.isContextLost()) kept = make()
	if (!kept) return
	const { canvas, gl, p } = kept
	const [x, y] = e?.clientX ? [e.clientX, e.clientY] : [innerWidth / 2, innerHeight]
	const began = performance.now()
	const dots = dotsOf(wordsOf(chats))
	const at = chats.getBoundingClientRect()
	const box = chats.querySelector('.composer')?.getBoundingClientRect()
	const scrolls = [...chats.querySelectorAll<HTMLElement>('.transcript')].map(el => [el, el.scrollTop] as const)
	world.hold = began + LAKE * 1000

	requestAnimationFrame(() => {
		const home = document.querySelector('.home')
		const peak = home?.querySelector('.peak-spot')?.getBoundingClientRect()
		if (!home || !peak || chats.isConnected) return void (world.hold = 0)

		// The conversation itself stays for as long as the dots need to take it over, from the press outwards.
		Object.assign(chats.style, { position: 'fixed', left: `${at.x}px`, top: `${at.y}px`, width: `${at.width}px`, height: `${at.height}px`, animation: 'none', pointerEvents: 'none' })
		chats.inert = true
		chats.ariaHidden = 'true'
		chats.classList.add('crossing')
		// A disc of plain ground grows over it. It only gets scaled, so nothing is painted again.
		const cover = document.createElement('div')
		cover.className = 'crossing-cover'
		Object.assign(cover.style, { left: `${at.x}px`, top: `${at.y}px`, width: `${at.width}px`, height: `${at.height}px` })
		const disc = cover.appendChild(document.createElement('i'))
		Object.assign(disc.style, { left: `${x - at.x}px`, top: `${y - at.y}px` })
		document.querySelector('.world')!.after(chats, cover, canvas)
		for (const [el, top] of scrolls) el.scrollTop = top

		const far = Math.hypot(Math.max(x - at.x, at.right - x), Math.max(y - at.y, at.bottom - y))
		const wipe = disc.animate([{ transform: 'scale(0)' }, { transform: `scale(${(far + 40) / 100})` }], { duration: SWEEP * 1000, fill: 'forwards', easing: 'linear' })
		wipe.onfinish = () => (chats.remove(), cover.remove())

		const [cx, cy, s] = [peak.x + peak.width / 2, peak.y + peak.height / 2, peak.height / 2]
		// One star for each line of text, anywhere in the sky but on the letter or close to another star.
		const lines = new Map<number, { min: number; max: number; x: number; y: number }>()
		const place = () => ({ x: at.x + 20 + Math.random() * (at.width - 40), y: 56 + Math.random() * (cy + s * 0.7 - 56) })
		const free = (p: { x: number; y: number }) => (Math.abs(p.x - cx) > s * 1.15 || Math.abs(p.y - cy) > s * 0.95) && [...lines.values()].every(l => Math.hypot(l.x - p.x, l.y - p.y) > 34)
		for (const d of dots) {
			const n = Math.floor(d.y / LINE)
			const l = lines.get(n)
			if (l) { l.min = Math.min(l.min, d.x); l.max = Math.max(l.max, d.x); continue }
			let p = place()
			for (let i = 0; i < 40 && !free(p); i++) p = place()
			lines.set(n, { min: d.x, max: d.x, ...p })
		}
		const data = new Float32Array(dots.length * 12)
		dots.forEach((d, i) => {
			const seed = Math.random()
			const wave = (Math.hypot(d.x - x, d.y - y) / (far + 40)) * SWEEP
			const l = lines.get(Math.floor(d.y / LINE))!
			data.set([d.x, d.y, d.r, wave + seed * 0.05, ...d.c, seed, l.x, l.y, (l.min + l.max) / 2, (d.x - l.min) / Math.max(1, l.max - l.min)], i * 12)
		})

		gl.useProgram(p)
		const buffer = gl.createBuffer()
		gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
		gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW)
		for (const i of [0, 1, 2]) (gl.enableVertexAttribArray(i), gl.vertexAttribPointer(i, 4, gl.FLOAT, false, 48, i * 16))
		const u = (n: string) => gl.getUniformLocation(p, n)
		const dpr = Math.min(devicePixelRatio || 1, 2)
		Object.assign(canvas, { width: innerWidth * dpr, height: innerHeight * dpr })
		gl.viewport(0, 0, canvas.width, canvas.height)
		gl.enable(gl.BLEND)
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
		const tone = document.createElement('canvas').getContext('2d', { willReadFrequently: true })!
		const rgb = (n: string) => { tone.fillStyle = getComputedStyle(document.documentElement).getPropertyValue(n); tone.fillRect(0, 0, 1, 1); return [...tone.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v / 255) as [number, number, number] }
		gl.uniform2f(u('size'), innerWidth, innerHeight)
		gl.uniform1f(u('dpr'), dpr)
		gl.uniform3f(u('accent'), ...rgb('--accent'))
		gl.uniform3f(u('peak'), ...rgb('--peak'))
		const time = u('T')

		// The box travels; the words draw themselves later; the buttons are printed dot by dot.
		const later = DESK * 1000
		const desk = home.querySelector('.st-box')
		const r = desk?.getBoundingClientRect()
		if (desk && r && box) desk.animate([{ transform: `translate(${box.x + box.width / 2 - r.x - r.width / 2}px, ${box.y + box.height / 2 - r.y - r.height / 2}px) scaleX(${box.width / r.width})` }, { transform: 'none' }], { duration: 900, easing: EASE.firm, fill: 'backwards' })
		for (const a of home.querySelector('.st-title')?.getAnimations({ subtree: true }) ?? []) a.currentTime = -later
		const printed = [...home.querySelectorAll<HTMLElement>('.st-modes, .st-line')]
		printed.forEach((el, i) => { el.classList.add('printing'); el.style.animationDelay = `${later + 120 + i * 90}ms`; el.onanimationend = e => e.target === el && (el.classList.remove('printing'), (el.style.animationDelay = '')) })

		const t0 = performance.now()
		world.hold = t0 + LAKE * 1000
		wake((END + 1) * 1000)
		let frame = 0
		stop = () => {
			cancelAnimationFrame(frame)
			gl.deleteBuffer(buffer)
			canvas.remove()
			canvas.width = canvas.height = 1 // gives the memory back
			chats.remove()
			cover.remove()
			printed.forEach(el => el.classList.remove('printing'))
			world.hold = 0
			stop = () => {}
		}
		const draw = (now: number) => {
			const T = (now - t0) / 1000
			// Opened something else in the meantime: that comes first.
			if (T > END || !home.isConnected) return stop()
			gl.uniform1f(time, Math.max(0, T))
			gl.clear(gl.COLOR_BUFFER_BIT)
			gl.drawArrays(gl.POINTS, 0, dots.length)
			frame = requestAnimationFrame(draw)
		}
		draw(t0)
	})
}
