// One conversation: who it is, what was said, what mode it is in, and the box to answer in.
import { createEffect, createMemo, createSignal, For, on, onCleanup, Show } from 'solid-js'
import { Asks } from './Asks'
import { askedApart, Beside } from './Beside'
import { Composer } from './Composer'
import type { Item } from './convo'
import { Island, Lettering, type Mood } from './line'
import { Margin } from './Margin'
import { Presence } from './motion'
import { panel, PANELS, panels, setDoomed, setOverlay, setPanel, setSplit, split } from './panel'
import { Bar } from './parts'
import { act, busy, closeView, command, nameOf, prompt, set, setEditorText, state, titleOf, vibeOn, wide, type View } from './store'
import { createRoom, Drum, Room, Stage } from './sides'
import { renameSession } from './Sidebar'
import { goBack, Transcript } from './Transcript'
import { compact, duration, Icon, IconButton, Menu } from './ui'

export const moodOf = (v: View): Mood => (v.asks.length ? 'ask' : busy(v) ? 'busy' : 'idle')

/** Drag to look back in this session; every notch is one of your messages. */
function Rewind(p: { turns: number; at: number; onAt: (turn: number) => void }) {
	let box!: HTMLDivElement
	const share = () => (p.at + 1) / p.turns
	const put = (n: number) => p.onAt(Math.max(0, Math.min(p.turns - 1, n)))
	const drag = (e: PointerEvent) => {
		const r = box.getBoundingClientRect()
		box.setPointerCapture(e.pointerId)
		const move = (m: PointerEvent) => put(Math.ceil(((m.clientX - r.x) / r.width) * p.turns) - 1)
		box.addEventListener('pointermove', move)
		box.addEventListener('lostpointercapture', () => box.removeEventListener('pointermove', move), { once: true })
		move(e)
	}
	const keys = (e: KeyboardEvent) => {
		const to = { ArrowLeft: p.at - 1, ArrowRight: p.at + 1, Home: 0, End: p.turns, Escape: p.turns }[e.key]
		if (to !== undefined) (e.preventDefault(), put(to))
	}
	return (
		<div ref={box} class="timeline" data-tip="Look back" data-side="down" classList={{ back: share() < 1 }} role="slider" tabindex="0" aria-label="Look back in this session" aria-valuemin={1} aria-valuemax={p.turns} aria-valuenow={p.at + 1} aria-valuetext={share() < 1 ? `Message ${p.at + 1} of ${p.turns}` : 'Now'} onPointerDown={drag} onKeyDown={keys}>
			<i class="track" style={{ '--at': share() }} />
			<i class="needle" style={{ left: `${share() * 100}%` }} />
		</div>
	)
}

/** What omp is held to right now, and the way out of it. */
function Modes(p: { v: View }) {
	const st = () => p.v.st ?? {}
	const goal = () => (st().goal?.enabled || st().goal?.goal?.status === 'paused' ? st().goal.goal : undefined)
	const op = (o: string) => act(command(p.v.id, 'goal', { op: o }))
	const [now, setNow] = createSignal(Date.now())
	const timer = setInterval(() => setNow(Date.now()), 1000)
	onCleanup(() => clearInterval(timer))
	const limit = () => st().loop?.limit
	const loopAt = () => (!limit() ? 0 : limit().kind === 'iterations' ? 1 - limit().remaining / limit().initial : Math.min(1, 1 - (limit().deadlineMs - now()) / limit().durationMs))
	const loopText = () => {
		const l = limit()
		const where = { waiting: 'Send a prompt and omp repeats it', running: 'Running', paused: 'Paused until your next message' }[st().loop.state as string]
		if (!l) return where
		return `${where}, ${l.kind === 'iterations' ? `${l.remaining} of ${l.initial} rounds left` : `${duration(Math.max(0, l.deadlineMs - now()))} left`}`
	}
	return (
		<>
			<Show when={vibeOn(p.v) && wide()}>
				<Stage v={p.v} />
			</Show>
			<Show when={st().planModeEnabled}>
				<Bar name="Plan" text="omp reads and thinks. Nothing is changed until you approve the plan."><button type="button" class="link" onClick={() => act(prompt(p.v.id, '/plan off', []))}>Leave</button></Bar>
			</Show>
			<Show when={goal()}>
				{g => (
					<Bar name="Goal" text={g().objective} at={g().tokenBudget ? Math.min(1, g().tokensUsed / g().tokenBudget) : undefined}>
						<small>{compact(g().tokensUsed)} tokens{g().timeUsedSeconds >= 1 ? `, ${duration(g().timeUsedSeconds * 1000).replace('.0', '')}` : ''}</small>
						<Show when={g().status !== 'complete' && g().status !== 'completed'}>
							<button type="button" class="link" onClick={() => op(g().status === 'paused' ? 'resume' : 'pause')}>{g().status === 'paused' ? 'Resume' : 'Pause'}</button>
						</Show>
						<button type="button" class="link" onClick={() => op('drop')}>Drop</button>
					</Bar>
				)}
			</Show>
			<Show when={st().loop}>
				<Bar name="Loop" text={loopText() + (st().loop.condition ? `, ${st().loop.condition.until ? 'until' : 'while'} ${st().loop.condition.command}` : '')} at={limit() ? loopAt() : undefined}>
					<button type="button" class="link" onClick={() => act(prompt(p.v.id, '/loop off', []))}>Stop</button>
				</Bar>
			</Show>
		</>
	)
}

