import { createRoot, createSignal } from 'solid-js'
import { createStore } from 'solid-js/store'

/** Kept per device: a phone and a desktop rarely want the same sizes. */
export const defaults = {
	/** Empty is the app's own grey; `omp` follows omp's theme setting. */
	theme: '',
	accent: '',
	sans: '',
	mono: '',
	size: 14,
	density: 'comfortable' as 'compact' | 'comfortable' | 'roomy',
	width: 'medium' as 'narrow' | 'medium' | 'wide' | 'full',
	/** `auto` does what the system asks for. Some Windows set-ups ask for stillness without anyone having chosen it, so it is not the default. */
	motion: 'full' as 'auto' | 'full' | 'none',
	thinking: 'live' as 'open' | 'live' | 'closed',
	tools: 'preview' as 'open' | 'preview' | 'closed',
	enterSends: true,
	predict: true,
	/** Plan limits on the message box: the one that runs out first, or all of them. */
	usage: 'first' as 'first' | 'all' | 'off',
	/** The map leaned back, as a land to fly over. */
	map3d: false,
	sidebar: true,
	sidebarWidth: 292,
	drawer: '' as string,
	drawerWidth: 420,
	pins: [] as string[],
	closedGroups: [] as string[],
	keys: {} as Record<string, string>,
	segments: ['model', 'thinking', 'context'] as string[],
	/** Which edition of the look these were saved under. */
	look: 2,
	drafts: {} as Record<string, string>,
	history: [] as string[],
	/** What was chosen from the command menu, the last one first. */
	recent: [] as string[],
}
export type Prefs = typeof defaults

let saved: any = {}
try {
	saved = JSON.parse(localStorage.getItem('omp.prefs') ?? '{}')
} catch {
	// Unreadable preferences fall back to defaults.
}
// What was chosen for the old look does not fit the new one; everything else stays.
if (saved.look !== defaults.look) for (const k of ['theme', 'accent', 'motion', 'segments', 'sidebarWidth', 'drawerWidth', 'sidebar', 'look']) delete saved[k]
export const [prefs, set] = createStore<Prefs>({ ...structuredClone(defaults), ...saved })

let timer = 0
const save = () => localStorage.setItem('omp.prefs', JSON.stringify(prefs))
export function setPref<K extends keyof Prefs>(key: K, value: Prefs[K]) {
	set(key as any, value as any)
	clearTimeout(timer)
	timer = window.setTimeout(save, 200)
}
// The last letters typed must not be lost to a reload.
globalThis.addEventListener?.('pagehide', save)
export function resetPrefs() {
	const { pins, drafts, history, recent } = prefs
	set({ ...structuredClone(defaults), pins, drafts, history, recent })
	save()
}
if (typeof addEventListener === 'function') addEventListener('pagehide', save)

/** The system asks apps to keep still. Windows does so when its animation effects are off. */
export const calm = createRoot(() => {
	const q = matchMedia('(prefers-reduced-motion: reduce)')
	const [now, set] = createSignal(q.matches)
	q.addEventListener('change', () => set(q.matches))
	return now
})
export const moving = () => prefs.motion === 'full' || (prefs.motion === 'auto' && !calm())
