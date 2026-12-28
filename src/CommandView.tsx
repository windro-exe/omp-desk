// The commands that list or tell something, as views: what omp prints for them, with its actions beside it.
import { createSignal, For, onCleanup, Show, type JSX } from 'solid-js'
import { asPrinted } from './convo'
import { Markdown } from './Markdown'
import { setChosen, setOverlay } from './panel'
import { Choice } from './parts'
import { Steps } from './settings/catalogue'
import { setQuery } from './settings/rows'
import { act, busy, capture, restart, runCommand, setCapture, state, type View } from './store'
import { Dialog, Icon, IconButton, Long, strip, Switch } from './ui'
import { answer, fill, fits, grouped, lineOf, read, versions, type Act, type Fields, type Form, type Part, type Shown } from './views'

/** One line at a time: what omp prints goes to whoever asked last. */
let turn: Promise<unknown> = Promise.resolve()
const ask = (id: string, line: string) => {
	const said = turn.catch(() => {}).then(async () => {
		try {
			await runCommand(id, line)
			return strip(capture()?.lines.join('\n') ?? '')
		} finally {
			setCapture()
		}
	})
	turn = said
	return said
}

export function CommandView(p: { v: View; shown: Shown }) {
	const s = p.shown
	const id = p.v.id
	const close = () => setChosen()
	const word = (t: string) => s.words?.[t] ?? t
	const tabs = s.parts.filter(x => x.tab)
	const [tab, setTab] = createSignal(tabs[0])
	const parts = () => (tabs.length ? [tab()] : s.parts)
	const [told, setTold] = createSignal<Record<string, string>>({})
	const [doing, setDoing] = createSignal('')
	const [sure, setSure] = createSignal('')
	const [said, setSaid] = createSignal<{ at: string; text: string }>()
	const [find, setFind] = createSignal('')
	const load = async () => {
		for (const x of s.parts) {
			const text = await ask(id, x.load)
			setTold(t => ({ ...t, [x.load]: text }))
		}
	}
	act(load())
	if (s.every) {
		const t = setInterval(() => !doing() && !document.hidden && load().catch(() => {}), s.every * 1000)
		onCleanup(() => clearInterval(t))
	}
	const off = () => !!s.off && Object.values(told()).some(t => new RegExp(s.off!, 'm').test(t))

	/** Runs a line and says, where it was asked for, what came of it. */
	const run = async (line: string, at: string, shut?: string) => {
		if (doing()) return false
		setDoing(at)
		setSaid()
		try {
			const text = await ask(id, line)
			if (shut && text.includes(shut)) return close(), true
			setSaid({ at, text: answer(s, text) })
			await load()
			return true
		} finally {
			setDoing('')
		}
	}
	const Do = (b: { a: Act; f?: Fields; at: string }) => {
		const key = () => `${b.at} ${b.a.label}`
		const press = () => {
			if (b.a.sure && sure() !== key()) return void setSure(key())
			setSure('')
			act(run(fill([b.a.line], b.f ?? {})[0], b.at, b.a.shut))
		}
		return (
			<button type="button" class="button small" classList={{ danger: sure() === key() }} disabled={!!doing()} onClick={press} onBlur={() => sure() === key() && setSure('')}>
				{sure() === key() ? b.a.sure : b.a.label}
			</button>
		)
	}
	const Said = (b: { at: string }) => (
		<Show when={doing() === b.at ? 'Working…' : said()?.at === b.at && said()!.text}>
			{t => <div class="cv-said" role="status"><Markdown text={asPrinted(t())} /></div>}
		</Show>
	)

	const Row = (b: { x: Part; f: Fields; at: string }) => {
		const tags = () => fill(b.x.tags ?? [], b.f).map(t => word(t.replace(/^\((.*)\)$/, '$1')))
		const note = () => fill(b.x.note ?? [], b.f).join(' · ')
		const acts = () => b.x.acts?.filter(a => fits(a, b.f)) ?? []
		const w = b.x.switch
		const steps = () => {
			const l = b.x.steps?.by[b.f.name]
			const now = b.f.value === 'provider default' ? 'default' : b.f.value
			return l && { now, list: (l.includes(now) ? l : [l[0], now, ...l.slice(1)].sort((x, y) => (x === 'default' ? -1 : y === 'default' ? 1 : +x - +y))).map(v => [v, v === 'default' ? 'Default' : v] as [string, string]) }
		}
		return (
			<li>
				<div class="cv-row">
					<div>
						<b><Long text={word(b.x.name ? fill([b.x.name], b.f)[0] : b.f.name)} /></b>
						<For each={tags()}>{t => <small>{t}</small>}</For>
						<Show when={note()}><p><Long text={note()} /></p></Show>
					</div>
					<Show when={w}>{w => <Switch label={b.f.name} on={b.f[w().field] === w().is} onChange={on => act(run(fill([on ? w().on : w().off], b.f)[0], b.at))} />}</Show>
					<Show when={steps()}>{t => <Steps label={word(b.f.name)} list={t().list} value={t().now} onChange={value => act(run(fill([b.x.steps!.line], { ...b.f, value: String(value) })[0], b.at))} />}</Show>
				</div>
				<Show when={acts().length}><div class="cv-acts"><For each={acts()}>{a => <Do a={a} f={b.f} at={b.at} />}</For></div></Show>
				<Said at={b.at} />
			</li>
		)
	}
	const Body = (b: { x: Part }) => {
		const text = () => told()[b.x.load]
		const got = () => read(b.x, text() ?? '')
		const has = (n: string) => n.toLowerCase().includes(find().trim().toLowerCase())
		const kinds: Record<string, () => JSX.Element> = {
			facts: () => <dl class="cv-facts"><For each={got().rows}>{f => <><dt>{word(f.name)}</dt><dd><Long text={f.value} /></dd></>}</For></dl>,
			names: () => (
				<>
					<Show when={got().rows.length > 24}><input type="search" aria-label="Find a tool" placeholder="Find a tool" value={find()} onInput={e => setFind(e.currentTarget.value)} /></Show>
					<For each={grouped(b.x, got().rows).map(g => ({ ...g, names: g.names.filter(has) })).filter(g => g.names.length)}>{g => (
						<><h3>{g.title} <small>{g.names.length}</small></h3><ul class="cv-names"><For each={g.names}>{n => <li>{n}</li>}</For></ul></>
					)}</For>
				</>
			),
			text: () => <div class="cv-text"><Markdown text={asPrinted(got().rest)} /></div>,
			log: () => <For each={versions(got().rest)} fallback={<Markdown text={got().rest} />}>{(x, i) => <details class="cv-version" open={!i()}><summary><Icon name="chevron-right" size={14} />{x.name}</summary><Markdown text={x.text} /></details>}</For>,
		}
		return (
			<Show when={text() !== undefined} fallback={<p class="empty">Asking omp…</p>}>
				<Show when={!got().none} fallback={<Show when={b.x.empty}><p class="empty">{b.x.empty}</p></Show>}>
					<Show when={b.x.title}><h3>{b.x.title}</h3></Show>
					{kinds[b.x.kind ?? '']?.() ?? (
						<>
							<ul class="cv-rows"><For each={got().rows.map((_, i) => i)}>{i => <Show when={got().rows[i]}>{f => <Row x={b.x} f={f()} at={`${b.x.load} ${fill([b.x.name ?? '{name}'], f())[0]}`} />}</Show>}</For></ul>
							<Show when={got().rest}><div class="cv-text"><Markdown text={asPrinted(got().rest)} /></div></Show>
						</>
					)}
				</Show>
			</Show>
		)
	}
	const Ask = (b: { form: Form }) => {
		const [typed, setTyped] = createSignal<Fields>({})
		const one = b.form.fields.length === 1
		const [open, setOpen] = createSignal(one)
		const line = () => lineOf(b.form, typed())
		const put = (k: string, t: string) => setTyped(f => ({ ...f, [k]: t }))
		const send = async () => (await run(line(), b.form.title)) && (setTyped({}), setOpen(one))
		return (
			<Show when={open()} fallback={<div><button type="button" class="button" onClick={() => setOpen(true)}><Icon name="plus" size={14} />{b.form.title}</button><Said at={b.form.title} /></div>}>
				<form class="cv-form" classList={{ one }} onSubmit={e => (e.preventDefault(), line() && act(send()))}>
				<h3>{b.form.title}</h3>
				<For each={b.form.fields}>{x => x.pick
					? <Choice label={b.form.title} value={typed()[x.key] ?? x.pick[0][0]} options={x.pick} onChange={t => put(x.key, t)} />
					: <input type="text" aria-label={x.hint} placeholder={x.hint} value={typed()[x.key] ?? ''} onInput={e => put(x.key, e.currentTarget.value)} spellcheck={false} autocapitalize="off" autocomplete="off" />}</For>
				<button class="button primary" disabled={!line() || !!doing()}>{b.form.verb}</button>
				<Said at={b.form.title} />
			</form>
			</Show>
		)
	}

	return (
		<Dialog label={s.title} onClose={close} class="command cv">
			<header>
				<Icon name={s.icon} />
				<h2>{s.title}</h2>
				<Show when={s.text}><p>{s.text}</p></Show>
				<IconButton icon="x" label="Close" onClick={close} />
			</header>
			<Show when={!off()} fallback={
				<div class="cv-off">
					<p>This is switched off in omp's settings.</p>
					<button type="button" class="button" onClick={() => (close(), setQuery(s.find!), setOverlay('settings'))}>Open its setting</button>
				</div>
			}>
				<Show when={tabs.length}><Choice label={s.title} value={tab().tab} options={tabs.map(x => [x.tab!, x.tab!])} onChange={t => setTab(tabs.find(x => x.tab === t)!)} /></Show>
				<For each={parts()}>{x => <section><Body x={x} /></section>}</For>
				<Show when={s.acts}><div><div class="cv-acts"><For each={s.acts!.filter(a => a.needs === undefined || read(s.parts[a.needs], told()[s.parts[a.needs].load] ?? '').rows.length)}>{a => <Do a={a} at="view" />}</For></div><Said at="view" /></div></Show>
				<For each={s.forms}>{f => <Ask form={f} />}</For>
				<Show when={s.restart}>
					<p class="cv-hint">{s.hint} <button type="button" class="link" disabled={busy(state.views[id])} onClick={() => (close(), act(restart(id)))}>Restart it now</button></p>
				</Show>
			</Show>
		</Dialog>
	)
}
