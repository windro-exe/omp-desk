import { cross } from './crossing'
import { talk } from './Beside'
import { settle } from './marks'
import { dialog, drafts, openBox, overlay, page, panel, setChosen, setLosing, setOverlay, setPanel, setSheet, setShelf, sheet, type Panel } from './panel'
import { prefs, setPref } from './prefs'
import { extras, images } from './setup'
import { act, busy, closeView, command, copyPath, handOver, isDesktop, quietly, reload, restart, rpc, set, state, toast, view, wide } from './store'

export type Action = { id: string; label: string; icon: string; key?: string; when?: () => boolean; run: () => void }
const open = () => !!view()
const side = (p: Panel) => () => setPanel(panel() === p ? '' : p)
const step = (by: number) => () => {
	const ids = Object.keys(state.views)
	if (ids.length) set('current', ids[(ids.indexOf(state.current) + by + ids.length) % ids.length])
}

/** Loads the app again and comes back to this conversation. */
export function startAgain() {
	const v = view()
	if (v?.path && !page()) sessionStorage.setItem('omp.back', JSON.stringify({ path: v.path, cwd: v.cwd }))
	location.reload()
}
/** Loads the app again. What cannot come back is asked about first; words in a message box are kept. */
const reloadApp = () => {
	const shown = (draft: string, all: unknown[]) => settle(prefs.drafts[draft] ?? '', all)[1].length > 0
	const lost = [
		(shown('', images()) || extras().length || Object.values(state.views).some(v => shown(v.path ?? v.cwd, v.images) || v.extras.length)) && 'What you attached to a message you have not sent is let go.',
		Object.keys(drafts()).length > 0 && 'A file you changed in the instructions is not saved yet.',
	].filter(Boolean)
	lost.length ? setLosing(lost.join(' ')) : startAgain()
}

