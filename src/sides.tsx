// What goes with a conversation, moved out of it: beside it where there is room, slim where there is not.
import { createContext, createEffect, createMemo, createSignal, For, type JSX, on, onCleanup, onMount, Show, useContext } from 'solid-js'
import type { Block, Item } from './convo'
import { Island, Lettering } from './line'
import { Markdown } from './Markdown'
import { panel } from './panel'
import { moon, N } from './Start'
import { act, busy, tierOf, toggleVibe, type View } from './store'
import { RUNNING, Todos } from './tools'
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
				<button ref={wheel} type="button" class="drum" classList={{ slim: !atEnd(), full: part() === 1 }} aria-expanded={open()} aria-label={`${done()} of ${tasks().length} done. ${tasks()[now()]?.content}`} onClick={() => setOpen(!open())} onKeyDown={keys} onPointerLeave={() => setBy(0)} onBlur={() => setBy(0)}>
					<Show when={`${done()}`} keyed><svg viewBox={`0 0 ${N} ${N}`} aria-hidden="true"><path class="dark" d={moon(part(), false)} /><path d={moon(part(), true)} /></svg></Show>
					<ol aria-hidden="true"><For each={tasks()}>{(t, i) => (
						<li class={t.status} classList={{ far: Math.abs(i() - at()) > 1, on: i() === at() }} style={{ '--d': i() - at() }}><span>{t.content}</span><Show when={t.status === 'completed'}><Icon name="check" size={14} /></Show></li>
					)}</For></ol>
					<small>{part() === 1 ? 'All done' : `${done()} of ${tasks().length}`}</small>
				</button>
			</Show>
		</aside>
	)
}

const VERB: Record<string, [string, string, string]> = {
	read: ['read', 'file', 'files'], grep: ['searched', 'time', 'times'], ast_grep: ['searched code', 'time', 'times'], glob: ['looked for files', 'time', 'times'], edit: ['edited', 'file', 'files'], ast_edit: ['edited', 'file', 'files'],
	bash: ['ran', 'command', 'commands'], write: ['wrote', 'file', 'files'], web_search: ['searched the web', 'time', 'times'], todo: ['updated the todos', 'time', 'times'], eval: ['ran code', 'time', 'times'],
}
type Said = Extract<Item, { k: 'assistant' }>
/** Tools that show something of their own to follow or answer are never put away. */
const OWN = /^(task|ask|vibe_\w+)$/
export const isStep = (b?: Block) => !!b && prefs.tools !== 'open' && (b.t === 'tool' ? !OWN.test(b.name) : b.t === 'thinking' ? prefs.thinking !== 'open' : b.t === 'text' && !b.text)

export type Stop = { key: string; block: Block; item: Said; at: number }
/** The steps from here on, over as many messages as they take. Undefined when this is no step or an earlier one leads. */
export function runFrom(items: Item[], i: number, b: number): Stop[] | undefined {
	const here = items[i] as Said
	const before = items[i - 1]
	if (!isStep(here.blocks[b]) || isStep(b ? here.blocks[b - 1] : before?.k === 'assistant' && !before.error ? before.blocks.at(-1) : undefined)) return
	const out: Stop[] = []
	for (let item: Item | undefined = here; item?.k === 'assistant'; item = items[++i], b = 0) {
		for (; b < item.blocks.length; b++) {
			const block = item.blocks[b]
			if (!isStep(block)) return out
			if (block.t !== 'text') out.push({ key: block.t === 'tool' ? block.id : `${item.at}:${b}`, block, item, at: b })
		}
		if (item.error) return out
	}
	return out
}

/** The reader is further up: until they are back at the end, nothing folds under their eyes. */
export const Away = createContext<() => boolean>(() => false)

/** Steps that follow each other, as one. What failed stays in sight, and so do the last command and whatever is going on. */
export function Steps(p: { list: Stop[]; v: View; card: (s: () => Stop) => JSX.Element }) {
	const [open, setOpen] = createSignal(false)
	const run = (s: Stop) => (s.block.t === 'tool' ? p.v.tools[s.block.id] : undefined)
	const byKey = createMemo(() => new Map(p.list.map(s => [s.key, s])))
	const last = () => p.list.findLast(s => s.block.t === 'tool')
	const stays = (s: Stop) => s.block.t === 'tool'
		? run(s)?.state === 'error' || !!run(s)?.result?.details?.exitCode || (s === last() && (s.block.name === 'bash' || run(s)?.state !== 'done'))
		: !!s.item.live && s.at === s.item.blocks.length - 1
	const away = useContext(Away)
	const kept = createMemo<Set<string>>(was => new Set(p.list.filter(s => stays(s) || (away() && was.has(s.key))).map(s => s.key)), new Set())
	const quiet = createMemo(() => p.list.filter(s => s.block.t === 'tool' && !kept().has(s.key)))
	const folds = () => quiet().length > 1
	const ms = () => quiet().reduce((n, s) => { const r = run(s); return n + (r?.result?.details?.wallTimeMs ?? (r?.ended && r.started ? r.ended - r.started : 0)) }, 0)
	const said = () => [...Map.groupBy(quiet(), s => (s.block as Extract<Block, { t: 'tool' }>).name)].map(([n, l]) => { const [v, one, many] = VERB[n] ?? [n.replace(/^mcp__/, '').replace(/_+/g, ' '), 'time', 'times']; return `${v} ${l.length} ${l.length === 1 ? one : many}` }).join(', ')
	// By key, so a card that stays keeps its place and its state while the steps before it are put away.
	const cards = (keys: () => string[]) => <For each={keys()}>{k => { let was = byKey().get(k)!; return p.card(() => (was = byKey().get(k) ?? was)) }}</For>
	return (
		<>
			<Show when={folds()}>
				<section class="st-gather" classList={{ open: open() }}>
					<button type="button" aria-expanded={open()} onClick={() => setOpen(!open())}>
						<i aria-hidden="true"><For each={quiet().slice(0, 12).map(s => s.key)}>{() => <s />}</For></i>
						<b>{quiet().length} steps</b><span>{said()}</span><Show when={ms() > 1000}><small>{duration(ms())}</small></Show><Icon name="chevron-down" size={13} class="turn" />
					</button>
					<Show when={open()}><div>{cards(() => p.list.filter(s => !kept().has(s.key)).map(s => s.key))}</div></Show>
				</section>
			</Show>
			{cards(() => (folds() ? p.list.filter(s => kept().has(s.key)) : p.list).map(s => s.key))}
		</>
	)
}
