// Everything the interface knows, and the few functions that change it.
import { batch, createRoot, createSignal } from 'solid-js'
import { createStore, produce, reconcile } from 'solid-js/store'
import type { Extra } from './Attach'
import { applyFrame, cutOff, fromEntries, note, stillLive, type Convo } from './convo'
import { Link, type Endpoint, type LinkState } from './link'
import { strip as unmarked } from './marks'
import { prefs, setPref } from './prefs'
import { setUserThemes } from './theme'
import { copyText } from './ui'
import { onWatch, watcher, watching } from './watch'

export type Tab = { id: string; cwd: string; path: string | null; service?: boolean; ready: boolean; busy: boolean; title: string | null; asks: any[]; chrome: any[] }
export type Session = { path: string; id: string; cwd: string; title: string | null; first: string; modified: number; size: number; fork?: string; hidden?: boolean; versions?: { path: string; id: string; last: number; said: string }[] }

/** One open conversation. It may be only a saved file (`tab` unset) until something needs omp itself. */
export type View = Convo & {
	id: string
	cwd: string
	path?: string
	tab?: string
	starting: boolean
	loading: boolean
	more: boolean
	leaf?: string
	/** omp's `get_state` reply. */
	st: any
	stats: any
	commands: any[]
	agents: Record<string, any>
	todos: any[]
	queue: { steering: string[]; followUp: string[]; liveSteered?: number }
	asks: any[]
	status: Record<string, string>
	widgets: Record<string, string[]>
	btw: any[]
	/** Waiting in the message box; they stay while you look at something else. */
	images: Image[]
	extras: Extra[]
	/** Prompts handed to omp that it has not echoed yet. */
	sending: string[]
	activity: string
	/** The spoken conversation, while there is one. */
	live?: { phase: string; input: number; output: number; said: { role: string; turn: number; text: string }[] }
	git?: { branch: string; status: string; stat: string }
}

type State = {
	link: LinkState | 'unpaired'
	home: string
	sep: string
	/** What opens folders on the computer, by name. */
	explorer: string
	omp: string
	tabs: Tab[]
	sessions: Session[]
	sessionsLoaded: boolean
	views: Record<string, View>
	current: string
	settings: Record<string, any> | null
	themes: number
}
export const [state, set] = createStore<State>({
	link: 'connecting', home: '', sep: '/', explorer: '', omp: '', tabs: [], sessions: [], sessionsLoaded: false, views: {}, current: '', settings: null, themes: 0,
})

export type Toast = { id: number; level: string; text: string | (() => string); run?: () => void }
export const [toasts, setToasts] = createSignal<Toast[]>([])
let toastId = 0
/** `run` is what a tap on it does. Gives back what takes it away; one that stays waits for that. */
export function toast(text: Toast['text'], level = 'error', { run, stays }: { run?: () => void; stays?: boolean } = {}) {
	const id = ++toastId
	const away = () => void setToasts(t => t.filter(x => x.id !== id))
	// Said once is enough, when several things fail for one reason.
	setToasts(t => [...t.filter(x => x.text !== text).slice(-3), { id, level, text, run }])
	if (!stays) setTimeout(away, level === 'error' || run ? 8000 : 4000)
	return away
}
/** Runs a user action; a failure becomes a toast instead of vanishing. */
export const act = <T>(p: Promise<T>) => p.catch(e => void toast(e.message))

/** The desktop window is trusted by the host; a phone brings the key from its pairing link. */
const desktop = (globalThis as any).__OMP__ as Endpoint | undefined
export const isDesktop = !!desktop

let link: Link | undefined
/** `id` and `op` are the request's own, so no argument may be called that. */
export const ask = <T = any>(op: string, args?: { id?: never; op?: never; [k: string]: unknown }) => (link ? link.request<T>(op, args) : Promise.reject(new Error('Not connected'))).catch((e: Error) => {
	// The phone's page can be newer than the app it talks to.
	throw e.message.startsWith('Unknown request') ? new Error('omp desk on your computer is too old for this. Update it there: Settings, Updates.') : e
})

export function parsePairing(input: string): Endpoint | undefined {
	try {
		const u = new URL(input.trim())
		const key = new URLSearchParams(u.hash.slice(1)).get('k')
		if (key && /^[\w-]{43}$/.test(key)) return { url: `${u.protocol === 'https:' ? 'wss' : 'ws'}://${u.host}/ws`, key }
	} catch {
		// Not a link.
	}
}

