// Vibe mode. omp directs and its workers do the work: dots drift round its mark, and every worker it sends out
// draws some of them into a thread. Work runs down the thread as a swell, a report runs back up.
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from 'solid-js'
import { moodOf } from './Chat'
import { Island, Lettering, Mark } from './line'
import { setAgent, setPanel } from './panel'
import { prefs } from './prefs'
import { act, tierOf, toggleVibe, type View } from './store'
import { RUNNING } from './tools'
import { beat, wake, world } from './world'

const FAILED = /fail|abort|error/
const swell = (d: number, wide: number) => Math.exp(-((d / wide) ** 2))
const dots = Array.from({ length: 132 }, (_, i) => ({ x: NaN, y: 0, size: 0, lit: 0, quick: 5 + ((i * 7) % 11) * 0.45 }))

export function Vibe(p: { v: View }) {
	let scene!: HTMLDivElement
	let canvas!: HTMLCanvasElement
	const crew = createMemo(() => Object.values(p.v.agents).filter(tierOf).sort((a, b) => a.index - b.index))
	const [over, setOver] = createSignal('')
	/** When each worker last got work and last reported. */
	const news = new Map<string, { live: boolean; sent: number; back: number }>()

	onMount(() => {
		const c = canvas.getContext('2d')!
		const field = dots.map(d => ({ ...d }))
		let last = 0
		let still = 0
		let ends: { x: number; y: number }[] = []
		let from = { x: 0, y: 0 }
		const measure = () => {
			const mark = scene.querySelector<SVGElement>('.mark')!.getBoundingClientRect()
			const at = scene.getBoundingClientRect()
			from = { x: at.width / 2, y: mark.y - at.y + mark.height / 2 }
			ends = [...scene.querySelectorAll<HTMLElement>('li')].map(el => el.getBoundingClientRect()).map(r => ({ x: r.x - at.x + r.width / 2, y: r.y - at.y }))
		}
		const draw = (t: number) => {
			still = 0
			const dt = Math.min(t - last, 0.06)
			last = t
			const now = performance.now() / 1000
			const [w, h, dpr] = [canvas.clientWidth, canvas.clientHeight, Math.min(devicePixelRatio || 1, 2)]
			if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) Object.assign(canvas, { width: Math.round(w * dpr), height: Math.round(h * dpr) })
			c.setTransform(dpr, 0, 0, dpr, 0, 0)
			c.clearRect(0, 0, w, h)
			const css = getComputedStyle(canvas)
			const [ink, blue] = ['--fg', '--accent'].map(n => css.getPropertyValue(n))
			const n = ends.length
			// A thread takes as many dots as its length needs, and some always stay with omp.
			const room = n ? Math.floor((field.length - 28) / n) : 0
			const needs = ends.map(e => Math.min(room, Math.max(4, Math.round(Math.hypot(e.x - from.x, e.y - from.y - 22) / 7))))
			const loose = field.length - needs.reduce((a, b) => a + b, 0)
			let k = 0
			let step = 0
			for (const [i, d] of field.entries()) {
				while (k < n && step >= needs[k]) (k++, (step = 0))
				let [x, y, size, lit] = [0, 0, 0, 0]
				if (k < n) {
					const [a, told] = [crew()[k], news.get(crew()[k]?.id)]
					const u = (step++ + 0.5) / needs[k]
					const [y0, v] = [from.y + 22, 1 - u]
					const mid = (y0 + ends[k].y) / 2
					x = v ** 3 * from.x + 3 * v * v * u * from.x + 3 * v * u * u * ends[k].x + u ** 3 * ends[k].x
					y = v ** 3 * y0 + 3 * v * v * u * mid + 3 * v * u * u * mid + u ** 3 * ends[k].y
					const flow = told?.live ? swell((((u - t * 0.42 - k * 0.31) % 1) + 1) % 1 - 0.5, 0.16) * 0.55 : 0
					const down = told ? swell(u - (now - told.sent) / 0.8, 0.13) : 0
					const up = told ? swell(v - (now - told.back) / 0.8, 0.13) : 0
					lit = Math.min(1, Math.max(flow, down, up))
					size = 1.05 + lit * 1.5 + (over() === a?.id ? 0.5 : 0)
				} else {
					// Three flat rings round omp: what is in front is larger than what is behind.
					const ring = i % 3
					const wide = n ? 27 + ring * 7 : Math.min(w * 0.42, 58 + ring * 34)
					const angle = (i / loose) * 6.2832 + t * (0.42 - ring * 0.1)
					const near = Math.sin(angle) * 0.5 + 0.5
					x = from.x + Math.cos(angle) * wide
					y = from.y + Math.sin(angle) * (n ? wide * 0.5 : 14 + ring * 8)
					lit = swell(((t * 0.24 - ring * 0.12) % 1) * 2.4 - 0.6 - near, 0.3) * (n ? 0.25 : 0.8)
					size = 0.55 + near * 0.95 + lit * 0.7
				}
				if (Number.isNaN(d.x) || !world.motion) Object.assign(d, { x, y, size, lit })
				const go = 1 - Math.exp(-dt * d.quick)
				d.x += (x - d.x) * go
				d.y += (y - d.y) * go
				d.size += (size - d.size) * Math.min(1, dt * 16)
				d.lit += (lit - d.lit) * Math.min(1, dt * 16)
				c.globalAlpha = Math.min(1, 0.2 + d.size * 0.17 + d.lit * 0.4)
				c.fillStyle = d.lit > 0.3 ? blue : ink
				c.beginPath()
				c.arc(d.x, d.y, d.size, 0, 6.2832)
				c.fill()
			}
		}
		const kick = () => (still ||= requestAnimationFrame(t => draw(t / 1000)))
		beat(() => world.motion, draw)
		createEffect(on(() => crew().map(a => [a.id, RUNNING.test(a.status)] as const), list => {
			const now = performance.now() / 1000
			for (const [id, live] of list) {
				const was = news.get(id)
				if (!was) news.set(id, { live, sent: live ? now : -9, back: -9 })
				else if (was.live !== live) Object.assign(was, { live, [live ? 'sent' : 'back']: now })
			}
			measure()
			wake(1600)
			kick()
		}))
		createEffect(() => (over(), prefs.theme, prefs.accent, prefs.motion, kick()))
		const r = new ResizeObserver(() => (measure(), kick()))
		r.observe(scene)
		onCleanup(() => (cancelAnimationFrame(still), r.disconnect()))
	})

	return (
		<section class="vibe" aria-label="Vibe mode">
			<header>
				<Lettering text="vibe" size={24} draw />
				<button type="button" class="link" onClick={() => act(toggleVibe(p.v.id))}>Leave</button>
			</header>
			<div class="vibe-room">
				<div ref={scene} class="vibe-scene" style={{ '--n': crew().length }}>
					<canvas ref={canvas} aria-hidden="true" />
					<Mark size={24} mood={moodOf(p.v)} />
					<Show when={crew().length} fallback={<p>Say what you want. omp sends out workers and checks what they bring back.</p>}>
						<ul aria-label="Workers">
							<For each={crew().map(a => a.id)}>{id => {
								const a = () => p.v.agents[id] ?? {}
								const live = () => RUNNING.test(a().status)
								const failed = () => FAILED.test(a().status)
								const doing = () => (live() ? a().progress?.currentToolIntent || a().progress?.lastIntent || a().progress?.currentTool || 'Working' : failed() ? 'Stopped' : 'Ready for more')
								return (
									<li>
										<button type="button" title={`${tierOf(a()) === 'good' ? 'Strong' : 'Fast'} worker: ${a().task ?? id}`} onClick={() => (setAgent(id), setPanel('agents'))} onPointerEnter={() => setOver(id)} onPointerLeave={() => setOver('')} onFocus={() => setOver(id)} onBlur={() => setOver('')}>
											<Island seed={id} size={38} mood={live() ? 'busy' : failed() ? 'failed' : 'done'} />
											<b>{id}</b>
											<small>{doing()}</small>
										</button>
									</li>
								)
							}}</For>
						</ul>
					</Show>
				</div>
			</div>
		</section>
	)
}
