// Springs for the whole interface. Everything here can be interrupted: a new move starts from where the last one is.
import { children, createEffect, createSignal, on, onCleanup, type JSX } from 'solid-js'
import { wake, world } from './world'

/** A damped spring as a CSS `linear()` easing, so the browser runs it off the main thread. */
function springEase(bounce: number) {
	const zeta = 1 - bounce
	const w = 9.2 / Math.max(zeta, 0.35)
	const damped = w * Math.sqrt(Math.max(1 - zeta * zeta, 1e-4))
	const at = (t: number) => 1 - Math.exp(-zeta * w * t) * (Math.cos(damped * t) + ((zeta * w) / damped) * Math.sin(damped * t))
	return `linear(${Array.from({ length: 41 }, (_, i) => (i === 40 ? 1 : at(i / 40)).toFixed(4)).join(',')})`
}
export const EASE = { spring: springEase(0.26), lively: springEase(0.42), firm: springEase(0.06) }
export type Feel = keyof typeof EASE

export function installEases() {
	for (const [k, v] of Object.entries(EASE)) document.documentElement.style.setProperty(`--${k}`, v)
}

export function animate(el: Element, frames: Keyframe[] | PropertyIndexedKeyframes, ms = 520, feel: Feel = 'spring', more: KeyframeAnimationOptions = {}) {
	wake(ms + 100)
	return el.animate(frames, { duration: world.motion ? ms : 1, easing: EASE[feel], fill: 'backwards', ...more, delay: world.motion ? more.delay ?? 0 : 0 })
}

/** Grows one element out of another: an empty plate travels between the two while the contents cross over. */
export function morph(from: DOMRect | undefined, to: HTMLElement, ms = 560, plate = true) {
	if (!from || !world.motion) return
	const r = to.getBoundingClientRect()
	if (!r.width) return
	const css = getComputedStyle(to)
	if (plate) {
		const ghost = document.createElement('i')
		ghost.className = 'plate'
		ghost.style.cssText = `border-radius:${css.borderRadius};background:${css.backgroundColor}`
		document.body.append(ghost)
		const box = (b: DOMRect) => ({ left: `${b.x}px`, top: `${b.y}px`, width: `${b.width}px`, height: `${b.height}px` })
		const a = ghost.animate([box(from), box(r)], { duration: ms, easing: EASE.spring, fill: 'both' })
		ghost.animate([{ opacity: 1 }, { opacity: 1, offset: 0.55 }, { opacity: 0 }], { duration: ms, fill: 'both' })
		a.onfinish = () => ghost.remove()
	}
	const x = from.x + from.width / 2 - r.x - r.width / 2
	const y = from.y + from.height / 2 - r.y - r.height / 2
	const s = Math.max(Math.min(from.width / r.width, 1), 0.2)
	animate(to, [{ opacity: 0, transform: `translate(${x}px,${y}px) scale(${s})` }, { opacity: 0, offset: 0.12 }, { opacity: 1, offset: 0.45 }, { opacity: 1, transform: 'none' }], ms)
}

/** Carries an element from where its twin stood to where it stands now. */
export function fly(from: DOMRect | undefined, to: Element) {
	const r = to.getBoundingClientRect()
	if (!from || !world.motion || !r.width) return
	animate(to, [{ transform: `translate(${from.x + from.width / 2 - r.x - r.width / 2}px,${from.y + from.height / 2 - r.y - r.height / 2}px) scale(${from.width / r.width})` }, { transform: 'none' }], 640)
}

/** `<Show>` that lets its content leave before it goes. */
export function Presence(p: { when: unknown; in?: Keyframe[]; out?: Keyframe[]; ms?: number; feel?: Feel; children: JSX.Element }) {
	const [mounted, setMounted] = createSignal(!!p.when)
	let leaving: Animation[] = []
	const inner = children(() => (mounted() ? p.children : undefined))
	const els = () => inner.toArray().filter((e): e is HTMLElement => e instanceof HTMLElement)
	createEffect(
		on(
			() => !!p.when,
			(now, was) => {
				if (now) {
					leaving.forEach(a => a.cancel())
					leaving = []
					setMounted(true)
					// After the elements are in the page: started earlier, Chromium leaves them on the first frame.
					if (p.in && was !== undefined) queueMicrotask(() => els().forEach(e => animate(e, p.in!, p.ms ?? 480, p.feel ?? 'spring')))
				} else if (was) {
					const list = els()
					if (!list.length || !world.motion) return setMounted(false)
					leaving = list.map(e => animate(e, p.out ?? [{ opacity: 1 }, { opacity: 0 }], 200, 'firm', { fill: 'forwards' }))
					leaving[0].onfinish = () => setMounted(false)
				}
			},
		),
	)
	return inner as unknown as JSX.Element
}

/** Rows that change place slide there. Offsets, not screen positions, so scrolling never sets it off. */
export function flow(el: HTMLElement, track: () => unknown) {
	const places = new Map<Element, number>()
	createEffect(() => {
		track()
		queueMicrotask(() => {
			for (const c of el.children as unknown as HTMLElement[]) {
				const was = places.get(c)
				const y = c.offsetTop
				if (was === undefined && places.size) animate(c, [{ opacity: 0, transform: 'translateY(-10px) scale(.97)' }, { opacity: 1, transform: 'none' }], 460)
				else if (was !== undefined && Math.abs(was - y) > 1) animate(c, [{ transform: `translateY(${was - y}px)` }, { transform: 'none' }], 520)
				places.set(c, y)
			}
			for (const k of places.keys()) if (k.parentElement !== el) places.delete(k)
		})
	})
}

/** A number that follows its target like a weight on a spring; used for things under the finger. */
export function springy(start: number, onMove: (v: number) => void, stiffness = 260, damping = 24) {
	let x = start
	let v = 0
	let to = start
	let id = 0
	let last = 0
	const step = (t: number) => {
		const dt = Math.min((t - (last || t - 16)) / 1000, 0.032)
		last = t
		for (let i = 0; i < 2; i++) {
			v += (-stiffness * (x - to) - damping * v) * (dt / 2)
			x += v * (dt / 2)
		}
		const done = Math.abs(v) < 0.02 && Math.abs(x - to) < 0.02
		if (done) x = to
		onMove(x)
		id = done ? 0 : requestAnimationFrame(step)
	}
	const api = {
		get value() {
			return x
		},
		set(target: number, now = !world.motion) {
			to = target
			if (now) {
				x = target
				v = 0
				cancelAnimationFrame(id)
				id = 0
				return onMove(x)
			}
			if (!id) ((last = 0), (id = requestAnimationFrame(step)))
		},
		push(speed: number) {
			v = speed
		},
	}
	onCleanup(() => cancelAnimationFrame(id))
	return api
}
