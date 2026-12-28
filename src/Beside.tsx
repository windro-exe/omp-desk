// What omp does beside the conversation: a run that cleans up or writes a rule, prompts for later, a pause, and a talk.
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from 'solid-js'
import { Asks } from './Asks'
import { Island } from './line'
import { chosen, setChosen } from './panel'
import { Bar, Dots } from './parts'
import { act, command, deskOf, quietly, rpc, setView, wide, type Run, type View } from './store'
import { Dialog, Icon, IconButton } from './ui'
import { ruleOf } from './views'
import { beat } from './world'

export const clock = (at: number) => new Date(at).toLocaleString([], { ...(Math.abs(Date.now() - at) > 6 * 864e5 ? { day: 'numeric', month: 'short' } : new Date(at).toDateString() !== new Date().toDateString() && { weekday: 'short' }), hour: '2-digit', minute: '2-digit' })

const span = (ms: number) => (ms >= 36e5 ? `${Math.floor(ms / 36e5)} h ${Math.floor((ms % 36e5) / 6e4)} min` : ms >= 6e4 ? `${Math.floor(ms / 6e4)} min` : `${Math.max(0, Math.round(ms / 1000))} s`)

/** Takes a line and hands it to one of omp's commands. */
type Give = { icon: string; title: string; text: string; hint: string; go: string; empty?: boolean; tests?: boolean }
export const GIVE: Record<string, Give> = {
	tan: { icon: 'git-fork', title: 'Send off a side agent', text: 'It knows this conversation, works on its own and reports back. You go on here.', hint: 'What should it do?', go: 'Send it off' },
	omfg: { icon: 'scale', title: 'Write a rule', text: 'Say roughly what omp keeps doing wrong. It writes the full rule, tries it on this conversation and asks you before it saves.', hint: 'Stop writing comments that repeat the code', go: 'Write the rule' },
	cleanse: { icon: 'brush-cleaning', title: 'Clean up', text: 'Runs the project’s own checkers, then sends agents to fix what they find.', hint: 'Leave empty to pick a checker, or say what to look for', go: 'Start', empty: true, tests: true },
	'guided-goal': { icon: 'target', title: 'Find the goal together', text: 'omp asks you a few questions, then sets the goal and works until it is met.', hint: 'Roughly, what should be true at the end?', go: 'Start the talk', empty: true },
	ratchet: { icon: 'gauge', title: 'Improve an AI flow', text: 'omp builds a measure for one of your AI flows, then improves the flow against it without you.', hint: 'Which flow, and what should get better?', go: 'Start', empty: true },
}
export function Giving(p: { v: View; name: string }) {
	const { v, name } = p // the dialog is gone by the time the line is sent
	const g = GIVE[name]
	const [text, setText] = createSignal('')
	const [tests, setTests] = createSignal(false)
	const send = () => {
		if (!text().trim() && !g.empty) return
		setChosen()
		act(quietly(v.id, ['/' + name, text().trim(), tests() && '--tests'].filter(Boolean).join(' ')))
	}
	return (
		<Dialog label={g.title} onClose={() => setChosen()} class="command">
			<header>
				<Icon name={g.icon} />
				<h2>{g.title}</h2>
				<p>{g.text}</p>
				<IconButton icon="x" label="Close" onClick={() => setChosen()} />
			</header>
			<form onSubmit={e => (e.preventDefault(), send())}>
				<textarea rows="3" autofocus aria-label={g.hint} placeholder={g.hint} value={text()} onInput={e => setText(e.currentTarget.value)} onKeyDown={e => e.key === 'Enter' && !e.shiftKey && wide() && (e.preventDefault(), send())} />
				<footer>
					<Show when={g.tests}><label class="tick"><input type="checkbox" checked={tests()} onChange={e => setTests(e.currentTarget.checked)} /> Run the tests too</label></Show>
					<span class="spacer" />
					<button class="button primary" disabled={!g.empty && !text().trim()}>{g.go}</button>
				</footer>
			</form>
		</Dialog>
	)
}

