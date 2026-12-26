// Resolves an omp theme file into CSS variables, one per omp colour token.
import builtin from './themes.json'

export type Theme = { name: string; vars?: Record<string, string | number>; colors: Record<string, string | number>; terminal?: Record<string, any> }

/** The app's own look: neutral grey, and blue only where something is live or chosen. */
export const GREY = 'grey'
const own: Theme = {
	name: GREY,
	vars: { ink: '#ededed', grey: '#a6a6a6', line: '#333333', blue: '#4c9dff', green: '#7cc28d', red: '#f0807c', amber: '#e0b15e', sky: '#8fbdf5', sand: '#cdbb94' },
	colors: {
		accent: 'blue', border: 'line', borderAccent: 'blue', borderMuted: '#262626', success: 'green', error: 'red', warning: 'amber', muted: 'grey', dim: '#8c8c8c', text: '', thinkingText: 'grey',
		selectedBg: '#2b2b2b', userMessageBg: '#232323', userMessageText: '', customMessageBg: '#232323', customMessageText: '', customMessageLabel: 'sky', toolPendingBg: '#1c1c1c', toolSuccessBg: '#1c1c1c', toolErrorBg: '#241b1b', toolTitle: '', toolOutput: 'grey',
		mdHeading: 'ink', mdLink: 'blue', mdLinkUrl: 'sky', mdCode: 'ink', mdCodeBlock: '#d0d0d0', mdCodeBlockBorder: 'line', mdQuote: 'grey', mdQuoteBorder: 'line', mdHr: 'line', mdListBullet: 'grey', toolDiffAdded: 'green', toolDiffRemoved: 'red', toolDiffContext: 'grey',
		syntaxComment: '#8c8c8c', syntaxKeyword: 'sky', syntaxFunction: 'ink', syntaxVariable: 'ink', syntaxString: 'sand', syntaxNumber: 'amber', syntaxType: 'sky', syntaxOperator: 'grey', syntaxPunctuation: 'grey',
		thinkingOff: '#8c8c8c', thinkingMinimal: '#9a9a9a', thinkingLow: 'grey', thinkingMedium: 'sky', thinkingHigh: 'blue', thinkingXhigh: 'blue', bashMode: 'green', pythonMode: 'amber', btwMode: 'blue',
		statusLineBg: '#141414', statusLineSep: 'line', statusLineModel: 'ink', statusLinePath: 'ink', statusLineGitClean: 'green', statusLineGitDirty: 'amber', statusLineContext: 'grey', statusLineSpend: 'grey', statusLineStaged: 'green', statusLineDirty: 'amber', statusLineUntracked: 'grey', statusLineOutput: 'grey', statusLineCost: 'grey', statusLineSubagents: 'blue',
	},
	terminal: { background: '#171717', foreground: 'ink', chrome: '#171717', widget: '#1f1f1f' },
}

const CUBE = [0, 95, 135, 175, 215, 255]
const BASE = ['#000000', '#cc0000', '#4e9a06', '#c4a000', '#3465a4', '#75507b', '#06989a', '#d3d7cf', '#555753', '#ef2929', '#8ae234', '#fce94f', '#729fcf', '#ad7fa8', '#34e2e2', '#eeeeec']
const rgb = (...c: number[]) => '#' + c.map(v => v.toString(16).padStart(2, '0')).join('')
/** xterm 256-colour index to hex. */
const indexed = (n: number) => {
	if (n < 16) return BASE[n]
	if (n > 231) return rgb(...Array(3).fill(8 + (n - 232) * 10))
	const i = n - 16
	return rgb(CUBE[Math.floor(i / 36)], CUBE[Math.floor(i / 6) % 6], CUBE[i % 6])
}

