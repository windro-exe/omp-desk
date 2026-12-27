// The sessions: what waits for you on top, then every project with its open and its saved ones. One plate runs after the pointer from row to row.
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from 'solid-js'
import { once } from './Asks'
import { cross } from './crossing'
import { ACTIONS, shortcutText } from './keys'
import { Island, Mark, type Mood } from './line'
import { flow, springy } from './motion'
import { offered, told } from './update'
import { askText, overlay, page, setDoomed, setEarlier, setOverlay, setPlace, setSheet, setSplit } from './panel'
import { copying, offer, reveal } from './Names'
import { prefs, setPref } from './prefs'
import { instruct } from './settings/Instructions'
import { openTabs, act, answer, ask, busy, closeView, command, copyPath, here, hostName, hosts, isDesktop, isHidden, isPinned, loadSessions, nameOf, newSession, openSession, restart, set, state, titleOf, view, viewOfTab, wide, type Session, type Tab, type View } from './store'
import { ago, Icon, IconButton, Menu, rank, strip, type Choice } from './ui'
import { rippleFrom, wake, world } from './world'

const samePath = (a: string, b: string) => a.replace(/\\/g, '/').toLowerCase() === b.replace(/\\/g, '/').toLowerCase()

export async function renameSession(v: View) {
	const name = (await askText('Rename session', titleOf(v).slice(0, 80)))?.trim()
	if (name) act(command(v.id, 'set_session_name', { name }).then(loadSessions))
}

/** Sessions that finished while you were looking at something else. */
export const [done, setDone] = createSignal<string[]>([])
/** Call once: notices when a session in the background comes to its end. */
export function watchDone() {
	let was = new Map<string, boolean>()
	createEffect(() => {
		const here = page() ? '' : view()?.tab
		const now = new Map(openTabs().map(t => [t.id, t.busy]))
		const ended = [...now].filter(([id, busy]) => !busy && was.get(id) && id !== here).map(([id]) => id)
		was = now
		setDone(l => {
			const next = [...l.filter(id => id !== here && now.has(id) && !now.get(id)), ...ended.filter(id => !l.includes(id))]
			return next.length === l.length && next.every((x, i) => x === l[i]) ? l : next
		})
	})
}
export const tabMood = (t?: Tab): Mood => (!t ? 'idle' : t.asks.length ? 'ask' : t.busy ? 'busy' : done().includes(t.id) ? 'done' : 'idle')
export const mood = (): Mood => (openTabs().some(t => t.asks.length) ? 'ask' : openTabs().some(t => t.busy) ? 'busy' : 'idle')
export const sessionOf = (t: Tab) => state.sessions.find(s => s.path === t.path)
export const tabTitle = (t: Tab) => {
	const v = viewOfTab(t.id)
	const s = sessionOf(t)
	return (v?.items.length ? titleOf(v) : s?.title || s?.first) || `New in ${nameOf(t.cwd)}`
}
export const tabDoes = (t: Tab) => (t.asks.length ? strip(t.asks[0].title ?? 'Needs your answer').split('\n')[0] : t.busy ? viewOfTab(t.id)?.activity || 'Working' : done().includes(t.id) ? 'Finished' : 'Ready')

export const goHome = (e?: MouseEvent) => (cross(e), setSheet(false), setOverlay(''), set('current', ''))
export function open(s: { path?: string | null; cwd: string; tab?: string }) {
	setSheet(false)
	setOverlay('')
	return act(openSession(s))
}

/** What is looked for in the list, and the session under the pointer there: the map shows both. */
export const [find, setFind] = createSignal('')
export const [pointed, setPointed] = createSignal('')