/** The pairing link in whatever was pasted: with words around it, broken over two lines, or with its signs encoded on the way. */
export function pairingIn(text: string) {
	for (const t of [text, text.replace(/\s+/g, '')]) {
		const found = /https?:\/\/[^\s/#%]+\/?(?:#|%23)k(?:=|%3D)[\w-]{43}(?![\w-])/i.exec(t)
		if (found) return parsePairing(found[0].replace(/%23/, '#').replace(/%3D/i, '='))
	}
}

/** Whether a phone that opens this link would reach this computer: the whole way out and back, with the key. */
export const reaches = (to: string) => new Promise<boolean>(done => {
	const end = (yes: boolean) => (clearTimeout(late), probe.stop(), done(yes))
	const late = setTimeout(() => end(false), 12000)
	// No phone may ask this, and being told so takes the right key.
	const probe = new Link(parsePairing(to)!, { state: s => s === 'open' && setTimeout(() => probe.request('remote').then(() => end(true), e => end(e.message !== 'Connection lost'))), event: () => {} })
})

/** The computers this phone was paired with. */
export type Host = Endpoint & { name?: string }
export const addressOf = (h: Endpoint) => new URL(h.url).host
export const hostName = (h: Host) => h.name || addressOf(h)
/** The key says which computer it is, so a new address replaces the old one. A new key at the same address is that computer paired again. */
export const withHost = (list: Host[], to: Host): Host[] => {
	const rest = list.filter(h => h.url !== to.url || h.key === to.key)
	return rest.some(h => h.key === to.key) ? rest.map(h => (h.key === to.key ? { ...h, ...to } : h)) : [...rest, to]
}
const readHosts = (): Host[] => {
	try {
		return JSON.parse(localStorage.getItem('omp.hosts') ?? '[]')
	} catch {
		return []
	}
}
export const [hosts, setHostList] = createSignal<Host[]>(readHosts())
const setHosts = (list: Host[]) => (setHostList(list), localStorage.setItem('omp.hosts', JSON.stringify(list)))
/** The one in use. */
export const [here, setHere] = createSignal<Endpoint>()

/** Goes to a computer. The app starts afresh, so nothing of the last one is mixed in. */
export function join(to: Endpoint) {
	if (location.protocol === 'https:' && to.url.startsWith('ws:')) return toast('This page came over https, so it can only reach https addresses. The Android app can reach both.')
	localStorage.setItem('omp.pair', JSON.stringify({ url: to.url, key: to.key, me: to.me }))
	location.reload()
}
/** Disconnects. The computer stays in the list. */
export function leave() {
	link?.stop()
	localStorage.removeItem('omp.pair')
	location.reload()
}
export function forget(h: Host) {
	setHosts(hosts().filter(x => x.key !== h.key))
	if (here()?.key === h.key) leave()
}

export function connect(to?: Endpoint) {
	if (!to && !desktop) {
		to = parsePairing(location.href)
		if (to) history.replaceState(null, '', location.pathname)
		else to = JSON.parse(localStorage.getItem('omp.pair') ?? 'null') ?? undefined
	}
	to ??= desktop
	if (!to) return watcher?.to(''), set('link', 'unpaired')
	if (!desktop) {
		localStorage.setItem('omp.pair', JSON.stringify(to))
		setHosts(withHost(hosts(), to))
		setHere(to)
	}
	link?.stop()
	link = new Link(to, { state: onLink, event: onEvent }, () => watching().on)
}

/** What the computer knows this phone by. */
const ownName = () => {
	const name = localStorage.getItem('omp.me') ?? btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(18)))).replace(/\+/g, '-').replace(/\//g, '_')
	localStorage.setItem('omp.me', name)
	return name
}

/** Goes to the session of a pressed notification, once there is a connection to see it over. */
function openTold() {
	const to = state.link === 'open' && state.sessionsLoaded && watcher?.opens()
	if (!to) return
	const s = JSON.parse(to)
	act(openSession({ ...s, tab: state.tabs.some(t => t.id === s.tab) ? s.tab : undefined }))
}
onWatch(openTold)

