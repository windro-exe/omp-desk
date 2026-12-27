// The map: every project an island, every session a mountain on it. Flat like a chart, or leaned back to fly over.
import { createEffect, createMemo, createRoot, createSignal, For, on, onCleanup, onMount, Show } from 'solid-js'
import { cam, CELL, fresh, hidden, HIGH, mask, size, startDots, survey, toLand, toScreen, type Cam, type Land, type Made, type Peak } from './atlas'
import { Island, Lettering } from './line'
import { Choice } from './parts'
import { prefs, setPref } from './prefs'
import { find, open, pointed, tabDoes, tabMood, tabTitle } from './Sidebar'
import { isHidden, nameOf, openTabs, state } from './store'
import { ago, Icon, IconButton, rank } from './ui'
import { behind, world } from './world'

/** Sessions as peaks. Each keeps its identity while its title, mood and age are read afresh. */
function usePeaks() {
	const tabs = createMemo(() => new Map(openTabs().map(t => [t.path ?? t.id, t])))
	const saved = createMemo(() => new Map(state.sessions.map(s => [s.path, s])))
	const known = new Map<string, Peak>()
	const folders = new Map<string, string>()
	const peak = (id: string, cwd: string, bytes: number): Peak => {
		const key = cwd.replace(/\\/g, '/').toLowerCase()
		if (!folders.has(key)) folders.set(key, cwd)
		const tab = () => tabs().get(id)
		const s = () => saved().get(id)
		const title = () => (tab() ? tabTitle(tab()!) : s()?.title || s()?.first || 'Untitled').split('\n')[0]
		return {
			id, project: folders.get(key)!, size: Math.max(0.1, Math.min(1, (Math.log10(bytes + 1) - 4) / 3)), topic: /^([A-Z][A-Z0-9-]{1,11}): /.exec(title())?.[1] ?? '',
			get title() { return title() },
			get at() { return s()?.modified ?? Date.now() },
			get mood() { return tabMood(tab()) },
			get does() { return tab() && tabMood(tab()) !== 'idle' ? tabDoes(tab()!) : ago(this.at) },
			go: () => open({ path: s()?.path ?? tab()?.path, cwd, tab: tab()?.id }),
		}
	}
	return createMemo(() => {
		const live = [...tabs()].map(([id, t]) => [id, t.cwd, saved().get(id)?.size ?? 0] as const)
		// shortcut: the newest 400 sessions, raise it once laying out more takes less than a blink.
		const rest = state.sessions.filter(s => !isHidden(s) && !tabs().has(s.path)).sort((a, b) => b.modified - a.modified).slice(0, 400).map(s => [s.path, s.cwd, s.size] as const)
		// By file name, which starts with the date: a new session adds a peak and the others stay where they are.
		return [...live, ...rest].sort((a, b) => (a[0] < b[0] ? -1 : 1)).map(([id, cwd, bytes]) => known.get(id) ?? (known.set(id, peak(id, cwd, bytes)), known.get(id)!))
	}, [] as Peak[], { equals: (a, b) => a.length === b.length && a.every((s, i) => s === b[i]) })
}

/** Laying out hundreds of sessions takes a second, so that happens in the background, and peaks and land outlive the page. */
let kept: ReturnType<typeof usePeaks> | undefined
const allPeaks = () => (kept ??= createRoot(usePeaks))
const isTall = () => innerWidth < innerHeight * 0.8
let laid: { peaks: Peak[]; tall: boolean; land: Promise<Land> } | undefined
let recent: Land | undefined
const make = (peaks: Peak[], tall: boolean) =>
	new Promise<Made>((done, fail) => {
		const worker = new Worker(new URL('./atlas-worker.ts', import.meta.url), { type: 'module' })
		worker.onmessage = e => (done(e.data), worker.terminate())
		worker.onerror = fail
		worker.postMessage([peaks.map(({ id, project, topic, size, at, mood }) => ({ id, project, topic, size, at, mood, title: '', does: '' })), tall])
	}).catch(() => undefined).then(made => survey(peaks, tall, made))
function landOf(peaks: Peak[], tall: boolean) {
	if (laid?.peaks !== peaks || laid.tall !== tall) laid = { peaks, tall, land: make(peaks, tall) }
	return laid.land
}
/** Has the land ready before anyone asks for it. */
export const prepareMap = () => allPeaks()().length && landOf(allPeaks()(), isTall())

