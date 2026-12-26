// omp's own lettering. Each letter is a bare path; stroking it several times, wide to narrow, in ink and
// ground turns it into parallel lines.
import { createEffect, createMemo, For, on, onMount } from 'solid-js'
import { Dynamic } from 'solid-js/web'
import { beat } from './world'

const BOWL = 'M10 -5A5 5 0 1 0 0 -5A5 5 0 1 0 10 -5'
const HOOK = 'M10 -10V1A5 5 0 0 1 5 6H1.5'
export const G: Record<string, [number, ...string[]]> = {
	a: [10, BOWL, 'M10 -10V0'], b: [10, 'M0 -16V0', BOWL], c: [8.6, 'M8.6 -8.5A5 5 0 1 0 8.6 -1.5'], d: [10, BOWL, 'M10 -16V0'],
	e: [10, 'M0.2 -5H10A5 5 0 1 0 8.6 -1.5'], f: [6.5, 'M7 -16H6.5A4 4 0 0 0 2.5 -12V0', 'M-0.5 -10H6.5'], g: [10, BOWL, HOOK],
	h: [10, 'M0 -16V0', 'M0 -5A5 5 0 0 1 10 -5V0'], i: [0, 'M0 -10V0', 'M0 -15.4V-15.39'], j: [3, 'M3 -10V2A4 4 0 0 1 -1 6', 'M3 -15.4V-15.39'],
	k: [8.6, 'M0 -16V0', 'M8 -10L0.4 -4.2', 'M3.4 -6.4L8.6 0'], l: [0, 'M0 -16V0'], m: [17, 'M0 -10V0', 'M0 -5.7A4.25 4.25 0 0 1 8.5 -5.7V0', 'M8.5 -5.7A4.25 4.25 0 0 1 17 -5.7V0'],
	n: [10, 'M0 -10V0', 'M0 -5A5 5 0 0 1 10 -5V0'], o: [10, BOWL], p: [10, 'M0 -10V6', BOWL], q: [10, BOWL, 'M10 -10V6'],
	r: [5.5, 'M0 -10V0', 'M0 -5A5 5 0 0 1 5 -10H5.5'], s: [7.5, 'M7.2 -10H2.5A2.5 2.5 0 0 0 2.5 -5H5A2.5 2.5 0 0 1 5 0H0.2'],
	t: [6.5, 'M2.5 -15V-4A4 4 0 0 0 6.5 0', 'M-0.5 -10H6.5'], u: [10, 'M0 -10V-5A5 5 0 0 0 10 -5', 'M10 -10V0'], v: [10, 'M0 -10L5 0L10 -10'],
	w: [16, 'M0 -10V-4A4 4 0 0 0 8 -4V-10', 'M8 -4A4 4 0 0 0 16 -4V-10'], x: [9, 'M0 -10L9 0', 'M9 -10L0 0'], y: [10, 'M0 -10V-5A5 5 0 0 0 10 -5', HOOK],
	z: [8.5, 'M0 -10H8.5L0 0H8.5'],
	'0': [10, 'M10 -10.5V-5A5 5 0 0 1 0 -5V-10.5A5 5 0 0 1 10 -10.5'], '1': [4, 'M0 -13L4 -15.5V0'], '2': [9, 'M0 -11.5A4.5 4.5 0 0 1 9 -11C9 -7 0 -4 0 0H9'],
	'3': [9, 'M0 -15.5H9L4 -9.6A4.8 4.8 0 1 1 0 -2'], '4': [10, 'M7.5 0V-15.5L0 -4H10'], '5': [9, 'M8.5 -15.5H1V-9H4.4A4.5 4.5 0 0 1 4.4 0H0'],
	'6': [10, BOWL, 'M0 -5C0 -11 4 -14 7 -15.5'], '7': [9, 'M0 -15.5H9L3 0'], '8': [9, 'M4.5 -8.6A3.45 3.45 0 1 0 4.5 -15.5A3.45 3.45 0 1 0 4.5 -8.6', 'M4.5 -8.6A4.3 4.3 0 1 0 4.5 0A4.3 4.3 0 1 0 4.5 -8.6'],
	'9': [10, 'M10 -10.5A5 5 0 1 0 0 -10.5A5 5 0 1 0 10 -10.5', 'M10 -10.5C10 -5 6 -1.5 3 0'],
	π: [15, 'M0 -8.4C0.8 -9.6 1.6 -10 3 -10H15', 'M4.6 -10V-4C4.6 -2 3.8 -0.8 2.6 0', 'M10.8 -10V-3A3 3 0 0 0 14.6 -0.6'],
	'.': [0, 'M0 0V0.01'], ',': [0, 'M0 0V0.01', 'M0 0L-1 3'], '-': [6, 'M0 -5H6'], '?': [9, 'M0 -11.5A4.5 4.5 0 1 1 6 -7.2C4.8 -6.6 4.5 -6 4.5 -4.6', 'M4.5 0V0.01'], '!': [0, 'M0 -16V-5.6', 'M0 0V0.01'], "'": [0, 'M0 -16V-13'],
}
const WIDE = 4.6

