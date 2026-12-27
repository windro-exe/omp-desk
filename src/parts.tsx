// The pieces with a character of their own: a plate that slides, thoughts that settle, dots that swell with effort.
import { createEffect, createSignal, For, Index, on, onCleanup, onMount, Show, type JSX } from 'solid-js'
import { Lettering } from './line'
import { animate, springy } from './motion'
import { prefs } from './prefs'
import type { Resolved } from './theme'
import { state } from './store'
import { beat, ground, ripple, wake, world, type Ground } from './world'

/** Tells the ground of dots what to do under an element. */
export const stand = (want: () => Ground) => (el: HTMLElement) => onMount(() => ground(el, want))
export const rise = (el: HTMLElement, i = 0) => onMount(() => animate(el, [{ opacity: 0, transform: 'translateY(26px)' }, { opacity: 1, transform: 'none' }], 640, 'spring', { delay: i * 45 }))

/** One plate that slides to the chosen option. */
export function Choice<T extends string | number>(p: { label: string; value: T | undefined; options: [T, JSX.Element][]; onChange: (v: T) => void; class?: string }) {
	let box!: HTMLDivElement
	const [plate, setPlate] = createSignal<{ x: number; y: number; w: number; h: number }>()
	const place = () => {
		const el = box.querySelector<HTMLElement>('[aria-checked=true]')
		setPlate(el ? { x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight } : undefined)
		if (el && box.scrollWidth > box.clientWidth) box.scrollTo({ left: el.offsetLeft - (box.clientWidth - el.offsetWidth) / 2, behavior: world.motion ? 'smooth' : 'auto' })
	}
	onMount(() => {
		const r = new ResizeObserver(place)
		r.observe(box)
		onCleanup(() => r.disconnect())
	})
	createEffect(on(() => [p.value, p.options.length], () => queueMicrotask(place)))
	const at = (k: 'x' | 'y' | 'w' | 'h') => `${plate()?.[k] ?? 0}px`
	return (
		<div ref={box} class={`choice ${p.class ?? ''}`} role="radiogroup" aria-label={p.label}>
			<i class="slide" style={{ transform: `translate(${at('x')}, ${at('y')})`, width: at('w'), height: at('h'), opacity: plate() ? 1 : 0 }} />
			<For each={p.options}>{([v, label]) => <button type="button" role="radio" aria-checked={v === p.value} onClick={() => p.onChange(v)}>{label}</button>}</For>
		</div>
	)
}

