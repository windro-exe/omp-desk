// A shell command as a line with stops, and what it printed as instruments.
import { createMemo, createSignal, For, Index, Match, Show, Switch } from 'solid-js'
import { Lettering } from './line'
import { copying, offer } from './Names'
import { Station } from './parts'
import { Copy, duration, Icon, strip } from './ui'
import { bytes, read, steps, type Part } from './read'

type P = { command: string; text: string; state: string; code?: number; ms?: number; open: boolean; /** Yours, not omp's. */ mine?: boolean; onOpen: () => void; ref?: (el: Element) => void }
const JOIN = { '': '', '|': 'into', '&&': 'if fine', '||': 'or else', ';': 'then' }

/** A bar of print dots: they swell where it is full and shrink to specks where it is not. */
function Field(p: { of: number; cols?: number; rows?: number; tone?: string }) {
	const cols = () => p.cols ?? 40
	const rows = () => p.rows ?? 2
	const dots = (lit: boolean) => {
		let d = ''
		for (let y = 0; y < rows(); y++) for (let x = 0; x < cols(); x++) {
			const on = Math.max(0, Math.min(1, (p.of * cols() - x + (y % 2 ? .5 : 0)) / 3))
			if (on > .05 !== lit) continue
			const r = lit ? .16 + on * .26 : .13
			d += `M${(x + .5 - r).toFixed(2)} ${y + .5}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`
		}
		return d
	}
	return <svg class={`field ${p.tone ?? ''}`} viewBox={`0 0 ${cols()} ${rows()}`} aria-hidden="true"><path class="off" d={dots(false)} /><path d={dots(true)} /></svg>
}

/** Without the shell's own last word about how it went, which the row already says. */
export const printed = (t: string) => strip(t).replace(/(\s*(\n|^)(\[?Command exited with code \d+\]?|\[(exit code \d+|took [^\]\n]+|ended by [^\]\n]+)\]))+\s*$/, '').trimEnd()

export function ShellCard(p: P) {
	const text = createMemo(() => printed(p.text))
	const going = () => p.state === 'running' || p.state === 'waiting'
	const failed = () => p.state === 'error' || !!p.code
	const [whole, setWhole] = createSignal(false)
	const all = createMemo(() => steps(p.command))
	const stops = createMemo(() => (whole() ? all() : all().slice(0, 8)).map(s => {
		const name = s.text.split(/\s/)[0] || s.text
		return { ...s, name, rest: s.text.slice(name.length).trim(), lost: new RegExp(`(^|\\W)${name.replace(/\W/g, '\\$&')}: (command )?not found`, 'm').test(text()) }
	}))
	const down = () => whole() || all().length > 5
	const end = () => (going() ? 'Running' : p.state === 'stopped' ? 'Stopped' : p.state === 'behind' ? 'In the background' : (p.ms ?? 0) > 0 ? duration(p.ms!) : failed() ? 'Failed' : 'Done')
	return (
		<section ref={el => (p.ref?.(el), offer(el, () => [copying('Copy command', p.command), !!text() && copying('Copy output', text()), { label: p.open ? 'Hide output' : 'Show output', icon: p.open ? 'chevron-up' : 'chevron-down', run: p.onOpen }]))} class="tool sh" classList={{ live: going(), failed: failed(), open: p.open }}>
			<Station live={going()} />
			<div class="route" classList={{ stacked: down(), lone: all().length === 1 }}>
				<ol aria-label={going() ? 'Running' : 'Ran'}>
					<For each={stops()}>{s => (
						<li classList={{ lost: s.lost, pipe: s.join === '|' }}>
							<Show when={s.join}><em>{JOIN[s.join]}</em></Show>
							<button type="button" aria-label={s.text} aria-expanded={down()} title={down() ? undefined : s.text} onClick={() => setWhole(!whole())}><b>{s.name}</b> <span>{s.lost && !down() ? 'not on this computer' : s.rest}</span><Show when={s.lost && down()}><small>not on this computer</small></Show></button>
						</li>
					)}</For>
					<Show when={all().length > stops().length}><li class="rest"><button type="button" onClick={() => setWhole(true)}>{all().length - stops().length} more</button></li></Show>
				</ol>
				<button type="button" class="route-end" aria-expanded={p.open} aria-label={`${end()}${p.code ? `, exit ${p.code}` : ''}. ${p.open ? 'Hide' : 'Show'} what it printed`} onClick={p.onOpen}>
					<i aria-hidden="true"><Show when={!going()}><Icon name={failed() || p.state === 'stopped' ? 'x' : 'check'} size={12} /></Show></i>
					<span>{p.mine ? 'You ran this' : end()}<Show when={p.code}><small>exit {p.code}</small></Show></span>
					<Icon name="chevron-down" size={13} class="turn" />
				</button>
				<span class="sh-does"><Copy text={() => p.command} label="Copy command" /></span>
			</div>
			<Show when={p.open}><Readout text={text()} going={going()} failed={failed()} lost={stops().filter(s => s.lost).map(s => s.name)} /></Show>
		</section>
	)
}

