// What goes with a conversation, moved out of it: beside it where there is room, slim where there is not.
import { createContext, createEffect, createMemo, createSignal, For, Index, type JSX, on, onCleanup, onMount, Show, useContext } from 'solid-js'
import type { Block, Item } from './convo'
import { Island, Lettering } from './line'
import { Markdown } from './Markdown'
import { panel } from './panel'
import { moon, N } from './Start'
import { act, busy, tierOf, toggleVibe, type View, wide } from './store'
import { Thought, Work } from './parts'
import { missed, RUNNING, short, title, Todos, UNCHANGED } from './tools'
import { duration, Icon } from './ui'
import { Vibe } from './Vibe'
import { prefs } from './prefs'

/** Whether a conversation has room beside it, and whether its end is in sight. Each side of a split has its own. */
export const Room = createContext<{ roomy: () => boolean; atEnd: () => boolean }>({ roomy: () => false, atEnd: () => true })
export function createRoom(chat: () => HTMLElement) {
	const [roomy, setRoomy] = createSignal(false)
	const [atEnd, setAtEnd] = createSignal(true)
	const [low, setLow] = createSignal(false)
	onMount(() => {
		const el = chat()
		const look = () => {
			const side = (el.clientWidth - el.querySelector<HTMLElement>('.dock')!.offsetWidth) / 2
			el.style.setProperty('--side', `${side}px`)
			setRoomy(side >= 230)
			// An open keyboard leaves little; the conversation gets it.
			setLow(el.clientHeight < 560)
		}
		const o = new ResizeObserver(look)
		o.observe(el)
		o.observe(el.querySelector('.dock')!)
		look()
		// Folding gives the conversation more room, so coming back takes the very end and leaving takes a real step.
		const scroll = (e: Event) => {
			const b = e.target as HTMLElement
			if (!b.classList?.contains('transcript')) return
			const left = b.scrollHeight - b.scrollTop - b.clientHeight
			if (left < 24) setAtEnd(true)
			else if (left > 320) setAtEnd(false)
		}
		el.addEventListener('scroll', scroll, true)
		onCleanup(() => (o.disconnect(), el.removeEventListener('scroll', scroll, true)))
	})
	return { roomy, atEnd: () => atEnd() && !low() }
}

/** Notes stand level with what they are about, below the note before them, and may rise a little to stay clear of the stage. */
export function settle(column: Element) {
	const zero = column.getBoundingClientRect().top
	let last = -Infinity
	for (const side of column.querySelectorAll<HTMLElement>('.ad-side')) {
		const row = side.parentElement!.getBoundingClientRect()
		const tall = side.firstElementChild!.getBoundingClientRect().height
		const top = Math.max(row.bottom - zero - tall, last + 18)
		const from = Math.max(top - 260, last + 18)
		side.style.top = `${from - (row.top - zero)}px`
		side.style.height = `${top + tall - from}px`
		last = top + tall
	}
}

export type Note = { note: string; severity?: string; advisor?: string }
export const kindOf = (n: Note) => n.severity ?? 'note'
/** Notes that came one after the other stand together, with the first. */
export function notesAt(items: Item[], at: number) {
	const out: Note[] = []
	if (items[at]?.k === 'advice' && items[at - 1]?.k !== 'advice') for (let i = at, it = items[i]; it?.k === 'advice'; it = items[++i]) out.push(...it.notes)
	return out
}
/** How much a note weighs. One without a kind is a plain note, as omp has it. */
export const KIND: Record<string, string> = { blocker: 'octagon-alert', concern: 'triangle-alert', nit: 'lightbulb' }

