// What omp prints for a command, read into rows. `views.json` says how, for this page and the PC app alike.
import all from './views.json' with { type: 'json' }

export type Fields = Record<string, string>
export type Act = { label: string; line: string; if?: Record<string, string[]>; sure?: string; /** The view closes once omp says this. */ shut?: string; /** Only while this part has rows. */ needs?: number }
export type Field = { key: string; hint?: string; word?: boolean; quote?: boolean; may?: boolean; as?: [string, string]; pick?: [string, string][] }
export type Form = { title: string; verb: string; line: string[]; fields: Field[] }
export type Part = {
	load: string; kind?: 'facts' | 'names' | 'text' | 'log' | 'json'; title?: string; tab?: string
	row?: string; skip?: string; split?: [string, string]; more?: boolean; none?: string; empty?: string
	name?: string; note?: string[]; tags?: string[]; acts?: Act[]; groups?: [string, string][]
	switch?: { field: string; is: string; on: string; off: string }
	steps?: { line: string; by: Record<string, string[]> }
}
export type Shown = { icon: string; title: string; text: string; opens: string[]; parts: Part[]; acts?: Act[]; forms?: Form[]; words?: Fields; hint?: string; restart?: boolean; every?: number; find?: string; off?: string }
export const VIEWS = all as unknown as Record<string, Shown>
export const shownFor = (name: string): Shown | undefined => (Object.hasOwn(VIEWS, name) ? VIEWS[name] : undefined)

/** Fills in what is between braces. A piece with nothing to fill in is left out. */
export const fill = (pieces: string[], f: Fields) => pieces.flatMap(p => {
	let bare = false
	const t = p.replace(/\{(\w+)\}/g, (_, k) => ((bare ||= !f[k]), f[k] ?? ''))
	return bare ? [] : [t]
})
/** What is typed into a form, as omp's line; nothing while something is missing. */
export function lineOf(form: Form, typed: Fields) {
	const f: Fields = {}
	for (const x of form.fields) {
		let t = (typed[x.key] ?? x.pick?.[0][0] ?? '').trim().replace(/\s*\n\s*/g, ' ')
		if (x.word) t = t.replace(/\s+/g, '-')
		if (!t && !x.may) return ''
		if (x.quote && /\s/.test(t)) t = `"${t}"`
		f[x.as ? x.as[/^https?:\/\//i.test(t) ? 0 : 1] : x.key] = t
	}
	return fill(form.line, f).join(' ')
}
export const fits = (a: Act, f: Fields) => Object.entries(a.if ?? {}).every(([k, l]) => l.includes(f[k] ?? ''))

/** The rows in what omp printed. `rest` is what could not be read, to be shown as it is. */
export function read(p: Part, text: string): { rows: Fields[]; rest: string; none?: boolean } {
	const t = text.trim()
	if (p.none && new RegExp(p.none).test(t)) return { rows: [], rest: '', none: true }
	if (p.kind === 'text' || p.kind === 'log') return { rows: [], rest: t }
	if (p.kind === 'json') {
		try {
			return { rows: JSON.parse(t).map((o: object) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, typeof v === 'object' ? '' : String(v)]))), rest: '' }
		} catch {
			return { rows: [], rest: t }
		}
	}
	const [row, skip] = [new RegExp(p.row!), p.skip && new RegExp(p.skip)]
	const rows: Fields[] = []
	const rest: string[] = []
	for (const l of p.split ? t.replace(new RegExp(p.split[0]), '').split(p.split[1]) : text.replace(/\s+$/, '').split('\n')) {
		const m = row.exec(l)
		if (skip && skip.test(l)) continue
		if (m) rows.push(Object.fromEntries(Object.entries(m.groups!).map(([k, v]) => [k, (v ?? '').trim()])))
		else if (p.more && rows.length) rows.at(-1)!.more = [rows.at(-1)!.more, l.replace(/^[\s│|]+/, '')].filter(Boolean).join(' ')
		else if (l.trim()) rest.push(l)
	}
	return { rows, rest: rest.join('\n') || (rows.length ? '' : t) } // nothing known in it: omp words it differently now
}
/** Tools by how omp reaches them; what is on in one way is not listed as off as well. */
export const grouped = (p: Part, rows: Fields[]) => {
	const seen = new Set<string>()
	return p.groups!.map(([on, title]) => ({ title, names: rows.filter(f => f.on === on && !seen.has(f.name)).map(f => (seen.add(f.name), f.name)) }))
}
/** What an action has to say, without the list that some print again after it. */
export const answer = (v: Shown, text: string) => {
	const known = v.parts.flatMap(p => [p.row, p.skip]).filter(Boolean).map(r => new RegExp(r!))
	return text.split('\n').filter(l => !known.some(r => r.test(l))).join('\n').trim()
}
/** A changelog, version by version. */
export const versions = (text: string) => text.split(/^## /m).slice(1).map(t => ({ name: t.slice(0, t.indexOf('\n') < 0 ? undefined : t.indexOf('\n')).replace(/[[\]]/g, '').trim(), text: t.includes('\n') ? t.slice(t.indexOf('\n') + 1).trim() : '' }))

/** Commands whose own screen says more than their print. */
const SCREENS = ['model', 'switch', 'effort', 'context', 'usage', 'compact', 'goal', 'loop', 'todo', 'plugins', 'marketplace', 'plan', 'fast', 'slow', 'advisor', 'add-dir', 'remove-dir', 'omfg', 'tan', 'schedule']
/** The view a typed line opens, and what it already says there: a complaint goes to where its rule is written. */
export function opens(line: string): { name: string; text?: string } | undefined {
	const text = /^\/omfg\s+(?!stop$)([\s\S]+)$/.exec(line.trim())?.[1]
	const name = text ? 'omfg' : looksAt(line)
	return name ? { name, text } : undefined
}
export type Rule = { name: string; about: string; rows: [string, string[]][]; body: string }
/** A rule as omp writes its file; nothing while it is still on the way. */
export function ruleOf(text: string): Rule | undefined {
	const m = /^---\n([\s\S]*?)\n---\n?([\s\S]*)$/.exec(text.trim())
	if (!m) return
	const f: Record<string, string[]> = {}
	for (const l of m[1].split('\n')) {
		const [, k, v] = /^(\w+):\s*(.*)$/.exec(l) ?? []
		if (!k) continue
		try {
			f[k] = [JSON.parse(v)].flat().map(String)
		} catch {
			f[k] = [v]
		}
	}
	const rows = ([['Pattern', [...(f.condition ?? []), ...(f.astCondition ?? [])]], ['Question', f.question ?? []], ['Watches', f.scope ?? []]] as [string, string[]][]).filter(r => r[1].length)
	return { name: f.name?.[0] ?? '', about: f.description?.[0] ?? '', rows, body: m[2].trim() }
}
/** The command that a typed line only wants to look at; with anything to do in it, omp gets the line. */
export function looksAt(line: string) {
	const m = /^\/([\w-]+)(?:\s+(\S+))?\s*$/.exec(line)
	if (!m) return
	if (SCREENS.includes(m[1])) return m[2] ? undefined : m[1]
	return shownFor(m[1])?.opens.includes(m[2]?.toLowerCase() ?? '') ? m[1] : undefined
}
