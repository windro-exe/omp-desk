// Every omp command and mode as a real control, plus the palette that finds them.
import { createMemo, createSignal, For, onCleanup, Show } from 'solid-js'
import { ACTIONS, OF_APP, PLACES, shortcutText } from './keys'
import { Markdown } from './Markdown'
import { GIVE, Giving, Later, RuleWriter, talk } from './Beside'
import { chosen, openBox, setChosen, setOverlay, setPanel, setPlace, setSheet } from './panel'
import { Choice } from './parts'
import { added } from './addons'
import { prefs, setPref } from './prefs'
import { all, alsoCalled, CATS } from './settings/catalogue'
import { setQuery } from './settings/rows'
import { setCwd } from './setup'
import { goHome, open } from './Sidebar'
import { act, agentOf, agents, ask, busy, capture, command, deskOf, ensure, fetchAgents, handOver, isDesktop, isHidden, nameOf, prompt, quietly, recentFolders, runCommand, set, setCapture, setEditorText, short, state, toggleVibe, useAgent, vibeOn, view, type View } from './store'
import { CommandView } from './CommandView'
import { opens, shownFor } from './views'
import { byGroup, Dialog, Icon, IconButton, Picker, rank, strip, Switch } from './ui'

/** How the groups of the command menu follow each other. */
const FIRST = ['This session', 'Go to', 'App']
const GROUPS: [string, string, string[]][] = [
	['Modes', 'sliders-horizontal', ['agent', 'plan', 'vibe', 'precise', 'goal', 'guided-goal', 'loop', 'pause', 'fast', 'ultrafast', 'slow', 'advisor', 'prewalk', 'computer', 'browser', 'skillful', 'extended-context', 'ratchet']],
	['Model', 'cpu', ['model', 'switch', 'modelpreset', 'effort', 'sampling', 'force']],
	['Context', 'layers', ['context', 'compact', 'shake', 'handoff', 'fresh', 'reload', 'memory', 'todo']],
	['Beside the chat', 'git-fork', ['tan', 'schedule', 'omfg', 'cleanse', 'plan-review']],
	['Session', 'hard-drive', ['session', 'rename', 'move', 'wt', 'dirs', 'add-dir', 'remove-dir', 'pin', 'unpin', 'export', 'dump', 'share', 'retry', 'commit', 'jobs', 'trace']],
	['Connections', 'plug', ['mcp', 'ssh', 'plugins', 'marketplace', 'tools', 'security', 'forget-approvals']],
	['About', 'info', ['usage', 'stats', 'perf', 'changelog']],
]
const groupOf = (name: string) => GROUPS.find(g => g[2].includes(name))
/** Subcommands that remove something omp cannot bring back. */
const DESTRUCTIVE = /^(share|session delete|session drop|memory (clear|reset)|memory mm delete|mcp remove|ssh remove|marketplace (remove|uninstall)|modelpreset (clear|delete)|jobs kill|todo (rm|drop)|forget-approvals)\b/

