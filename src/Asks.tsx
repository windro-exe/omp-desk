// Everything omp can stop and ask: approvals, choices, text, question sets and HTML forms.
import { createSignal, For, Match, onMount, Show, Switch } from 'solid-js'
import { HtmlForm } from './Form'
import { Island } from './line'
import { followLink, Markdown } from './Markdown'
import { animate } from './motion'
import { act, answer, ask, isDesktop, type View } from './store'
import { Copy, Icon, strip, typing } from './ui'

/** Approves this one call. omp lists wider grants first, so the first option is not it. */
export const once = (a: any): string | undefined => (a.approval ? a.options.find((o: string) => /^approve( once| file)?$/i.test(o)) : undefined)

function Select(p: { v: View; ask: any }) {
	const a = p.ask
	const many = a.selectionMarker === 'checkbox'
	const [plan, setPlan] = createSignal('')
	if (a.planFilePath) ask('file', { path: a.planFilePath }).then(f => setPlan(f.text ?? ''), () => {})
	// An approval's first line names the action; the rest is what would run.
	const [head, ...rest] = strip(a.title).split('\n')
	let list!: HTMLDivElement
	const pick = (value: string) => answer(p.v.id, a, { value })
	// An approval never starts on a button: a key held or meant for something else must not grant it.
	onMount(() => !typing() && (a.approval || a.planFilePath ? list : list.querySelectorAll('button')[a.initialIndex ?? 0])?.focus({ preventScroll: true }))
	const keys = (e: KeyboardEvent) => {
		const all = [...list.querySelectorAll('button')]
		const i = all.indexOf(document.activeElement as HTMLButtonElement)
		if (e.key === 'ArrowDown' || e.key === 'ArrowRight') all[(i + 1) % all.length].focus()
		else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') all[(Math.max(i, 0) - 1 + all.length) % all.length].focus()
		else return
		e.preventDefault()
	}
	return (
		<>
			<h3>
				<Show when={a.approval} fallback={<Icon name="message-circle-question-mark" />}><Island seed={p.v.path ?? p.v.id} size={28} mood="ask" /></Show>
				{head}
			</h3>
			<Show when={rest.join('').trim() && !plan()}>
				<pre class="detail">{rest.join('\n').trim()}</pre>
			</Show>
			<Show when={plan()}>
				<div class="plan">
					<Markdown text={plan()} />
				</div>
			</Show>
			<div ref={list} tabindex="-1" class="options" classList={{ inline: a.options.length <= 4 && !a.optionDetails }} role="group" onKeyDown={keys}>
				<For each={a.options as string[]}>
					{(o, i) => (
						<button type="button" class="option" classList={{ primary: o === once(a) || (!!a.planFilePath && i() === 0), danger: !!a.approval && /^(deny|reject)/i.test(o) }} onClick={() => pick(o)}>
							<Show when={a.selectionMarker && i() < (a.markableCount ?? a.options.length)}>
								<i class="marker" classList={{ box: many, on: a.checkedIndices?.includes(i()) }} aria-hidden="true" />
							</Show>
							<span>
								{o}
								<Show when={o === once(a)}>
									<kbd>Ctrl Enter</kbd>
								</Show>
								<Show when={a.optionDetails?.[i()]?.description}>
									<small>{a.optionDetails[i()].description}</small>
								</Show>
							</span>
						</button>
					)}
				</For>
			</div>
		</>
	)
}

function Text(p: { v: View; ask: any }) {
	const a = p.ask
	const [value, setValue] = createSignal<string>(a.prefill ?? '')
	const send = () => answer(p.v.id, a, { value: value() })
	return (
		<form onSubmit={e => (e.preventDefault(), send())}>
			<h3>{a.title}</h3>
			<Show
				when={a.method === 'editor'}
				fallback={<input autofocus type={a.secret ? 'password' : 'text'} aria-label={a.title} placeholder={a.placeholder} autocomplete="off" value={value()} onInput={e => setValue(e.currentTarget.value)} />}
			>
				<textarea autofocus rows="8" aria-label={a.title} value={value()} onInput={e => setValue(e.currentTarget.value)} onKeyDown={e => e.key === 'Enter' && (e.ctrlKey || e.metaKey) && send()} />
			</Show>
			<div class="options inline">
				<button class="option primary">Submit</button>
			</div>
		</form>
	)
}