/** What omp asks about the rule it writes. */
const ruleAsks = (v: View) => !!deskOf(v).rule && /TTSR rule|^Validation$/.test(v.asks[0]?.title ?? '')
/** The question stands in the open window, not a second time above the message box. */
export const askedApart = (v: View) => chosen()?.name === 'omfg' && ruleAsks(v)
/** A rough complaint, the rule omp makes of it as it is written, and where to keep it. */
export function RuleWriter(p: { v: View; text?: string }) {
	const { v } = p
	const g = GIVE.omfg
	const run = createMemo(() => deskOf(v).rule)
	const [text, setText] = createSignal(p.text ?? run()?.about ?? '')
	const [sent, setSent] = createSignal(false)
	let again = false
	const send = () => {
		if (!text().trim() || sent()) return
		setSent(true)
		// omp says at once that it began, or why it cannot.
		act(quietly(v.id, `/omfg ${text().trim()}`).finally(() => setTimeout(() => setSent(false), 1500)))
	}
	const stop = (back: boolean) => ((again = back), act(quietly(v.id, '/omfg stop')))
	onMount(() => p.text && !run() && send())
	// It is gone once the rule is saved or thrown away.
	createEffect(on(run, (r, was) => {
		if (!was || r) return
		setSent(false)
		if (!again) setChosen()
		again = false
	}))
	const draft = () => run()?.lines.slice(1, run()!.end ? -1 : undefined).join('\n') ?? ''
	const rule = createMemo(() => ruleOf(draft()))
	let box: HTMLPreElement | undefined
	createEffect(() => (draft(), box && (box.scrollTop = box.scrollHeight)))
	return (
		<Dialog label={g.title} onClose={() => setChosen()} class="command rule">
			<header>
				<Icon name={g.icon} />
				<h2>{g.title}</h2>
				<p>{run() || sent() ? text() || run()?.about : g.text}</p>
				<IconButton icon="x" label="Close" onClick={() => setChosen()} />
			</header>
			<Show when={run() || sent()} fallback={
				<form onSubmit={e => (e.preventDefault(), send())}>
					<textarea rows="3" autofocus aria-label={g.hint} placeholder={g.hint} value={text()} onInput={e => setText(e.currentTarget.value)} onKeyDown={e => e.key === 'Enter' && !e.shiftKey && wide() && (e.preventDefault(), send())} />
					<footer><button class="button primary" disabled={!text().trim()}>{g.go}</button></footer>
				</form>
			}>
				<div class="rule-now" role="status">
					<Island seed="omfg" size={28} mood={!run()?.end ? 'busy' : run()!.end === 'error' ? 'failed' : 'idle'} />
					<span>{run()?.lines[0] ?? 'Starting…'}</span>
				</div>
				<Show when={rule()} fallback={<Show when={draft()}><pre ref={box}>{draft()}</pre></Show>}>
					{r => (
						<dl>
							<div><dt>Rule</dt><dd><b>{r().name}</b><p>{r().about}</p></dd></div>
							<For each={r().rows}>{([name, list]) => <div><dt>{name}</dt><dd><For each={list}>{x => name === 'Question' ? <p>{x}</p> : <code>{x}</code>}</For></dd></div>}</For>
							<div><dt>Tells omp</dt><dd class="body">{r().body}</dd></div>
						</dl>
					)}
				</Show>
				<Show when={ruleAsks(v)} fallback={
					<footer class="row-buttons">
						<Show when={run()?.end} fallback={<button type="button" class="button" disabled={!run()} onClick={() => stop(true)}>Stop</button>}>
							<button type="button" class="button primary" onClick={() => stop(true)}>Try again</button>
							<button type="button" class="button" onClick={() => stop(false)}>Done</button>
						</Show>
					</footer>
				}>
					{/* Escape shuts the window and leaves the rule waiting, instead of throwing it away. */}
					<div ref={el => el.addEventListener('keydown', e => e.key === 'Escape' && e.stopPropagation())}><Asks v={v} /></div>
				</Show>
			</Show>
		</Dialog>
	)
}