export const luminance = (hex: string) => {
	const [r, g, b] = [1, 3, 5].map(i => {
		const c = parseInt(hex.slice(i, i + 2), 16) / 255
		return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
	})
	return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

export function resolve(theme: Theme) {
	const value = (v: unknown, depth = 0): string => {
		if (typeof v === 'number') return indexed(v)
		if (typeof v !== 'string' || !v || depth > 8) return ''
		if (/^#[0-9a-f]{6}$/i.test(v)) return v
		if (/^#[0-9a-f]{3}$/i.test(v)) return '#' + [...v.slice(1)].map(c => c + c).join('')
		return theme.vars && v in theme.vars ? value(theme.vars[v], depth + 1) : ''
	}
	const c = Object.fromEntries(Object.entries(theme.colors).map(([k, v]) => [k, value(v)]))
	const t = theme.terminal ?? {}
	const guess = c.userMessageBg || c.statusLineBg || '#16181d'
	const bg = value(t.background) || (luminance(guess) > 0.4 ? '#fbfbfa' : '#131519')
	const light = luminance(bg) > 0.4
	const fg = value(t.foreground) || (light ? '#23262d' : '#e4e7ec')
	const tokens: Record<string, string> = {}
	for (const [k, v] of Object.entries(c)) tokens[k] = v || (k.endsWith('Bg') ? bg : fg)
	tokens.thinkingMax ||= tokens.thinkingXhigh
	tokens.btwMode ||= tokens.accent
	return { name: theme.name, light, bg, fg, chrome: value(t.chrome) || tokens.statusLineBg, widget: value(t.widget) || tokens.userMessageBg, tokens }
}
export type Resolved = ReturnType<typeof resolve>

const cache = new Map<string, Resolved>()
let mine: Theme[] = []
export const setUserThemes = (list: Theme[]) => {
	mine = list
	cache.clear()
}
export const allThemes = () => {
	const names = new Set(mine.map(t => t.name))
	return [own, ...mine, ...(builtin as unknown as Theme[]).filter(t => !names.has(t.name))]
}
export function theme(name: string) {
	const found = allThemes().find(t => t.name === name) ?? own
	let r = cache.get(found.name)
	if (!r) cache.set(found.name, (r = resolve(found)))
	return r
}

const channels = (c: string) => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16))
const mix = (a: string, b: string, k: number) => rgb(...channels(a).map((v, i) => Math.round(v + (channels(b)[i] - v) * k)))
export const contrast = (a: string, b: string) => {
	const [x, y] = [luminance(a), luminance(b)]
	return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}
/** The colour itself where it reads well on `on`, else the nearest one towards black or white that does (WCAG AA). */
export function legible(c: string, on: string, light: boolean) {
	for (let k = 0; k < 1; k += 0.04) {
		const to = mix(c, light ? '#000000' : '#ffffff', k)
		if (contrast(to, on) >= 4.7) return to
	}
	return light ? '#000000' : '#ffffff'
}
const READ = /^(success|warning|error|syntax|md(Heading|Link|Code|Quote)|toolDiff|customMessageLabel|userMessageText|thinking|bashMode|pythonMode)/

/** Called once the new colours are in place; the dots take theirs from it. */
export const painted = { recolour: () => {} }
export function paint(r: Resolved, accent?: string) {
	const root = document.documentElement
	const css = root.style
	const a = accent ?? r.tokens.accent
	// Panels are the hardest ground text stands on.
	const on = mix(r.bg, r.fg, 0.11)
	const read = (c: string) => legible(c, on, r.light)
	for (const [k, v] of Object.entries(r.tokens)) css.setProperty(`--${k}`, READ.test(k) && !/Border$|Url$/.test(k) ? read(accent && k === 'mdLink' ? accent : v) : v)
	css.setProperty('--bg', r.bg)
	css.setProperty('--accent', a)
	css.setProperty('--accent-text', read(a))
	css.setProperty('--fg', read(r.fg))
	css.setProperty('--ink2', read(mix(r.bg, r.fg, r.light ? 0.9 : 0.8)))
	css.setProperty('--ink3', read(mix(r.bg, r.fg, r.light ? 0.78 : 0.67)))
	// Whichever of black and white reads better on the accent.
	css.setProperty('--on-accent', luminance(a) > 0.18 ? '#0b0d10' : '#ffffff')
	css.colorScheme = r.light ? 'light' : 'dark'
	root.dataset.light = String(r.light)
	document.querySelector('meta[name=theme-color]')?.setAttribute('content', r.bg)
	painted.recolour()
}
