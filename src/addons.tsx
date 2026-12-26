// What plugins add to the app itself: switches, buttons and panels, named in the plugin's `omp-desk.json` (see docs/plugins.md).
// They are drawn here and only ever send the plugin's slash commands, so no code of a plugin runs in this window.
import { createMemo, createSignal, For, Match, Show, Switch } from 'solid-js'
import { Markdown } from './Markdown'
import { Dots } from './parts'
import { act, ask, prompt, type View } from './store'
import { iconOr, strip } from './ui'

export type Flip = { id: string; from: string; name: string; say: string; icon: string; on: string; off: string; status: string }
export type Press = { id: string; from: string; name: string; icon: string; run: string }
export type Pane = { id: `add:${string}`; from: string; label: string; icon: string; widget: string; run?: string }
type Added = { switches: Flip[]; buttons: Press[]; panels: Pane[] }

const line = (v: unknown, most: number) => (typeof v === 'string' ? strip(v).replace(/\s+/g, ' ').trim().slice(0, most) : '')
/** A slash command on one line, or nothing. */
const slash = (v: unknown) => (typeof v === 'string' && /^\/[\w:.-]+( [^\r\n]*)?$/.test(v) ? v : '')

/** Reads what `omp plugin list` and the files say. Anything half filled in is left out. */
export function addedBy(raw: any): Added {
	const plugins: [string, any][] = [
		...(raw.npm ?? []).filter((p: any) => p.enabled).map((p: any) => [p.manifest?.name ?? p.name, p.parts?.desk]),
		...(raw.marketplace ?? []).filter((p: any) => p.entries[0].enabled !== false).map((p: any) => [p.id.slice(0, p.id.lastIndexOf('@')), p.parts?.desk]),
		['Your own', raw.desk],
	]
	const all = <T,>(key: string, make: (x: any, from: string, id: string) => T | false) =>
		plugins.flatMap(([from, desk]) => (Array.isArray(desk?.[key]) ? desk[key] : []).slice(0, 8).map((x: any) => make(x ?? {}, from, `${from}/${line(x?.name, 24)}`)).filter(Boolean) as T[])
	return {
		switches: all('switches', (x, from, id) => { const f = { id, from, name: line(x.name, 24), say: line(x.say, 120), icon: iconOr(x.icon), on: slash(x.on), off: slash(x.off), status: line(x.status, 80) }; return !!(f.name && f.on && f.off && f.status) && f }),
		buttons: all('buttons', (x, from, id) => { const b = { id, from, name: line(x.name, 40), icon: iconOr(x.icon), run: slash(x.run) }; return !!(b.name && b.run) && b }),
		panels: all('panels', (x, from, id) => { const p: Pane = { id: `add:${id}`, from, label: line(x.name, 24), icon: iconOr(x.icon), widget: line(x.widget, 80), run: slash(x.run) || undefined }; return !!(p.label && p.widget) && p }),
	}
}
export const [added, setAdded] = createSignal<Added>({ switches: [], buttons: [], panels: [] })
export const loadAdded = () => ask('plugins').then(raw => setAdded(addedBy(raw)))

type Block = { text: string } | { bar: number; label: string; note: string } | { row: string[] } | { press: string; label: string }
/** A widget's lines: text, or one JSON object on a line for a bar, a pair or a button. */
export function blocksOf(lines: string[]): Block[] {
	const out: Block[] = []
	for (const l of lines) {
		let o: any
		if (l.startsWith('{')) try { o = JSON.parse(l) } catch {}
		const last = out.at(-1)
		if (typeof o?.bar === 'number') out.push({ bar: Math.max(0, Math.min(1, o.bar)), label: line(o.label, 80), note: line(o.note, 40) || `${Math.round(o.bar * 100)}%` })
		else if (Array.isArray(o?.row)) out.push({ row: o.row.slice(0, 2).map((x: unknown) => line(String(x), 200)) })
		else if (slash(o?.button)) out.push({ press: o.button, label: line(o.label, 40) || o.button })
		else if (last && 'text' in last) last.text += `\n${strip(l)}`
		else out.push({ text: strip(l) })
	}
	return out
}

export function AddedPanel(p: { v: View; of: Pane }) {
	const lines = () => p.v.widgets[p.of.widget] ?? []
	const blocks = createMemo(() => blocksOf(lines()))
	const send = (command: string) => act(prompt(p.v.id, command, []))
	return (
		<div class="plug-panel">
			<For each={blocks()} fallback={<p class="empty">{p.of.from} has nothing to show in this session yet.</p>}>
				{b => (
					<Switch>
						<Match when={'text' in b && b}>{x => <Markdown text={x().text} />}</Match>
						<Match when={'bar' in b && b}>{x => <div class="plug-bar"><span>{x().label}</span><small>{x().note}</small><Dots at={x().bar} /></div>}</Match>
						<Match when={'row' in b && b}>{x => <div class="pair"><b>{x().row[0]}</b><span>{x().row[1]}</span></div>}</Match>
						<Match when={'press' in b && b}>{x => <button type="button" class="button small" title={x().press} onClick={() => send(x().press)}>{x().label}</button>}</Match>
					</Switch>
				)}
			</For>
			<Show when={p.of.run}>{run => <button type="button" class="link" title={run()} onClick={() => send(run())}>Refresh</button>}</Show>
		</div>
	)
}
