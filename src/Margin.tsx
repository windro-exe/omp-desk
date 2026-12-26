// On a phone the notes, the crew and the todos wait in a margin beside the conversation. At rest it is a row of dots
// on the edge; pull the conversation aside and each dot travels to its place and becomes what it stands for.
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from 'solid-js'
import { moodOf } from './Chat'
import type { Item } from './convo'
import { Island, Mark } from './line'
import { Markdown } from './Markdown'
import { margin, panel, setAgent, setMargin, setPanel } from './panel'
import { moving } from './prefs'
import { kindOf, notesAt } from './sides'
import { moon, N } from './Start'
import { act, busy, tierOf, toggleVibe, vibeOn, type View } from './store'
import { RUNNING, Todos } from './tools'

const OPEN = 0.82
const DOT = 7
const clamp = (x: number) => Math.max(0, Math.min(1, x))
/** Where a pull ends: a flick goes its own way, a slow one to the nearer side. */
export const lands = (k: number, speed: number) => (Math.abs(speed) > 0.35 ? speed > 0 : k > 0.5)

/** The marks in sight, or the one that was tapped, by the key of their first note. */
const [near, setNear] = createSignal<string[]>([], { equals: (a, b) => a.join() === b.join() })

export function Margin(p: { v: View }) {
	let box!: HTMLElement
	let k = 0
	let speed = 0
	let held = false
	let frame = 0
	const notes = createMemo(() => near().flatMap(k => notesAt(p.v.items, p.v.items.findIndex(i => i.key === k))))
	const crew = createMemo(() => Object.values(p.v.agents).filter(tierOf).sort((a, b) => a.index - b.index).map(a => a.id as string))
	const tasks = () => p.v.todos.flatMap(x => x.tasks).filter(t => t.status !== 'abandoned')
	const done = () => tasks().filter(t => t.status === 'completed').length
	const todos = () => tasks().length > 0 && panel() !== 'todos' && (done() < tasks().length || busy(p.v))
	const dots = () => notes().length + (vibeOn(p.v) ? crew().length || 1 : 0) + (todos() ? 1 : 0)

	const pulled = () => box.parentElement!.querySelector<HTMLElement>(':scope > :is(.transcript-wrap, .blank)')
	const draw = () => {
		const slide = box.parentElement!.clientWidth * OPEN
		const talk = pulled()
		if (talk) Object.assign(talk.style, { transform: k ? `translateX(${-k * slide}px)` : '', opacity: k ? `${1 - k * 0.55}` : '' })
		box.style.transform = `translateX(${(1 - k) * slide}px)`
		box.style.setProperty('--k', `${clamp(k * 1.6 - 0.4)}`)
		const pegs = [...box.querySelectorAll<HTMLElement>('.peg')]
		pegs.forEach((el, i) => {
			const [w, h] = [el.offsetWidth, el.offsetHeight]
			const x = 7 - el.offsetLeft - w / 2
			const y = box.clientHeight / 2 + box.scrollTop + (i - (pegs.length - 1) / 2) * 14 - el.offsetTop - h / 2
			el.style.transform = `translate(${x * (1 - k)}px, ${y * (1 - k)}px) scale(${k + (1 - k) * (DOT / w)})`
		})
	}
	let last = 0
	const step = (ms: number) => {
		const dt = Math.min(0.033, (ms - last) / 1000)
		last = ms
		const to = +margin()
		if (!moving()) k = to
		else {
			speed += ((to - k) * 190 - speed * 26) * dt
			k = clamp(k + speed * dt)
			if (Math.abs(to - k) < 0.002 && Math.abs(speed) < 0.05) k = to
		}
		draw()
		frame = k === to || held ? 0 : requestAnimationFrame(step)
		if (!frame && !held) speed = 0
	}
	const go = () => { if (!frame && !held) ((last = performance.now()), (frame = requestAnimationFrame(step))) }

	const look = () => {
		const at = pulled()?.getBoundingClientRect()
		const seen = [...box.parentElement!.querySelectorAll<HTMLElement>('.marks')].filter(m => { const r = m.getBoundingClientRect(); return !!at && r.top < at.bottom && r.bottom > at.top })
		if (!margin()) setNear(seen.map(m => m.dataset.key!))
	}
	onMount(() => {
		const chat = box.parentElement!
		let due = 0
		const soon = () => (due ||= requestAnimationFrame(() => ((due = 0), look())))
		chat.addEventListener('scroll', soon, true)
		const o = new ResizeObserver(() => (soon(), go()))
		o.observe(box)
		o.observe(chat)
		for (const el of box.children) o.observe(el)
		createEffect(() => (p.v.items.length, soon()))

		let from: { x: number; y: number; k: number; id: number; on: boolean; t: number; was: number } | undefined
		/** What scrolls sideways by itself keeps its own swipe. */
		const sideways = (el: Element | null) => { for (; el && el !== chat; el = el.parentElement) if (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX)) return true; return false }
		let dragged = false
		/** The strip of conversation that is left is the way back. It is inert, so the press lands on the chat itself. */
		const press = (e: MouseEvent) => { if (margin() && !dragged && e.target === chat) setMargin(false) }
		const down = (e: PointerEvent) => {
			dragged = false
			const talk = pulled()
			const el = e.target as Element
			if (!e.isPrimary || !dots() || !(box.contains(el) || talk?.contains(el) || el === chat || el.closest('.edge')) || (!margin() && sideways(el))) return
			from = { x: e.clientX, y: e.clientY, k, id: e.pointerId, on: false, t: e.timeStamp, was: k }
		}
		const move = (e: PointerEvent) => {
			if (from?.id !== e.pointerId) return
			const [dx, dy] = [e.clientX - from.x, e.clientY - from.y]
			if (!from.on) {
				if (Math.max(Math.abs(dx), Math.abs(dy)) < 8) return
				if (Math.abs(dy) > Math.abs(dx) || getSelection()?.type === 'Range') return void (from = undefined)
				Object.assign(from, { on: true, x: from.x + Math.sign(dx) * 8 })
				held = dragged = true
				cancelAnimationFrame(frame)
				frame = 0
				chat.setPointerCapture(e.pointerId)
			}
			k = clamp(from.k - (e.clientX - from.x) / (chat.clientWidth * OPEN))
			const dt = (e.timeStamp - from.t) / 1000
			if (dt > 0.012) ((speed = (k - from.was) / dt), Object.assign(from, { t: e.timeStamp, was: k }))
			draw()
		}
		const up = (e: PointerEvent) => {
			if (from?.id !== e.pointerId) return
			const f = from
			from = undefined
			if (!f.on) return
			held = false
			if (e.timeStamp - f.t > 90) speed = 0
			setMargin(lands(k, speed))
			go()
		}
		chat.addEventListener('click', press)
		chat.addEventListener('pointerdown', down)
		chat.addEventListener('pointermove', move)
		for (const t of ['pointerup', 'pointercancel'] as const) chat.addEventListener(t, up)
		onCleanup(() => {
			chat.removeEventListener('scroll', soon, true)
			chat.removeEventListener('click', press)
			chat.removeEventListener('pointerdown', down)
			chat.removeEventListener('pointermove', move)
			for (const t of ['pointerup', 'pointercancel'] as const) chat.removeEventListener(t, up)
			o.disconnect()
			cancelAnimationFrame(frame)
			cancelAnimationFrame(due)
			setMargin(false)
			const talk = pulled()
			if (talk) (Object.assign(talk.style, { transform: '', opacity: '' }), (talk.inert = false))
		})
	})
	createEffect(() => {
		const talk = pulled()
		if (talk) talk.inert = margin()
		if (!margin()) look()
		if (!margin()) box.scrollTop = 0
		go()
	})
	createEffect(on(() => [p.v.id, p.v.sending.length], () => setMargin(false), { defer: true }))
	createEffect(() => dots() || setMargin(false))
	createEffect(on(dots, () => queueMicrotask(draw)))

	return (
		<>
			<aside ref={box} class="margin" classList={{ open: margin() }} inert={!margin()} aria-label="Notes, crew and todos">
				<div class="mg-notes">
					<For each={notes()}>{n => (
						<article class={`k-${kindOf(n)}`}>
							<i class="peg" />
							<header><b>{kindOf(n)}</b><small>{n.advisor ?? 'Advisor'}</small></header>
							<Markdown text={n.note} />
						</article>
					)}</For>
				</div>
				<div class="mg-crew">
					<Show when={vibeOn(p.v)}>
						<header>
							<Show when={crew().length} fallback={<span class="peg"><Mark size={22} mood={moodOf(p.v)} /></span>}><span class="mg-pi"><Mark size={22} mood={moodOf(p.v)} /></span></Show>
							<b>Vibe</b>
							<button type="button" class="link" onClick={() => act(toggleVibe(p.v.id))}>Leave</button>
						</header>
						<Show when={!crew().length}><p>Say what you want. omp sends out workers and checks what they bring back.</p></Show>
						<For each={crew()}>{id => {
							const a = () => p.v.agents[id] ?? {}
							const live = () => RUNNING.test(a().status)
							const failed = () => /fail|abort|error/.test(a().status)
							return (
								<button type="button" classList={{ live: live() }} onClick={() => (setAgent(id), setPanel('agents'))}>
									<span class="peg"><Island seed={id} size={32} mood={live() ? 'busy' : failed() ? 'failed' : 'done'} /></span>
									<b>{id}</b>
									<small>{live() ? a().progress?.currentToolIntent || a().progress?.lastIntent || a().progress?.currentTool || 'Working' : failed() ? 'Stopped' : 'Ready for more'}</small>
								</button>
							)
						}}</For>
					</Show>
				</div>
				<div class="mg-todos">
					<Show when={todos()}>
						<header>
							<span class="peg"><svg viewBox={`0 0 ${N} ${N}`} aria-hidden="true"><path class="dark" d={moon(done() / tasks().length, false)} /><path d={moon(done() / tasks().length, true)} /></svg></span>
							<b>Todos</b><small>{done()} of {tasks().length}</small>
						</header>
						<Todos phases={p.v.todos} />
					</Show>
				</div>
			</aside>
			<Show when={dots() && !margin()}><button type="button" class="edge" aria-label="Show notes, crew and todos" style={{ height: `${Math.max(48, dots() * 14 + 28)}px` }} onClick={() => setMargin(true)} /></Show>
		</>
	)
}

/** An advisor note in a phone's conversation is a mark after the reply. A blocker says its first words too. */
export function Marks(p: { v: View; item: Extract<Item, { k: 'advice' }>; at: number }) {
	const notes = createMemo(() => notesAt(p.v.items, p.at))
	const worst = () => ['blocker', 'concern', 'nit'].map(k => notes().find(n => kindOf(n) === k)).find(Boolean) ?? notes()[0]
	return (
		<Show when={notes().length}>
			<button type="button" class={`marks k-${kindOf(worst())}`} data-key={p.item.key} onClick={() => (setNear([p.item.key]), setMargin(true))} aria-label={`${notes().length === 1 ? kindOf(worst()) : `${notes().length} notes`} from the advisor. Show`}>
				<i /><b>{kindOf(worst())}</b><Show when={notes().length > 1}><small>+{notes().length - 1}</small></Show>
				<Show when={kindOf(worst()) === 'blocker'}><span>{worst().note.replace(/[*`]/g, '').slice(0, 160)}</span></Show>
			</button>
		</Show>
	)
}