function Questions(p: { v: View; ask: any }) {
	const qs: any[] = p.ask.questions
	const [step, setStep] = createSignal(0)
	const [picked, setPicked] = createSignal<Record<string, string[]>>({})
	const [custom, setCustom] = createSignal<Record<string, string>>({})
	const q = () => qs[step()]
	const chosen = () => picked()[q().id] ?? []
	const done = () => chosen().length > 0 || !!custom()[q().id]?.trim()
	const next = () => {
		if (step() < qs.length - 1) return setStep(step() + 1)
		answer(p.v.id, p.ask, { answers: qs.map(x => ({ id: x.id, selectedOptions: picked()[x.id] ?? [], customInput: custom()[x.id]?.trim() || undefined })) })
	}
	const toggle = (label: string) => {
		const now = chosen()
		setPicked({ ...picked(), [q().id]: q().multi ? (now.includes(label) ? now.filter(x => x !== label) : [...now, label]) : [label] })
		if (!q().multi && !custom()[q().id]) next()
	}
	return (
		<form onSubmit={e => (e.preventDefault(), done() && next())}>
			<h3>
				<Icon name="message-circle-question-mark" />
				{q().question}
				<Show when={qs.length > 1}>
					<small>
						{step() + 1} of {qs.length}
					</small>
				</Show>
			</h3>
			<div class="options" role={q().multi ? 'group' : 'radiogroup'} aria-label={q().question}>
				<For each={q().options}>
					{(o: any, i) => (
						<button type="button" class="option" role={q().multi ? 'checkbox' : 'radio'} aria-checked={chosen().includes(o.label)} onClick={() => toggle(o.label)}>
							<i class="marker" classList={{ box: q().multi, on: chosen().includes(o.label) }} aria-hidden="true" />
							<span>
								{o.label}
								<Show when={q().recommended === i()}>
									<em>Recommended</em>
								</Show>
								<Show when={o.description}>
									<small>{o.description}</small>
								</Show>
								<Show when={o.preview}>
									<pre>{o.preview}</pre>
								</Show>
							</span>
						</button>
					)}
				</For>
			</div>
			<input type="text" placeholder="Something else…" aria-label="Your own answer" value={custom()[q().id] ?? ''} onInput={e => setCustom({ ...custom(), [q().id]: e.currentTarget.value })} />
			<div class="options inline">
				<Show when={step() > 0}>
					<button type="button" class="option" onClick={() => setStep(step() - 1)}>Back</button>
				</Show>
				<button class="option primary" disabled={!done()}>{step() < qs.length - 1 ? 'Next' : 'Send answers'}</button>
			</div>
		</form>
	)
}

export function Asks(p: { v: View }) {
	const current = () => p.v.asks[0]
	const cancel = () => answer(p.v.id, current(), { cancelled: true })
	return (
		<Show when={current()} keyed>
			{a => (
				<section
					ref={el => queueMicrotask(() => el.isConnected && animate(el, [{ opacity: 0, transform: 'translateY(30px) scale(.96)' }, { opacity: 1, transform: 'none' }], 640, 'lively'))}
					class="asking"
					classList={{ approval: a.approval }}
					role="alertdialog"
					aria-label={a.title ?? 'omp is asking'}
					onClick={followLink}
					onKeyDown={e => {
						if (e.key === 'Escape') cancel()
						if (e.key === 'Enter' && e.ctrlKey && !e.repeat && once(a)) answer(p.v.id, a, { value: once(a) })
					}}
				>
					<button type="button" class="icon-button dismiss" aria-label="Dismiss" title="Dismiss (Esc)" onClick={cancel}>
						<Icon name="x" size={14} />
					</button>
					<Switch>
						<Match when={a.method === 'select'}>
							<Select v={p.v} ask={a} />
						</Match>
						<Match when={a.method === 'confirm'}>
							<h3>{a.title}</h3>
							<p>{a.message}</p>
							<div class="options inline">
								<button type="button" autofocus class="option primary" onClick={() => answer(p.v.id, a, { confirmed: true })}>Yes</button>
								<button type="button" class="option" onClick={() => answer(p.v.id, a, { confirmed: false })}>No</button>
							</div>
						</Match>
						<Match when={a.method === 'input' || a.method === 'editor'}>
							<Text v={p.v} ask={a} />
						</Match>
						<Match when={a.method === 'ask'}>
							<Questions v={p.v} ask={a} />
						</Match>
						<Match when={a.method === 'form'}>
							<HtmlForm v={p.v} ask={a} />
						</Match>
						<Match when={a.method === 'open_url'}>
							<h3>
								<Icon name="external-link" />
								Continue in your browser
							</h3>
							<Show when={a.instructions}>
								<p>{a.instructions}</p>
							</Show>
							<p class="url">
								<code>{a.url}</code>
								<Copy text={() => a.url} label="Copy link" />
							</p>
							<div class="options inline">
								<button type="button" autofocus class="option primary" onClick={() => (isDesktop ? act(ask('browse', { url: a.url })) : window.open(a.url, '_blank', 'noopener'), answer(p.v.id, a, {}))}>Open link</button>
							</div>
						</Match>
					</Switch>
					<Show when={p.v.asks.length > 1}>
						<small class="queue-count">{p.v.asks.length - 1} more waiting</small>
					</Show>
				</section>
			)}
		</Show>
	)
}