export function Lettering(p: { text: string; size?: number; class?: string; lines?: 1 | 2 | 3; draw?: boolean; as?: 'h1' | 'h2' | 'span' }) {
	const lines = () => p.lines ?? 1
	// Ink, ground, ink, ground, ink: each a little narrower than the last.
	const layers = () => Array.from({ length: lines() * 2 - 1 }, (_, i) => ({ ink: i % 2 === 0, w: lines() === 1 ? 1.7 : WIDE * (1 - i / (lines() * 2 - 0.7)) }))
	let order = 0
	const words = () => {
		order = 0
		return p.text.toLowerCase().split(' ')
	}
	return (
		<Dynamic component={p.as ?? 'span'} class={`lettering ${p.class ?? ''}`} aria-label={p.text}>
			<For each={words()}>{word => {
				let x = 0
				const parts = [...word].flatMap(ch => {
					const [w, ...paths] = G[ch] ?? G['.']
					const here = x + WIDE / 2
					x += w + WIDE + 1.1
					const n = order++
					return paths.map(d => ({ d, x: here, n }))
				})
				const w = x - 1.1
				const h = p.size ?? 40
				return (
					<svg viewBox={`-0.4 -19 ${w + 0.8} 28.5`} style={{ height: `${h}px`, width: `${((w + 0.8) * h) / 28.5}px` }} classList={{ drawn: p.draw }} aria-hidden="true">
						<For each={layers()}>
							{l => (
								<g class={l.ink ? 'ink' : 'gap'} stroke-width={l.w}>
									<For each={parts}>{s => <path d={s.d} transform={`translate(${s.x} 0)`} pathLength="1" style={{ '--n': s.n }} />}</For>
								</g>
							)}
						</For>
					</svg>
				)
			}}</For>
		</Dynamic>
	)
}

// ---- emblems: every session has its own round of dots, grown from its name ----

const seeded = (text: string) => {
	let h = 2166136261
	for (const c of text) h = Math.imul(h ^ c.charCodeAt(0), 16777619)
	return () => ((h = Math.imul(h ^ (h >>> 15), 2246822507)), (h = Math.imul(h ^ (h >>> 13), 3266489909)), ((h ^= h >>> 16) >>> 0) / 4294967296)
}
export type Mood = 'idle' | 'busy' | 'ask' | 'done' | 'failed'
export function Island(p: { seed: string; size?: number; mood?: Mood; class?: string }) {
	let path!: SVGPathElement
	const n = (p.size ?? 28) < 32 ? 5 : (p.size ?? 28) < 70 ? 7 : 11
	const step = 48 / n
	const dots = createMemo(() => {
		const r = seeded(p.seed)
		const [a, b, c, d] = [r() * 6.28, r() * 6.28, 1.6 + r() * 2, r() * 6.28]
		return Array.from({ length: n * n }, (_, i) => {
			const [x, y] = [((i % n) + 0.5) / n * 2 - 1, (Math.floor(i / n) + 0.5) / n * 2 - 1]
			const size = 0.5 + 0.28 * Math.sin((x * Math.cos(a) + y * Math.sin(a)) * c + b) + 0.28 * Math.sin((x * Math.cos(d) - y * Math.sin(d)) * 3.4 + a)
			return { x: (x + 1) * 24, y: (y + 1) * 24, far: Math.hypot(x, y), size: p.mood === 'failed' ? (Math.abs(Math.abs(x) - Math.abs(y)) < 0.1 ? 0.8 : 0.16) : Math.max(0.34, Math.min(1, size)) }
		}).filter(o => o.far < 1.02)
	})
	// Kept outside the memo: the last paint comes when the emblem is already leaving.
	let shown: ReturnType<typeof dots> = []
	const paint = (f: (far: number) => number) => path.setAttribute('d', shown.map(o => {
		const r = (o.size * f(o.far) * step * 0.47).toFixed(2)
		return `M${(o.x - +r).toFixed(2)} ${o.y.toFixed(2)}a${r} ${r} 0 1 0 ${+r * 2} 0a${r} ${r} 0 1 0 ${-r * 2} 0`
	}).join(''))
	const rest = () => paint(() => 1)
	createEffect(on(dots, d => ((shown = d), rest())))
	// Working: a swell runs outwards. Asking: the whole round breathes.
	beat(() => p.mood === 'busy', t => paint(far => 0.78 + 0.3 * Math.sin(t * 4 - far * 3)), rest)
	beat(() => p.mood === 'ask', t => paint(() => 0.86 + 0.2 * Math.sin(t * 3.4)), rest)
	return <svg class={`island ${p.mood ?? 'idle'} ${p.class ?? ''}`} width={p.size ?? 28} height={p.size ?? 28} viewBox="0 0 48 48" aria-hidden="true"><path ref={path} /></svg>
}