async function onLink(s: LinkState) {
	set('link', s)
	if (s !== 'open') {
		// Their answers went to the old connection. What was typed is left out: omp did get it, and failing it would invite sending it twice.
		for (const r of replies.values()) if (!/^(prompt|bash)$/.test(r.type)) r.fail(new Error('Connection lost'))
		return replies.clear()
	}
	try {
		const hello = await ask('hello')
		if (!desktop && !here()!.me) {
			// The link's key is for pairing. This phone gets one of its own, so the computer can forget it alone.
			const mine = await ask('enroll', { me: ownName() }).catch(() => undefined) // omp desk before 0.6 has only the one key
			if (mine) {
				setHosts(hosts().filter(h => h.key !== here()!.key && h.name !== hello.name))
				return connect({ url: here()!.url, key: mine.key, me: mine.id, name: hello.name } as Host)
			}
		}
		// Not before its own key: that is the only one the computer lets the app stay connected with.
		if (here()?.me) watcher?.to(JSON.stringify({ ...here(), name: hello.name, agent: navigator.userAgent }))
		setUserThemes(hello.themes)
		if (!desktop && hello.name) setHosts(withHost(hosts(), { ...here()!, name: hello.name }))
		batch(() => {
			set({ home: hello.home, sep: hello.sep, explorer: hello.explorer ?? 'the file manager', omp: hello.omp, themes: state.themes + 1 })
			onTabs(hello.tabs)
		})
		// Anything missed while disconnected is in the file and in omp's own state.
		for (const v of Object.values(state.views)) {
			setView(v.id, 'sending', [])
			// After a restart of the computer's app the session runs again under another tab.
			const tab = v.tab ?? hello.tabs.find((t: Tab) => t.path && t.path === v.path)?.id
			if (tab) (setView(v.id, 'tab', tab), act(sync(v.id)))
		}
		await loadSessions()
		const back = sessionStorage.getItem('omp.back')
		sessionStorage.removeItem('omp.back')
		if (back) {
			const s = JSON.parse(back)
			act(openSession({ ...s, tab: hello.tabs.find((t: Tab) => t.path === s.path)?.id }))
		}
		openTold()
		set('settings', reconcile(await ask('settings')))
	} catch (e: any) {
		if (state.link === 'open') toast(e.message)
	}
}

/** omp may start a title with a Nerd Font icon, which only a patched terminal font can draw. */
export const readable = (title: string) => title.replace(/[\uE000-\uF8FF\u{F0000}-\u{10FFFD}]/gu, '').trim()

export async function loadSessions() {
	const list = await ask<Session[]>('sessions')
	set('sessions', reconcile(list.map(s => ({ ...s, title: readable(s.title ?? '') })), { key: 'path' }))
	set('sessionsLoaded', true)
}
let sessionsTimer = 0
const refreshSessions = () => {
	clearTimeout(sessionsTimer)
	sessionsTimer = window.setTimeout(() => loadSessions().catch(() => {}), 600)
}

// ---- events from the host ----

const replies = new Map<string, { type: string; ok: (v: any) => void; fail: (e: Error) => void }>()
const readyWaiters = new Map<string, { ok: () => void; fail: (e: Error) => void }[]>()

function onTabs(tabs: Tab[]) {
	set('tabs', reconcile(tabs, { key: 'id' }))
	for (const t of tabs) {
		const v = viewOfTab(t.id)
		if (v) {
			// Only this side knows about links to open; the host's list never has them.
			setView(v.id, 'asks', reconcile([...v.asks.filter(a => a.method === 'open_url'), ...t.asks], { key: 'id' }))
			if (t.path && v.path !== t.path) setView(v.id, 'path', t.path)
		}
		if (t.ready) {
			for (const w of readyWaiters.get(t.id) ?? []) w.ok()
			readyWaiters.delete(t.id)
		}
	}
	for (const v of Object.values(state.views)) {
		if (v.tab && !tabs.some(t => t.id === v.tab)) (setView(v.id, { tab: undefined, starting: false, asks: [], activity: '' }), cutOff(convo(v.id)))
	}
}

