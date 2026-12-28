import { createEffect, createMemo, createSignal, For, Index, Match, on, onCleanup, onMount, Show, Switch, useContext } from 'solid-js'
import { brief, nested, type Block, type Item, type Report } from './convo'
import { Island, Swarm } from './line'
import { asks, Markdown } from './Markdown'
import { Marks } from './Margin'
import { strip as unmarked } from './marks'
import { Magic, Thought, Work } from './parts'
import { copying, offer, quote, selecting, wordsOf } from './Names'
import { setAgent, setPanel } from './panel'
import { moving, prefs } from './prefs'
import { ShellCard } from './shell'
import { Away, Glimpse, isStep, KIND, Notes, notesAt, onTheWay, runFrom, settle, Steps, type Note } from './sides'
import { act, ask, busy, command, loadOlder, reload, set, setEditorText, toast, wide, type View } from './store'
import { Picture, ToolCard } from './tools'
import { compact, Copy, duration, Icon, Menu, money, strip } from './ui'

const textOf = (blocks: Block[]) => blocks.map(b => (b.t === 'text' ? b.text : '')).filter(Boolean).join('\n\n')

/** Live messages carry no entry id; the saved file does, under the same role and time. */
async function entryOf(v: View, item: Item) {
	if ('entry' in item && item.entry) return item.entry
	const r = await ask('read', { path: v.path, limit: 400 })
	const at = 'at' in item ? item.at : 0
	const found = r.entries.findLast((e: any) => e.message?.role === item.k && e.message.timestamp === at)
	if (!found) throw new Error('omp has not saved this message yet')
	return found.id as string
}

/** Leaves a later part of the conversation behind, in the same file or in a copy. */
export async function goBack(v: View, item: Extract<Item, { k: 'user' }>, type: 'branch' | 'fork', text?: string) {
	const entryId = await entryOf(v, item)
	const r = await command(v.id, type, { entryId })
	if (r.cancelled) return
	await reload(v.id)
	if (type === 'branch') setEditorText({ view: v.id, text: unmarked(text ?? r.text ?? textOf(item.blocks)) })
	else toast('Continuing in a copy of this session', 'info')
}

/** Your message, with the words omp acts on marked. */
const Said = (p: { text: string }) => <div class="plain"><Magic text={p.text} /></div>

/** Text that wraps leaves its box as wide as it could be; this takes it back to the longest line. */
function hug(el: HTMLElement) {
	const row = () => el.closest<HTMLElement>('[data-row]')
	const look = () => {
		el.style.width = ''
		const [box, pad] = [el.getBoundingClientRect(), parseFloat(getComputedStyle(el).paddingRight)]
		if (el.querySelector('img')) return
		let end = 0
		const all = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
		const line = document.createRange()
		while (all.nextNode()) { line.selectNodeContents(all.currentNode); for (const r of line.getClientRects()) end = Math.max(end, r.right) }
		if (end && end + pad < box.right - 2) el.style.width = `${Math.ceil(end - box.left + pad) + 1}px`
	}
	onMount(() => {
		let wide = 0
		const o = new ResizeObserver(([e]) => { if (e.contentRect.width !== wide) (wide = e.contentRect.width, look()) })
		if (row()) o.observe(row()!)
		document.fonts?.ready.then(look)
		onCleanup(() => o.disconnect())
	})
}

function UserMessage(p: { v: View; item: Extract<Item, { k: 'user' }> }) {
	const acts = () => [
		{ label: 'Edit from here', hint: 'new branch', icon: 'undo-2', apart: true, run: () => act(goBack(p.v, p.item, 'branch')) },
		{ label: 'Fork the session here', icon: 'git-fork', run: () => act(goBack(p.v, p.item, 'fork')) },
	]
	return (
		<article class="user" ref={el => offer(el, () => [copying('Copy', textOf(p.item.blocks)), ...acts(), selecting(el.querySelector('.bubble')!)])}>
			<div class="bubble" ref={hug}>
				<For each={p.item.blocks}>{b => (b.t === 'text' ? <Said text={b.text} /> : b.t === 'image' ? <Picture data={b.data} mime={b.mime} /> : null)}</For>
			</div>
			<div class="actions">
				<Copy text={() => textOf(p.item.blocks)} />
				<Menu
					label="Message actions"
					class="icon-button"
					choices={() => acts().map(c => ({ ...c, apart: false }))}
				>
					<Icon name="ellipsis" size={14} />
				</Menu>
			</div>
		</article>
	)
}