const is = <T extends Part['t']>(x: Part, t: T) => (x.t === t ? (x as Extract<Part, { t: T }>) : undefined)
export function Readout(p: { text: string; going: boolean; failed: boolean; lost: string[] }) {
	const [raw, setRaw] = createSignal(false)
	// The stop itself already says that its program is missing.
	const parts = createMemo(() => {
		const all = read(p.text, p.failed)
		const bare = (t: string) => t.replace(/\s*\([\d.]+\s?m?s\)$/, '')
		const failed = new Set(all.flatMap(x => (x.t === 'checks' ? x.list.filter(c => !c.ok).map(c => bare(c.name)) : [])))
		const tested = all.some(x => x.t === 'checks')
		// What the dots already say is not said again.
		return all.map(x => (tested && x.t === 'text' ? { ...x, lines: x.lines.filter(l => !/^\W*(tests|suites|pass|fail|cancelled|skipped|todo|duration_ms|failing tests:)( [\d.]+)?$/.test(l)) } : x))
			.filter(x => !(x.t === 'bad' && (failed.has(bare(x.text)) || p.lost.some(n => x.text.includes(`${n}: `)))) && !(x.t === 'text' && !x.lines.some(l => l.trim())))
			.map(x => (x.t === 'text' ? { ...x, lines: x.lines.join('\n').replace(/^(\s*\n)+|\s+$/g, '').split('\n') } : x))
	})
	const made = () => parts().some(x => x.t !== 'text')
	return (
		<div class="readout">
			<Show when={!raw()} fallback={<pre class="sh-raw" tabindex="0">{p.text}</pre>}>
				<Index each={parts()} fallback={<Show when={!p.going && !p.lost.length}><p class="sh-none">It printed nothing.</p></Show>}>{at => { const x = () => at(); return (
					<Switch>
						<Match when={is(x(), 'facts')}>{f => <Facts list={f().list} />}</Match>
						<Match when={is(x(), 'sizes')}>{s => <Sizes list={s().list} />}</Match>
						<Match when={is(x(), 'checks')}>{c => <Checks list={c().list} />}</Match>
						<Match when={is(x(), 'table')}>{t => <Table head={t().head} rows={t().rows} />}</Match>
						<Match when={is(x(), 'bad')}>{b => <p class="sh-bad"><Icon name="circle-alert" size={15} /><span>{b().text}</span><Show when={b().times > 1}><small>{b().times} times</small></Show></p>}</Match>
						<Match when={is(x(), 'text')}>{t => <Text lines={t().lines} />}</Match>
					</Switch>
				) }}</Index>
			</Show>
			<Show when={made() || raw()}><button type="button" class="sh-more" aria-pressed={raw()} onClick={() => setRaw(!raw())}>{raw() ? 'Show the readout' : 'Show as printed'}</button></Show>
		</div>
	)
}

/** Amounts of one kind are drawn against each other; the rest is set to be read. */
function Facts(p: { list: [string, string][] }) {
	const amounts = createMemo(() => { const l = p.list.filter(x => bytes(x[1]) > 0); return l.length > 1 ? l : [] })
	const words = () => p.list.filter(x => !amounts().includes(x))
	const most = () => Math.max(...amounts().map(x => bytes(x[1])))
	return (
		<>
			<Show when={words().length}><dl class="sh-facts"><For each={words()}>{([k, v]) => <div><dt>{k}</dt><dd>{v}</dd></div>}</For></dl></Show>
			<Show when={amounts().length}><dl class="gauges"><For each={amounts()}>{([k, v], i) => <div style={{ '--i': i() }}><dt>{k}</dt><dd><Field of={bytes(v) / most()} /><b>{v}</b></dd></div>}</For></dl></Show>
		</>
	)
}