// Deltas arrive far faster than the screen refreshes; one batch per frame keeps typing smooth.
let queue: any[] = []
function onEvent(e: any) {
	if (e.ev === 'frame' && e.frame.type !== 'response') {
		queue.push(e)
		if (queue.length === 1) document.hidden ? setTimeout(flush, 100) : requestAnimationFrame(flush)
		return
	}
	flush()
	if (e.ev === 'frame') {
		const id = e.frame.id.split(':').pop()
		const w = replies.get(id)
		replies.delete(id)
		e.frame.success ? w?.ok(e.frame.data) : w?.fail(new Error(e.frame.error))
	} else if (e.ev === 'tabs') {
		onTabs(e.tabs)
		refreshSessions()
	} else if (e.ev === 'deleted') {
		const v = Object.values(state.views).find(v => v.path === e.path)
		if (v) drop(v.id)
		loadSessions()
	} else if (e.ev === 'answered') {
		const v = viewOfTab(e.tab)
		if (v) setView(v.id, 'asks', (a: any[]) => a.filter(x => x.id !== e.id))
	} else if (e.ev === 'exit') {
		for (const w of readyWaiters.get(e.tab) ?? []) w.fail(new Error(e.detail || `omp stopped (code ${e.code})`))
		readyWaiters.delete(e.tab)
		const v = viewOfTab(e.tab)
		if (v && e.unexpected) note(convo(v.id), 'error', e.detail || `Exit code ${e.code}`, 'omp stopped')
	}
}
function flush() {
	const events = queue
	queue = []
	batch(() => {
		for (const e of events) {
			const v = viewOfTab(e.tab)
			if (v) onFrame(v, e.frame)
		}
	})
}

export const setView: any = (id: string, ...rest: any[]) => (set as any)('views', id, ...rest)
const convo = (id: string) => (...a: any[]) => setView(id, ...a)
export const viewOfTab = (tab: string) => Object.values(state.views).find(v => v.tab === tab)
export const view = () => state.views[state.current] as View | undefined
export const tabOf = (v?: View) => state.tabs.find(t => t.id === v?.tab)
export const busy = (v?: View) => !!v?.starting || !!v?.sending.length || !!v?.st?.isStreaming || !!v?.st?.isCompacting

const activityOf: Record<string, (f: any) => string> = {
	agent_start: () => 'Thinking',
	turn_start: () => 'Thinking',
	tool_execution_start: f => f.intent || `Running ${f.toolName}`,
	auto_compaction_start: () => 'Compacting context',
	manual_compaction_start: () => 'Compacting context',
	auto_retry_start: () => 'Waiting to retry',
	advisor_catchup_start: () => 'Waiting for the advisor',
}

/** While a command runs from its own dialog, its output is shown there and not in the conversation. */
export const [capture, setCapture] = createSignal<{ view: string; lines: string[]; running: boolean }>()
export async function runCommand(id: string, line: string) {
	setCapture({ view: id, lines: [], running: true })
	try {
		await ensure(id)
		const path = state.views[id].path
		const r = await rpc(id, 'prompt', { message: line })
		await loadState(id)
		if (state.views[id].path !== path) await reload(id)
		return r?.agentInvoked !== false
	} finally {
		setCapture(c => c && { ...c, running: false })
	}
}

/** omp says so through `src-tauri/src/desk.ts`, which adds the mode for the app. */
export const VIBE = 'vibe-mode'
export const vibeOn = (v: View) => !!v.status[VIBE]
/** Runs a command whose effect shows by itself, without an entry in the conversation. */
export const quietly = (id: string, line: string) => runCommand(id, line).finally(() => setCapture())
/** Main agents of your own. They are written on the computer. */
export type Agent = { name: string; description: string; model: string; effort: string; text: string }
export const [agents, setAgents] = createSignal<Agent[]>([])
export const fetchAgents = () => ask<Agent[]>('main-agents').then(setAgents)
/** The agent a session is on, as omp says it; empty for omp itself. */
export const agentOf = (v: View) => /agent: (\S+)/.exec(v.status['main-agents'] ?? '')?.[1].replace(/\x1b.*/, '') ?? ''
export async function useAgent(id: string, name: string) {
	await ensure(id)
	// A session that began before there were agents has no such command, and would send the line to the model.
	if (!state.views[id]?.commands.some(c => c.name === 'agent')) throw new Error('This session began before omp knew your agents. Start a new one to use them.')
	await quietly(id, `/agent ${name || 'off'}`)
	await refreshState(id)
}
export const toggleVibe = (id: string) => quietly(id, '/vibe')
/** What else `desk.ts` tells: precise mode, the pause, prompts for later, and runs of /omfg and /cleanse. */
export const DESK = 'desk'
export type Run = { about: string; lines: string[]; busy: string[]; part?: number; end?: string }
export type Desk = { precise?: boolean; paused?: number; schedule?: { id: number; text: string; dueAt: number }[]; rule?: Run; clean?: Run }
export const deskOf = (v: View): Desk => JSON.parse(v.status[DESK] ?? '{}')
/** The workers omp directs in vibe mode, and how strong a model each has. */
export const tierOf = (a: any) => /^vibe (fast|good) session$/.exec(a.description ?? '')?.[1]

