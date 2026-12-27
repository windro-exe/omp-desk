import { createEffect, createMemo, createSignal, For, Match, on, onCleanup, onMount, Show, Switch } from 'solid-js'
import { loadAdded } from './addons'
import { Chat } from './Chat'
import { CommandHost } from './Commands'
import { Drawer } from './Drawer'
import { onKey } from './keys'
import { MapView, prepareMap } from './Map'
import { Names } from './Names'
import { Presence } from './motion'
import { sheetPull } from './swipe'
import { ompTheme, Overlays, Pair } from './Overlays'
import { warm } from './crossing'
import { watchUpdates } from './update'
import { watcher } from './watch'
import { boxTab, doomed, earlier, setBoxTab, overlay, page, panel, place, question, setOverlay, setPage, setPanel, setPlace, setSheet, sheet, split, margin, setMargin } from './panel'
import { Pi, stand } from './parts'
import { Plugins } from './Plugins'
import { moving, prefs, setPref } from './prefs'
import { Settings } from './Settings'
import { act, isDesktop, setToasts, state, tabOf, openTabs, titleOf, toasts, view, wide, leave } from './store'
import { Beacon, Carried, Sidebar, watchDone } from './Sidebar'
import { Start } from './Start'
import { GREY, paint, painted, theme } from './theme'
import { Themes } from './Themes'
import { Icon, IconButton, Tip } from './ui'
import { startWorld, wake, world } from './world'

const win = () => (window as any).__TAURI__.window.getCurrentWindow()

/** Shown again with every message, which puts messages above whichever dialog opened last. */
const raise = (el: HTMLDivElement) =>
	createEffect(() => {
		overlay(), question()
		const some = toasts().length > 0
		queueMicrotask(() => {
			if (!el.isConnected) return
			el.hidePopover()
			if (some) el.showPopover()
		})
	})

const WindowControls = () => (
	<div class="window-controls">
		<button type="button" aria-label="Minimize" onClick={() => win().minimize()}>
			<svg viewBox="0 0 10 10"><path d="M0 5h10" /></svg>
		</button>
		<button type="button" aria-label="Maximize" onClick={() => win().toggleMaximize()}>
			<svg viewBox="0 0 10 10"><path d="M.5.5h9v9h-9z" /></svg>
		</button>
		<button type="button" class="close" aria-label="Close" onClick={() => win().close()}>
			<svg viewBox="0 0 10 10"><path d="M0 0l10 10M10 0L0 10" /></svg>
		</button>
	</div>
)

const Home = () => (
	<section class="home" aria-label="Home">
		<div class="home-in">
			<Pi />
			<Start />
		</div>
	</section>
)

/** Drag, or arrow keys, to resize the panel beside it. */
function Handle(p: { pref: 'sidebarWidth' | 'drawerWidth'; side: 1 | -1; min: number; max: number }) {
	const [held, setHeld] = createSignal(false)
	const put = (w: number) => setPref(p.pref, Math.round(Math.min(p.max, Math.max(p.min, w))))
	const down = (e: PointerEvent) => {
		const el = e.currentTarget as HTMLElement
		const [x, w] = [e.clientX, prefs[p.pref]]
		el.setPointerCapture(e.pointerId)
		setHeld(true)
		const move = (m: PointerEvent) => put(w + (m.clientX - x) * p.side)
		el.addEventListener('pointermove', move)
		el.addEventListener('lostpointercapture', () => (setHeld(false), el.removeEventListener('pointermove', move)), { once: true })
	}
	return <div class="grip" classList={{ left: p.side === 1, held: held() }} role="separator" aria-orientation="vertical" aria-label="Resize" aria-valuenow={prefs[p.pref]} tabindex="0" onPointerDown={down} onKeyDown={e => /^Arrow(Left|Right)$/.test(e.key) && put(prefs[p.pref] + (e.key === 'ArrowRight' ? 16 : -16) * p.side)} />
}

const LINK: Record<string, [string, string?]> = { connecting: ['Connecting…'], lost: ['Connection lost', 'Trying again…'], refused: ['No longer paired'] }
const WIDTH = { narrow: '640px', medium: '816px', wide: '980px', full: '100%' }
const ROOM = { compact: 0.72, comfortable: 1, roomy: 1.34 }