function Beside(p: { n: Note }) {
	const [open, setOpen] = createSignal(p.n.severity === 'blocker')
	let text!: HTMLDivElement
	const [long, setLong] = createSignal(false)
	onMount(() => setLong(text.scrollHeight > text.clientHeight + 4))
	const kind = () => p.n.severity ?? 'note'
	return (
		<article class={`k-${kind()}`} classList={{ open: open() }}>
			<header><b>{p.n.advisor ?? 'Advisor'}</b><em><Icon name={KIND[kind()] ?? 'info'} size={15} />{kind()}</em></header>
			<div ref={text} class="ad-text"><Markdown text={p.n.note} /></div>
			<Show when={long()}><button type="button" onClick={() => setOpen(!open())}>{open() ? 'Less' : 'Read on'}</button></Show>
		</article>
	)
}
export function Notes(p: { notes: Note[]; line: () => JSX.Element }) {
	const { roomy } = useContext(Room)
	const watch = (el: HTMLElement) => onMount(() => {
		const o = new ResizeObserver(() => { const c = el.closest('.column'); if (c) settle(c) })
		o.observe(el)
		onCleanup(() => o.disconnect())
	})
	return (
		<Show when={roomy()} fallback={p.line()}>
			<aside class="ad-side" aria-label="From the advisor"><div ref={watch}><For each={p.notes}>{n => <Beside n={n} />}</For></div></aside>
		</Show>
	)
}

/** The stage as it is, on the right. With no room there it is one line above the box, and unfolds when asked. */
export function Stage(p: { v: View }) {
	let box!: HTMLDivElement
	const { roomy, atEnd } = useContext(Room)
	const [shown, setShown] = createSignal(false)
	createEffect(on(atEnd, end => end || setShown(false)))
	const slim = () => !roomy() && !shown()
	const crew = () => Object.values(p.v.agents).filter(tierOf)
	const working = () => crew().filter(a => RUNNING.test(a.status)).length
	onMount(() => {
		const chat = box.closest<HTMLElement>('.chat')!
		// Notes stop above the stage instead of going under it.
		const look = () => chat.style.setProperty('--over', `${roomy() ? Math.max(0, chat.querySelector('.dock')!.getBoundingClientRect().top - box.getBoundingClientRect().top) : 0}px`)
		const o = new ResizeObserver(look)
		for (const el of [box, chat, chat.querySelector('.dock')!]) o.observe(el)
		onCleanup(() => (o.disconnect(), chat.style.removeProperty('--over')))
	})
	return (
		<div ref={box} class="stage-box" classList={{ slim: slim(), beside: roomy() }}>
			<Show when={slim()}>
				<div class="slim-line">
					<Lettering text="vibe" size={20} />
					<ul><For each={crew()}>{a => <li title={a.id}><Island seed={a.id} size={22} mood={RUNNING.test(a.status) ? 'busy' : 'done'} /></li>}</For></ul>
					<span>{working() ? `${working()} working` : 'All ready'}</span>
					<button type="button" onClick={() => act(toggleVibe(p.v.id))}>Leave</button>
					<button type="button" class="icon-button" aria-label="Show the stage" onClick={() => setShown(true)}><Icon name="chevron-down" size={15} class="flip" /></button>
				</div>
			</Show>
			<div class="fold-rows"><div><Vibe v={p.v} /></div></div>
			<Show when={!roomy() && !slim()}><button type="button" class="icon-button fold-it" aria-label="Fold the stage" onClick={() => setShown(false)}><Icon name="chevron-down" size={15} /></button></Show>
		</div>
	)
}