const LEAN = { tilt: 0.88, yaw: 0.24 }
/** Everything that wants room for words. */
type Name = { el: HTMLElement; s?: Peak; project?: string; w: number; h: number; on: number }
type Box = [x: number, y: number, w: number, h: number]
const meet = (a: Box, b: Box) => a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]

/** A browser may take the graphics away, on a phone in the background for one: then the map starts again. */
export function MapView() {
	const [start, again] = createSignal({})
	return <Show when={start()} keyed>{_ => <Atlas onLost={() => again({})} />}</Show>
}

function Atlas(p: { onLost: () => void }) {
	let field!: HTMLDivElement
	let dots!: HTMLCanvasElement
	let over!: HTMLCanvasElement
	let mini!: HTMLCanvasElement
	let card: HTMLElement | undefined
	const peaks = allPeaks()
	const [drawable, setDrawable] = createSignal(true)
	const [chosen, setChosen] = createSignal<Peak>()
	const [hot, setHot] = createSignal<Peak>()
	const [here, setHere] = createSignal('')
	const [away, setAway] = createSignal(false)
	const [tall, setTall] = createSignal(isTall())
	const [land, setLand] = createSignal(recent)
	createEffect(() => {
		const [now, high] = [peaks(), tall()]
		if (!now.length) return void setLand()
		// Until the new land is there the old one stays.
		landOf(now, high).then(l => peaks() === now && tall() === high && setLand((recent = l)))
	})
	const deep = () => prefs.map3d
	const focus = () => [hot(), peaks().find(s => s.id === pointed()), chosen()].find(s => s && land()?.placeOf.has(s))
	const kin = createMemo(() => new Set(focus() ? [focus()!, ...land()!.near(focus()!)] : []))
	const found = createMemo(() => new Set(find().trim() ? rank(peaks(), find().trim(), s => `${s.title} ${nameOf(s.project)}`).slice(0, 24) : []))
	const names = new Set<Name>()
	const name = (n: Pick<Name, 's' | 'project'>) => (el: HTMLElement) => {
		const mine = { el, w: 0, h: 0, on: -1, ...n }
		names.add(mine)
		onCleanup(() => names.delete(mine))
	}

	// ---- the camera's journeys ----
	const calm = () => !world.motion
	const narrow = () => size.w < 620
	let until = 0
	let trip: { from: Cam; to: Cam; t: number; ms: number; dip: number } | undefined
	let glide = { x: 0, y: 0 }
	let grown = calm() ? 1 : 0
	const wake = (ms = 500) => (until = Math.max(until, performance.now() + ms))
	const fly = (to: Partial<Cam>, ms = 900) => {
		const from = { ...cam }
		const goal = { ...cam, ...to }
		goal.yaw = from.yaw + Math.atan2(Math.sin(goal.yaw - from.yaw), Math.cos(goal.yaw - from.yaw))
		glide = { x: 0, y: 0 }
		trip = undefined
		// Far away places are reached by rising first.
		const way = Math.hypot(goal.x - from.x, goal.y - from.y) * Math.min(from.z, goal.z)
		if (calm()) Object.assign(cam, goal)
		else trip = { from, to: goal, t: performance.now(), ms, dip: Math.min(0.55, way / 2600) }
		wake(ms + 400)
	}
	/** Room taken by the bar above the map, which floats over it. */
	const TOP = 44
	const whole = (): Cam => {
		const l = land()!.islands
		const [x0, x1] = [Math.min(...l.map(i => i.x - i.size)), Math.max(...l.map(i => i.x + i.size))]
		const [y0, y1] = [Math.min(...l.map(i => i.y - i.size)), Math.max(...l.map(i => i.y + i.size))]
		const z = Math.max(0.02, Math.min(1.6, (size.w - 24) / (x1 - x0), (size.h - TOP - (narrow() ? 110 : 60)) / (y1 - y0) / (deep() ? 0.82 : 1)))
		return { x: (x0 + x1) / 2, y: (y0 + y1) / 2 + (deep() ? 0 : (narrow() ? 14 : -10) / z), z, yaw: deep() ? LEAN.yaw : 0, tilt: deep() ? LEAN.tilt : 0 }
	}
	const least = () => whole().z * 0.7
	const visit = (s: Peak) => {
		const p = land()?.placeOf.get(s)
		if (!p) return
		setChosen(s)
		setHot()
		const z = Math.max(cam.z, narrow() ? 1.2 : 1.45)
		// The card takes a side of the window: the place goes to the middle of the rest.
		const [ox, oy] = narrow() ? [0, 130 / z] : [150 / z, 0]
		fly({ x: p.x + ox * Math.cos(cam.yaw) - oy * Math.sin(cam.yaw), y: p.y + ox * Math.sin(cam.yaw) + oy * Math.cos(cam.yaw), z })
	}
	const visitProject = (name: string) => {
		setChosen()
		const l = land()!.islands.find(i => i.name === name)!
		fly({ x: l.x, y: l.y, z: Math.min(1.9, Math.min(size.w, (size.h - TOP - 60) * (deep() ? 1.2 : 1)) / 2 / l.size) })
	}
	createEffect(on(deep, () => land() && fly(chosen() ? { tilt: deep() ? LEAN.tilt : 0, yaw: deep() ? LEAN.yaw : 0 } : whole(), 1300), { defer: true }))
	createEffect(on([kin, found], () => wake(700)))

	onMount(() => {
		const drawn = startDots(dots)
		if (!drawn) return void setDrawable(false)
		const lost = () => (document.hidden ? document.addEventListener('visibilitychange', lost, { once: true }) : p.onLost())
		dots.addEventListener('webglcontextlost', lost)
		const ctx = over.getContext('2d')!
		const css = getComputedStyle(field)
		const COLOUR = { fg: css.getPropertyValue('--fg'), accent: css.getPropertyValue('--accent') }
		let dpr = 1
		let frame = 0
		let last = 0
		let wave = 0
		let spot: [number, number, number] = [0, 0, 0]
		const measure = () => (names.forEach(n => ((n.w = n.el.offsetWidth), (n.h = n.el.offsetHeight))), wake())
		const fit = () => {
			const was = size.w
			Object.assign(size, { w: field.clientWidth, h: field.clientHeight })
			if (!size.w || !size.h) return
			setTall(size.w < size.h * 0.8)
			dpr = Math.min(devicePixelRatio || 1, 2)
			over.width = size.w * dpr
			over.height = size.h * dpr
			drawn.fit()
			measure()
			if (land() && !chosen() && was !== size.w) ((trip = undefined), Object.assign(cam, whole()))
		}
		const watch = new ResizeObserver(fit)
		watch.observe(field)
		document.fonts.ready.then(measure)
		createEffect(on(land, (l, old) => {
			if (!l) return
			if (chosen() && !l.placeOf.has(chosen()!)) setChosen()
			if (!size.w) return
			if (!old || l.bounds.w / l.bounds.h > 1 !== old.bounds.w / old.bounds.h > 1) Object.assign(cam, whole())
		}))
		createEffect(on(() => [land(), peaks().map(s => s.mood).join()], () => {
			const l = land()
			if (!l) return
			l.bake()
			drawn.lay(l)
			base = undefined
			queueMicrotask(measure)
		}))
		createEffect(on(() => peaks().map(s => s.title + s.does).join('\n'), () => queueMicrotask(measure), { defer: true }))

		// ---- one frame ----
		/** The way from the session you look at to those on the same thing. */
		const routes = (l: Land) => {
			const f = focus()
			if (!f) return
			const way = (a: Land['places'][number], b: Land['places'][number], bow: number) => {
				const [mx, my] = [(a.x + b.x) / 2 - (b.y - a.y) * bow, (a.y + b.y) / 2 + (b.x - a.x) * bow]
				const n = Math.max(6, Math.round((Math.hypot(a.x - b.x, a.y - b.y) * cam.z) / 9))
				ctx.fillStyle = COLOUR.accent
				ctx.beginPath()
				for (let i = 0; i < n; i++) {
					const t = (i + ((wave * 1.6) % 1)) / n
					const [x, y] = [(1 - t) ** 2 * a.x + 2 * t * (1 - t) * mx + t * t * b.x, (1 - t) ** 2 * a.y + 2 * t * (1 - t) * my + t * t * b.y]
					const h = l.heightAt(x, y) * HIGH + 3
					if (hidden(l, x, y, h)) continue
					const s = toScreen(x, y, h)
					const r = 1.9 * Math.min(1.2, s.k / cam.z)
					ctx.moveTo(s.x + r, s.y)
					ctx.arc(s.x, s.y, r, 0, 7)
				}
				ctx.fill()
			}
			for (const k of kin()) if (k !== f) way(l.placeOf.get(f)!, l.placeOf.get(k)!, k.project === f.project ? 0 : 0.16)
		}
		/** Gives every name a place of its own, or none. */
		const write = (l: Land) => {
			const [f, kin_, some, lean] = [focus(), kin(), found(), deep()]
			const edges: Box = [6, TOP + 2, size.w - 12, size.h - TOP - 8]
			const taken: Box[] = []
			for (const el of [card, ...field.querySelectorAll<HTMLElement>('.keep')]) if (el?.isConnected) {
				const [r, o] = [el.getBoundingClientRect(), field.getBoundingClientRect()]
				if (r.width) taken.push([r.x - o.x, r.y - o.y, r.width, r.height])
			}
			const live = l.places.filter(p => p.s.mood !== 'idle').map(p => {
				const at = toScreen(p.x, p.y, p.high * HIGH * 0.8)
				return { s: p.s, box: [at.x - 11, at.y - 11, 22, 22] as Box }
			})
			const free = (b: Box, own?: Peak) => b[0] > edges[0] && b[1] > edges[1] && b[0] + b[2] < edges[0] + edges[2] && b[1] + b[3] < edges[1] + edges[3] && !taken.some(t => meet(b, t)) && !live.some(o => o.s !== own && meet(b, o.box))
			let budget = Math.round(2 + 12 * Math.max(0, cam.z / whole().z - 0.9) ** 1.4 + (narrow() ? 0 : 2))
			const weight = (n: Name) => (n.s ? (n.s === f ? 9 : kin_.has(n.s) ? 7 : some.has(n.s) ? 6 : n.s.mood !== 'idle' ? 5 : fresh(n.s) + n.s.size * 0.35) + (n.on >= 0 ? 0.12 : 0) : 8)
			for (const [first, n] of [...names].map(n => [weight(n), n] as const).sort((a, b) => b[0] - a[0])) {
				let spots: [number, number][] = []
				let stem: { x: number; y: number } | undefined
				let show = true
				if (n.project) {
					const i = l.islands.find(i => i.name === n.project)
					if (!i) continue
					const [dx, dy] = [-Math.sin(cam.yaw), Math.cos(cam.yaw)]
					const [lo, up] = [i.reach(dx, dy), i.reach(-dx, -dy)]
					const [p, t] = [toScreen(i.x + dx * lo, i.y + dy * lo), toScreen(i.x - dx * up, i.y - dy * up)]
					const inside = (x: number) => Math.max(8, Math.min(size.w - n.w - 8, x))
					spots = [[inside(p.x - n.w / 2), p.y + 2], [p.x - n.w * 0.9, p.y - 4], [p.x - n.w * 0.1, p.y - 4], [inside(t.x - n.w / 2), t.y - n.h - 4]]
				} else {
					const p = l.placeOf.get(n.s!)
					if (!p) continue
					show = n.s === f || kin_.has(n.s!) || some.has(n.s!) || n.s!.mood !== 'idle' || (!f && !some.size && budget > 0)
					const h = l.heightAt(p.x, p.y) * HIGH
					if (show && n.s !== f && hidden(l, p.x, p.y, h)) show = false
					const at = toScreen(p.x, p.y, h)
					if (lean) {
						stem = at
						spots = [24, 44, 66, 90].flatMap(up => [[at.x - n.w / 2, at.y - up - n.h], [at.x - 10, at.y - up - n.h], [at.x - n.w + 10, at.y - up - n.h]] as [number, number][])
					} else {
						const r = 8 + p.r * 0.22 * at.k
						spots = [[at.x - n.w / 2, at.y + r], [at.x - n.w / 2, at.y - r - n.h], [at.x + r + 2, at.y - n.h / 2], [at.x - r - 2 - n.w, at.y - n.h / 2]]
					}
				}
				const pad = n.s && !kin_.has(n.s) ? 5 : 3
				const boxed = (i: number): Box => [spots[i][0] - pad, spots[i][1] - 2, n.w + pad * 2, n.h + 4]
				const pole = (i: number): Box => [stem!.x - 2, spots[i][1] + n.h, 4, Math.max(1, stem!.y - spots[i][1] - n.h - 12)]
				const fits = (i: number) => free(boxed(i), n.s) && (!stem || free(pole(i), n.s))
				// It keeps the side it is on as long as that is free.
				const pick = !show ? -1 : n.on >= 0 && spots[n.on] && fits(n.on) ? n.on : spots.findIndex((_, i) => fits(i))
				if (pick < 0) {
					if (n.on >= 0) ((n.on = -1), n.el.classList.remove('shown'), n.el.setAttribute('tabindex', '-1'))
					continue
				}
				const [x, y] = spots[pick]
				if (n.on < 0) (n.el.classList.add('shown'), n.el.removeAttribute('tabindex'))
				n.on = pick
				n.el.style.transform = `translate(${x.toFixed(1)}px, ${y.toFixed(1)}px)`
				n.el.classList.toggle('lit', !!f && n.s === f)
				taken.push(boxed(pick))
				if (stem) taken.push(pole(pick))
				// Lines end where words begin, and the dots part.
				ctx.clearRect(x - 2, y, n.w + 4, n.h)
				for (let j = Math.max(0, Math.floor((y + 1) / CELL)); j < Math.min(mask.h, (y + n.h - 1) / CELL); j++) mask.want.fill(1, j * mask.w + Math.max(0, Math.floor((x + 1) / CELL)), j * mask.w + Math.min(mask.w, Math.ceil((x + n.w - 1) / CELL)))
				if (first < 5) budget--
				if (stem) {
					ctx.strokeStyle = n.s === f ? COLOUR.accent : COLOUR.fg
					ctx.globalAlpha = n.s === f ? 1 : 0.5
					ctx.lineWidth = 1.2
					ctx.beginPath()
					ctx.moveTo(stem.x, stem.y - 3)
					ctx.lineTo(stem.x, y + n.h + 1)
					ctx.stroke()
					ctx.globalAlpha = 1
				}
			}
		}
		let base: HTMLCanvasElement | undefined
		const small = (l: Land) => {
			const x = mini.getContext('2d')!
			const { bounds, grid, relief } = l
			const [w, h] = bounds.w > bounds.h * 1.2 ? [264, Math.round((264 * bounds.h) / bounds.w)] : [Math.round((200 * bounds.w) / bounds.h), 200]
			if (!base) {
				base = Object.assign(document.createElement('canvas'), { width: w, height: h })
				Object.assign(mini, { width: w, height: h })
				mini.style.width = `${w / 2}px`
				const b = base.getContext('2d')!
				b.fillStyle = COLOUR.fg
				for (let j = 0; j < h; j += 4) for (let i = 0; i < w; i += 4) {
					const v = relief[(Math.floor((j / h) * grid.h) * grid.w + Math.floor((i / w) * grid.w)) * 4]
					if (v <= 0) continue
					b.globalAlpha = 0.25 + v * 0.6
					b.beginPath()
					b.arc(i + 2, j + 2, 1.6, 0, 7)
					b.fill()
				}
			}
			x.clearRect(0, 0, w, h)
			x.drawImage(base, 0, 0)
			const top = deep() ? size.h * 0.2 : 0
			x.strokeStyle = COLOUR.accent
			x.lineWidth = 2.5
			x.beginPath()
			for (const [a, b] of [[0, top], [size.w, top], [size.w, size.h], [0, size.h]]) {
				const p = toLand(a, b)
				x.lineTo(((p.x - bounds.x) / bounds.w) * w, ((p.y - bounds.y) / bounds.h) * h)
			}
			x.closePath()
			x.stroke()
		}
		const draw = (t: number) => {
			frame = requestAnimationFrame(draw)
			const l = land()
			if (document.hidden || !l || !size.w) return
			const busy = t < until || !!trip || grown < 1 || Math.abs(glide.x) + Math.abs(glide.y) > 0.05
			// Nothing but the beacons and the water moves: a slow rate looks the same.
			if (!busy && (calm() || behind() || t - last < 48)) return
			const dt = Math.min(0.05, (t - last) / 1000)
			last = t
			if (!calm()) wave += dt
			grown = calm() ? 1 : Math.min(1, grown + dt * 0.8)
			if (trip) {
				const u = Math.max(0, Math.min(1, (t - trip.t) / trip.ms))
				const e = u < 0.5 ? 4 * u ** 3 : 1 - (-2 * u + 2) ** 3 / 2
				for (const k of ['x', 'y', 'yaw', 'tilt'] as const) cam[k] = trip.from[k] + (trip.to[k] - trip.from[k]) * e
				cam.z = Math.exp(Math.log(trip.from.z) * (1 - e) + Math.log(trip.to.z) * e) * (1 - trip.dip * Math.sin(Math.PI * e))
				if (u === 1) trip = undefined
			} else if (!dragging && (glide.x || glide.y)) {
				cam.x += glide.x * dt
				cam.y += glide.y * dt
				glide = { x: glide.x * Math.exp(-dt * 4.2), y: glide.y * Math.exp(-dt * 4.2) }
			}
			const goal = focus() && l.placeOf.get(focus()!)
			if (goal) ((spot[0] = goal.x), (spot[1] = goal.y))
			spot[2] += ((goal ? 1 : 0) - spot[2]) * Math.min(1, dt * 12)
			mask.want.fill(0)
			ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
			ctx.clearRect(0, 0, size.w, size.h)
			routes(l)
			write(l)
			const ease = calm() ? 1 : Math.min(1, dt * 16)
			for (let i = 0; i < mask.now.length; i++) mask.bytes[i] = (mask.now[i] += (mask.want[i] - mask.now[i]) * ease) * 255
			drawn.draw({ wave, grow: 1 - (1 - grown) ** 3, spot })
			const w = whole()
			const off = cam.z > w.z * 1.25 || Math.hypot(cam.x - w.x, cam.y - w.y) * cam.z > 160
			if (off !== away()) (setAway(off), wake(300))
			if (off && !narrow()) small(l)
			const c = toLand(size.w / 2, size.h / 2)
			setHere(cam.z > w.z * 1.5 && l.islands.length > 1 ? l.islands.map(i => ({ name: i.name, d: Math.hypot(i.x - c.x, i.y - c.y) - i.size })).sort((a, b) => a.d - b.d)[0].name : '')
		}
		frame = requestAnimationFrame(draw)

		// ---- hands on the map ----
		type Point = { x: number; y: number }
		let dragging: (Point & { at: Point; turn: boolean; far: number; t: number; lx: number; ly: number }) | undefined
		let pinch: { d: number; a: number; z: number; yaw: number; at: Point } | undefined
		const touches = new Map<number, Point>()
		const local = (e: PointerEvent | WheelEvent) => {
			const r = field.getBoundingClientRect()
			return { x: e.clientX - r.x, y: e.clientY - r.y }
		}
		const under = (p: Point, touch = false) => {
			const l = land()!
			let [best, far] = [undefined as Peak | undefined, 1]
			for (const pl of l.places) {
				const h = l.heightAt(pl.x, pl.y) * HIGH
				const at = toScreen(pl.x, pl.y, h * 0.7)
				const d = Math.hypot(at.x - p.x, at.y - p.y) / Math.max(touch ? 24 : 10, pl.r * 0.8 * at.k)
				if (d < far && !(deep() && hidden(l, pl.x, pl.y, h))) ((far = d), (best = pl.s))
			}
			return best
		}
		const keepAt = (g: Point, p: Point) => {
			const { bounds: b } = land()!
			const n = toLand(p.x, p.y)
			cam.x = Math.max(b.x, Math.min(b.x + b.w, cam.x + g.x - n.x))
			cam.y = Math.max(b.y, Math.min(b.y + b.h, cam.y + g.y - n.y))
		}
		const zoom = (p: Point, z: number) => {
			const g = toLand(p.x, p.y)
			trip = undefined
			cam.z = Math.max(least(), Math.min(4, z))
			keepAt(g, p)
			wake()
		}
		const onPanel = (e: Event) => (e.target as Element).closest('.keep, .map-card')
		field.addEventListener('pointerdown', e => {
			if (onPanel(e) || !land()) return
			const p = local(e)
			trip = undefined
			glide = { x: 0, y: 0 }
			field.setPointerCapture(e.pointerId)
			touches.set(e.pointerId, p)
			wake()
			if (touches.size === 2) {
				const [a, b] = [...touches.values()]
				dragging = undefined
				pinch = { d: Math.hypot(a.x - b.x, a.y - b.y), a: Math.atan2(b.y - a.y, b.x - a.x), z: cam.z, yaw: cam.yaw, at: toLand((a.x + b.x) / 2, (a.y + b.y) / 2) }
				return
			}
			dragging = { ...p, at: toLand(p.x, p.y), turn: deep() && (e.button === 2 || e.shiftKey), far: 0, t: e.timeStamp, lx: p.x, ly: p.y }
			field.classList.add('held')
		})
		field.addEventListener('pointermove', e => {
			if (!land()) return
			const p = local(e)
			if (touches.has(e.pointerId)) touches.set(e.pointerId, p)
			if (pinch && touches.size === 2) {
				const [a, b] = [...touches.values()]
				cam.z = Math.max(least(), Math.min(4, (pinch.z * Math.hypot(a.x - b.x, a.y - b.y)) / pinch.d))
				if (deep()) cam.yaw = pinch.yaw - (Math.atan2(b.y - a.y, b.x - a.x) - pinch.a)
				keepAt(pinch.at, { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 })
				return void wake()
			}
			if (!dragging) {
				if (e.pointerType === 'touch') return
				const label = (e.target as Element).closest('.place')
				const s = onPanel(e) ? undefined : label ? [...names].find(n => n.el === label)?.s : under(p)
				if (s !== hot()) setHot(s)
				field.classList.toggle('pointing', !!s)
				return
			}
			const d = dragging
			d.far = Math.max(d.far, Math.hypot(p.x - d.x, p.y - d.y))
			const dt = Math.max(1, e.timeStamp - d.t) / 1000
			if (d.far < 4) return
			if (d.turn) {
				cam.yaw += (p.x - d.lx) * 0.006
				cam.tilt = Math.max(0.35, Math.min(1.22, cam.tilt - (p.y - d.ly) * 0.004))
			} else {
				const was = { x: cam.x, y: cam.y }
				keepAt(d.at, p)
				glide = { x: glide.x * 0.6 + ((cam.x - was.x) / dt) * 0.4, y: glide.y * 0.6 + ((cam.y - was.y) / dt) * 0.4 }
			}
			Object.assign(d, { t: e.timeStamp, lx: p.x, ly: p.y })
			wake()
		})
		const up = (e: PointerEvent) => {
			touches.delete(e.pointerId)
			field.classList.remove('held')
			if (pinch) return void (touches.size || (pinch = undefined))
			const d = dragging
			dragging = undefined
			if (!d) return
			if (e.timeStamp - d.t > 80 || calm() || d.turn) glide = { x: 0, y: 0 }
			wake()
			if (d.far >= 4 || e.type === 'pointercancel' || e.button === 2) return
			const label = document.elementsFromPoint(e.clientX, e.clientY).find(x => x.classList.contains('place'))
			const n = [...names].find(n => n.el === label)
			if (n?.project) return visitProject(n.project)
			const hit = n?.s ?? under(d, e.pointerType === 'touch')
			if (!hit) setChosen()
			else hit === chosen() ? hit.go() : visit(hit)
		}
		field.addEventListener('pointerup', up)
		field.addEventListener('pointercancel', up)
		field.addEventListener('pointerleave', () => dragging || setHot())
		field.addEventListener('contextmenu', e => e.preventDefault())
		field.addEventListener('wheel', e => {
			if (!land() || (e.target as Element).closest('.map-card')) return
			e.preventDefault()
			zoom(local(e), cam.z * Math.exp(-e.deltaY * (e.ctrlKey ? 0.01 : 0.0015)))
		}, { passive: false })
		mini.addEventListener('pointerdown', e => {
			const [r, { bounds: b }] = [mini.getBoundingClientRect(), land()!]
			fly({ x: b.x + ((e.clientX - r.x) / r.width) * b.w, y: b.y + ((e.clientY - r.y) / r.height) * b.h }, 700)
		})
		const keys = (e: KeyboardEvent) => {
			if (!land() || e.ctrlKey || e.altKey || e.metaKey || (e.target as Element).closest?.('input, textarea, dialog, .menu, .side, [role=radiogroup]')) return
			if (e.key === 'Escape') return void (chosen() && (e.preventDefault(), e.stopPropagation(), setChosen()))
			const mid = { x: size.w / 2, y: size.h / 2 }
			if (e.key === '+' || e.key === '=') return zoom(mid, cam.z * 1.25)
			if (e.key === '-') return zoom(mid, cam.z / 1.25)
			if (e.key === '0') return fly(whole())
			const way = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] } as Record<string, number[]>)[e.key]
			if (!way) return
			e.preventDefault()
			const [g, c] = [toLand(mid.x + way[0] * 160, mid.y + way[1] * 130), toLand(mid.x, mid.y)]
			fly({ x: cam.x + g.x - c.x, y: cam.y + g.y - c.y }, 350)
		}
		addEventListener('keydown', keys, true)
		onCleanup(() => (dots.removeEventListener('webglcontextlost', lost), document.removeEventListener('visibilitychange', lost), cancelAnimationFrame(frame), watch.disconnect(), removeEventListener('keydown', keys, true), drawn.end(), (size.w = 0)))
	})
	const enter = (f: () => void) => (e: KeyboardEvent) => e.key === 'Enter' && (e.preventDefault(), f())
	return (
		<section class="map" aria-label="Map of all sessions">
			<div ref={field} class="map-field">
				<canvas ref={dots} aria-hidden="true" />
				<canvas ref={over} aria-hidden="true" />
				<div class="names">
					<For each={land()?.islands.map(i => i.name)}>{p => {
						const count = () => land()?.islands.find(i => i.name === p)?.count ?? 0
						return (
							<button type="button" class="place project" title={p} ref={name({ project: p })} onKeyDown={enter(() => visitProject(p))}>
								<Show when={/^[\w .-]{1,16}$/.test(nameOf(p))} fallback={<b>{nameOf(p)}</b>}><Lettering text={nameOf(p).replace(/_/g, '-')} size={30} /></Show>
								<small>{count()} {count() === 1 ? 'session' : 'sessions'}</small>
							</button>
						)
					}}</For>
					<For each={peaks()}>{s => (
						<button type="button" class={`place ${s.mood}`} ref={name({ s })} onKeyDown={enter(() => (chosen() === s ? s.go() : visit(s)))} onFocus={e => e.currentTarget.matches(':focus-visible') && setHot(s)}>
							<b>{s.title}</b>
							<Show when={s.mood !== 'idle'}><small>{s.does}</small></Show>
						</button>
					)}</For>
				</div>
				<Show when={!drawable()}><p class="none">The map needs WebGL 2, and this browser does not offer it. All sessions are in the list.</p></Show>
				<Show when={!peaks().length && state.sessionsLoaded}><p class="none">Sessions show up here once you have some.</p></Show>
				<Show when={here()}><div class="map-here keep"><button type="button" onClick={() => (setChosen(), fly(whole()))}>All projects</button><Icon name="chevron-right" size={14} /><b>{nameOf(here())}</b></div></Show>
				<div class="map-tools keep">
					<div class="map-mini" classList={{ on: away() }}><canvas ref={mini} aria-hidden="true" /></div>
					<div class="map-buttons">
						<Choice label="View" value={deep() ? '3D' : 'Flat'} options={[['Flat', 'Flat'], ['3D', '3D']]} onChange={v => setPref('map3d', v === '3D')} />
						<Show when={deep()}><IconButton icon="rotate-ccw" label="Turn the land" onClick={() => fly({ yaw: cam.yaw + 0.6 }, 700)} /></Show>
						<IconButton icon="minus" label="Zoom out" onClick={() => land() && fly({ z: Math.max(least(), cam.z / 1.5) }, 350)} />
						<IconButton icon="plus" label="Zoom in" onClick={() => fly({ z: Math.min(4, cam.z * 1.5) }, 350)} />
						<IconButton icon="maximize-2" label="Show everything" onClick={() => land() && (setChosen(), fly(whole()))} />
					</div>
				</div>
				<Show when={chosen()} keyed>{s => (
					<aside ref={el => ((card = el), onCleanup(() => (card = undefined)))} class="map-card" aria-label={s.title}>
						<header><Island seed={s.id} size={44} mood={s.mood} /><IconButton icon="x" label="Close" onClick={() => setChosen()} /></header>
						<h2>{s.title}</h2>
						<p><span class={s.mood}>{s.does}</span><span>{nameOf(s.project)}</span></p>
						<button type="button" class="button primary" onClick={s.go}>Open</button>
						<Show when={land()?.near(s).length}>
							<h3>On the same path</h3>
							<ul><For each={land()!.near(s)}>{n => <li><button type="button" onPointerEnter={() => setHot(n)} onPointerLeave={() => setHot()} onClick={() => visit(n)}><span>{n.title}</span><small>{n.does}</small></button></li>}</For></ul>
						</Show>
					</aside>
				)}</Show>
			</div>
		</section>
	)
}