function onFrame(v: View, f: any) {
	const id = v.id
	if (f.type === 'command_output' && capture()?.running && capture()!.view === id) return void setCapture(c => ({ ...c!, lines: [...c!.lines, f.text] }))
	applyFrame(convo(id), f)
	const activity = activityOf[f.type]
	if (activity) setView(id, 'activity', activity(f))
	switch (f.type) {
		case 'agent_start':
			setView(id, 'st', 'isStreaming', true)
			return
		case 'message_start':
			if (f.message.role === 'user') setView(id, 'sending', (s: string[]) => s.slice(1))
			if (f.message.role === 'assistant') setView(id, 'activity', 'Writing')
			return
		case 'agent_end':
			setView(id, { activity: f.awaitingAsyncWork ? 'Waiting for background work' : '' })
			setView(id, 'st', 'isStreaming', false)
			refreshState(id)
			refreshGit(id)
			return
		case 'prompt_result':
			setView(id, 'sending', [])
			if (f.status === 'error' && f.error && !f.agentInvoked) note(convo(id), 'error', f.error.message)
			refreshState(id)
			return
		case 'session_settled':
			refreshSessions()
		// falls through
		case 'turn_end':
		case 'model_changed':
		case 'thinking_level_changed':
		case 'config_update':
		case 'session_info_update':
		case 'manual_compaction_end':
		case 'auto_compaction_end':
			return refreshState(id)
		case 'queue_update':
			return setView(id, 'queue', { steering: f.steering, followUp: f.followUp, liveSteered: f.liveSteered })
		case 'todo_updated':
			return setView(id, 'todos', reconcile(f.phases))
		case 'todo_auto_clear':
			return setView(id, 'todos', [])
		case 'tool_execution_end':
			if (f.toolName === 'vibe_kill' && f.result?.details?.killed) setView(id, 'agents', f.result.details.killed.id, undefined!)
			if (f.toolName === 'todo' && f.result?.details?.phases) setView(id, 'todos', reconcile(f.result.details.phases))
			if (/^(edit|write|bash|ast_edit)$/.test(f.toolName)) refreshGit(id)
			return
		case 'goal_updated':
			return setView(id, 'st', 'goal', f.state ?? null)
		case 'loop_updated':
			return setView(id, 'st', 'loop', f.loop)
		case 'available_commands_update':
			return setView(id, 'commands', f.commands)
		case 'subagent_lifecycle':
		case 'subagent_progress': {
			const p = f.payload
			const key = p.id ?? p.progress.id
			return setView(id, 'agents', key, (a: any) => ({ ...a, ...p, id: key, status: p.status ?? p.progress.status }))
		}
		case 'btw_record':
			return setView(id, 'btw', (l: any[]) => [...l.filter(r => r.id !== f.record.id), f.record])
		case 'btw_delta':
			return setView(
				id,
				'btw',
				(r: any) => r.id === f.recordId,
				produce((r: any) => {
					const turn = r.followUps?.at(-1) ?? r
					turn.answer = (turn.answer ?? '') + f.delta
				}),
			)
		case 'live_phase':
			return setView(id, 'live', (l: View['live']) => ({ input: 0, output: 0, said: [], ...l, phase: f.phase }))
		case 'live_levels':
			return v.live && setView(id, 'live', { input: f.input, output: f.output })
		case 'live_transcript':
			return v.live && setView(id, 'live', 'said', (l: any[]) => [...l.filter(s => s.role !== f.role || s.turn !== f.turn).slice(-3), { role: f.role, turn: f.turn, text: f.text }])
		case 'live_end':
			if (f.error) toast(f.error)
			return setView(id, 'live', undefined!)
		case 'dictation_transcript':
			return dictation()?.(f.text)
		case 'dictation_end':
			dictation()?.(f.text)
			if (f.error) toast(f.error)
			return void setDictation(() => undefined)
		case 'extension_ui_request':
			return onUi(id, f)
	}
}
/** Set while the composer is taking dictation. */
export const [dictation, setDictation] = createSignal<((text: string) => void) | undefined>()
/** Text for the composer. It replaces what is there unless told which side of it to join. */
export const [editorText, setEditorText] = createSignal<{ view: string; text: string; join?: 'before' | 'after' }>()