const WHEN: [string, string][] = [['30m', 'In 30 minutes'], ['1h', 'In an hour'], ['3h', 'In 3 hours'], ['reset', 'When my limit resets'], ['', 'At…']]
export function Later(p: { v: View }) {
	const [text, setText] = createSignal('')
	const [when, setWhen] = createSignal('1h')
	const [at, setAt] = createSignal('')
	const planned = createMemo(() => deskOf(p.v).schedule ?? [])
	const add = () => act(quietly(p.v.id, `/schedule ${when() || at()} ${text().trim()}`).then(() => setText('')))
	return (
		<Dialog label="Send later" onClose={() => setChosen()} class="command">
			<header>
				<Icon name="clock" />
				<h2>Send later</h2>
				<p>omp sends it here at that time, as long as this session is open.</p>
				<IconButton icon="x" label="Close" onClick={() => setChosen()} />
			</header>
			<form onSubmit={e => (e.preventDefault(), add())}>
				<textarea rows="3" autofocus aria-label="Prompt" placeholder="Run the full test suite and fix what fails" value={text()} onInput={e => setText(e.currentTarget.value)} />
				<div class="chips plain" role="radiogroup" aria-label="When">
					<For each={WHEN}>{([id, name]) => <button type="button" role="radio" aria-checked={when() === id} onClick={() => setWhen(id)}>{name}</button>}</For>
					<Show when={!when()}><input type="time" aria-label="Time" value={at()} onInput={e => setAt(e.currentTarget.value)} /></Show>
				</div>
				<footer><button class="button primary" disabled={!text().trim() || !(when() || at())}>Send later</button></footer>
			</form>
			<Show when={planned().length}>
				<ul class="planned" aria-label="Waiting">
					<For each={planned()}>{s => <li><time>{clock(s.dueAt)}</time><span title={s.text}>{s.text}</span><IconButton icon="x" size={13} label="Don’t send" onClick={() => act(quietly(p.v.id, `/schedule cancel ${s.id}`))} /></li>}</For>
				</ul>
			</Show>
		</Dialog>
	)
}

/** How a run of /cleanse or /omfg goes, from omp's own panel. */
function Going(p: { v: View; name: 'cleanse' | 'omfg'; run: Run }) {
	const over = () => !!p.run.end
	return (
		<section class="going" aria-label={GIVE[p.name].title}>
			<Island seed={p.name} size={44} mood={!over() ? 'busy' : p.run.end === 'success' ? 'done' : p.run.end === 'error' ? 'failed' : 'idle'} />
			<div>
				<header><b>{p.name === 'cleanse' ? 'Cleaning up' : 'Writing a rule'}</b><span title={p.run.about}>{p.run.about}</span></header>
				<Show when={p.run.lines.length}><pre>{(p.name === 'omfg' ? p.run.lines.slice(0, 1) : p.run.lines).join('\n')}</pre></Show>
				<Show when={p.run.busy.length}><small role="status">{p.run.busy.join(', ')}</small></Show>
				<Show when={!over() && p.run.part !== undefined}><Dots at={p.run.part!} /></Show>
			</div>
			<Show when={p.name === 'omfg'}><button type="button" class="link" onClick={() => setChosen({ name: 'omfg' })}>Open</button></Show>
			<button type="button" class="link" onClick={() => act(quietly(p.v.id, `/${p.name} stop`))}>{over() ? 'Done' : 'Stop'}</button>
		</section>
	)
}