function CommandDialog(p: { v: View; cmd: any }) {
	const subs: any[] = p.cmd.subcommands ?? []
	const [sub, setSub] = createSignal('')
	const [args, setArgs] = createSignal('')
	const [confirm, setConfirm] = createSignal(false)
	const [ran, setRan] = createSignal('')
	const line = () => ['/' + p.cmd.name, sub(), args().trim()].filter(Boolean).join(' ')
	const close = () => (setChosen(), setCapture())
	const current = () => subs.find(s => s.name === sub())
	const run = async () => {
		if (DESTRUCTIVE.test(line().slice(1)) && !confirm()) return setConfirm(true)
		setConfirm(false)
		setRan(line())
		// Commands that hand work to the model belong in the conversation.
		if (await runCommand(p.v.id, line())) close()
	}
	onCleanup(() => setCapture())
	const output = () => strip(capture()?.lines.join('\n\n') ?? '')
	return (
		<Dialog label={`/${p.cmd.name}`} onClose={close} class="command">
			<header>
				<Icon name={groupOf(p.cmd.name)?.[1] ?? 'command'} />
				<h2>/{p.cmd.name}</h2>
				<p>{p.cmd.description}</p>
				<IconButton icon="x" label="Close" onClick={close} />
			</header>
			<form onSubmit={e => (e.preventDefault(), act(run()))}>
				<Show when={subs.length}>
					<div class="chips" role="radiogroup" aria-label="Action">
						<For each={subs}>
							{s => (
								<button type="button" role="radio" aria-checked={sub() === s.name} title={s.description} onClick={() => (setSub(sub() === s.name ? '' : s.name), setConfirm(false))}>
									{s.name}
								</button>
							)}
						</For>
					</div>
					<Show when={current()?.description}>
						<p class="hint">{current().description}</p>
					</Show>
				</Show>
				<Show when={subs.length || p.cmd.input?.hint}>
				<input type="text" aria-label="Arguments" autofocus placeholder={current()?.usage ?? (sub() ? undefined : p.cmd.input?.hint) ?? 'Arguments (optional)'} value={args()} onInput={e => (setArgs(e.currentTarget.value), setConfirm(false))} spellcheck={false} />
				</Show>
				<Show when={confirm()}>
					<p class="note warning">
						<Icon name="triangle-alert" size={14} />
						<span>This cannot be undone. Run it again to confirm.</span>
					</p>
				</Show>
				<footer>
					<code>{line()}</code>
					<button class="button primary" classList={{ danger: confirm() }} disabled={capture()?.running}>
						{capture()?.running ? 'Running…' : confirm() ? 'Yes, run it' : 'Run'}
					</button>
				</footer>
			</form>
			<Show when={ran()}>
				<div class="command-output" aria-live="polite">
					<Show when={output()} fallback={<p class="empty">{capture()?.running ? 'Running…' : 'Done. omp printed nothing.'}</p>}>
						<Markdown text={/^\s*[|#*-]/m.test(output()) ? output() : '```\n' + output() + '\n```'} />
					</Show>
				</div>
			</Show>
		</Dialog>
	)
}
export const CommandHost = () => (
	<Show when={chosen() && view()} keyed>
		{v => (chosen().name === 'omfg' ? <RuleWriter v={v} text={chosen().text} /> : GIVE[chosen().name] ? <Giving v={v} name={chosen().name} /> : chosen().name === 'schedule' ? <Later v={v} /> : shownFor(chosen().name) ? <CommandView v={v} shown={shownFor(chosen().name)!} /> : <CommandDialog v={v} cmd={chosen()} />)}
	</Show>
)

/** Commands with a dedicated screen go there; the rest get the general form. */
export function openCommand(v: View, c: any) {
	const screens: Record<string, () => void> = {
		model: () => openBox('model'), switch: () => openBox('model'), effort: () => openBox('effort'), compact: () => setOverlay('compact'), usage: () => setOverlay('usage'),
		agent: () => setOverlay('modes'), goal: () => setPanel('info'), context: () => setPanel('info'), 'add-dir': () => setChosen({ name: 'dirs' }), 'remove-dir': () => setChosen({ name: 'dirs' }), todo: () => setPanel('todos'), advisor: () => setOverlay('modes'), plan: () => setOverlay('modes'), vibe: () => setOverlay('modes'), loop: () => setOverlay('modes'), fast: () => setOverlay('modes'), slow: () => setOverlay('modes'), plugins: () => setOverlay('plugins'), marketplace: () => setOverlay('plugins'), precise: () => setOverlay('modes'),
		pause: () => act(quietly(v.id, '/pause')), 'plan-review': () => act(quietly(v.id, '/plan-review')),
	}
	setOverlay('')
	const ours = screens[c.name] || GIVE[c.name] || c.name === 'schedule'
	if (c.source !== 'builtin' && !ours) return void setEditorText({ view: v.id, join: 'before', text: `/${c.name} ` })
	;(screens[c.name] ?? (() => setChosen(c)))()
}
/** Shows the view of a command that was typed only to look at it. False when omp has to get the line. */
export function openTyped(v: View, line: string) {
	const at = opens(line)
	if (at) openCommand(v, { ...at, source: 'builtin' })
	return !!at
}

export function Palette() {
	const v = view()
	if (v && !v.tab) act(ensure(v.id))
	type Entry = { of: string; group: string; icon: string; label: string; hint?: string; also?: string; key?: string; run: () => void }
	const order = (g: string) => GROUPS.findIndex(x => `Commands: ${x[0]}` === g) + (g === 'Skills' ? 100 : g === 'Commands from plugins' ? 99 : 0)
	const entries = createMemo<Entry[]>(() => [
		...ACTIONS.filter(a => a.id !== 'palette' && (!a.when || a.when()))
			.map(a => ({ of: a.id, group: PLACES.includes(a.id) ? 'Go to' : OF_APP.includes(a.id) ? 'App' : 'This session', icon: a.icon, label: a.label, key: shortcutText(a.id), run: a.run }))
			.sort((a, b) => FIRST.indexOf(a.group) - FIRST.indexOf(b.group)),
		...(v?.commands ?? [])
			.map(c => ({ of: `/${c.name}`, group: c.source === 'builtin' ? (g => (g ? `Commands: ${g[0]}` : 'Commands'))(groupOf(c.name)) : c.source === 'skill' ? 'Skills' : 'Commands from plugins', icon: c.source === 'builtin' ? (groupOf(c.name)?.[1] ?? 'command') : c.source === 'skill' ? 'book-open' : 'puzzle', label: `/${c.name}`, hint: c.description, run: () => openCommand(v!, c) }))
			.sort((a, b) => order(a.group) - order(b.group)),
	])
	/** Only for what is typed: these are too many to read through. */
	const rest = createMemo<Entry[]>(() => [
		...state.sessions.filter(s => !isHidden(s)).map(s => ({ of: '', group: 'Sessions', icon: 'message-square', label: s.title || s.first || 'Untitled', hint: nameOf(s.cwd), also: s.first, run: () => void open(s) })),
		...recentFolders().map(c => ({ of: '', group: 'Projects', icon: 'folder-open', label: nameOf(c), hint: short(c), run: () => (setCwd(c), goHome()) })),
		...CATS.map(c => ({ of: '', group: 'Settings', icon: c.icon, label: c.name, hint: c.text, run: () => (setQuery(''), setPlace(c.id), setOverlay('settings')) })),
		...all().map(e => ({ of: '', group: 'Settings', icon: 'settings', label: e.name, hint: e.text, also: alsoCalled(e.id), run: () => (setQuery(e.name), setOverlay('settings')) })),
	])
	const listed = (q: string) => {
		if (q.trim()) return byGroup(rank([...entries(), ...rest()], q.trim(), e => `${e.label} ${e.hint ?? ''} ${e.also ?? ''}`), 6)
		const last = prefs.recent.flatMap(id => entries().filter(e => e.of === id)).slice(0, 4)
		return [...last.map(e => ({ ...e, group: 'Last used' })), ...entries().filter(e => !last.includes(e))]
	}
	return (
		<Picker
			label="Commands"
			placeholder="Search everything"
			items={listed}
			group={e => e.group}
			onClose={() => setOverlay('')}
			onPick={e => (e.of && setPref('recent', [e.of, ...prefs.recent.filter(x => x !== e.of)].slice(0, 8)), setSheet(false), setOverlay(''), e.run())}
			row={e => (
				<>
					<Icon name={e.icon} />
					<b>{e.label}</b>
					<span class="grow">{e.hint}</span>
					<Show when={e.key}>
						<kbd>{e.key}</kbd>
					</Show>
				</>
			)}
		/>
	)
}

export function ModeRow(p: { icon: string; name: string; text: string; on: boolean; off?: string; onChange: (v: boolean) => Promise<unknown> }) {
	const [wait, setWait] = createSignal(false)
	const change = async (v: boolean) => {
		setWait(true)
		await act(p.onChange(v))
		setWait(false)
	}
	return (
		<li class="mode-row" classList={{ on: p.on, wait: wait(), unavailable: !!p.off }}>
			<Icon name={p.icon} />
			<div>
				<b>{p.name}</b>
				<p>{p.off ?? p.text}</p>
			</div>
			<Show when={!p.off}>
				<Switch label={p.name} on={p.on} onChange={change} />
			</Show>
		</li>
	)
}

/** Why a mode cannot be switched on now, as in omp's terminal: plan, vibe, precise and a goal exclude each other. */
const taken = (v: View, own: string) => (v.st?.planModeEnabled ? 'Leave plan mode first' : v.st?.goal?.enabled || v.st?.goal?.goal?.status === 'paused' ? 'Drop the goal first' : own !== 'vibe' && vibeOn(v) ? 'Leave vibe mode first' : own !== 'precise' && deskOf(v).precise ? 'Leave precise mode first' : undefined)
/** Who omp is in this session, once you have written an agent on the computer. */
export function AgentChoice(p: { v: View }) {
	act(fetchAgents())
	return (
		<Show when={agents().length}>
			<section class="agent-choice">
				<h3>Agent</h3>
				<Choice label="Agent" value={agentOf(p.v)} options={[['', 'omp'], ...agents().map(a => [a.name, a.name] as [string, string])]} onChange={name => act(useAgent(p.v.id, name))} />
			</section>
		</Show>
	)
}
export const VibeRow = (p: { v: View; text: string }) => <ModeRow icon="bot" name="Vibe" text={p.text} off={vibeOn(p.v) ? undefined : taken(p.v, 'vibe')} on={vibeOn(p.v)} onChange={() => toggleVibe(p.v.id)} />
export const PreciseRow = (p: { v: View; text: string }) => <ModeRow icon="crosshair" name="Precise" text={p.text} off={deskOf(p.v).precise ? undefined : taken(p.v, 'precise')} on={!!deskOf(p.v).precise} onChange={() => quietly(p.v.id, '/precise')} />

/** Switches of plugins, in a session. */
export const AddedRows = (p: { v: View }) => (
	<For each={added().switches}>{s => <ModeRow icon={s.icon} name={s.name} text={s.say || `From ${s.from}`} on={!!p.v.status[s.status]} onChange={on => quietly(p.v.id, on ? s.on : s.off)} />}</For>
)

export async function saveSetting(key: string, value: unknown) {
	await ask('set', { key, value: typeof value === 'string' ? value : JSON.stringify(value) })
	set('settings', key, (s: any) => ({ ...s, value, mine: true }))
}

export function Modes(p: { v: View }) {
	const v = p.v
	if (!v.tab) act(ensure(v.id))
	const st = () => v.st
	const slash = (line: string) => quietly(v.id, line)
	const give = (name: string) => () => (setOverlay(''), setChosen({ name }))
	const Go = (b: { icon: string; name: string; text: string; off?: boolean; run: () => void }) => (
		<li><button type="button" class="option" disabled={b.off} onClick={b.run}><Icon name={b.icon} /><span>{b.name}<small>{b.text}</small></span></button></li>
	)
	const [loop, setLoop] = createSignal('')
	return (
		<Dialog label="Modes" onClose={() => setOverlay('')} class="modes">
			<header>
				<h2>Modes</h2>
				<p>How omp works in this session.</p>
				<IconButton icon="x" label="Close" onClick={() => setOverlay('')} />
			</header>
			<Show when={st().sessionId} fallback={<p class="empty">Starting omp…</p>}>
				<AgentChoice v={v} />
				<section>
					<h3>Approvals</h3>
					<Choice
						label="Tool approvals"
						value={state.settings?.['tools.approvalMode']?.value}
						options={[['always-ask', 'Always ask'], ['always-ask-cached', 'Ask and remember'], ['write', 'Ask for commands'], ['yolo', 'Never ask']]}
						onChange={m => act(saveSetting('tools.approvalMode', m))}
					/>
					<p class="hint">Applies to every session, in the terminal too.</p>
				</section>
				<section>
					<h3>Thinking</h3>
					<Choice label="Thinking level" value={st().configuredThinkingLevel ?? st().thinkingLevel} options={(st().thinkingLevels ?? []).map((l: string) => [l, l === 'xhigh' ? 'X-high' : l[0].toUpperCase() + l.slice(1)])} onChange={level => act(command(v.id, 'set_thinking_level', { level }))} />
				</section>
				<ul class="mode-list">
					<ModeRow icon="clipboard-list" name="Plan" text="Read only. omp writes a plan and waits for your approval before it edits." off={vibeOn(v) ? 'Not while Vibe is on.' : deskOf(v).precise ? 'Not while Precise is on.' : undefined} on={st().planModeEnabled} onChange={on => slash(`/plan ${on ? 'on' : 'off'}`)} />
					<VibeRow v={v} text="You give directions. omp hands the work to its own workers, checks it and never edits itself." />
					<PreciseRow v={v} text="After each answer omp checks its own work for cut corners, and goes on when it finds some." />
					<ModeRow icon="eye" name="Advisor" text="A second model reviews each turn and passes notes to the main one." on={st().advisorEnabled} onChange={on => slash(`/advisor ${on ? 'on' : 'off'}`)} />
					<ModeRow icon="zap" name="Fast" text="Priority service. Quicker replies at a higher price." on={st().fastModeEnabled} off={st().fastModeSupported || st().fastModeEnabled ? undefined : 'This model has no fast service.'} onChange={enabled => command(v.id, 'set_fast_mode', { enabled })} />
					<ModeRow icon="turtle" name="Slow" text="Low priority. Cheaper, and easier on usage limits." on={st().slowModeEnabled} off={st().slowModeSupported ? undefined : 'This model has no low-priority service.'} onChange={enabled => command(v.id, 'set_slow_mode', { enabled })} />
					<ModeRow icon="maximize-2" name="Extended context" text="Use the model's larger context window." on={st().extendedContextEnabled} onChange={on => slash(`/extended-context ${on ? 'on' : 'off'}`)} />
					<ModeRow icon="monitor" name="Computer use" text="Let omp see the screen and use the mouse and keyboard." on={st().computerActive} onChange={() => slash('/computer')} />
					<ModeRow icon="globe" name="Show the browser" text="When omp uses a browser, let it open a window you can watch." on={state.settings?.['browser.headless']?.value === false} onChange={on => slash(`/browser ${on ? 'visible' : 'headless'}`).then(() => set('settings', 'browser.headless', 'value', !on))} />
					<ModeRow icon="pause" name="Pause" text="Hold every agent at its next step, until you switch this off." on={!!deskOf(v).paused} onChange={() => slash('/pause')} />
					<ModeRow icon="archive" name="Auto-compact" text="Summarise older messages when the context fills up." on={st().autoCompactionEnabled} onChange={enabled => command(v.id, 'set_auto_compaction', { enabled })} />
					<AddedRows v={v} />
				</ul>
				<section>
					<h3>Goal and loop</h3>
					<div class="row-buttons">
						<button type="button" class="button" onClick={() => (setOverlay(''), setPanel('info'))}>
							<Icon name="target" size={14} /> {st().goal?.goal ? 'View goal' : 'Set a goal'}
						</button>
						<Show
							when={!st().loop}
							fallback={
								<button type="button" class="button danger" onClick={() => act(slash('/loop off'))}>
									<Icon name="repeat" size={14} /> Stop loop
								</button>
							}
						>
							<form class="inline-form" onSubmit={e => (e.preventDefault(), act(slash(`/loop ${loop().trim()}`.trim())))}>
								<input type="text" aria-label="Loop limit" placeholder="Loop limit: 5, or 30m" value={loop()} onInput={e => setLoop(e.currentTarget.value)} />
								<button class="button">
									<Icon name="repeat" size={14} /> Start loop
								</button>
							</form>
						</Show>
					</div>
					<p class="hint">A loop sends your next prompt again after each reply, until the limit.</p>
				</section>
				<section>
					<h3>Beside the conversation</h3>
					<ul class="go-list">
						<Go icon="audio-lines" name={v.live ? 'End the talk' : 'Talk to omp'} text="With the computer’s microphone and speakers" run={() => (setOverlay(''), talk(v))} />
						<Go icon="clock" name="Send later" text="At a time, or when your limit resets" run={give('schedule')} />
						<For each={Object.entries(GIVE)}>{([name, g]) => <Go icon={g.icon} name={g.title} text={g.text.split('. ')[0].replace(/\.$/, '')} run={give(name)} />}</For>
					</ul>
				</section>
				<Show when={isDesktop}>
					<section>
						<h3>In omp’s own terminal</h3>
						<ul class="go-list">
							<Go icon="square-terminal" name="Go on there" text="Closes the session here and opens it there" off={busy(v)} run={() => (setOverlay(''), act(handOver(v.id)))} />
							<Go icon="radio" name="Share it live" text="Others can watch or join by a link" off={busy(v)} run={() => (setOverlay(''), act(handOver(v.id, '/collab')))} />
							<Go icon="video" name="Record it" text="Films the terminal as you work" off={busy(v)} run={() => (setOverlay(''), act(handOver(v.id, '/record')))} />
						</ul>
						<p class="hint">omp can share and record only from its terminal. The command waits there until you press Enter. Sharing sends the session through a relay server.</p>
					</section>
				</Show>
				<section>
					<h3>Messages sent while omp works</h3>
					<div class="setting">
						<span>Interrupt the current step</span>
						<Choice label="Interrupt" value={st().interruptMode} options={[['immediate', 'At once'], ['wait', 'After the step']]} onChange={mode => act(command(v.id, 'set_interrupt_mode', { mode }))} />
					</div>
					<div class="setting">
						<span>Deliver steering messages</span>
						<Choice label="Steering" value={st().steeringMode} options={[['one-at-a-time', 'One by one'], ['all', 'Together']]} onChange={mode => act(command(v.id, 'set_steering_mode', { mode }))} />
					</div>
					<div class="setting">
						<span>Deliver follow-ups</span>
						<Choice label="Follow-ups" value={st().followUpMode} options={[['one-at-a-time', 'One by one'], ['all', 'Together']]} onChange={mode => act(command(v.id, 'set_follow_up_mode', { mode }))} />
					</div>
				</section>
			</Show>
		</Dialog>
	)
}

const COMPACT: [string, string, string][] = [
	['', 'Standard', "omp's configured method."],
	['soft', 'Summary', 'A model writes a summary of the older messages.'],
	['handoff', 'Handoff', 'A document written for a fresh start.'],
	['shake', 'Shake', 'Drops heavy tool output. No model call.'],
	['remote', 'Provider', "The provider's own compaction, where it has one."],
	['smolscan', 'Smolscan', 'A small model picks what to keep.'],
	['snapcompact', 'Snapshot', 'Packs old turns into images.'],
]
export function Compact(p: { v: View }) {
	const [mode, setMode] = createSignal('')
	const [focus, setFocus] = createSignal('')
	const run = () => {
		setOverlay('')
		act(mode() ? prompt(p.v.id, `/compact ${mode()} ${focus()}`.trim(), []) : command(p.v.id, 'compact', { customInstructions: focus().trim() || undefined }))
	}
	return (
		<Dialog label="Compact context" onClose={() => setOverlay('')} class="command">
			<header>
				<Icon name="archive" />
				<h2>Compact context</h2>
				<p>Older messages stay in the file; omp stops sending them.</p>
				<IconButton icon="x" label="Close" onClick={() => setOverlay('')} />
			</header>
			<form onSubmit={e => (e.preventDefault(), run())}>
				<div class="options" role="radiogroup" aria-label="Method">
					<For each={COMPACT}>
						{([id, name, text]) => (
							<button type="button" class="option" role="radio" aria-checked={mode() === id} onClick={() => setMode(id)}>
								<i class="marker" classList={{ on: mode() === id }} aria-hidden="true" />
								<span>
									{name}
									<small>{text}</small>
								</span>
							</button>
						)}
					</For>
				</div>
				<input type="text" aria-label="What to keep" placeholder="What must be kept? (optional)" value={focus()} onInput={e => setFocus(e.currentTarget.value)} />
				<footer>
					<span class="spacer" />
					<button class="button primary">Compact</button>
				</footer>
			</form>
		</Dialog>
	)
}