function onUi(id: string, f: any) {
	switch (f.method) {
		case 'notify':
			if (id === SERVICE) return setView(id, 'activity', f.message)
			return toast(f.message, f.notifyType ?? 'info')
		case 'setStatus':
			// Leaving vibe mode ends its workers.
			if (f.statusKey === VIBE && !f.statusText) setView(id, 'agents', reconcile(Object.fromEntries(Object.entries(state.views[id].agents).filter(([, a]) => !tierOf(a)))))
			if (f.statusKey === 'desk' && f.statusText && JSON.parse(f.statusText).named) refreshState(id)
			return setView(id, 'status', f.statusKey, f.statusText)
		case 'setWidget':
			return setView(id, 'widgets', f.widgetKey, f.widgetLines)
		case 'set_editor_text':
			return void setEditorText({ view: id, text: f.text })
		case 'open_url':
			return setView(id, 'asks', (a: any[]) => [...a.filter(x => x.id !== f.id), f])
		case 'cancel':
			return setView(id, 'asks', (a: any[]) => a.filter(x => x.id !== f.targetId))
		case 'setTitle':
			return
		default:
			return setView(id, 'asks', (a: any[]) => (a.some(x => x.id === f.id) ? a : [...a, f]))
	}
}

const stateTimers = new Map<string, number>()
function refreshState(id: string) {
	clearTimeout(stateTimers.get(id))
	stateTimers.set(id, window.setTimeout(() => loadState(id).catch(() => {}), 120))
}
async function loadState(id: string) {
	const [st, stats] = await Promise.all([rpc(id, 'get_state'), rpc(id, 'get_session_stats')])
	if (!state.views[id]) return
	batch(() => {
		setView(id, { stats, todos: st.todoPhases ?? [], queue: st.queuedMessages, path: st.sessionFile ?? state.views[id].path })
		setView(id, 'st', reconcile(st))
		if (!st.isStreaming && !st.hasPendingAsyncWork) setView(id, 'activity', '')
	})
}
export async function refreshGit(id: string) {
	const git = await ask('git', { cwd: state.views[id].cwd }).catch(() => undefined)
	if (state.views[id]) setView(id, 'git', git)
}

// ---- conversations ----

const blank = (id: string, cwd: string): View => ({
	id, cwd, items: [], tools: {}, starting: false, loading: false, more: false, st: {}, stats: null, commands: [], agents: {}, todos: [],
	queue: { steering: [], followUp: [] }, asks: [], status: {}, widgets: {}, btw: [], images: [], extras: [], sending: [], activity: '',
})
/** The omp behind the settings page: it signs in and out, holds no conversation and is never listed. */
export const SERVICE = 'service'
export const openTabs = () => state.tabs.filter(t => !t.service)
export function service() {
	if (!state.views[SERVICE]) set('views', SERVICE, blank(SERVICE, state.home))
	return ensure(SERVICE)
}
let viewId = 0
const PAGE = 120

/** Shows a saved session at once from its file. omp starts later, on first use. */
export async function openSession(s: { path?: string | null; cwd: string; tab?: string }) {
	const open = Object.values(state.views).find(v => (s.tab && v.tab === s.tab) || (s.path && v.path === s.path))
	if (open) return set('current', open.id)
	const id = `v${++viewId}`
	const tab = s.tab ?? state.tabs.find(t => t.path && t.path === s.path)?.id
	batch(() => {
		set('views', id, { ...blank(id, s.cwd), path: s.path ?? undefined, tab })
		set('current', id)
	})
	refreshGit(id)
	await (tab ? sync(id) : loadEntries(id))
}

export function newSession(cwd: string) {
	const id = `v${++viewId}`
	batch(() => {
		set('views', id, blank(id, cwd))
		set('current', id)
	})
	refreshGit(id)
	return ensure(id)
}

export async function loadEntries(id: string) {
	const v = state.views[id]
	if (!v.path) return
	setView(id, 'loading', true)
	try {
		let r = await ask('read', { path: v.path, limit: PAGE })
		// omp may stand on another branch than the newest entry in the file.
		const at = v.tab && r.leaf ? (await rpc(id, 'get_entries', { since: r.leaf })).leafId : undefined
		if (at && at !== r.leaf) r = await ask('read', { path: v.path, leaf: at, limit: PAGE })
		const { items, tools } = fromEntries(r.entries)
		const live = stillLive(v.items, items)
		// Calls without a saved result are running if omp is, and were cut off if it is not.
		batch(() => {
			setView(id, { items: [...items, ...live], tools: { ...v.tools, ...tools }, more: r.more, leaf: r.leaf })
		})
	} catch (e: any) {
		// A new session has no file until its first message.
		if (!v.tab) throw e
	} finally {
		if (state.views[id]) setView(id, 'loading', false)
	}
}