function Thinking(p: { text: string; live: boolean; only?: boolean; within?: boolean }) {
	const [touched, setTouched] = createSignal<boolean>()
	const away = useContext(Away)
	const self = createMemo<boolean>(was => prefs.thinking === 'open' || (prefs.thinking === 'live' && (p.live || (!!was && away()))))
	// The line it is all of is its head. It stays open when more steps join it.
	createEffect(() => p.only && setTouched(true))
	const open = () => p.only || (touched() ?? self())
	const peek = () => !p.within && prefs.thinking === 'live' && touched() === undefined && self()
	const plain = () => p.text.replace(/\*\*/g, '')
	return (
		<Show when={p.text.trim() || p.live}>
			<section class="tool thinking" classList={{ live: p.live, open: open(), own: !p.within }}>
				<Show when={!p.only}><button type="button" class="tool-head" aria-expanded={open()} onClick={() => setTouched(!open())}>
					<Work name="thought" live={p.live} />
					<b>{p.live ? 'Thinking' : 'Thought'}</b>
					<span class="what words"><Show when={!open() && !p.live}>{p.text.replace(/\*\*/g, '').trim().split('\n')[0].slice(0, 110)}</Show></span>
					<Icon name="chevron-down" size={13} class="turn" />
				</button></Show>
				<Show when={open()}>
					<Show when={p.live || (away() && prefs.thinking === 'live' && self())} fallback={<Markdown text={p.text} class="thought" />}><Show when={peek()} fallback={<Thought text={plain()} live={p.live} />}><Show when={p.text.trim()}><Glimpse text={plain()} live={p.live} onOpen={() => setTouched(true)} /></Show></Show></Show>
				</Show>
			</section>
		</Show>
	)
}

function AssistantMessage(p: { v: View; item: Extract<Item, { k: 'assistant' }>; at: number; last: boolean }) {
	const text = () => textOf(p.item.blocks)
	const run = (i: number) => runFrom(p.v.items, p.at, i)
	/** All of it may be steps that an earlier message already gathers. */
	const bare = () => !p.item.error && p.item.blocks.length > 0 && p.item.blocks.every((b, i) => isStep(b) && !run(i))
	/** Words that come after steps stand clear of them. */
	const after = (i: number) => { const was = p.v.items[p.at - 1]; return isStep(i ? p.item.blocks[i - 1] : was?.k === 'assistant' ? was.blocks.at(-1) : undefined) }
	/** It ended with a question, and nothing came after it. */
	const waits = createMemo(() => p.at === p.v.items.length - 1 && !p.item.live && !busy(p.v) && p.item.blocks.at(-1)?.t === 'text' && asks((p.item.blocks.at(-1) as any).text))
	return (
		<Show when={!bare()}>
		<article class="assistant" classList={{ live: p.item.live, asks: waits() }} ref={el => offer(el, () => (text().trim() ? [copying('Copy reply', wordsOf(el)), copying('Copy as Markdown', text()), quote(p.v, text()), selecting(el)] : []))}>
			<Index each={p.item.blocks}>
				{(b, i) => (
					<Switch>
						<Match when={isStep(b())}>
							<Show when={run(i)}>{list => (
								<Steps list={list()} v={p.v} card={(s, only) => (
									<Show when={s().block.t === 'tool'} fallback={<Thinking within only={only()} text={(s().block as any).text} live={!!s().item.live && s().at === s().item.blocks.length - 1} />}>
										<ToolCard within only={only()} call={s().block as any} run={p.v.tools[(s().block as any).id]} live={busy(p.v) && s().item === p.v.items.findLast(x => x.k === 'assistant')} agents={p.v.agents} />
									</Show>
								)} />
							)}</Show>
						</Match>
						<Match when={b().t === 'text' && (b() as any).text}>
							<Markdown text={(b() as any).text} class={`${onTheWay(p.v.items, p.at, i) ? 'way' : ''} ${after(i) ? 'after' : ''}`} />
						</Match>
						<Match when={b().t === 'thinking'}>
							<Thinking text={(b() as any).text} live={!!p.item.live && i === p.item.blocks.length - 1} />
						</Match>
						<Match when={b().t === 'tool'}>
							<ToolCard call={b() as any} run={p.v.tools[(b() as any).id]} live={p.last && busy(p.v)} agents={p.v.agents} />
						</Match>
						<Match when={b().t === 'image'}>
							<Picture data={(b() as any).data} mime={(b() as any).mime} />
						</Match>
					</Switch>
				)}
			</Index>
			<Show when={p.item.error}>
				<p class="note error">
					<Icon name="circle-alert" size={14} />
					<span>{p.item.error}</span>
				</p>
			</Show>
			<Show when={!p.item.live && text() && !p.item.blocks.some(b => b.t === 'tool')}>
				<footer class="actions">
					<Copy text={text} label="Copy reply" />
					<small>
						{p.item.model}
						<Show when={p.item.usage?.output}> · {compact(p.item.usage.output)} tokens</Show>
						<Show when={p.item.usage?.cost?.total}> · {money(p.item.usage.cost.total)}</Show>
						<Show when={p.item.ms}> · {duration(p.item.ms)}</Show>
					</small>
				</footer>
			</Show>
		</article>
		</Show>
	)
}