// What omp turns over in its head: a question, code, itself, an idea.
const THOUGHTS = [
	' ### |#   #|    #|  ## |  #  |     |  #  ',
	'  # #  | #   # |#     #| #   # |  # #  ',
	' ######|# #  # |  #  # |  #  # | ##  ##',
	' ### |#   #|#   #| # # | ### |     |  #  '
].map(t => {
	const rows = t.split('|')
	const at = rows.flatMap((r, y) => [...r].flatMap((c, x) => (c === '#' ? [[17 + (x - (rows[0].length - 1) / 2) * 4, 17 + (y - (rows.length - 1) / 2) * 4]] : [])))
	return Array.from({ length: 18 }, (_, i) => at[i % at.length])
})
/** Dots that keep rearranging themselves into the next thought. */
export function Swarm() {
	let path!: SVGPathElement
	let from = -1
	const paint = (t: number) => {
		if (from < 0) from = t
		const n = (t - from) / 1.15
		const [a, b] = [THOUGHTS[Math.floor(n) % 4], THOUGHTS[(Math.floor(n) + 1) % 4]]
		path.setAttribute('d', a.map((p, i) => {
			// Each dot leaves a little after the one before it, on a curve of its own.
			const k = Math.max(0, Math.min(1, ((n % 1) - 0.42 - i * 0.009) / 0.42))
			const e = k * k * (3 - 2 * k)
			const [dx, dy, away] = [b[i][0] - p[0], b[i][1] - p[1], Math.sin(Math.PI * e) * (i % 2 ? 0.55 : -0.55)]
			const r = 1.55 - Math.sin(Math.PI * e) * 0.5
			return `M${(p[0] + dx * e - dy * away - r).toFixed(2)} ${(p[1] + dy * e + dx * away).toFixed(2)}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`
		}).join(''))
	}
	onMount(() => paint(0))
	onMount(() => (from = -1))
	beat(() => true, paint)
	return <svg class="swarm" viewBox="0 0 34 34" width="34" height="34" aria-hidden="true"><path ref={path} /></svg>
}

/** The mark: π, which glows while omp works. */
export function Mark(p: { size?: number; mood?: Mood }) {
	let svg!: SVGSVGElement
	const glow = (f: (i: number) => string) => [...svg.children].forEach((g, i) => (g as SVGGElement).style.setProperty('--e', f(i)))
	beat(() => p.mood === 'busy' || p.mood === 'ask', t => glow(i => `${Math.round(50 - 50 * Math.cos(t * 3.4 - i * 0.8))}%`), () => glow(() => '0%'))
	return (
		<svg ref={svg} class={`mark ${p.mood ?? 'idle'} ${(p.size ?? 26) < 40 ? 'small' : ''}`} viewBox="-3.4 -14 21.8 18" style={{ height: `${p.size ?? 26}px` }} aria-hidden="true">
			<For each={[0]}>
				{i => (
					<g class={i % 2 ? 'gap' : 'ink'} style={{ '--i': i }}>
						<For each={G.π.slice(1) as string[]}>{d => <path d={d} />}</For>
					</g>
				)}
			</For>
		</svg>
	)
}