export function App() {
	let canvas!: HTMLCanvasElement
	onMount(() => (painted.recolour = startWorld(canvas) as () => void)())
	createEffect(() => {
		state.themes
		const name = prefs.theme === 'omp' ? ompTheme() : prefs.theme || GREY
		if (prefs.theme === 'omp' && state.settings) localStorage.setItem('omp.theme', name)
		paint(theme(name), prefs.accent || undefined)
	})
	createEffect(() => {
		const root = document.documentElement
		root.style.setProperty('--size', `${prefs.size}px`)
		root.style.setProperty('--column', WIDTH[prefs.width])
		root.style.setProperty('--room', `${ROOM[prefs.density]}`)
		root.style.setProperty('--sans', `${prefs.sans ? `"${prefs.sans}", ` : ''}"Instrument Sans Variable", system-ui, sans-serif`)
		root.style.setProperty('--mono', `${prefs.mono ? `"${prefs.mono}", ` : ''}"JetBrains Mono Variable", ui-monospace, monospace`)
		root.dataset.motion = moving() ? 'on' : 'off'
		world.motion = moving()
		wake(900)
	})
	// Dots cover the ground only where nothing has to be read.
	const home = () => !page() && !view()
	createEffect(() => {
		Object.assign(world.want, { land: home() ? 1 : 0, letter: home() ? 1 : 0 })
		wake(2600)
	})
	createEffect(() => state.sessionsLoaded && state.link === 'open' && loadAdded().catch(e => console.warn('plugins', e.message)))
	createEffect(() => state.sessionsLoaded && isDesktop && requestIdleCallback(() => prepareMap()))
	createEffect(() => view() && requestIdleCallback(warm))
	createEffect(() => ((world.alive = openTabs().filter(t => t.busy || t.asks.length).length), wake()))
	watchDone()
	createEffect(() => watcher?.shows((!page() && view()?.tab) || ''))
	onMount(watchUpdates)
	// Whatever is opened next is meant to be seen.
	createEffect(on(() => state.current, id => (id && setPage(''), setSheet(false)), { defer: true }))
	createEffect(() => (document.title = view() ? `${tabOf(view())?.asks.length ? '● ' : ''}${titleOf(view()!).slice(0, 60)}` : 'omp'))
	addEventListener('keydown', onKey)
	onCleanup(() => removeEventListener('keydown', onKey))

	// The message box closes with the conversation it belongs to.
	createEffect(on(() => [state.current, page()], () => setBoxTab(), { defer: true }))

	// On a phone, Back closes whatever is on top instead of leaving the app.
	const layered = () => !wide() && (!!overlay() || !!panel() || sheet() || !!boxTab() || margin() || !!doomed() || !!earlier())
	let ours = false
	const back = () => {
		if (ours) return void (ours = false) // the step the app took back itself, below
		const top = [...document.querySelectorAll('dialog[open]')].at(-1)
		if (top) top.dispatchEvent(new Event('cancel', { cancelable: true }))
		else if (boxTab()) setBoxTab()
		else if (page() === 'settings' && place()) setPlace(place().split('/').slice(0, -1).join('/'))
		else if (margin() && !overlay() && !panel() && !sheet()) setMargin(false)
		else (setOverlay(''), setSheet(false), !wide() && setPanel(''))
		if (layered()) history.pushState('layer', '') // for what is still open underneath
	}
	sheetPull()
	addEventListener('popstate', back)
	onCleanup(() => removeEventListener('popstate', back))
	let pushed = false
	// Judged once things settle: closing the session list to open a page is one step, not a Back.
	createEffect(on(layered, () => queueMicrotask(() => {
		if (layered() === pushed) return
		if ((pushed = !pushed)) history.pushState('layer', '')
		else if (history.state === 'layer') ((ours = true), history.back())
	}), { defer: true }))

	const shown = createMemo(() => (wide() && split().includes(state.current) && split().every(id => state.views[id]) ? split() : view() ? [state.current] : []), [] as string[], { equals: (a, b) => a.join() === b.join() })
	const bench = () => !!view() && !!panel() && !page()
	return (
		<>
			<canvas ref={canvas} class="world" aria-hidden="true" />
			<Show when={state.link !== 'unpaired'} fallback={<Pair />}>
				<div
					class="app"
					classList={{ desktop: isDesktop, narrow: !wide(), 'has-bench': bench() && wide() }}
					style={wide() ? { '--side': `${prefs.sidebar ? prefs.sidebarWidth : 78}px`, '--bench': bench() ? `min(${prefs.drawerWidth}px, 46vw, max(280px, 100vw - var(--side) - 440px))` : '0px' } : undefined}
				>
					<Show when={wide()}><Sidebar /></Show>
					<main class="stage">
						<header class="top" data-tauri-drag-region ref={stand(() => ({ quiet: wide() ? 0 : 0.9, radius: 0 }))}>
							<Show when={!wide()}><IconButton icon="panel-left" label="Sessions" onClick={() => setSheet(true)} /></Show>
							<Show when={state.link === 'open'} fallback={
								<p class="banner" role="status">
									<Icon name="wifi-off" size={14} />
									<span>{LINK[state.link]?.[0]}<Show when={LINK[state.link]?.[1]}>{t => <small>{t()}</small>}</Show></span>
									<Show when={state.link === 'refused' && !isDesktop}>
										<button type="button" class="link" onClick={leave}>Pair again</button>
									</Show>
									<Show when={state.link === 'lost' && !isDesktop}>
										<button type="button" class="link" aria-label="Switch to another computer" onClick={() => setOverlay('hosts')}>Switch</button>
									</Show>
								</p>
							}>
								<Beacon />
							</Show>
							<Show when={!wide()}><IconButton icon="map" label="Map" active={page() === 'map'} onClick={() => setOverlay(page() === 'map' ? '' : 'map')} /></Show>
						</header>
						<Switch fallback={<Home />}>
							<Match when={page() === 'settings'}><Settings /></Match>
							<Match when={page() === 'themes'}><Themes /></Match>
							<Match when={page() === 'plugins'}><Plugins /></Match>
							<Match when={page() === 'map'}><MapView /></Match>
							<Match when={shown().length}>
								<div class="chats" classList={{ split: shown().length > 1 }}><For each={shown()}>{id => <Chat v={state.views[id]} />}</For></div>
							</Match>
						</Switch>
					</main>
					<Presence when={bench()} in={wide() ? [{ opacity: 0, transform: 'translateX(60px)' }, { opacity: 1, transform: 'none' }] : [{ transform: 'translateY(100%)' }, { transform: 'none' }]} out={wide() ? [{ opacity: 1 }, { opacity: 0, transform: 'translateX(40px)' }] : [{ transform: 'none' }, { transform: 'translateY(100%)' }]}>
						<Show when={view()}><Drawer v={view()!} /></Show>
					</Presence>
					<Show when={!wide() && bench()}><div class="scrim" onClick={() => setPanel('')} /></Show>
					<Show when={wide() && prefs.sidebar}><Handle pref="sidebarWidth" side={1} min={230} max={420} /></Show>
					<Show when={wide() && bench()}><Handle pref="drawerWidth" side={-1} min={320} max={760} /></Show>
				</div>
				<Show when={!wide()}>
					<Show when={sheet()}><div class="scrim" onClick={() => setSheet(false)} /></Show>
					<Presence when={sheet()} in={[{ transform: 'translateX(-100%)' }, { transform: 'none' }]} out={[{ transform: 'none' }, { transform: 'translateX(-100%)' }]} feel="firm">
						<div class="sheet"><Sidebar /></div>
					</Presence>
				</Show>
				<Overlays />
				<Names />
				<CommandHost />
				<Carried />
			</Show>
			<Show when={isDesktop}><WindowControls /></Show>
			<Tip />
			<div ref={raise} popover="manual" class="toasts" role="status" aria-live="polite">
				<For each={toasts()}>
					{t => (
						<button type="button" class={`toast ${t.level}`} onClick={() => (setToasts(l => l.filter(x => x.id !== t.id)), t.run && act((async () => t.run!())()))}>
							<Icon name={t.level === 'info' ? 'info' : 'triangle-alert'} size={14} />
							{typeof t.text === 'function' ? t.text() : t.text}
						</button>
					)}
				</For>
			</div>
		</>
	)
}