/** Carry a session out of the list; dropping it on a conversation opens it beside that one. */
type Carry = { name: string; seed: string; x: number; y: number; over: boolean }
const [carried, setCarried] = createSignal<Carry>()
function carry(s: { path?: string | null; cwd: string; tab?: string }, name: string, seed: string, e: PointerEvent) {
	if (e.button || e.pointerType === 'touch' || !wide()) return
	const [x0, y0] = [e.clientX, e.clientY]
	const beside = view()?.id
	const here = () => (s.tab ? view()?.tab === s.tab : view()?.path === s.path)
	const move = (m: PointerEvent) => {
		if (!carried() && Math.hypot(m.clientX - x0, m.clientY - y0) < 7) return
		const r = document.querySelector('.stage')!.getBoundingClientRect()
		setCarried({ name, seed, x: m.clientX, y: m.clientY, over: !!beside && !page() && !here() && m.clientX > r.x && m.clientX < r.right })
	}
	const up = () => {
		removeEventListener('pointermove', move)
		removeEventListener('pointerup', up)
		removeEventListener('pointercancel', up)
		if (carried()?.over) open(s).then(() => state.current !== beside && setSplit([beside!, state.current]))
		setTimeout(() => setCarried(undefined)) // after the click that ends the drag
	}
	addEventListener('pointermove', move)
	addEventListener('pointerup', up)
	addEventListener('pointercancel', up)
}
export const Carried = () => (
	<Show when={carried()}>
		{c => (
			<div class="carried" classList={{ over: c().over }} style={{ transform: `translate(${c().x}px, ${c().y}px)` }}>
				<Island seed={c().seed} size={32} mood="busy" />
				<span>{c().over ? 'Open beside' : c().name}</span>
			</div>
		)}
	</Show>
)

const menuFor = (s: Session) => () => {
	const pinned = isPinned(s)
	const older = s.versions ?? []
	const v = Object.values(state.views).find(v => v.path === s.path)
	return [
		{ label: pinned ? 'Unpin' : 'Pin', icon: pinned ? 'pin-off' : 'pin', run: () => setPref('pins', pinned ? prefs.pins.filter(x => x !== s.id && !older.some(v => v.id === x)) : [...prefs.pins, s.id]) },
		v && { label: 'Rename', icon: 'pencil', run: () => renameSession(v) },
		older.length > 0 && { label: 'Earlier versions', icon: 'history', hint: `${older.length}`, run: () => setEarlier(s) },
		{ label: 'Copy file path', icon: 'copy', run: () => copyPath(s.path) },
		!!v?.tab && !busy(v) && { label: 'Reload this session', icon: 'refresh-cw', run: () => act(restart(v.id)) },
		v && { label: v.tab ? 'Close and stop omp' : 'Close', icon: 'x', apart: true, run: () => act(closeView(v.id)) },
		{ label: 'Delete', icon: 'trash-2', danger: true, apart: !v, run: () => setDoomed({ path: s.path, name: s.title || s.first || 'Untitled' }) },
	]
}

function Live(p: { t: Tab }) {
	const v = () => viewOfTab(p.t.id)
	const here = () => !page() && !!v() && v()!.id === state.current
	const seed = () => p.t.path ?? v()?.id ?? p.t.id
	const a = () => p.t.asks[0]
	const reply = (value: string) => (v() ? answer(v()!.id, a(), { value }) : act(ask('send', { tab: p.t.id, frame: { type: 'extension_ui_response', id: a().id, value } })))
	const where = () => ({ path: p.t.path, cwd: p.t.cwd, tab: p.t.id })
	return (
		<li class={`live ${tabMood(p.t)}${here() ? ' here' : ''}`} ref={el => offer(el, () => (s => (s ? menuFor(s)() : []))(sessionOf(p.t)))}>
			<button type="button" class="live-open lit" data-hover aria-current={here() ? 'page' : undefined} data-tip={tabTitle(p.t)} data-side={wide() && !prefs.sidebar ? 'right' : 'down'} data-cut onPointerDown={e => carry(where(), tabTitle(p.t), seed(), e)} onClick={() => !carried() && open(where())}>
				<Island seed={seed()} size={28} mood={tabMood(p.t)} />
				<span class="live-text">
					<b>{tabTitle(p.t)}</b>
					<Show when={tabDoes(p.t)} keyed>{t => <small class="swap">{t}</small>}</Show>
				</span>
			</button>
			<Show when={sessionOf(p.t)} fallback={<IconButton icon="x" label="Close" size={13} onClick={() => act(v() ? closeView(v()!.id) : ask('close', { tab: p.t.id }))} />}>
				{s => <Menu label="Session actions" class="icon-button" choices={menuFor(s())}><Icon name="ellipsis" size={14} /></Menu>}
			</Show>
			{/* Only this one call, and only with what would run in plain sight. */}
			<Show when={a() && !here() && prefs.sidebar && once(a())}>
				{yes => (
					<div class="live-ask">
						<code>{strip(a().title).split('\n').slice(1).join('\n').trim() || strip(a().title)}</code>
						<button type="button" class="button small" onClick={() => reply(yes())}>Approve once</button>
						<button type="button" class="button small bare" onClick={() => reply('Deny')}>Deny</button>
					</div>
				)}
			</Show>
		</li>
	)
}