/** What a worker brings back: the start of it, and the rest when you ask. */
function ReportOf(p: { v: View; r: Report }) {
	const { r } = p
	const short = brief(r.text)
	const [all, setAll] = createSignal(false)
	const more = short.length < nested(r.text).trim().length
	return (
		<li>
			<Island seed={r.who} size={28} mood={r.ok ? 'done' : 'failed'} />
			<div>
				<b>{r.who}<small>{r.ok ? 'reports back' : 'did not finish'}{r.note && ` · ${r.note}`}</small></b>
				<Markdown text={all() ? r.text : short} />
				<Show when={more || (r.cut && p.v.agents[r.who])}>
					<p class="report-more">
						<Show when={more}><button type="button" class="link" aria-expanded={all()} onClick={() => setAll(!all())}>{all() ? 'Show less' : 'Show all'}</button></Show>
						{/* omp passes on only the start of a very long one. */}
						<Show when={r.cut && (all() || !more) && p.v.agents[r.who]}><button type="button" class="link" onClick={() => (setAgent(r.who), setPanel('agents'))}>Read the rest</button></Show>
					</p>
				</Show>
			</div>
		</li>
	)
}

function Fold(p: { title: string; text: string }) {
	return (
		<details class="fold">
			<summary>
				<Icon name="chevron-right" size={13} />
				{p.title}
			</summary>
			<Markdown text={p.text} />
		</details>
	)
}