const STARTS = ['Explain what this project does', 'Find a bug worth fixing', 'Review my uncommitted changes']

export function Chat(p: { v: View }) {
	let chat!: HTMLElement
	const room = createRoom(() => chat)
	const mine = () => set('current', p.v.id)
	const users = createMemo(() => p.v.items.flatMap((i, n) => (i.k === 'user' ? [n] : [])))
	const [at, setAt] = createSignal(Infinity)
	const turn = () => Math.min(at(), users().length - 1)
	/** The first item that comes after the point looked at; undefined means now. */
	const cut = () => users()[turn() + 1]
	createEffect(on(() => [p.v.id, p.v.sending.length], () => setAt(Infinity)))
	const quick = ['todos', 'agents', 'changes', 'files']
	return (
		<Room.Provider value={room}>
		<section ref={chat} class="chat" data-view={p.v.id} aria-label={titleOf(p.v)} onPointerDown={mine} onFocusIn={mine}>
			<header class="chat-head">
				<Island seed={p.v.path ?? p.v.id} size={28} mood={moodOf(p.v)} />
				<div class="chat-name">
					<h1><button type="button" title="Rename" onClick={() => renameSession(p.v)}>{titleOf(p.v).split('\n')[0]}</button></h1>
					<small>
						{nameOf(p.v.cwd)}
						<Show when={p.v.git?.branch}><button type="button" title="Show the changes" onClick={() => setPanel('changes')}>{p.v.git!.branch}</button></Show>
					</small>
				</div>
				<div class="chat-side"><Show when={users().length > 1}><Rewind turns={users().length} at={turn()} onAt={n => setAt(n === users().length - 1 ? Infinity : n)} /></Show></div>
				<div class="chat-tools">
					<Show when={(!panel() || !wide()) && !split().length}>
						<For each={PANELS.filter(x => quick.includes(x.id) && (wide() || x.id === 'changes'))}>{x => <IconButton icon={x.icon} label={x.label} tip="down" onClick={() => setPanel(x.id)} />}</For>
					</Show>
						<Menu
							label="Session menu"
							class="icon-button"
							choices={() => [
								...panels().filter(x => !wide() || split().length || !quick.includes(x.id)).map(x => ({ label: x.label, icon: x.icon, run: () => setPanel(x.id) })),
								{ label: 'Modes', icon: 'sliders-horizontal', run: () => setOverlay('modes') },
								!wide() && { label: 'Commands', icon: 'command', run: () => setOverlay('palette') },
								{ label: 'Rename', icon: 'pencil', run: () => renameSession(p.v) },
								{ label: 'Compact context', icon: 'archive', run: () => setOverlay('compact') },
								{ label: 'Export as HTML', icon: 'download', run: () => act(command(p.v.id, 'export_html')) },
								{ label: p.v.tab ? 'Close and stop omp' : 'Close', icon: 'x', run: () => act(closeView(p.v.id)) },
								state.sessions.some(s => s.path === p.v.path) && { label: 'Delete', icon: 'trash-2', danger: true, run: () => setDoomed({ path: p.v.path!, name: titleOf(p.v).split('\n')[0] }) },
							]}
						>
							<Icon name="ellipsis" />
						</Menu>
					<Show when={split().length}>
						<IconButton icon="x" label="Close this side" tip="down" onClick={() => (set('current', split().find(x => x !== p.v.id)!), setSplit([]))} />
					</Show>
				</div>
			</header>
			<Show when={p.v.items.length || p.v.loading || p.v.sending.length} fallback={
				<div class="blank">
					<Lettering as="h2" text="what's the job?" size={wide() ? 40 : 32} draw />
					<ul><For each={STARTS}>{t => <li><button type="button" onClick={() => setEditorText({ view: p.v.id, text: t })}>{t}</button></li>}</For></ul>
					<p><kbd>/</kbd> commands <kbd>@</kbd> files <kbd>!</kbd> shell</p>
				</div>
			}>
				<Transcript v={p.v} cut={cut()} />
			</Show>
			<Show when={!wide()}><Margin v={p.v} /></Show>
			<div class="dock">
				<Presence when={cut() !== undefined} in={[{ opacity: 0, transform: 'translateY(16px) scale(.95)' }, { opacity: 1, transform: 'none' }]}>
					<div class="rewind">
						<Icon name="history" size={15} /><span>You’re looking back</span>
						<button type="button" class="button primary" disabled={busy(p.v)} onClick={() => act(goBack(p.v, p.v.items[cut()!] as Extract<Item, { k: 'user' }>, 'branch', '').then(() => setAt(Infinity)))}>Branch from here</button>
						<button type="button" class="button" onClick={() => setAt(Infinity)}>Back to now</button>
					</div>
				</Presence>
				<Show when={!askedApart(p.v)}><Asks v={p.v} /></Show>
				<Beside v={p.v} />
				<Show when={wide()}><Drum v={p.v} /></Show>
				<Modes v={p.v} />
				<Composer v={p.v} />
			</div>
		</section>
		</Room.Provider>
	)
}