function Sizes(p: { list: Extract<Part, { t: 'sizes' }>['list'] }) {
	const [all, setAll] = createSignal(false)
	const sorted = createMemo(() => p.list.toSorted((a, b) => b.bytes - a.bytes))
	const total = () => { const n = p.list.reduce((n, x) => n + x.bytes, 0); return n >= 1e6 ? `${(n / 1e6).toFixed(1)} MB` : `${Math.round(n / 1e3)} kB` }
	return (
		<div class="sizes">
			<p class="hero"><Lettering text={`${p.list.length}`} size={46} /><span>{p.list.every(x => /[./]/.test(x.name)) ? 'files' : 'sizes'}, {total()} together<Show when={p.list.length > 5}><small>The largest first</small></Show></span></p>
			<dl class="gauges"><Index each={all() ? sorted() : sorted().slice(0, 5)}>{(x, i) => <div style={{ '--i': i }}><dt title={x().name}>{x().name.split('/').pop()}</dt><dd><Field of={x().bytes / sorted()[0].bytes} /><b>{x().size}</b></dd></div>}</Index></dl>
			<Show when={p.list.length > 5}><button type="button" class="sh-more" onClick={() => setAll(!all())}>{all() ? 'Only the largest' : `Show all ${p.list.length}`}</button></Show>
		</div>
	)
}

/** One dot to a test, in the groups their names make. */
function Checks(p: { list: { name: string; ok: boolean }[] }) {
	const groups = createMemo(() => { const g = [...Map.groupBy(p.list, x => x.name.split(/[\s:>/.]/)[0])]; return g.length > 12 || p.list.length < g.length * 2 ? [['', p.list] as const] : g })
	const failed = () => p.list.filter(x => !x.ok)
	const [on, setOn] = createSignal('')
	return (
		<div class="tests">
			<p class="hero" classList={{ good: !failed().length }}><Lettering text={`${p.list.length - failed().length}`} size={46} /><span>of {p.list.length} passed<small>{on() || 'Point at a dot to read its name'}</small></span></p>
			<div class="groups" onPointerLeave={() => setOn('')}><For each={groups()}>{([name, list], i) => (
				<div style={{ '--i': i() }}><Show when={name}><span>{name}</span></Show><i><For each={list}>{x => <s classList={{ bad: !x.ok }} title={x.name} onPointerEnter={() => setOn(x.name)} />}</For></i></div>
			)}</For></div>
			<For each={failed()}>{f => <p class="sh-bad"><Icon name="x" size={15} /><span>{f.name}</span></p>}</For>
		</div>
	)
}

function Table(p: { head: string[]; rows: string[][] }) {
	const at = () => p.rows[0].findIndex((_, i) => p.rows.every(r => /^\d{1,3}%$/.test(r[i])))
	const num = (i: number) => p.rows.every(r => /^[\d.,]+\s?[\w%]{0,2}$/.test(r[i]))
	return (
		<Show when={at() >= 0 && p.rows.length <= 8} fallback={
			<div class="sh-table"><table>
				<thead><tr><For each={p.head}>{(h, i) => <th classList={{ num: num(i()) }}>{h}</th>}</For></tr></thead>
				<tbody><For each={p.rows}>{r => <tr><For each={r}>{(c, i) => <td classList={{ num: num(i()) }}>{c}</td>}</For></tr>}</For></tbody>
			</table></div>
		}>
			{/* How full something is comes first; its other columns say the rest in a line. */}
			<div class="tanks"><For each={p.rows}>{(r, i) => {
				const full = () => parseInt(r[at()])
				return (
					<div style={{ '--i': i() }}>
						<p><Lettering text={`${full()}`} size={46} /><span>%</span></p>
						<div><b>{r.at(-1)}</b><Field of={full() / 100} cols={44} rows={4} tone={full() > 85 ? 'high' : ''} /><small>{r.slice(0, -1).map((c, k) => (k === at() || !num(k) ? '' : `${c} ${p.head[k].toLowerCase().replace(/^avail$/, 'free')}`)).filter(Boolean).join(', ')}</small></div>
					</div>
				)
			}}</For></div>
		</Show>
	)
}

function Text(p: { lines: string[] }) {
	const [all, setAll] = createSignal(false)
	const cut = () => !all() && p.lines.length > 10
	return <>
		<Show when={cut()}><button type="button" class="sh-more" onClick={() => setAll(true)}>{p.lines.length - 8} lines before this</button></Show>
		<pre class="sh-raw" tabindex="0">{(cut() ? p.lines.slice(-8) : p.lines).join('\n')}</pre>
	</>
}