/** The advisor read along. It talks to omp, not to you, so a note is one quiet line until you open it; only a blocker opens itself. */
const Advice = (p: { notes: Note[] }) => (
	<For each={p.notes}>
		{n => (
			<details class={`advice ${n.severity ?? 'note'}`} open={n.severity === 'blocker'}>
				<summary>
					<Icon name={KIND[n.severity ?? ''] ?? 'info'} size={15} />
					<b>{n.advisor ?? 'Advisor'}</b>
					<em>{n.severity ?? 'note'}</em>
					<span>{n.note.replace(/[*`]/g, '').slice(0, 160)}</span>
					<Icon name="chevron-down" size={13} class="turn" />
				</summary>
				<Markdown text={n.note} />
			</details>
		)}
	</For>
)

function Row(p: { v: View; item: Item; at: number; last: boolean }) {
	const notes = createMemo(() => notesAt(p.v.items, p.at))
	const [open, setOpen] = createSignal(true)
	const as = <K extends Item['k']>(k: K) => (p.item.k === k ? (p.item as Extract<Item, { k: K }>) : undefined)
	return (
		<Switch>
			<Match when={as('user')}>{i => <UserMessage v={p.v} item={i()} />}</Match>
			<Match when={as('assistant')}>{i => <AssistantMessage v={p.v} item={i()} at={p.at} last={p.last} />}</Match>
			<Match when={as('reports')}>
				{i => (
					<ul class="reports">
						<For each={i().list}>{r => <ReportOf v={p.v} r={r} />}</For>
					</ul>
				)}
			</Match>
			<Match when={as('advice')}>{i => <Show when={wide()} fallback={<Marks v={p.v} item={i()} at={p.at} />}><Show when={notes().length}><Notes notes={notes()} line={() => <Advice notes={notes()} />} /></Show></Show>}</Match>
			<Match when={as('fold')}>{i => <Fold title={i().title} text={i().text} />}</Match>
			<Match when={as('shell')}>
				{i => (
					<ShellCard mine command={i().command} text={i().output} state="done" code={i().code} open={open()} onOpen={() => setOpen(!open())} />
				)}
			</Match>
			<Match when={as('note')}>
				{i => (
					<div class={`note ${i().level}`}>
						<Show when={i().level !== 'quiet'}>
							<Icon name={i().level === 'info' ? 'corner-down-right' : 'triangle-alert'} size={14} />
						</Show>
						<div>
							<Show when={i().title}>
								<b>{i().title}</b>
							</Show>
							<Show when={i().level === 'info'} fallback={<span>{strip(i().text)}</span>}>
								<Show when={i().text.split('\n').length > 40} fallback={<Markdown text={strip(i().text)} />}>
									<details class="note-long"><summary><Icon name="chevron-right" size={14} />omp printed {i().text.split('\n').length} lines</summary><Markdown text={strip(i().text)} /></details>
								</Show>
							</Show>
						</div>
					</div>
				)}
			</Match>
		</Switch>
	)
}

/** Between two steps there is nothing to show yet, but omp is at it. */
function Activity(p: { v: View }) {
	const [now, setNow] = createSignal(Date.now())
	const began = Date.now()
	const timer = setInterval(() => setNow(Date.now()), 1000)
	onCleanup(() => clearInterval(timer))
	const seconds = () => Math.floor((now() - began) / 1000)
	return (
		<p class="activity" role="status">
			<Swarm />
			<span>{p.v.starting ? 'Starting omp' : p.v.activity || 'Working'}</span>
			<Show when={seconds() > 2}>
				<small aria-hidden="true">{duration(seconds() * 1000).replace('.0', '')}</small>
			</Show>
		</p>
	)
}

/** Items from `cut` on are still to come at the point you are looking back to. */
export function Transcript(p: { v: View; cut?: number }) {
	let box!: HTMLDivElement
	let inner!: HTMLDivElement
	const [stuck, setStuck] = createSignal(true)
	const now = () => p.cut === undefined
	const bottom = (smooth = false) => box.scrollTo({ top: box.scrollHeight, behavior: smooth && moving() ? 'smooth' : 'instant' })
	const lastAssistant = createMemo(() => p.v.items.findLastIndex(i => i.k === 'assistant'))
	/** A step or a thought that moves by itself already says that omp is working. */
	const shows = () => {
		const i = p.v.items[lastAssistant()] as Extract<Item, { k: 'assistant' }> | undefined
		const b = i?.blocks.at(-1)
		return lastAssistant() === p.v.items.length - 1 && !!b && (b.t === 'tool' ? /running|waiting/.test(p.v.tools[b.id]?.state ?? 'waiting') : !!i!.live && b.t !== 'image')
	}

	onMount(() => {
		// Follows new content only while the reader is already at the end.
		const watch = new ResizeObserver(() => (settle(inner), stuck() && now() && bottom()))
		watch.observe(inner)
		watch.observe(box)
		onCleanup(() => watch.disconnect())
	})
	createEffect(on(() => p.v.id, (id, was) => id !== was && (setStuck(true), queueMicrotask(bottom))))
	createEffect(on(() => p.v.sending.length, (n, was = 0) => n > was && (setStuck(true), queueMicrotask(() => bottom(true)))))
	createEffect(() => stuck() && (inner.style.minHeight = ''))
	// By value: every new message works it out again, and must not take a reader to the end.
	createEffect(on(createMemo(() => p.cut), cut => {
		if (cut === undefined) return bottom()
		const last = inner.querySelectorAll<HTMLElement>(':scope > [data-row]:not(.later) > .user')
		last[last.length - 1]?.scrollIntoView({ block: 'start', behavior: moving() ? 'smooth' : 'instant' })
	}, { defer: true }))

	let seen = 0
	let tall = 0
	const onScroll = async () => {
		const [top, all, high] = [box.scrollTop, box.scrollHeight, box.clientHeight]
		const left = all - top - high
		// A thought that folds makes the page shorter and moves it too: only the reader leaves the end or comes back to it.
		if (top < seen && all >= tall && left > 1) setStuck(false)
		else if (top > seen && left < 60) setStuck(true)
		;[seen, tall] = [top, all]
		// What folds below must not pull away the page being read.
		if (!stuck()) inner.style.minHeight = `${top + high}px`
		if (box.scrollTop < 400 && p.v.more && !p.v.loading) {
			const from = box.scrollHeight - box.scrollTop
			await act(loadOlder(p.v.id))
			box.scrollTop = box.scrollHeight - from
		}
	}
	return (
		<div class="transcript-wrap">
			<div ref={el => (offer((box = el), () => [{ label: 'New session', icon: 'plus', run: () => set('current', '') }, !stuck() && { label: 'Jump to the latest message', icon: 'arrow-down', run: () => (setStuck(true), bottom(true)) }]))} class="transcript" onScroll={onScroll} tabindex="-1" role="log" aria-label="Conversation">
				<div ref={inner} class="column">
					<Show when={p.v.loading}>
						<p class="empty">{p.v.items.length ? 'Loading earlier messages…' : 'Opening the session…'}</p>
					</Show>
					<Away.Provider value={() => !stuck()}>
						<For each={p.v.items}>{(item, i) => <div data-row classList={{ later: i() >= (p.cut ?? Infinity) }}><Row v={p.v} item={item} at={i()} last={i() >= lastAssistant()} /></div>}</For>
					</Away.Provider>
					<For each={p.v.sending}>
						{text => (
							<article class="user pending">
								<div class="bubble">
									<Said text={text} />
								</div>
							</article>
						)}
					</For>
					<Show when={(busy(p.v) || p.v.activity) && !p.v.asks.length && !shows()}>
						<Activity v={p.v} />
					</Show>
				</div>
			</div>
			<Show when={!stuck() && now()}>
				<button type="button" class="to-end" aria-label="Jump to the latest message" onClick={() => (setStuck(true), bottom(true))}>
					<Icon name="arrow-down" />
				</button>
			</Show>
		</div>
	)
}