/** The todos on a drum. It turns to the next one as each is done; the wheel or the arrow keys turn it to look around. */
export function Drum(p: { v: View }) {
	const { atEnd } = useContext(Room)
	const tasks = createMemo(() => p.v.todos.flatMap(x => x.tasks).filter(t => t.status !== 'abandoned'))
	const done = () => tasks().filter(t => t.status === 'completed').length
	const now = () => { const i = tasks().findIndex(t => t.status === 'in_progress'); const j = i < 0 ? tasks().findIndex(t => t.status !== 'completed') : i; return j < 0 ? tasks().length - 1 : j }
	const [by, setBy] = createSignal(0)
	const at = () => Math.max(0, Math.min(tasks().length - 1, now() + by()))
	const [open, setOpen] = createSignal(false)
	const turn = (n: number) => setBy(at() + n - now())
	createEffect(on(now, () => setBy(0), { defer: true }))
	const wheel = (n: HTMLElement) => { let sum = 0; n.addEventListener('wheel', e => { e.preventDefault(); sum += e.deltaY; if (Math.abs(sum) > 40) (turn(Math.sign(sum)), (sum = 0)) }, { passive: false }) }
	const keys = (e: KeyboardEvent) => { const n = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (n) (e.preventDefault(), turn(n)); else if (e.key === 'Escape' && open()) (e.stopPropagation(), setOpen(false)) }
	const part = () => done() / (tasks().length || 1)
	// A finished list stays to the end of the run that finished it; the next question has nothing to do with it.
	const fresh = createMemo<boolean>(was => part() < 1 || (was && busy(p.v)), false)
	return (
		<aside class="drum-box" aria-label="Todos">
			<Show when={tasks().length && panel() !== 'todos' && fresh()}>
				<Show when={open()}><div class="td-pop"><Todos phases={p.v.todos} /></div></Show>
				<button ref={wheel} type="button" class="drum" classList={{ slim: !atEnd(), full: part() === 1, first: tasks().length > 1 && !at(), last: tasks().length > 1 && at() === tasks().length - 1 }} aria-expanded={open()} aria-label={`${done()} of ${tasks().length} done. ${tasks()[now()]?.content}`} onClick={() => setOpen(!open())} onKeyDown={keys} onPointerLeave={() => setBy(0)} onBlur={() => setBy(0)}>
					<Show when={`${done()}`} keyed><svg viewBox={`0 0 ${N} ${N}`} aria-hidden="true"><path class="dark" d={moon(part(), false)} /><Show when={busy(p.v) && part() < 1}><path class="next" d={moon((done() + 1) / tasks().length, true)} /></Show><path d={moon(part(), true)} /></svg></Show>
					<ol aria-hidden="true"><For each={tasks()}>{(t, i) => (
						<li class={t.status} classList={{ far: Math.abs(i() - at()) > 1, on: i() === at() }} style={{ '--d': i() - at() }}><span>{t.content}</span><Show when={t.status === 'completed'}><Icon name="check" size={14} /></Show></li>
					)}</For></ol>
					<small>{part() === 1 ? 'All done' : `Step ${now() + 1} of ${tasks().length}`}</small>
				</button>
			</Show>
		</aside>
	)
}

type Said = Extract<Item, { k: 'assistant' }>
/** Tools that show something of their own to follow or answer are never put away. */
const OWN = /^(task|ask)$/
export const isStep = (b?: Block) => !!b && prefs.tools !== 'open' && (b.t === 'tool' ? !OWN.test(b.name) : b.t === 'thinking' ? prefs.thinking !== 'open' : b.t === 'text' && !b.text)

export type Stop = { key: string; block: Block; item: Said; at: number }
/** The steps from here on, over as many messages as they take. Undefined when this is no step or an earlier one leads. */
export function runFrom(items: Item[], i: number, b: number): Stop[] | undefined {
	const here = items[i] as Said
	const before = items[i - 1]
	if (!isStep(here.blocks[b]) || isStep(b ? here.blocks[b - 1] : before?.k === 'assistant' && !before.error ? before.blocks.at(-1) : undefined)) return
	const out: Stop[] = []
	run: for (let item: Item | undefined = here; item?.k === 'assistant'; item = items[++i], b = 0) {
		for (; b < item.blocks.length; b++) {
			const block = item.blocks[b]
			if (!isStep(block)) break run
			// Some models keep their thoughts to themselves: once such a thought is over there is nothing to show.
			const blank = block.t === 'text' || (block.t === 'thinking' && !block.text.trim() && !(item.live && b === item.blocks.length - 1))
			if (!blank) out.push({ key: block.t === 'tool' ? block.id : `${item.at}:${b}`, block, item, at: b })
		}
		if (item.error) break
	}
	return out.length ? out : undefined
}

