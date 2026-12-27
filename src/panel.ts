import { createSignal } from 'solid-js'
import { added } from './addons'
import { prefs, setPref } from './prefs'
import type { Session } from './store'

export type Panel = 'todos' | 'agents' | 'changes' | 'files' | 'tree' | 'aside' | 'info' | `add:${string}`
export const PANELS: { id: Panel; icon: string; label: string }[] = [
	{ id: 'todos', icon: 'list-todo', label: 'Todos' },
	{ id: 'agents', icon: 'bot', label: 'Agents' },
	{ id: 'changes', icon: 'file-diff', label: 'Changes' },
	{ id: 'files', icon: 'files', label: 'Files' },
	{ id: 'tree', icon: 'list-tree', label: 'History' },
	{ id: 'aside', icon: 'message-circle-question-mark', label: 'Side question' },
	{ id: 'info', icon: 'gauge', label: 'Session' },
]
/** The app's own panels, then those of plugins. */
export const panels = () => [...PANELS, ...added().panels]
export const panel = () => prefs.drawer as Panel | ''
export const setPanel = (p: Panel | '') => (p && setPage(''), setPref('drawer', p))

export type Overlay = 'palette' | 'sessions' | 'settings' | 'themes' | 'phone' | 'hosts' | 'folder' | 'providers' | 'keys' | 'modes' | 'usage' | 'compact' | 'plugins' | 'map' | ''
/** These take the place of the conversation; the others lie over whatever is there. */
const PAGES = ['settings', 'themes', 'plugins', 'map']
const [dialog, setDialog] = createSignal<Overlay>('')
const [page, setPage] = createSignal<Overlay>('')
export { dialog, page, setPage }
export const overlay = () => dialog() || page()
/** Nothing closes what is on top: the dialog first, then the page. */
export const setOverlay = (o: Overlay) => void (PAGES.includes(o) ? (setDialog(''), setPage(o)) : o || dialog() ? setDialog(o) : setPage(''))
/** The part of the message box that is open, in the conversation you are in. */
export type BoxTab = 'model' | 'effort' | 'modes' | 'usage' | 'session' | 'attach'
export const [boxTab, setBoxTab] = createSignal<BoxTab>()
export const openBox = (t: BoxTab) => (setDialog(''), setPage(''), setBoxTab(t))
/** The subagent that is open in the Agents panel. */
export const [agent, setAgent] = createSignal('')
/** Two conversations side by side: their view ids, left first. */
export const [split, setSplit] = createSignal<string[]>([])
/** On a phone the session list slides over the conversation. */
export const [sheet, setSheet] = createSignal(false)
/** On a phone the conversation is pulled aside, off what stands beside it. */
export const [margin, setMargin] = createSignal(false)

/** Where you are in the settings: a category, and inside Providers one of them after a slash. */
export const [place, setPlace] = createSignal('')

/** One line of text from the user; null when they back out. */
export const [question, setQuestion] = createSignal<{ title: string; value: string; verb: string; done: (v: string | null) => void }>()
export const askText = (title: string, value = '', verb = 'Save') =>
	new Promise<string | null>(ok => setQuestion({ title, value, verb, done: v => (setQuestion(), ok(v)) }))

/** What was typed into files of the instructions and not saved, by path. */
export type Draft = { text: string; at: number | null }
export const [drafts, setDrafts] = createSignal<Record<string, Draft>>({})
/** What a reload would lose, while it waits for a yes. */
/** The picture that is shown over the page. */
export const [looking, setLooking] = createSignal<{ data: string; mimeType: string }>()
export const [losing, setLosing] = createSignal('')

/** A saved session that waits for a yes before it goes to the bin. */
/** The session whose earlier versions are listed. */
export const [earlier, setEarlier] = createSignal<Session>()
export const [doomed, setDoomed] = createSignal<{ path: string; name: string }>()

/** A file or folder to show in the side panel, once it is open. */
export const [seen, see] = createSignal<{ path: string; dir: boolean; line?: number }>()

/** The command whose dialog is open. */
export const [chosen, setChosen] = createSignal<any>()
/** The part of the plugins page to open on. */
export const [shelf, setShelf] = createSignal('installed')