/** 1 for a session of just now, 0 for one of two months ago. */
const fresh = (at: number) => Math.max(0, 1 - Math.log1p(Math.max(0, Date.now() - at) / 3.6e6) / Math.log(1440)).toFixed(2)

function Row(p: { s: Session }) {
	const here = () => !page() && view()?.path === p.s.path
	const name = () => p.s.title || p.s.first || 'Untitled'
	return (
		<li class="row" ref={el => offer(el, menuFor(p.s))} classList={{ here: here() }} onPointerEnter={() => setPointed(p.s.path)} onPointerLeave={() => setPointed('')}>
			<button type="button" class="row-open" data-hover aria-current={here() ? 'page' : undefined} data-tip={name()} data-side="down" data-cut onPointerDown={e => carry(p.s, name(), p.s.path, e)} onClick={() => !carried() && open(p.s)}>
				<Island seed={p.s.path} size={24} />
				<i class="when" style={{ '--k': fresh(p.s.modified) }} />
				<span>{name()}</span>
				<time>{ago(p.s.modified)}</time>
			</button>
			<Menu label="Session actions" class="icon-button" choices={menuFor(p.s)}><Icon name="ellipsis" size={14} /></Menu>
		</li>
	)
}

export function Sidebar() {
	let list!: HTMLDivElement
	let hover!: HTMLElement
	const rail = () => wide() && !prefs.sidebar
	const [limit, setLimit] = createSignal<Record<string, number>>({})
	const shown = createMemo(() => state.sessions.filter(s => !isHidden(s)))
	const rest = createMemo(() => shown().filter(s => !openTabs().some(t => t.path === s.path)))
	const pinned = createMemo(() => rest().filter(isPinned))
	// Only what waits for you leaves its project and stands on top.
	const waiting = createMemo(() => openTabs().filter(t => t.asks.length))
	const groups = createMemo(() => {
		const by = new Map<string, { tabs: Tab[]; saved: Session[] }>()
		const at = (cwd: string) => {
			const key = [...by.keys()].find(k => samePath(k, cwd)) ?? cwd
			if (!by.has(key)) by.set(key, { tabs: [], saved: [] })
			return by.get(key)!
		}
		// A project keeps its place by its newest session, open or not; one that was never saved is the newest.
		for (const t of openTabs()) if (!sessionOf(t)) at(t.cwd)
		for (const s of shown()) {
			const t = openTabs().find(t => t.path === s.path)
			if (t) at(t.cwd)
			else if (!isPinned(s)) at(s.cwd).saved.push(s)
		}
		for (const t of openTabs()) if (!t.asks.length) at(t.cwd).tabs.push(t)
		for (const [k, g] of by) if (!g.tabs.length && !g.saved.length) by.delete(k)
		return by
	})
	const folders = createMemo(() => [...groups().keys()], [], { equals: (a, b) => a.join('|') === b.join('|') })
	/** The folder of the user is where sessions without a project run. */
	const project = (cwd: string) => (state.home && samePath(cwd, state.home) ? 'No project' : nameOf(cwd))
	const found = createMemo(() => rank(shown(), find(), s => `${s.title ?? ''} ${s.first} ${nameOf(s.cwd)}`).slice(0, 80))
	const isClosed = (cwd: string) => prefs.closedGroups.some(x => samePath(x, cwd))
	const begin = (cwd: string) => (isClosed(cwd) && toggle(cwd), setSheet(false), setOverlay(''), act(newSession(cwd)))
	const toggle = (cwd: string) => (setPref('closedGroups', isClosed(cwd) ? prefs.closedGroups.filter(x => !samePath(x, cwd)) : [...prefs.closedGroups, cwd]), wake(700))

	onMount(() => {
		let over = false
		const y = springy(0, v => (hover.style.transform = `translateY(${v}px)`), 520, 38)
		const h = springy(0, v => (hover.style.height = `${v}px`), 520, 40)
		list.addEventListener('pointerover', e => {
			const el = (e.target as Element).closest('li')?.querySelector<HTMLElement>('[data-hover]')
			if (!el || e.pointerType === 'touch') return
			const r = el.getBoundingClientRect()
			y.set(r.y - list.getBoundingClientRect().y + list.scrollTop, !over || !world.motion)
			h.set(r.height, !over || !world.motion)
			over = true
			hover.style.opacity = '1'
		})
		list.addEventListener('pointerleave', () => ((over = false), (hover.style.opacity = '0')))
	})
	return (
		<nav class="side" classList={{ rail: rail() }} aria-label="Sessions">
			<header class="side-head" data-tauri-drag-region>
				<button type="button" class="brand" aria-label="Home" data-tip="Home" data-side={rail() ? 'right' : 'down'} onClick={goHome}><Mark size={26} mood={mood()} /></button>
				<span class="spacer" data-tauri-drag-region />
				<IconButton icon="map" label="Map" tip={rail() ? 'right' : 'down'} active={overlay() === 'map'} onClick={() => (setSheet(false), setOverlay(overlay() === 'map' ? '' : 'map'))} />
				<Show when={wide()}><IconButton icon="panel-left" label={rail() ? 'Widen' : 'Narrow'} tip={rail() ? 'right' : 'down'} onClick={() => (setPref('sidebar', !prefs.sidebar), wake(900))} /></Show>
			</header>
			<Show when={!isDesktop && hosts().find(h => h.key === here()?.key)}>
				{h => <button type="button" class="host-now" aria-label={`Computer: ${hostName(h())}. Switch`} onClick={() => (setSheet(false), setOverlay('hosts'))}><Icon name="monitor" size={16} /><span>{hostName(h())}</span><Icon name="chevron-down" size={14} /></button>}
			</Show>
			<button type="button" class="new lit" aria-label="New session" data-tip={rail() ? 'New session' : undefined} data-side="right" onClick={goHome}>
				<Icon name="plus" size={17} />
				<span>New session</span>
				<kbd>{shortcutText('home')}</kbd>
			</button>
			<label class="find">
				<Icon name="search" size={15} />
				<input type="search" placeholder="Find" aria-label="Search sessions" value={find()} onInput={e => setFind(e.currentTarget.value)} onFocus={() => rail() && setPref('sidebar', true)} />
			</label>
			<div ref={list} class="side-list">
				<i ref={hover} class="hover-plate" />
				<Show when={!find()} fallback={<ul><For each={found()} fallback={<li class="empty">Nothing matches “{find()}”.</li>}>{s => <Row s={s} />}</For></ul>}>
					<ul ref={el => flow(el, () => waiting().map(t => t.id).join())} class="lives"><For each={waiting()}>{t => <Live t={t} />}</For></ul>
					<Show when={pinned().length}>
						<section class="group">
							<h2>Pinned</h2>
							<ul><For each={pinned()}>{s => <Row s={s} />}</For></ul>
						</section>
					</Show>
					<Show when={!state.sessionsLoaded}>
						<div class="skeleton" aria-label="Loading sessions"><For each={[70, 90, 55, 80, 62, 88]}>{w => <i style={{ width: `${w}%` }} />}</For></div>
					</Show>
					<For each={folders()}>
						{cwd => {
							const closed = () => isClosed(cwd)
							const mine = () => groups().get(cwd)?.saved ?? []
							const tabs = () => groups().get(cwd)?.tabs ?? []
							const max = () => limit()[cwd] ?? (rail() ? 3 : 5)
							return (
								<section class="group" classList={{ closed: closed() }}>
									<h2 ref={el => offer(el, () => [
										{ label: 'New session here', icon: 'plus', run: () => begin(cwd) },
										project(cwd) !== 'No project' && { label: 'Project instructions', icon: 'book-open', run: () => (setSheet(false), instruct(cwd)) },
										isDesktop && { label: `Open in ${state.explorer}`, icon: 'folder-open', apart: true, run: () => reveal(cwd) },
										{ ...(copying('Copy path', cwd) as object), apart: !isDesktop } as Choice,
										{ label: closed() ? 'Show sessions' : 'Hide sessions', icon: closed() ? 'chevron-down' : 'chevron-right', apart: true, run: () => toggle(cwd) },
									])}>
										<button type="button" aria-expanded={!closed()} data-tip={cwd} data-side="down" onClick={() => toggle(cwd)}>
											<Icon name={closed() ? 'folder' : 'folder-open'} size={16} />
											<span>{project(cwd)}</span>
											<Icon name="chevron-down" size={13} />
										</button>
										<IconButton icon="plus" size={14} label={`New session in ${project(cwd)}`} onClick={() => begin(cwd)} />
									</h2>
									{/* Without its name there is nothing to open a project with, so what runs in it stays. */}
									<Show when={rail()}><ul class="lives"><For each={tabs()}>{t => <Live t={t} />}</For></ul></Show>
									<div class="fold">
										<div>
											<Show when={!rail()}><ul ref={el => flow(el, () => tabs().map(t => t.id).join())} class="lives"><For each={tabs()}>{t => <Live t={t} />}</For></ul></Show>
											<ul ref={el => flow(el, () => mine().slice(0, max()).map(s => s.path).join())}><For each={mine().slice(0, max())}>{s => <Row s={s} />}</For></ul>
											<Show when={mine().length > max() && !rail()}>
												<button type="button" class="older" onClick={() => setLimit({ ...limit(), [cwd]: max() + 20 })}>{mine().length - max()} older</button>
											</Show>
										</div>
									</div>
								</section>
							)
						}}
					</For>
					<Show when={state.sessionsLoaded && !shown().length && !openTabs().length && !rail()}>
						<p class="empty">No saved sessions yet. Start one in any folder.</p>
					</Show>
				</Show>
			</div>
			<Show when={offered() && page() !== 'settings'}>
				<button type="button" class="host-now fresh" onClick={() => (setSheet(false), setPlace('updates'), setOverlay('settings'))}><Icon name="download" size={16} /><span>{told()!.news!.v} is here</span><Icon name="chevron-right" size={14} /></button>
			</Show>
			<Dock rail={rail()} />
		</nav>
	)
}