/** The reader is further up: until they are back at the end, nothing folds under their eyes. */
export const Away = createContext<() => boolean>(() => false)

/** Words on the way: omp went on working after them. What it says last is the answer. */
export function onTheWay(items: Item[], i: number, b: number) {
	for (let item: Item | undefined = items[i], from = b + 1; item?.k === 'assistant'; item = items[++i], from = 0) if (item.blocks.slice(from).some(b => b.t === 'tool')) return true
	return false
}

export type Part = { name: string; on: string[]; n: number; failed: boolean }
/** A todo update that did not go through. */
export const slipped = (p: Part) => p.name === 'todo' && p.on[0] === UNCHANGED
/** Each kind of work once, in the order it came. What failed stands for itself, and so does a todo update that missed. */
export function partsOf(calls: { name: string; on: string; failed: boolean }[]) {
	let out: Part[] = []
	for (const c of calls) {
		const slip = c.name === 'todo' && c.on === UNCHANGED
		// A later update that went through put the list right: the line needs no word on the miss before it.
		if (c.name === 'todo' && !slip) out = out.filter(p => !slipped(p))
		const p = out.find(p => p.name === c.name && p.failed === c.failed && slipped(p) === slip)
		if (!p) out.push({ name: c.name, on: [c.on], n: 1, failed: c.failed })
		else if (p.n++, !p.on.includes(c.on)) p.on.push(c.on)
	}
	return out
}
export const more = (p: Part, rest = 0) => { const n = p.on.length - 1 + rest; return n ? `and ${n} more` : p.n > 1 ? `${p.n} times` : '' }

/** The sentence a thought has got to, for a line that has no room for more. One that has only just begun brings the one before it. */
export function newest(text: string) {
	const t = text.trim()
	const from = [...t.matchAll(/[.?!](?=\s)|\n/g)].map(m => m.index + 1).findLast(i => t.slice(i).trim().length >= 12) ?? 0
	return t.slice(from).trim().replace(/\s+/g, ' ').slice(0, 160)
}

/** The last lines of a thought. A press opens all of it. */
export const Glimpse = (p: { text: string; live: boolean; onOpen: () => void }) => (
	<div class="glimpse" ref={el => createEffect(() => (p.text, el.classList.toggle('long', el.firstElementChild!.clientHeight > el.clientHeight)))} onClick={p.onOpen}><Thought text={p.text} live={p.live} /></div>
)