/** The newest letters are still characters; they settle into words as the thought goes on. */
export function Thought(p: { text: string; live?: boolean }) {
	let tail!: HTMLSpanElement
	const cut = () => (p.live && world.motion ? Math.max(0, p.text.length - 18) : p.text.length)
	let last = 0
	beat(() => p.live, t => {
		if (t - last < 0.07) return
		last = t
		for (const c of tail.children) {
			const set = /[iljtfr.,' ]/.test(c.textContent!) ? '.:·' : '-=+*/<{%#π'
			;(c as HTMLElement).dataset.c = set[Math.floor(Math.random() * set.length)]
		}
	})
	return <p class="thought">{p.text.slice(0, cut())}<span ref={tail} class="unsettled"><Index each={[...p.text.slice(cut())]}>{(c, i) => <i data-c="·" style={{ '--i': i }}>{c()}</i>}</Index></span></p>
}

const WORK: Record<string, string[]> = {
	failed: ['10001', '01010', '00100', '01010', '10001'], read: ['11111', '00000', '11110', '00000', '11100'], run: ['10000', '01000', '00100', '01000', '10011'],
	edit: ['00011', '00111', '01110', '11100', '11000'], find: ['01100', '10010', '10010', '01100', '00011'], thought: ['01110', '10001', '10001', '10001', '01110'], other: ['00100', '01110', '11111', '01110', '00100'],
}
const LIKE: Record<string, string> = { bash: 'run', eval: 'run', ast_edit: 'edit', write: 'edit', grep: 'find', ast_grep: 'find', glob: 'find', web_search: 'find' }
/** What kind of work a step was, in dots. While it goes on they swell one after the other. */
export const Work = (p: { name: string; live?: boolean; failed?: boolean }) => (
	<svg class="work" classList={{ live: p.live, bad: p.failed }} viewBox="0 0 15 15" aria-hidden="true">
		<For each={WORK[p.failed ? 'failed' : (LIKE[p.name] ?? p.name)] ?? WORK.other}>{(row, y) => <For each={[...row]}>{(c, x) => c === '1' && <circle cx={x() * 3 + 1.5} cy={y() * 3 + 1.5} r="1.28" style={{ '--i': x() + y() }} />}</For>}</For>
	</svg>
)

/** Two rings run off the dot of a step that is under way. */
export const Station = (p: { live: boolean }) => (
	<i class="station" aria-hidden="true" ref={el => beat(() => p.live, t => (el.style.setProperty('--a', ((t / 1.5) % 1 * 0.95).toFixed(2)), el.style.setProperty('--b', ((t / 1.5 + 0.5) % 1 * 0.95).toFixed(2))))} />
)

/** Halftone: dots that swell with effort, then stretch into lines and join.
    With `auto` they gather into a round instead. It goes from level to level weighing each one, and leaves a trail. */
export function Halftone(p: { value: () => number; class?: string; cell?: number; live?: () => boolean; auto?: () => boolean; stops?: () => number }) {
	let canvas!: HTMLCanvasElement
	onMount(() => {
		const c = canvas.getContext('2d')!
		const cell = p.cell ?? 7
		let shown = p.value()
		let t0 = performance.now()
		let phase = 0
		let still = 0
		let moving = false
		let free = p.auto?.() ? 1 : 0
		let spot = shown
		let speed = 0
		let goal = shown
		let next = 0
		let landed = 9
		let heat = new Float32Array()
		const draw = (seconds: number) => {
			const t = seconds * 1000
			still = 0
			const dpr = Math.min(devicePixelRatio || 1, 2)
			const [w, h] = [canvas.clientWidth, canvas.clientHeight]
			if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) Object.assign(canvas, { width: w * dpr, height: h * dpr })
			const dt = Math.min(t - t0, 50) / 1000
			t0 = t
			const to = p.value()
			shown += (to - shown) * (1 - Math.exp(-dt * 13))
			phase += dt * (0.7 + shown * 2.6)
			c.setTransform(dpr, 0, 0, dpr, 0, 0)
			c.clearRect(0, 0, w, h)
			const css = getComputedStyle(canvas)
			const [low, high, faint] = ['--accent', '--peak', '--fg'].map(n => css.getPropertyValue(n))
			const [cols, rows] = [Math.ceil(w / cell), Math.ceil(h / cell)]
			const edge = shown * cols
			const auto = !!p.auto?.()
			free += ((auto ? 1 : 0) - free) * (1 - Math.exp(-dt * 7))
			if (heat.length !== cols * rows) heat = new Float32Array(cols * rows)
			if (auto && world.motion) {
				// It keeps coming back to the level omp settled on.
				if (seconds > next) {
					const steps = Math.max(1, (p.stops?.() ?? 5) - 1)
					const home = Math.abs(goal - to) > 0.01 && Math.random() < 0.5
					goal = home ? to : 0.06 + 0.88 * (Math.floor(Math.random() * (steps + 1)) / steps)
					next = seconds + (home ? 2.4 : 0.9 + Math.random() * 0.9)
					landed = 0
				}
				speed += ((goal - spot) * 62 - speed * 9.5) * dt
				spot += speed * dt
				landed += dt
			} else if (!auto || !world.motion) ((spot = to), (speed = 0), (goal = to))
			c.lineCap = 'round'
			for (let i = 0; i < cols; i++) {
				const u = i / cols
				const inside = Math.max(0, Math.min(1, (edge - i) / 3 + 0.5))
				for (let j = 0; j < rows; j++) {
					const v = (j + 0.5) / rows - 0.5
					const wave = Math.sin(i * 0.34 - phase * 2.1 + Math.sin(j * 0.75 + phase * 0.8) * 1.5) * 0.5 + 0.5
					const shape = Math.max(0, 1 - (Math.abs(v) * 2) ** 2 * (1.18 - u * 0.75))
					let force = inside * shape * (0.34 + 0.66 * u) * (0.45 + 0.55 * wave)
					let x = i * cell + cell / 2
					let y = j * cell + cell / 2 + (wave - 0.5) * u * inside * 3.4 * (1 - free)
					let lit = inside
					let bright = wave * u > 0.52
					if (free > 0.01) {
						const [dx, dy] = [x - (0.04 + spot * 0.92) * w, (j * cell + cell / 2 - h / 2)]
						// Quick moves draw the round out along its way.
						const far = Math.hypot(dx / (1 + Math.min(1.4, Math.abs(speed) * 0.7)), dy) / (h * 0.46)
						const round = Math.max(0, 1 - far ** 2.4)
						const k = i * rows + j
						heat[k] = Math.max(heat[k] * Math.exp(-dt * 2.3), round * (0.8 + 0.2 * Math.sin(phase * 1.7 - far * 4)))
						// A ring runs off every time it lands.
						const ring = Math.exp(-(((Math.hypot(dx, dy) / h - landed * 1.5 - 0.2) / 0.16) ** 2)) * Math.max(0, 1 - landed * 1.1) * 0.62
						const roam = Math.max(heat[k] ** 1.15, ring)
						force += (roam - force) * free
						lit += ((roam > 0.05 ? 1 : 0) - lit) * free
						bright = free > 0.5 ? round > 0.42 : bright
						// The dots lean towards it.
						const pull = free * Math.exp(-((far / 2.1) ** 2)) * 0.16
						x -= dx * pull * (1 - round)
						y -= dy * pull * (1 - round)
					}
					// Past the middle the dots reach for their neighbour.
					const reach = Math.max(0, u - 0.42) * 1.55 * inside * cell * (0.35 + 0.65 * wave) * shape * (1 - free)
					c.globalAlpha = lit > 0.02 ? 0.16 + 0.06 * lit + 0.78 * force ** 0.7 : 0.16
					c.strokeStyle = lit > 0.02 ? (bright ? high : low) : faint
					c.lineWidth = (0.6 + force * cell * 0.42) * 2
					c.beginPath()
					c.moveTo(x - reach * 0.5, y)
					c.lineTo(x + reach * 0.5 + 0.01, y)
					c.stroke()
				}
			}
			if (!moving && (Math.abs(to - shown) > 0.002 || Math.abs((auto ? 1 : 0) - free) > 0.01)) (world.motion || ((shown = to), (free = auto ? 1 : 0)), kick())
		}
		const kick = () => (still ||= requestAnimationFrame(t => draw(t / 1000)))
		beat(() => (moving = world.motion && (p.live?.() ?? true)), draw)
		createEffect(() => (p.value(), p.auto?.(), p.live?.(), prefs.theme, prefs.accent, prefs.motion, wake(700), kick()))
		const r = new ResizeObserver(kick)
		r.observe(canvas)
		onCleanup(() => (cancelAnimationFrame(still), r.disconnect()))
	})
	return <canvas ref={canvas} class={`halftone ${p.class ?? ''}`} aria-hidden="true" />
}

/** omp's letter, drawn by the ground behind it. */
export function Pi() {
	let el!: HTMLDivElement
	onMount(() => {
		world.letterEl = el
		world.settled = false
		wake(2400)
		onCleanup(() => (world.letterEl = undefined))
	})
	return <div ref={el} class="peak-spot" onPointerDown={e => ripple(e.clientX, e.clientY, 1.3)} />
}

export const Swatch = (p: { look: Resolved }) => <span class="swatch" style={{ background: p.look.bg, color: p.look.fg }} aria-hidden="true">Aa<i style={{ background: p.look.tokens.accent }} /></span>

// ---- effort ----

export const LEVELS: Record<string, string> = { off: 'Off', auto: 'Auto', minimal: 'Minimal', low: 'Low', medium: 'Medium', high: 'High', xhigh: 'Extra high', max: 'Max', persistent: 'Persistent' }
const FITS: Record<string, string> = {
	off: 'Answers straight away', minimal: 'A glance before it answers', low: 'Quick edits and questions', medium: 'Everyday changes', high: 'Bugs with a few moving parts',
	xhigh: 'Hard problems across files', max: 'The hardest work. Slow and thorough', persistent: 'Keeps at it the longest', auto: 'omp picks the effort for each message',
}
/** How far along its model's range a level is, from 0 to 1. */
export const share = (levels: string[], level: string) => {
	const steps = levels.filter(l => l !== 'auto')
	return steps.length < 2 ? 1 : Math.max(0, steps.indexOf(level)) / (steps.length - 1)
}

/** Drag, click or arrow keys; the level is sent once the finger lets go. */
export function Dial(p: { levels: string[]; value: string; now?: string; onPick: (level: string) => void }) {
	let track!: HTMLDivElement
	const steps = () => p.levels.filter(l => l !== 'auto')
	const last = () => steps().length - 1
	const auto = () => p.value === 'auto'
	const [at, setAt] = createSignal(Math.max(0, steps().indexOf(p.value)))
	const spot = () => at() / Math.max(1, last())
	const [x, setX] = createSignal(spot())
	const [held, setHeld] = createSignal(false)
	const spring = springy(spot(), setX, 420, 30)
	createEffect(on(() => p.value, v => !held() && !auto() && setAt(Math.max(0, steps().indexOf(v))), { defer: true }))
	createEffect(on(at, () => !held() && spring.set(spot()), { defer: true }))
	const choose = (i: number) => {
		const n = Math.max(0, Math.min(last(), i))
		if (n === at()) return
		setAt(n)
		const r = track.getBoundingClientRect()
		ripple(r.x + r.width * spot(), r.y + r.height / 2, 0.3)
	}
	const send = () => steps()[at()] !== p.value && p.onPick(steps()[at()])
	const drag = (e: PointerEvent) => {
		const r = track.getBoundingClientRect()
		const to = (c: number) => Math.max(0, Math.min(1, (c - r.x - 22) / (r.width - 44)))
		track.setPointerCapture(e.pointerId)
		setHeld(true)
		const move = (m: PointerEvent) => (spring.set(to(m.clientX)), choose(Math.round(to(m.clientX) * last())))
		const up = () => (setHeld(false), spring.set(spot()), track.removeEventListener('pointermove', move), send())
		track.addEventListener('pointermove', move)
		track.addEventListener('lostpointercapture', up, { once: true })
		move(e)
	}
	const keys = (e: KeyboardEvent) => {
		const to = { ArrowRight: at() + 1, ArrowUp: at() + 1, ArrowLeft: at() - 1, ArrowDown: at() - 1, Home: 0, End: last() }[e.key]
		if (to === undefined) return
		e.preventDefault()
		choose(to)
		send()
	}
	/** The level omp chose for itself last. */
	const own = () => (auto() && p.now && p.now !== 'auto' && steps().includes(p.now) ? p.now : undefined)
	const width = () => (auto() ? (own() ? steps().indexOf(own()!) / Math.max(1, last()) : 0.5) : x())
	const name = () => (auto() ? 'auto' : steps()[at()] ?? 'off')
	return (
		<div class="dial" classList={{ auto: auto(), held: held() }}>
			<header>
				<Show when={LEVELS[name()] ?? name()} keyed>{t => <Lettering text={t.toLowerCase()} size={44} draw />}</Show>
				<p>{own() ? `omp picks for each message. Last time: ${LEVELS[own()!]?.toLowerCase() ?? own()}` : FITS[name()]}</p>
				<Show when={p.levels.includes('auto')}>
					<button type="button" class="pill" classList={{ on: auto() }} aria-pressed={auto()} onClick={() => p.onPick(auto() ? steps()[at()] : 'auto')}>Auto</button>
				</Show>
			</header>
			<div ref={track} class="dial-track" role="slider" tabindex="0" aria-label="Effort" aria-valuemin={1} aria-valuemax={steps().length} aria-valuenow={at() + 1} aria-valuetext={LEVELS[name()]} onPointerDown={drag} onKeyDown={keys}>
				<Halftone value={() => (auto() ? width() : 0.06 + width() * 0.94)} auto={auto} stops={() => steps().length} />
				<i class="handle" style={{ left: `calc(22px + ${width()} * (100% - 44px))` }} />
			</div>
			<footer>
				<div class="stops"><For each={steps()}>{(l, i) => <button type="button" tabindex="-1" aria-hidden="true" classList={{ on: !auto() && i() <= at(), last: l === own() }} onClick={() => (choose(i()), send())} />}</For></div>
				<span>Faster</span>
				<span>Smarter</span>
			</footer>
		</div>
	)
}

/** Words omp acts on, but not inside a path or a name. */
export const MAGIC = /(?<![\w/\\.:-])(ultrathink|chillax|orchestrate|workflowz|jevify)(?![\w/\\(:-]|\.\w)/

/** A file or folder named with `@`: up to the next space, or in quotes. Or the mark of a picture. */
const FILE = /((?<![^\s(])@(?:"[^"\n]*[/\\.][^"\n]*"|[^\s"]*[/\\.]\S*[^\s.,;:!?)]|[^\s"]*[/\\])|\[Image #\d+\])/

const WORDS: Record<string, string> = { ultrathink: 'Thinks as hard as it can', chillax: 'Thinks only briefly', orchestrate: 'Hands the work to agents', workflowz: 'Runs agents in planned steps', jevify: 'Judges a long list in one go' }
/** What a word does, unless it is switched off in the settings. */
export const wordDoes = (w: string) => ['enabled', w.replace('workflowz', 'workflow')].every(k => state.settings?.[`magicKeywords.${k}`]?.value !== false) && WORDS[w]
/** Text in which those words move the way omp will work: each has its own rhythm. */
export const Magic = (p: { text: string }) => (
	<For each={p.text.split(FILE)}>{(part, at) => at() % 2 ? <span class="at">{part}</span> : <For each={part.split(MAGIC)}>{(t, i) => i() % 2 ? <mark class={wordDoes(t) ? `magic ${t}` : ''}><For each={[...t]}>{(c, n) => <span style={{ '--i': n(), '--r': (n() * 7) % 5 }}>{c}</span>}</For></mark> : t}</For>}</For>
)

/** A row of dots filled up to `at` (0 to 1). */
export const Dots = (p: { at: number; good?: boolean }) => <i class="dots" classList={{ good: p.good }} style={{ '--at': p.at }} aria-hidden="true" />
/** One line above the message box: what omp is held to, and the way out of it. */
export const Bar = (b: { name: string; text: string; at?: number; children: JSX.Element }) => (
	<div class="mode-bar">
		<b>{b.name}</b>
		<span title={b.text}>{b.text}</span>
		<Show when={b.at !== undefined}><Dots at={b.at!} /></Show>
		{b.children}
	</div>
)
export const TRAY = {
	in: [{ opacity: 0, transform: 'translateY(18px) scale(.94)' }, { opacity: 1, transform: 'none' }] as Keyframe[],
	out: [{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'translateY(10px) scale(.97)' }] as Keyframe[],
}