/** Icons that rise to meet the pointer. */
function Dock(p: { rail: boolean }) {
	let box!: HTMLDivElement
	const items: [string, string, 'settings' | 'themes' | 'plugins' | 'providers' | 'usage' | 'phone'][] = [['settings', 'Settings', 'settings'], ['palette', 'Themes', 'themes'], ['puzzle', 'Plugins', 'plugins'], ['key-round', 'Providers', 'providers'], ['gauge', 'Usage limits', 'usage'], ['smartphone', 'Phone', 'phone']]
	const near = (e: PointerEvent) => {
		if (!world.motion || e.pointerType === 'touch') return
		for (const b of box.children as unknown as HTMLElement[]) {
			const r = b.getBoundingClientRect()
			const d = Math.abs(p.rail ? e.clientY - r.y - r.height / 2 : e.clientX - r.x - r.width / 2)
			b.style.setProperty('--near', Math.max(0, 1 - d / 74).toFixed(3))
		}
	}
	return (
		<div ref={box} class="side-dock" onPointerMove={near} onPointerLeave={() => [...box.children].forEach(b => (b as HTMLElement).style.setProperty('--near', '0'))}>
			<For each={items.filter(i => i[2] !== 'phone' || isDesktop)}>{([icon, label, to]) => <IconButton icon={icon} label={label} tip={p.rail ? 'right' : 'up'} size={18} active={overlay() === to} onClick={() => (setSheet(false), setOverlay(overlay() === to ? '' : to))} />}</For>
			<Show when={wide()} fallback={<IconButton icon="command" label="Commands" size={18} onClick={() => setOverlay('palette')} />}>
				<IconButton icon="refresh-cw" label="Reload the app" tip={p.rail ? 'right' : 'up'} size={18} onClick={() => ACTIONS.find(a => a.id === 'reload')!.run()} />
			</Show>
		</div>
	)
}

