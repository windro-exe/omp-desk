// The page for updates: omp's own sign in halftone dots, which fills up as the new version comes in.
import { createEffect, For, onCleanup, onMount, Show } from 'solid-js'
import { art, sample } from './dots'
import { G, Lettering } from './line'
import { act } from './store'
import { look, looked, offered, take, told, whole } from './update'
import { ago, Icon } from './ui'
import { world } from './world'

const N = 33
const [, ...PI] = G.π
const sign = sample(art(PI.map(d => `<path d="${d}"/>`).join(''), 'fill="none" stroke="#000" stroke-width="2.7" stroke-linecap="round" stroke-linejoin="round"').replace('0 0 24 24', '-3.5 -16 22 22'), N)

/** `level` is how much of the sign is there, 0 to 1. While `busy`, rings of dots run out from it. */
function Filling(p: { level: number; busy: boolean }) {
	let el!: HTMLCanvasElement
	let frame = 0
	let ink: number[] = []
	let at = p.level
	const draw = (now: number) => {
		frame = 0
		const size = el.clientWidth * devicePixelRatio
		if (!size) return
		if (el.width !== Math.round(size)) el.width = el.height = Math.round(size)
		const c = el.getContext('2d')!
		const css = getComputedStyle(el)
		const [fg, accent] = ['--fg', '--accent'].map(v => css.getPropertyValue(v))
		at = world.motion ? at + (p.level - at) * 0.09 : p.level
		c.clearRect(0, 0, size, size)
		c.setTransform(size / N, 0, 0, size / N, 0, 0)
		ink.forEach((a, i) => {
			const [x, y] = [(i % N) + 0.5, Math.floor(i / N) + 0.5]
			const far = Math.hypot(x - N / 2, y - N / 2) / (N / 2)
			// The top of what is there dissolves over three rows.
			const full = Math.min(1, Math.max(0, (y - (N * 0.8 - at * N * 0.62)) / 3 + (at > 0.995 ? 1 : 0)))
			const ring = p.busy && world.motion ? Math.max(0, Math.sin(far * 11 - now / 260)) ** 3 * (1 - far) : 0
			const r = a > 0.15 ? a * (0.27 + 0.19 * full) : Math.max(0, 1 - far) * 0.13 + ring * 0.2
			if (r < 0.04) return
			c.globalAlpha = a > 0.15 ? 0.3 + 0.7 * full : 0.28
			c.fillStyle = a > 0.15 && full > 0.5 ? accent : fg
			c.beginPath()
			c.arc(x, y, r, 0, 7)
			c.fill()
		})
		c.setTransform(1, 0, 0, 1, 0, 0)
		if ((p.busy && world.motion) || Math.abs(p.level - at) > 0.002) frame = requestAnimationFrame(draw)
	}
	const wake = () => (frame ||= requestAnimationFrame(draw))
	onMount(() => sign.then(a => ((ink = a), wake())))
	createEffect(() => (p.level, p.busy, wake()))
	onCleanup(() => cancelAnimationFrame(frame))
	return <canvas ref={el} aria-hidden="true" />
}

const mb = (n: number) => `${(n / 1e6).toFixed(1)} MB`

export function Updates() {
	const step = () => told()?.step ?? 'idle'
	const news = () => told()?.news
	const busy = () => step() === 'check' || step() === 'get'
	const failed = () => step() === 'failed'
	const size = () => news()?.files[whole() ? 'omp-desk.apk' : 'web.zip']?.[0] ?? 0
	const title = () => (step() === 'get' ? 'On its way' : step() === 'ready' ? 'Starting it' : step() === 'check' ? 'Looking for a new version' : failed() && !offered() ? 'Could not look' : offered() ? 'A new version is here' : looked() ? 'You have the newest version' : 'Not looked yet')
	const says = () => {
		if (step() === 'get') return `${mb(told()!.done)} of ${mb(told()!.total)}`
		if (failed()) return told()!.error
		if (offered() && told()!.bad === news()!.v) return 'It did not start last time, so you are on the one before.'
		if (whole()) return `${mb(size())}. This one changes the app itself, so Android asks you before it installs.`
		if (offered()) return `${mb(size())}. The page starts anew; your sessions go on.`
		return looked() ? `Looked ${ago(looked())}` : ''
	}
	return (
		<div class="up">
			<Filling level={step() === 'get' ? told()!.done / (told()!.total || 1) : offered() ? 0 : 1} busy={busy()} />
			<div class="versions">
				<Lettering text={told()?.version ?? ''} size={34} />
				<Show when={offered()}><Icon name="arrow-right" size={18} /><Lettering text={news()!.v} size={34} draw /></Show>
			</div>
			<h1>{title()}</h1>
			<p role="status" classList={{ bad: failed() }}>{says()}</p>
			<Show when={offered()} fallback={<button type="button" class="button" disabled={busy()} onClick={() => act(look())}>Look again</button>}>
				<button type="button" class="button primary" disabled={busy() || step() === 'ready'} onClick={() => act(take())}>{failed() ? 'Try again' : whole() ? 'Get and install' : 'Update'}</button>
			</Show>
			<Show when={news()}>{n => (
				<section>
					<h2>New in {n().v}<time>{n().date}</time></h2>
					<ul><For each={n().notes}>{t => <li>{t}</li>}</For></ul>
				</section>
			)}</Show>
			<small>Looked for at GitHub and checked before use.</small>
		</div>
	)
}
