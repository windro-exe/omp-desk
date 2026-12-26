// Pictures drawn in halftone dots: icons, the logos of providers, and a letter for a provider without a logo.
import { onMount } from 'solid-js'
import logos from './logos.json'
import { Icon } from './ui'
import { world } from './world'

const drawn = new Map<string, Promise<number[]>>()
/** How full each of the n × n dots is. */
export const sample = (svg: string, n: number) =>
	new Promise<number[]>((ok, no) => {
		const img = new Image()
		img.onload = () => {
			const c = Object.assign(document.createElement('canvas'), { width: n * 4, height: n * 4 }).getContext('2d')!
			c.drawImage(img, 0, 0, n * 4, n * 4)
			const d = c.getImageData(0, 0, n * 4, n * 4).data
			ok(Array.from({ length: n * n }, (_, i) => {
				let a = 0
				for (let y = 0; y < 4; y++) for (let x = 0; x < 4; x++) a += d[((Math.floor(i / n) * 4 + y) * n * 4 + (i % n) * 4 + x) * 4 + 3]
				return a / 4080
			}))
		}
		img.onerror = no
		img.src = `data:image/svg+xml,${encodeURIComponent(svg)}`
	})

/** The dots grow in from the middle, part under the pointer and close again. */
function Dots(p: { key: string; art: () => string; n: number; size: number; class?: string }) {
	const { n } = p
	let el!: SVGPathElement
	let hold!: HTMLElement
	let ink: number[] = []
	let mouse: [number, number] | undefined
	let last: [number, number] | undefined
	let near = 0
	let grown = world.motion ? 0 : 1
	let frame = 0
	const draw = () => {
		frame = 0
		const goal = mouse ? 1 : 0
		near += (goal - near) * (world.motion ? 0.16 : 1)
		grown = Math.min(1, grown + 0.035)
		el.setAttribute('d', ink.map((a, i) => {
			let [x, y] = [(i % n) + 0.5, Math.floor(i / n) + 0.5]
			const late = Math.hypot(x - n / 2, y - n / 2) / n
			let r = (a > 0.12 ? 0.2 + a * 0.3 : 0) * (1 - (1 - Math.min(1, Math.max(0, grown * 1.7 - late))) ** 3)
			if (last && near > 0.01) {
				const [dx, dy] = [x - last[0], y - last[1]]
				const far = Math.hypot(dx, dy) || 1
				const push = Math.max(0, 1 - far / (n / 3)) * near
				x += (dx / far) * push * 1.6
				y += (dy / far) * push * 1.6
				r *= 1 + push * 0.5
			}
			return `M${(x - r).toFixed(2)} ${y.toFixed(2)}a${r.toFixed(2)} ${r.toFixed(2)} 0 1 0 ${(2 * r).toFixed(2)} 0a${r.toFixed(2)} ${r.toFixed(2)} 0 1 0 ${(-2 * r).toFixed(2)} 0`
		}).join(''))
		if (Math.abs(goal - near) > 0.01 || mouse || grown < 1) frame = requestAnimationFrame(draw)
	}
	const wake = () => (frame ||= requestAnimationFrame(draw))
	onMount(() => {
		if (!drawn.has(p.key)) drawn.set(p.key, sample(p.art(), n))
		drawn.get(p.key)!.then(a => ((ink = a), wake()), () => {})
		const box = hold.closest<HTMLElement>('.sx-title, button, li') ?? hold
		box.addEventListener('pointermove', e => {
			const r = hold.getBoundingClientRect()
			last = mouse = [((e.clientX - r.x) / r.width) * n, ((e.clientY - r.y) / r.height) * n]
			wake()
		})
		box.addEventListener('pointerleave', () => ((mouse = undefined), wake()))
	})
	return <i ref={hold} class={`sx-dots ${p.class ?? ''}`} style={{ width: `${p.size}px`, height: `${p.size}px` }} aria-hidden="true"><svg viewBox={`0 0 ${n} ${n}`}><path ref={el} /></svg></i>
}

export const art = (inside: string, more = '') => `<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96" viewBox="0 0 24 24" ${more}>${inside}</svg>`
export function DotIcon(p: { name: string; size: number }) {
	const icon = (<Icon name={p.name} />) as SVGElement
	return <Dots key={p.name} n={19} size={p.size} art={() => art(icon.innerHTML, 'fill="none" stroke="#000" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"')} />
}

const LOGOS = Object.entries(logos).sort((a, b) => b[0].length - a[0].length)
/** `kimi-code-global` carries the logo of `kimi`. */
export const logoOf = (id: string) => LOGOS.find(([k]) => id === k || id.startsWith(`${k}-`))
export function Logo(p: { id: string; size: number; on?: boolean }) {
	const n = p.size < 50 ? 17 : 23
	const [key, shape] = logoOf(p.id) ?? [`=${p.id[0]}`, `<text x="12" y="19.5" text-anchor="middle" font-family="system-ui, sans-serif" font-weight="800" font-size="23">${/\w/.test(p.id[0]) ? p.id[0] : '•'}</text>`]
	return <Dots class={p.on ? 'logo on' : 'logo'} key={`${key} ${n}`} n={n} size={p.size} art={() => art(shape)} />
}

/** From one point to several: dotted curves with a wave of light running along them. */
const W = 320
export function Wires(p: { to: number }) {
	const lines = () => {
		const ends = p.to > 1 ? Array.from({ length: p.to }, (_, i) => [((i + 0.5) / p.to) * W, 0]) : [[W / 2, -26], [W / 2, 26]]
		const pull = p.to > 1 ? [0.62, 0.4] : [0.16, 0.84] // the last curve leaves straight down, a pair of bows leaves sideways
		return ends.map(([x, bow]) => {
			const from = W / 2 + (x - W / 2) * 0.16 + bow / 5
			// Even steps along the curve: walk it finely and drop a dot whenever the last one is far enough.
			const dots: [number, number][] = []
			for (let i = 0, was = [NaN, NaN]; i <= 200; i++) {
				const t = i / 200
				const u = 1 - t
				const at: [number, number] = [u ** 3 * from + 3 * u * u * t * (from + bow) + 3 * u * t * t * (x + bow) + t ** 3 * (x + bow / 5), 3 + 58 * (3 * u * u * t * pull[0] + 3 * u * t * t * pull[1] + t ** 3)]
				if (!(Math.hypot(at[0] - was[0], at[1] - was[1]) < 6.6)) dots.push((was = at) as [number, number])
			}
			return dots
		})
	}
	return (
		<svg class="wires" viewBox={`0 0 ${W} 64`} aria-hidden="true">
			{lines().map((dots, k) => dots.map(([x, y], i) => <circle cx={x} cy={y} r="1.5" style={{ '--i': i, '--k': k }} />))}
		</svg>
	)
}
