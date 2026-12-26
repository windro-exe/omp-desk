import { batch, createMemo, createSignal, For, Show } from 'solid-js'
import { Lettering } from './line'
import { ompTheme } from './Overlays'
import { Choice, stand, Swatch } from './parts'
import { prefs, setPref } from './prefs'
import { state, wide } from './store'
import { allThemes, GREY, theme } from './theme'
import { Icon, rank } from './ui'
import { ripple, world } from './world'

/** `` is the app's own grey, `omp` whatever omp itself uses. */
const label = (name: string) => (name === 'omp' ? 'Follow omp' : name.replace(/[-_]/g, ' ').replace(/^./, c => c.toUpperCase()))

/** The new colours spread from where you pressed. A theme brings its own accent. */
export function wearTheme(name: string, e?: MouseEvent) {
	const [x, y] = [e?.clientX || innerWidth / 2, e?.clientY || innerHeight / 2]
	const change = () => batch(() => (setPref('theme', name === GREY ? '' : name), setPref('accent', '')))
	const start = (document as any).startViewTransition?.bind(document)
	if (!start || !world.motion) return change()
	const root = document.documentElement
	root.classList.add('spreading')
	const t = start(change)
	t.ready.then(() => {
		const far = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y))
		root.animate({ clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${far}px at ${x}px ${y}px)`] }, { duration: 720, easing: 'cubic-bezier(.3,.1,.1,1)', pseudoElement: '::view-transition-new(root)' })
	}).catch(() => {})
	t.finished.finally(() => (root.classList.remove('spreading'), ripple(x, y, 0.7)))
}

export function Faces(p: { names: string[] }) {
	return (
		<For each={p.names}>
			{n => (
				<button type="button" aria-pressed={(prefs.theme || GREY) === n} onClick={e => wearTheme(n, e)}>
					<Swatch look={theme(n === 'omp' ? ompTheme() : n)} />
					<span>{label(n)}</span>
				</button>
			)}
		</For>
	)
}

export function Themes() {
	const [q, setQ] = createSignal('')
	const [kind, setKind] = createSignal<'all' | 'dark' | 'light'>('all')
	const names = createMemo(() => (state.themes, [GREY, 'omp', ...allThemes().map(t => t.name).filter(n => n !== GREY)]))
	const list = createMemo(() => rank(names().filter(n => kind() === 'all' || theme(n === 'omp' ? ompTheme() : n).light === (kind() === 'light')), q(), label))
	return (
		<section class="page themes" aria-label="Themes">
			<header class="page-head">
				<Lettering as="h1" text="themes" size={wide() ? 42 : 36} draw />
				<Choice label="Kind" value={kind()} options={[['all', 'All'], ['dark', 'Dark'], ['light', 'Light']]} onChange={setKind} />
				<label class="find big"><Icon name="search" size={17} /><input type="search" placeholder={`Search ${names().length} themes`} aria-label="Search themes" value={q()} onInput={e => setQ(e.currentTarget.value)} /></label>
			</header>
			<div class="atlas" ref={stand(() => ({ quiet: 0.9, radius: 20 }))}><Faces names={list()} /></div>
			<Show when={!list().length}><p class="none">No theme matches “{q()}”.</p></Show>
		</section>
	)
}