export const ACTIONS: Action[] = [
	{ id: 'palette', label: 'Command palette', icon: 'command', key: 'Ctrl+K', run: () => setOverlay('palette') },
	{ id: 'new', label: 'New session in a folder', icon: 'plus', key: 'Ctrl+N', run: () => setOverlay('folder') },
	{ id: 'home', label: 'Home', icon: 'message-square', key: 'Ctrl+H', run: () => (cross(), set('current', ''), setOverlay('')) },
	{ id: 'map', label: 'Map of all sessions', icon: 'map', key: 'Ctrl+Shift+S', run: () => setOverlay(overlay() === 'map' ? '' : 'map') },
	{ id: 'sessions', label: 'Switch session', icon: 'search', key: 'Ctrl+P', run: () => setOverlay('sessions') },
	{ id: 'model', label: 'Choose model', icon: 'cpu', key: 'Ctrl+M', when: open, run: () => openBox('model') },
	{ id: 'modes', label: 'Modes', icon: 'sliders-horizontal', key: 'Ctrl+Shift+M', when: open, run: () => setOverlay('modes') },
	{ id: 'thinking', label: 'Next thinking level', icon: 'brain', key: 'Ctrl+T', when: open, run: () => act(command(view()!.id, 'cycle_thinking_level')) },
	{ id: 'sidebar', label: 'Widen or narrow the session list', icon: 'panel-left', key: 'Ctrl+B', run: () => (wide() ? setPref('sidebar', !prefs.sidebar) : setSheet(!sheet())) },
	{ id: 'todos', label: 'Todos panel', icon: 'list-todo', key: 'Ctrl+1', when: open, run: side('todos') },
	{ id: 'agents', label: 'Agents panel', icon: 'bot', key: 'Ctrl+2', when: open, run: side('agents') },
	{ id: 'changes', label: 'Changes panel', icon: 'file-diff', key: 'Ctrl+3', when: open, run: side('changes') },
	{ id: 'files', label: 'Files panel', icon: 'files', key: 'Ctrl+4', when: open, run: side('files') },
	{ id: 'tree', label: 'History panel', icon: 'list-tree', key: 'Ctrl+5', when: open, run: side('tree') },
	{ id: 'aside', label: 'Side question', icon: 'message-circle-question-mark', key: 'Ctrl+6', when: open, run: side('aside') },
	{ id: 'info', label: 'Session panel', icon: 'gauge', key: 'Ctrl+7', when: open, run: side('info') },
	{ id: 'next', label: 'Next open session', icon: 'arrow-down', key: 'Ctrl+Tab', run: step(1) },
	{ id: 'previous', label: 'Previous open session', icon: 'arrow-up', key: 'Ctrl+Shift+Tab', run: step(-1) },
	{ id: 'close', label: 'Close session', icon: 'x', key: 'Ctrl+W', when: open, run: () => act(closeView(view()!.id)) },
	{ id: 'compact', label: 'Compact context', icon: 'archive', when: open, run: () => setOverlay('compact') },
	{ id: 'clear', label: 'Clear context', icon: 'rotate-ccw', when: open, run: () => act(command(view()!.id, 'clear_context').then(() => reload(view()!.id))) },
	{ id: 'retry', label: 'Resume the last turn', icon: 'play', when: open, run: () => act(rpc(view()!.id, 'resume')) },
	{ id: 'later', label: 'Send later', icon: 'clock', when: open, run: () => setChosen({ name: 'schedule' }) },
	{ id: 'tan', label: 'Send off a side agent', icon: 'git-fork', when: open, run: () => setChosen({ name: 'tan' }) },
	{ id: 'talk', label: 'Talk to omp, or end the talk', icon: 'audio-lines', when: open, run: () => void talk(view()!) },
	{ id: 'pause', label: 'Pause every agent, or go on', icon: 'pause', when: open, run: () => act(quietly(view()!.id, '/pause')) },
	{ id: 'restart', label: 'Reload this session', icon: 'refresh-cw', when: () => open() && !busy(view()), run: () => act(restart(view()!.id)) },
	{ id: 'terminal', label: "Go on in omp's own terminal", icon: 'square-terminal', when: () => isDesktop && open() && !busy(view()), run: () => act(handOver(view()!.id)) },
	{ id: 'copy-file', label: 'Copy session file path', icon: 'copy', when: () => !!view()?.path, run: () => copyPath(view()!.path!) },
	{ id: 'settings', label: 'Settings', icon: 'settings', key: 'Ctrl+,', run: () => setOverlay('settings') },
	{ id: 'themes', label: 'Themes', icon: 'palette', run: () => setOverlay('themes') },
	{ id: 'providers', label: 'Providers and sign-in', icon: 'key-round', run: () => setOverlay('providers') },
	{ id: 'plugins', label: 'Plugins', icon: 'puzzle', run: () => (setShelf('installed'), setOverlay('plugins')) },
	{ id: 'skills', label: 'Skills', icon: 'book-open', run: () => (setShelf('skills'), setOverlay('plugins')) },
	{ id: 'usage', label: 'Usage limits', icon: 'gauge', run: () => setOverlay('usage') },
	{ id: 'phone', label: 'Connect a phone', icon: 'smartphone', when: () => isDesktop, run: () => setOverlay('phone') },
	{ id: 'hosts', label: 'Switch computer', icon: 'monitor', when: () => !isDesktop, run: () => setOverlay('hosts') },
	{ id: 'reload', label: 'Reload the app', icon: 'refresh-cw', key: 'Ctrl+R', run: reloadApp },
	{ id: 'bigger', label: 'Larger text', icon: 'plus', key: 'Ctrl+=', run: () => setPref('size', Math.min(prefs.size + 1, 20)) },
	{ id: 'smaller', label: 'Smaller text', icon: 'minus', key: 'Ctrl+-', run: () => setPref('size', Math.max(prefs.size - 1, 11)) },
]
/** In the command menu, by group; the rest are about this session. */
export const PLACES = ['new', 'home', 'map', 'sessions', 'next', 'previous', 'settings', 'themes', 'providers', 'plugins', 'skills', 'usage', 'phone', 'hosts']
export const OF_APP = ['reload', 'sidebar', 'bigger', 'smaller']
export const shortcut = (id: string) => prefs.keys[id] ?? ACTIONS.find(a => a.id === id)?.key ?? ''

/** As shown on screen. */
export const shortcutText = (id: string) => shortcut(id).replace(/\+(?=.)/g, ' ')

export function describe(e: KeyboardEvent) {
	const key = e.key === ' ' ? 'Space' : e.key.length === 1 ? e.key.toUpperCase() : e.key
	return [(e.ctrlKey || e.metaKey) && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', key].filter(Boolean).join('+')
}
export function onKey(e: KeyboardEvent) {
	if (e.key === 'Escape' && !e.defaultPrevented && !dialog() && overlay()) return setOverlay('')
	if (e.defaultPrevented || (!e.ctrlKey && !e.metaKey && !e.altKey && !/^F\d+$/.test(e.key))) return
	const pressed = describe(e)
	const action = ACTIONS.find(a => shortcut(a.id) === pressed)
	if (!action || (action.when && !action.when())) return
	e.preventDefault()
	if (dialog() && !['bigger', 'smaller', 'palette'].includes(action.id)) return
	action.run()
}
export function rebind(id: string, key: string) {
	const clash = ACTIONS.find(a => a.id !== id && key && shortcut(a.id) === key)
	if (clash) return toast(`${key} is already used by “${clash.label}”`, 'warning')
	setPref('keys', { ...prefs.keys, [id]: key })
}