/** News from the other sessions. It opens, says it, and closes again. */
export function Beacon() {
	const elsewhere = (t: Tab) => page() !== '' || view()?.tab !== t.id
	const asking = createMemo(() => openTabs().find(t => t.asks.length && elsewhere(t)))
	const [ended, setEnded] = createSignal<string>()
	createEffect(on(done, (now, was) => {
		const id = now.find(x => !was?.includes(x))
		if (!id) return
		setEnded(id)
		const timer = setTimeout(() => setEnded(), 6000)
		onCleanup(() => clearTimeout(timer))
	}, { defer: true }))
	const news = () => asking() ?? openTabs().find(t => t.id === ended() && done().includes(t.id))
	return (
		<div class="beacon" classList={{ open: !!news() }} role="status">
			<Show when={news()} keyed>
				{t => (
					<div class="beacon-news">
						<Island seed={t.path ?? viewOfTab(t.id)?.id ?? t.id} size={32} mood={tabMood(t)} />
						<span><b>{tabTitle(t)}</b><small>{tabDoes(t)}</small></span>
						<button type="button" class="button small" onClick={e => (rippleFrom(e.currentTarget), open({ path: t.path, cwd: t.cwd, tab: t.id }))}>Look</button>
					</div>
				)}
			</Show>
		</div>
	)
}