export async function loadOlder(id: string) {
	const v = state.views[id]
	const first = v.items.find(i => 'entry' in i && i.entry) as { entry?: string } | undefined
	if (!v.more || v.loading || !first?.entry) return
	setView(id, 'loading', true)
	try {
		const r = await ask('read', { path: v.path, leaf: v.leaf, before: first.entry, limit: PAGE })
		const older = fromEntries(r.entries)
		batch(() => {
			setView(id, { items: [...older.items, ...state.views[id].items], tools: { ...older.tools, ...state.views[id].tools }, more: r.more && r.entries.length > 0 })
		})
	} finally {
		setView(id, 'loading', false)
	}
}

/** Brings a view level with a running omp process. */
async function sync(id: string) {
	const t = tabOf(state.views[id])
	if (!t) return loadEntries(id)
	if (!t.ready) await new Promise<void>((ok, fail) => readyWaiters.set(t.id, [...(readyWaiters.get(t.id) ?? []), { ok, fail }]))
	const now = tabOf(state.views[id]) ?? t
	setView(id, { path: now.path ?? state.views[id].path, asks: [...state.views[id].asks.filter(a => a.method === 'open_url'), ...now.asks] })
	for (const f of now.chrome) onUi(id, f)
	await Promise.all([
		loadEntries(id),
		loadState(id),
		rpc(id, 'get_available_commands').then(r => setView(id, 'commands', r.commands)),
		rpc(id, 'get_subagents').then(r => setView(id, 'agents', Object.fromEntries(r.subagents.map((a: any) => [a.id, a])))),
		rpc(id, 'get_btw_history').then(r => setView(id, 'btw', r.records)),
	])
}

const starting = new Map<string, Promise<void>>()
/** Starts omp for a view if it is not running yet. */
export function ensure(id: string): Promise<void> {
	if (state.views[id].tab) return starting.get(id) ?? Promise.resolve()
	let p = starting.get(id)
	if (!p) {
		p = (async () => {
			setView(id, 'starting', true)
			try {
				const v = state.views[id]
				const tab = await ask<string>('open', { cwd: v.cwd, path: v.path, service: id === SERVICE })
				setView(id, 'tab', tab)
				await sync(id)
			} finally {
				starting.delete(id)
				if (state.views[id]) setView(id, 'starting', false)
			}
		})()
		starting.set(id, p)
	}
	return p
}

let rpcId = 0
export function rpc<T = any>(id: string, type: string, params: object = {}): Promise<T> {
	const tab = state.views[id]?.tab
	if (!tab) return Promise.reject(new Error('This session is not running'))
	const key = `r${++rpcId}`
	return new Promise((ok, fail) => {
		replies.set(key, { type, ok, fail })
		ask('send', { tab, frame: { id: key, type, ...params } }).catch(e => {
			replies.delete(key)
			fail(e)
		})
	})
}
/** Starts omp if needed, sends one command, and refreshes what it may have changed. */
export async function command<T = any>(id: string, type: string, params?: object): Promise<T> {
	await ensure(id)
	const r = await rpc<T>(id, type, params)
	refreshState(id)
	return r
}

export type Image = { type: 'image'; data: string; mimeType: string }
export async function prompt(id: string, message: string, images: Image[], how?: 'steer' | 'followUp') {
	const v = state.views[id]
	// A picture is not kept, so neither is its mark.
	const words = unmarked(message)
	setPref('history', [words, ...prefs.history.filter(h => h !== words)].slice(0, 200))
	const running = !!v.st?.isStreaming
	if (!running) setView(id, 'sending', (s: string[]) => [...s, message])
	try {
		await ensure(id)
		// omp may have been given an earlier message while this one waited for it to start.
		const now = state.views[id]
		const joining = running || !!now.st?.isStreaming || now.sending[0] !== message
		if (message.startsWith('!') && message.length > 1) {
			const hidden = message.startsWith('!!')
			const cmd = message.slice(hidden ? 2 : 1).trim()
			setView(id, 'activity', `Running ${cmd}`)
			const r = await rpc(id, 'bash', { command: cmd, excludeFromContext: hidden })
			setView(id, 'activity', '')
			setView(id, 'items', (l: any[]) => [...l, { k: 'shell', key: `s${Date.now()}`, command: cmd, output: r.output ?? '', code: r.exitCode }])
			setView(id, 'sending', [])
			return
		}
		const r = await rpc(id, 'prompt', { message, images: images.length ? images : undefined, streamingBehavior: how ?? (joining ? 'steer' : undefined) })
		if (r?.agentInvoked === false) setView(id, 'sending', [])
		if (message.startsWith('/')) {
			// Commands such as /clear, /new or /tree can replace the whole transcript.
			const before = state.views[id].path
			await loadState(id)
			if (state.views[id].path !== before || /^\/(new|clear|drop|delete|tree|resume|branch|fork)\b/.test(message)) await reload(id)
		}
	} catch (e) {
		setView(id, 'sending', (s: string[]) => s.filter(x => x !== message))
		throw e
	}
}