/** Rings of dots that swell with the voice: yours from the rim inwards, omp's from the middle out. */
function Voice(p: { input: number; output: number }) {
	let canvas!: HTMLCanvasElement
	const level = [0, 0]
	const draw = (t: number) => {
		const c = canvas.getContext('2d')!
		const [size, dpr] = [canvas.clientWidth, Math.min(devicePixelRatio || 1, 2)]
		if (canvas.width !== size * dpr) canvas.width = canvas.height = size * dpr
		c.setTransform(dpr, 0, 0, dpr, 0, 0)
		c.clearRect(0, 0, size, size)
		const css = getComputedStyle(canvas)
		// Speech is quiet in numbers; the root brings it up to where the eye sees it.
		;[p.input, p.output].forEach((l, i) => (level[i] += (Math.sqrt(l) - level[i]) * 0.25))
		for (let ring = 0; ring < 7; ring++) {
			const far = ring / 6
			const mine = level[0] * far
			const its = level[1] * (1 - far * 0.7)
			c.fillStyle = css.getPropertyValue(its > mine ? '--accent' : '--fg')
			c.globalAlpha = Math.min(1, 0.28 + mine + its)
			const dots = ring ? ring * 6 : 1
			for (let n = 0; n < dots; n++) {
				const a = (n / dots) * 6.2832 + ring * 0.26
				const r = (far * (size - 10)) / 2
				const push = Math.max(mine, its) * (0.6 + 0.4 * Math.sin(t * 7 + n * 1.7 + ring * 2.1))
				c.beginPath()
				c.arc(size / 2 + Math.cos(a) * r, size / 2 + Math.sin(a) * r, 0.9 + push * 4, 0, 6.2832)
				c.fill()
			}
		}
	}
	beat(() => true, draw)
	return <canvas ref={canvas} aria-hidden="true" />
}
const PHASES: Record<string, string> = { connecting: 'Connecting…', listening: 'Listening', working: 'Working on it', speaking: 'Speaking', muted: 'You are muted', error: 'Something went wrong' }
function Talk(p: { v: View; live: NonNullable<View['live']> }) {
	const muted = () => p.live.phase === 'muted'
	return (
		<section class="talk" aria-label="Live voice">
			<Voice input={p.live.input} output={p.live.output} />
			<div>
				<b role="status">{PHASES[p.live.phase] ?? p.live.phase}</b>
				<For each={p.live.said.slice(-2)} fallback={<p>Speak as you would to a colleague. omp answers aloud and works in this session.</p>}>{s => <p classList={{ mine: s.role === 'user' }}>{s.text}</p>}</For>
			</div>
			<IconButton icon={muted() ? 'mic-off' : 'mic'} label={muted() ? 'Unmute' : 'Mute'} active={muted()} onClick={() => act(rpc(p.v.id, 'live_mute', { muted: !muted() }))} />
			<button type="button" class="button small" onClick={() => act(rpc(p.v.id, 'live_stop'))}>End</button>
		</section>
	)
}
export const talk = (v: View) =>
	act(v.live ? command(v.id, 'live_stop') : (setView(v.id, 'live', { phase: 'connecting', input: 0, output: 0, said: [] }), command(v.id, 'live_start').catch(e => {
		setView(v.id, 'live', undefined)
		throw e
	})))

/** Everything of this kind that goes on now, above the message box. */
export function Beside(p: { v: View }) {
	const desk = createMemo(() => deskOf(p.v))
	const [now, setNow] = createSignal(Date.now())
	createEffect(() => {
		if (!desk().paused && !desk().schedule) return
		setNow(Date.now())
		const timer = setInterval(() => setNow(Date.now()), 1000)
		onCleanup(() => clearInterval(timer))
	})
	const next = () => desk().schedule?.reduce((a, b) => (b.dueAt < a.dueAt ? b : a))
	return (
		<>
			<Show when={p.v.live}>{l => <Talk v={p.v} live={l()} />}</Show>
			<Show when={desk().clean}>{r => <Going v={p.v} name="cleanse" run={r()} />}</Show>
			<Show when={desk().rule}>{r => <Going v={p.v} name="omfg" run={r()} />}</Show>
			<Show when={desk().paused}>
				{at => <Bar name="Paused" text="Every agent waits at its next step. Nothing is lost."><small>{span(now() - at())}</small><button type="button" class="link" onClick={() => act(quietly(p.v.id, '/pause'))}>Resume</button></Bar>}
			</Show>
			<Show when={next()}>
				{s => <Bar name="Later" text={s().text}><small title={clock(s().dueAt)}>in {span(s().dueAt - now())}</small><button type="button" class="link" onClick={() => setChosen({ name: 'schedule' })}>{desk().schedule!.length > 1 ? `All ${desk().schedule!.length}` : 'Change'}</button></Bar>}
			</Show>
		</>
	)
}