/** Steps that follow each other, as one line under the words they belong to. It opens to every one of them. */
export function Steps(p: { list: Stop[]; v: View; card: (s: () => Stop, only: () => boolean) => JSX.Element }) {
	const [set, setSet] = createSignal<boolean>()
	const open = () => set() === true
	const run = (s: Stop) => (s.block.t === 'tool' ? p.v.tools[s.block.id] : undefined)
	const byKey = createMemo(() => new Map(p.list.map(s => [s.key, s])))
	const going = (s: Stop) => s.block.t === 'tool'
		? run(s) ? RUNNING.test(run(s)!.state) || run(s)!.state === 'waiting' : busy(p.v) && s.item === p.v.items.findLast(x => x.k === 'assistant')
		: !!s.item.live && s.at === s.item.blocks.length - 1
	const now = createMemo(() => p.list.findLast(going))
	const words = (s: Stop) => (s.block as { text: string }).text.replace(/\*\*/g, '').trim()
	const thoughts = () => p.list.filter(s => s.block.t === 'thinking' && words(s))
	/** omp is at these steps: at one of them, or between two. */
	const atIt = createMemo(() => {
		const end = p.list.at(-1)!
		// The next message may have begun with nothing in it yet.
		return !!now() || (busy(p.v) && p.v.items.slice(p.v.items.indexOf(end.item)).every(x => x.k === 'assistant' && x.blocks.slice(x === end.item ? end.at : 0).every(isStep)))
	})
	// While omp is at these steps its newest thought stands below them, through the tools between two thoughts too, so the page
	// moves once and not for each of them. It goes when omp goes on to something else, or once a reader further up is back.
	const away = useContext(Away)
	const stays = createMemo<boolean>(was => atIt() || (was && away()), false)
	const peek = () => set() === undefined && prefs.thinking === 'live' && stays() && thoughts().length > 0
	const after = () => { const n = p.list.filter(s => s.block.t === 'tool').length; return n ? `after ${n} step${n === 1 ? '' : 's'}` : '' }
	const said = createMemo(() => {
		const calls = (now() ? [now()!] : p.list).filter(s => s.block.t === 'tool').map(s => {
			const c = s.block as Extract<Block, { t: 'tool' }>
			const slip = missed(c.name, run(s))
			return { name: c.name, on: slip ? UNCHANGED : short(c), failed: !slip && (run(s)?.state === 'error' || !!run(s)?.result?.details?.exitCode) }
		})
		// Thinking is only named when there was nothing else. Opened, its words stand below.
		const first = () => (open() || peek() ? '' : !now() ? words(p.list[0]).split('\n')[0].slice(0, 160) : prefs.thinking === 'closed' ? '' : newest(words(now()!)))
		return calls.length ? partsOf(calls) : [{ name: 'thought', on: [first()], n: 1, failed: false }]
	})
	/** What does not fit is counted at the end. A failure is the last to go. */
	const shown = createMemo(() => {
		const all = said()
		if (all.length <= (wide() ? 3 : 1)) return all.map((part, i) => ({ part, more: part.name === 'thought' ? after() : more(part) }))
		const keep = wide() ? [...all].sort((a, b) => +b.failed - +a.failed).slice(0, 3).sort((a, b) => all.indexOf(a) - all.indexOf(b)) : [all.findLast(x => x.failed) ?? all.at(-1)!]
		const rest = all.filter(x => !keep.includes(x)).reduce((n, x) => n + x.n, 0)
		return keep.map((part, i) => ({ part, more: more(part, i === keep.length - 1 ? rest : 0) }))
	})
	const [clock, setClock] = createSignal(Date.now())
	createEffect(() => { if (now()) { const t = setInterval(() => setClock(Date.now()), 1000); onCleanup(() => clearInterval(t)) } })
	const ms = () => {
		if (now()) { const from = run(now()!)?.started; return from ? Math.floor((clock() - from) / 1000) * 1000 : 0 }
		return p.list.reduce((n, s) => { const r = run(s); return n + (r?.result?.details?.wallTimeMs ?? (r?.ended && r.started ? r.ended - r.started : 0)) }, 0)
	}
	return (
		<section class="work-box" classList={{ open: open() || peek() }}>
			<button type="button" class="work-line" aria-expanded={open() || peek()} onClick={() => setSet(!(open() || peek()))}>
				<Index each={shown()}>{x => (
					<span class="work-part" classList={{ bad: x().part.failed, quiet: x().part.name === 'thought' || slipped(x().part) }}>
						<Work name={x().part.name} live={!!now()} failed={x().part.failed} />
						{x().part.name === 'thought' ? (now() ? 'Thinking' : 'Thought') : title(x().part.name, !!now())}
						<b>{x().part.on[0]}</b>
						<Show when={x().part.failed}>failed</Show>
						<Show when={x().more}><small>{x().more}</small></Show>
					</span>
				)}</Index>
				<Show when={ms() >= 1000}><time>{duration(ms()).replace(now() ? '.0' : '\0', '')}</time></Show>
				<Icon name="chevron-down" size={13} class="turn" />
			</button>
			{/* By key, so a row keeps its place and its state while more of them come. */}
			<Show when={open()}><div class="work-in"><For each={p.list.map(s => s.key)}>{k => { let was = byKey().get(k)!; return p.card(() => (was = byKey().get(k) ?? was), () => p.list.length === 1) }}</For></div></Show>
			<Show when={peek()}><Glimpse text={words(thoughts().at(-1)!)} live={going(thoughts().at(-1)!)} onOpen={() => setSet(true)} /></Show>
		</section>
	)
}