/** Redraws from the file, after omp moved to another branch or session. */
export async function reload(id: string) {
	await loadState(id)
	setView(id, { items: [], tools: {} })
	await loadEntries(id)
}

export async function closeView(id: string) {
	const v = state.views[id]
	if (v.tab) await ask('close', { tab: v.tab })
	drop(id)
}
const drop = (id: string) =>
	set(
		produce(s => {
			delete s.views[id]
			if (s.current === id) s.current = Object.keys(s.views).filter(k => k !== SERVICE).at(-1) ?? ''
		}),
	)

/** Closes a session's omp and starts it again on the same conversation, so it reads plugins and settings anew. */
export async function restart(id: string) {
	const { path, cwd } = state.views[id]
	await closeView(id)
	await openSession(state.sessions.find(s => s.path === path) ?? { path, cwd })
	await ensure(state.current)
}
/** omp reads plugins as it starts. The session on show is back at once, others when they are used. Says what is still to come. */
export async function renew() {
	const id = state.current
	const ran = !!state.views[id]?.tab
	const left = await ask<number>('renew')
	// The word that it closed may come a moment later.
	const back = async () => {
		for (let i = 0; ran && i < 40; i++) {
			if (!state.views[id]) return
			if (!state.views[id].tab) return ensure(id)
			await new Promise(r => setTimeout(r, 50))
		}
	}
	act(back())
	return left ? '. Sessions at work or in a mode get it when they are done.' : ''
}
/** Moves a session to omp's own terminal window, with a command waiting in its box. */
export async function handOver(id: string, type = '') {
	const { path, cwd } = state.views[id]
	const saved = state.sessions.some(s => s.path === path)
	await closeView(id)
	await ask('terminal', { cwd, path: saved ? path : undefined, type })
	toast(type ? `omp’s terminal has ${type} ready. Press Enter there.` : 'The session goes on in omp’s terminal.', 'info')
}

export const answer = (id: string, request: any, reply: object) => {
	const v = state.views[id]
	setView(id, 'asks', (a: any[]) => a.filter(x => x.id !== request.id))
	if (request.method === 'open_url') return
	return act(ask('send', { tab: v.tab, frame: { type: 'extension_ui_response', id: request.id, ...reply } }))
}

export const titleOf = (v: View) => {
	const s = state.sessions.find(x => x.path === v.path)
	const first = v.items.find(i => i.k === 'user') as any
	return readable(v.st?.sessionName ?? '') || s?.title || s?.first || first?.blocks.find((b: any) => b.t === 'text')?.text || 'New session'
}
/** An older version of another session, or an agent's own. A computer from before 0.7.1 does not say, and cannot name the versions. */
export const isHidden = (s: Session) => s.hidden ?? /^(rewind|edit|retry|task)$/.test(s.fork ?? '')
/** Every file of the conversation this one belongs to. */
export function family(path: string) {
	const s = state.sessions.find(s => s.path === path || s.versions?.some(v => v.path === path))
	return s ? [s.path, ...(s.versions ?? []).map(v => v.path)] : [path]
}
export const isPinned = (s: Session) => [s, ...(s.versions ?? [])].some(x => prefs.pins.includes(x.id))
/** Folders with sessions in them, latest first; Windows writes the same one in several ways. */
export const recentFolders = () => [...new Map(state.sessions.map(s => [s.cwd.replace(/\\/g, '/').toLowerCase(), s.cwd])).values()]
export const nameOf = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path
export const short = (path: string) => (state.home && path.startsWith(state.home) ? '~' + path.slice(state.home.length) : path).replace(/\\/g, '/')

export const [wide, setWide] = createRoot(() => {
	const q = matchMedia('(min-width: 860px)')
	const [w, s] = createSignal(q.matches)
	q.addEventListener('change', () => s(q.matches))
	return [w, s] as const
})
export const copyPath = (path: string) => act(copyText(path).then(() => toast('Path copied', 'info')))
