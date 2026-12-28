// Every setting once, under names people look for: the app's own and omp's, in the same shape.
import { reconcile } from 'solid-js/store'
import { createMemo, createResource, createRoot, createSignal, For, onCleanup, Show, type JSX } from 'solid-js'
import { saveSetting } from '../Commands'
import { ACTIONS, describe, rebind, shortcutText } from '../keys'
import { twins, ROLES, type Listed } from '../Models'
import { setOverlay, setPlace } from '../panel'
import { Choice, LEVELS } from '../parts'
import { defaults, prefs, resetPrefs, setPref } from '../prefs'
import raw from '../settings-meta.json'
import { act, ask, isDesktop, set, state, toast } from '../store'
import { allThemes, GREY } from '../theme'
import { Faces } from '../Themes'
import { ago, Icon, IconButton, Long, Menu, Picker, rank, Switch } from '../ui'
import { isApp, updateSays } from '../update'

type Meta = { tab?: string; group?: string; label?: string; options?: [string, string, string | null][]; secret?: boolean }
const META = raw as unknown as Record<string, Meta>
export type Entry = { id: string; name: string; text: string; cat: string; group: string; view: () => JSX.Element; below?: () => JSX.Element; mine: () => boolean; reset: () => void }

export const val = (id: string) => state.settings?.[id]?.value
const put = (id: string, v: unknown) => act(saveSetting(id, v))
export const list = (id: string): string[] => val(id) ?? []
/** Every model omp can use now, without starting a session. */
export const [models, reloadModels] = createRoot(() => {
	const [asked, setAsked] = createSignal(0)
	const [m] = createResource(asked, () => ask<Listed[]>('models').then(l => l.filter((m: any) => m.kind === 'chat'), () => [] as Listed[]))
	return [() => (asked() || queueMicrotask(() => setAsked(1)), m.latest), () => new Promise<void>(ok => (setAsked(n => n + 1), queueMicrotask(async () => (await until(() => !m.loading), ok()))))] as const
})
const until = async (f: () => boolean) => {
	while (!f()) await new Promise(ok => setTimeout(ok, 60))
}
const big = (s: string) => s[0].toUpperCase() + s.slice(1)
const human = (k: string) => big(k.replace(/[._-]/g, ' ').replace(/([a-z])([A-Z])/g, '$1 $2').toLowerCase())

// ---- the categories ----

export type Cat = { id: string; name: string; icon: string; text: string; now?: () => string; common: string[] }
const asks = () => ({ 'always-ask': 'Asks before every change', 'always-ask-cached': 'Asks once, then remembers', write: 'Asks before commands', yolo: 'Never asks' })[val('tools.approvalMode') as string] ?? ''
const on = (id: string) => val(id) === true || val(id) === 'on'
const themeName = () => (prefs.theme === 'omp' ? 'Follows omp' : human(prefs.theme || GREY))
export const SHELVES: [string, Cat[]][] = [
	['This app', [
		{ id: 'general', name: 'General', icon: 'sliders-horizontal', text: 'The settings people change most.', now: () => `${asks()}, ${(LEVELS[val('defaultThinkingLevel')] ?? '').toLowerCase()} thinking`, common: ['tools.approvalMode', 'defaultThinkingLevel', 'app.theme', 'app.size', 'completion.notify', 'autoResume', 'app.phone', 'app.reset'] },
		{ id: 'appearance', name: 'Appearance', icon: 'palette', text: 'Theme, colour, text and motion in this app.', now: () => `${themeName()}, ${prefs.size} px`, common: ['app.theme', 'app.accent', 'app.size', 'app.density', 'app.width', 'app.motion', 'app.sans', 'app.mono'] },
		{ id: 'chat', name: 'Chat', icon: 'message-square', text: 'What you see of the work, and how you write.', now: () => `${prefs.enterSends ? 'Enter' : 'Ctrl Enter'} sends`, common: ['app.thinking', 'app.tools', 'app.enter', 'app.predict', 'app.segments'] },
		{ id: 'keys', name: 'Shortcuts', icon: 'keyboard', text: 'Press a shortcut to change it.', now: () => (n => (n ? `${n} changed` : 'Standard keys'))(Object.keys(prefs.keys).length), common: ACTIONS.map(a => `key.${a.id}`) },
		{ id: 'updates', name: 'Updates', icon: 'refresh-cw', text: 'New versions of this app.', now: updateSays, common: [] },
		{ id: 'logs', name: 'Logs', icon: 'scroll-text', text: 'What happened here, for when something breaks.', common: [] },
	]],
	['omp', [
		{ id: 'model', name: 'Models', icon: 'brain', text: 'How hard omp thinks, and what it does when a model fails.', now: () => `${LEVELS[val('defaultThinkingLevel')] ?? ''} thinking${on('advisor.enabled') ? ', with advisor' : ''}`, common: ['role.default', 'defaultThinkingLevel', 'role.smol', 'role.slow', 'role.plan', 'role.task', 'advisor.enabled', 'role.advisor', 'personality', 'retry.maxRetries', 'retry.modelFallback', 'retry.waitForUsageReset'] },
		{ id: 'permissions', name: 'Permissions', icon: 'shield-question-mark', text: 'What omp may do without asking you.', now: asks, common: ['tools.approvalMode', 'tools.restrictedFolders', 'secrets.enabled', 'bash.gitGuard', 'app.secrets'] },
		{ id: 'alerts', name: 'Notifications', icon: 'bell', text: 'When omp gets your attention.', now: () => [on('completion.notify') && 'done', on('ask.notify') && 'questions', on('error.notify') && 'errors'].filter(Boolean).join(', ').replace(/^./, c => c.toUpperCase()) || 'All off', common: ['completion.notify', 'ask.notify', 'error.notify', 'pty.notify', 'recap.enabled'] },
		{ id: 'input', name: 'Input', icon: 'pencil', text: 'What happens when you write, speak or press keys.', now: () => (val('interruptMode') === 'wait' ? 'New messages wait' : 'New messages go straight in'), common: ['interruptMode', 'steeringMode', 'magicKeywords.enabled', 'doubleEscapeAction', 'stt.enabled'] },
		{ id: 'tools', name: 'Tools and skills', icon: 'wrench', text: 'What omp can pick up and use.', now: () => ['web_search.enabled', 'browser.enabled', 'computer.enabled'].filter(on).map(k => ({ w: 'web', b: 'browser', c: 'your screen' })[k[0]]).join(', ').replace(/^./, c => c.toUpperCase()) || 'Files only', common: ['web_search.enabled', 'browser.enabled', 'browser.headless', 'computer.enabled', 'generate_image.enabled', 'skills.enabled', 'mcp.enableProjectConfig'] },
		{ id: 'files', name: 'Files and editing', icon: 'file-pen', text: 'How omp reads and changes your code.', now: () => (on('lsp.diagnosticsOnWrite') ? 'Checks for errors after edits' : 'Edits without checking'), common: ['lsp.diagnosticsOnWrite', 'lsp.formatOnWrite', 'edit.blockAutoGenerated', 'edit.mode'] },
		{ id: 'shell', name: 'Commands', icon: 'square-terminal', text: 'How omp runs commands and code.', now: () => (on('bash.enabled') ? 'Can run commands' : 'Cannot run commands'), common: ['bash.enabled', 'bash.gitGuard', 'eval.py', 'eval.js', 'shellMinimizer.enabled'] },
		{ id: 'agents', name: 'Agents and plans', icon: 'bot', text: 'How omp splits up work.', now: () => (val('task.maxRecursionDepth') === 0 ? 'Works alone' : val('task.maxConcurrency') ? `Up to ${val('task.maxConcurrency')} at once` : 'No limit'), common: ['app.agents', 'task.maxConcurrency', 'task.maxRecursionDepth', 'task.eager', 'task.maxEffort', 'plan.defaultOnStartup', 'goal.enabled'] },
		{ id: 'instructions', name: 'Instructions', icon: 'book-open', text: 'What omp is told before you write: your own files and those of a project.', common: ['app.instructions'] },
		{ id: 'context', name: 'Context', icon: 'layers', text: 'How much of a long chat omp keeps in view.', now: () => (on('compaction.enabled') ? 'Shortens long chats by itself' : 'You shorten chats yourself'), common: ['compaction.enabled', 'compaction.thresholdPercent', 'compaction.idleEnabled', 'extendedContext'] },
		{ id: 'memory', name: 'Memory', icon: 'history', text: 'What omp still knows in the next session.', now: () => ({ off: 'Off', local: 'On this computer' })[val('memory.backend') as string] ?? big(String(val('memory.backend') ?? '')), common: ['memory.backend', 'autolearn.enabled'] },
		{ id: 'providers', name: 'Providers', icon: 'globe', text: 'The services omp talks to.', now: () => (n => (n ? `${n} connected` : 'None yet'))(new Set(models()?.map(m => m.provider)).size), common: ['app.usage', 'usage.refreshInterval', 'providers.cacheRetention', 'providers.webKeyless'] },
		{ id: 'terminal', name: 'Terminal look', icon: 'terminal', text: 'How omp looks in a terminal. This app is not affected.', now: () => human(String(val('theme.dark') ?? '')), common: ['theme.dark', 'theme.light', 'statusLine.preset', 'terminal.showImages', 'tui.vimMode'] },
		{ id: 'system', name: 'Starting omp', icon: 'download', text: 'How omp itself starts, updates and stays awake.', now: () => (on('update.auto') ? 'Updates itself' : on('startup.checkUpdate') ? 'Tells you about updates' : 'No update checks'), common: ['autoResume', 'startup.checkUpdate', 'update.auto', 'update.channel', 'power.sleepPrevention', 'git.enabled'] },
		{ id: 'advanced', name: 'Advanced', icon: 'cpu', text: 'Rarely needed. Shown with omp’s own names.', common: [] },
	]],
]
export const CATS = SHELVES.flatMap(s => s[1]).filter(c => (c.id !== 'keys' || isDesktop) && (c.id !== 'updates' || isApp))
export const shelves = SHELVES.map(([name, list]) => [name, list.filter(c => CATS.includes(c))] as const)

const TAB: Record<string, string> = { model: 'model', context: 'context', memory: 'memory', tools: 'tools', files: 'files', shell: 'shell', tasks: 'agents', providers: 'providers', appearance: 'terminal' }
const GROUP: Record<string, string> = { Approvals: 'permissions', Privacy: 'permissions', Notifications: 'alerts', Input: 'input', 'Magic Keywords': 'input', Speech: 'input', Skills: 'tools' }
// omp gives these no category; the first part of the name says where they belong.
const PREFIX: Record<string, string> = {
	model: 'enabledModels modelRoles judgment modelPresets modelPreset modelTags modelProviderOrder cycleOrder retry thinkingBudgets images models', input: 'magicKeywords stt', context: 'compaction branchSummary', memory: 'memories sharpshooter autolearn mnemopi hindsight',
	providers: 'auth disabledProviders providers codexResets claudeResets', files: 'edit find', shell: 'launch async shellPath shellCommandPrefix bashInterceptor shellMinimizer eval', agents: 'task', tools: 'tools extensions disabledExtensions enabledExtensions skills plugins searxng mcp', permissions: 'toolInterceptor', terminal: 'statusLine tui',
}
const BY = new Map(Object.entries(PREFIX).flatMap(([cat, all]) => all.split(' ').map(p => [p, cat])))
/** Settings that matter to one provider only: its name, the provider ids it covers, and the settings. */
const OWNERS: [string, RegExp, RegExp][] = [
	['Anthropic', /^anthropic/, /^(providers\.anthropic\.|claudeResets\.)/], ['OpenAI Codex', /^openai-codex/, /^(codexResets\.|providers\.openai(-codex\.|Websockets|LiveSteering))/], ['OpenAI', /^openai$/, /^providers\.openai(Responses|External)/], ['Google', /^(google|antigravity)/, /^providers\.(gemini|antigravity)/],
	['OpenRouter', /^openrouter$/, /^providers\.openrouter/], ['Fireworks', /^fire/, /^providers\.fireworks/], ['Kimi', /^(kimi|moonshot)/, /^providers\.kimi/], ['Muse Code', /^muse-code$/, /^providers\.muse/], ['Ollama Cloud', /^ollama-cloud$/, /^providers\.ollama/],
]
const owner = (id: string) => OWNERS.find(o => o[2].test(id))
export const ownerOf = (id: string) => owner(id)?.[1]
// omp keeps these with its providers; people look for them under what they do.
const TOPIC: [RegExp, string, string][] = [[/^live\./, 'input', 'Live voice'], [/^(tts|speech)\./, 'input', 'Reading aloud'], [/^(exa|searxng)\.|webSearch|^providers\.fetch$/, 'tools', 'Web search'], [/^images\.urls\./, 'providers', 'Image links']]
const place = (id: string): [string, string] => {
	const m = META[id]
	const topic = TOPIC.find(t => t[0].test(id))
	if (topic) return [topic[1], topic[2]]
	if (owner(id)) return ['providers', owner(id)![0]]
	if (m?.tab === 'interaction') return [GROUP[m.group!] ?? 'system', m.group!]
	if (m?.group === 'Privacy') return ['permissions', 'Privacy']
	if (m?.tab && TAB[m.tab]) return [TAB[m.tab], m.group!]
	const p = id.split('.')[0]
	return [BY.get(p) ?? 'advanced', BY.has(p) ? 'Fine tuning' : ({ gc: 'Cleaning up old files', dev: 'For people who build omp', setupVersion: 'First run' } as Record<string, string>)[p] ?? human(p)]
}

// ---- plain words for the ones people meet first ----

const SAY: Record<string, [string, string]> = {
	'tools.approvalMode': ['Ask before acting', 'Counts for every session, in the terminal too.'], defaultThinkingLevel: ['Thinking level', 'Higher is slower, and better at hard problems.'],
	'completion.notify': ['Notify when done', 'A message when omp finishes or a plan is ready.'], 'ask.notify': ['Notify about questions', 'A message when omp waits for your answer.'], 'error.notify': ['Notify about errors', 'A message when omp stops with an error.'], 'pty.notify': ['Notify when a command needs you', 'A message when a running command waits for you to type.'],
	'recap.enabled': ['Recap when you come back', 'A short summary of where things stand after a pause.'], autoResume: ['Continue the last session', 'Open the newest session of a folder instead of a new one.'],
	'advisor.enabled': ['Advisor', 'A second model reads along and leaves notes.'], personality: ['Personality', 'How omp talks to you.'], 'retry.maxRetries': ['Retries', 'How often omp repeats a request that failed.'], 'retry.modelFallback': ['Switch model on errors', 'Move on to your backup models when one keeps failing.'], 'retry.waitForUsageReset': ['Wait for the usage limit', 'Stay ready until your limit resets, even if that takes hours.'],
	'tools.restrictedFolders': ['Protected folders', 'omp always asks before it touches these.'], 'secrets.enabled': ['Hide secrets', 'Passwords and keys are covered before a model sees them.'], 'bash.gitGuard': ['Protect git history', 'Refuse git commands that throw away or move shared work.'],
	interruptMode: ['Messages while it works', 'When omp reads what you send in the middle of a turn.'], steeringMode: ['Several messages at once', 'How omp takes messages that are waiting.'], 'magicKeywords.enabled': ['Magic words', 'Words like ultrathink change how omp works on that message.'], doubleEscapeAction: ['Escape twice', 'With an empty message box, in the terminal.'], 'stt.enabled': ['Speak instead of type', 'Use your microphone in the terminal.'],
	'web_search.enabled': ['Search the web', 'Look things up online.'], 'browser.enabled': ['Use a browser', 'Open and use web pages.'], 'browser.headless': ['Keep the browser hidden', 'Off: you can watch it work.'], 'computer.enabled': ['Control your screen', 'See your screen, use your mouse and keyboard.'], 'generate_image.enabled': ['Make images', 'Create and edit pictures.'], 'skills.enabled': ['Skills', 'Use the skills you have installed.'], 'mcp.enableProjectConfig': ['Project tool servers', 'Load the MCP servers that a project lists.'],
	'lsp.diagnosticsOnWrite': ['Check for errors after edits', 'omp sees mistakes right away and can fix them.'], 'lsp.formatOnWrite': ['Tidy the layout after edits', 'Uses the formatter of the language.'], 'edit.blockAutoGenerated': ['Leave generated files alone', 'Do not edit files that a tool writes.'], 'edit.mode': ['Editing method', 'The way omp hands over its edits.'],
	'bash.enabled': ['Run commands', 'Let omp use a shell.'], 'eval.py': ['Run Python', 'For quick calculations and scripts.'], 'eval.js': ['Run JavaScript', 'For quick calculations and scripts.'], 'shellMinimizer.enabled': ['Shorten long output', 'Keep the useful lines of noisy commands.'],
	'task.maxConcurrency': ['Agents at once', 'How many may work at the same time.'], 'task.maxRecursionDepth': ['Agents that start agents', 'How many levels deep.'], 'task.eager': ['Hand out work', 'How readily omp uses agents.'], 'task.maxEffort': ['Highest thinking level for agents', 'Agents never think harder than this.'], 'plan.defaultOnStartup': ['Start in plan mode', 'New sessions plan first and wait for your go.'], 'goal.enabled': ['Goal mode', 'Let a session keep working towards a goal.'],
	'compaction.enabled': ['Shorten long chats', 'Old parts become a summary when a chat gets too long.'], 'compaction.thresholdPercent': ['Shorten when this full', 'How much of the model’s room may fill up first.'], 'compaction.idleEnabled': ['Also while you are away', 'Shorten during a pause, so you do not wait for it.'], extendedContext: ['Larger context window', 'More room where a model has it. May cost more.'],
	'memory.backend': ['Remember between sessions', 'Where omp keeps what it learned.'], 'autolearn.enabled': ['Learn from finished work', 'An experiment: omp writes down lessons and skills.'], 'providers.cacheRetention': ['Prompt cache', 'How long providers keep your conversation ready.'], 'usage.refreshInterval': ['Check usage limits', 'How often omp asks your providers.'], disabledProviders: ['Switched-off providers', 'omp never uses these.'],
	'theme.dark': ['Dark theme', 'In terminals with a dark background.'], 'theme.light': ['Light theme', 'In terminals with a light background.'], 'statusLine.preset': ['Status line', 'What the line at the bottom shows.'], 'terminal.showImages': ['Show images', 'Inside the terminal, where it can.'], 'tui.vimMode': ['Vim keys', 'Edit messages the way Vim does.'],
	'startup.checkUpdate': ['Check for updates', 'Look for a new omp when it starts.'], 'update.auto': ['Install updates', 'In the background. The next start uses the new version.'], 'update.channel': ['Kind of updates', 'Canary gets new things first, and new bugs.'], 'power.sleepPrevention': ['Keep the computer awake', 'Only while omp is working.'], 'git.enabled': ['Show git', 'Branch, changes and pull requests in the terminal.'],
}
type Opt = [unknown, string, (string | null)?]
const OWN: Record<string, Opt[]> = {
	'tools.approvalMode': [['always-ask', 'Every change', 'Reading is free. Edits and commands wait for you.'], ['always-ask-cached', 'Once, then remember', 'Also asks before reading. Your answer can count for a file or folder.'], ['write', 'Only commands', 'Edits in your project go through.'], ['yolo', 'Never', 'Nothing waits for you. Your own rules still count.']],
	defaultThinkingLevel: ['auto', 'minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'persistent'].map(l => [l, LEVELS[l]]),
	'secrets.enabled': [['auto', 'Pasted ones'], ['on', 'All it finds'], ['off', 'Off']],
	interruptMode: [['immediate', 'Right away'], ['wait', 'After the step']], steeringMode: [['one-at-a-time', 'One by one'], ['all', 'All together']],
	'retry.maxRetries': [1, 2, 3, 5, 10].map(n => [n, n === 1 ? 'Once' : `${n} times`]),
	'task.maxConcurrency': [1, 2, 4, 8, 16, 32, 64].map((n): Opt => [n, String(n)]).concat([[0, 'No limit']]),
	'task.maxRecursionDepth': [[0, 'No agents at all'], [1, 'No'], [2, 'One level'], [3, 'Two levels'], [-1, 'No limit']],
	'compaction.thresholdPercent': [[-1, 'Automatic'], ...[50, 60, 70, 80, 90, 95].map((n): Opt => [n, `${n}%`])],
	'memory.backend': [['off', 'Off', 'Every session starts fresh.'], ['local', 'Short summaries', 'Kept on this computer.'], ['mnemopi', 'Mnemopi', 'A searchable memory on this computer.'], ['hindsight', 'Hindsight', 'An online memory service.'], ['sharpshooter', 'Sharpshooter', 'A model picks what matters.']],
}
/** An empty answer means there is no list to choose from. */
export const options = (id: string): Opt[] => (/^theme\.(dark|light)$/.test(id) ? allThemes().filter(t => t.name !== GREY).map((t): Opt => [t.name, human(t.name)]) : undefined) ?? OWN[id] ?? (META[id]?.options ?? []).map(o => [state.settings?.[id]?.type === 'number' ? (o[0] === 'default' ? -1 : +o[0]) : o[0], big(o[1]), o[2]])
/** Short lists lie open; the others say what the chosen one means. */
export const brief = (id: string) => options(id).length < 4 && options(id).map(o => o[1]).join('').length < 27
export const chosen = (id: string) => options(id).find(o => o[0] === val(id))?.[1] ?? (val(id) === undefined || val(id) === '' ? 'Not set' : String(val(id)))

// ---- controls ----

/** A round of stops: for things that go from little to much. */
export const Steps = (p: { label: string; list: Opt[]; value: unknown; live?: boolean; onChange: (v: unknown) => void }) => {
	// omp is asked to save once, when you let go.
	const [held, setHeld] = createSignal<number>()
	const at = () => held() ?? Math.max(0, p.list.findIndex(o => o[0] === p.value))
	const give = (i: number) => p.onChange(p.list[i][0])
	return (
		<label class="sx-steps">
			<b>{p.list[at()][1]}</b>
			<span><For each={p.list}>{(_, i) => <i classList={{ on: i() <= at(), here: i() === at() }} />}</For>
				<input type="range" aria-label={p.label} aria-valuetext={p.list[at()][1]} min={0} max={p.list.length - 1} value={at()} onInput={e => (p.live ? give : setHeld)(+e.currentTarget.value)} onChange={e => (setHeld(), p.live || give(+e.currentTarget.value))} /></span>
		</label>
	)
}
const Drop = (p: { label: string; list: Opt[]; value: unknown; shown: string; onChange: (v: unknown) => void }) => (
	<Menu class="sx-drop" label={p.label} choices={() => p.list.map(o => ({ label: o[1], hint: undefined, checked: o[0] === p.value, run: () => p.onChange(o[0]) }))}><span>{p.shown}</span><Icon name="chevron-down" size={14} /></Menu>
)
const STEPS = ['defaultThinkingLevel', 'task.maxEffort']
function OmpControl(p: { id: string; name: string }) {
	const s = () => state.settings![p.id]
	const list = createMemo(() => options(p.id))
	const text = () => (s().value === undefined || s().value === null ? '' : String(s().value))
	const commit = (e: { currentTarget: HTMLInputElement }) => {
		const v = e.currentTarget.value.trim()
		if (s().type !== 'number') return put(p.id, v)
		if (v && Number.isFinite(+v)) return put(p.id, +v)
		e.currentTarget.value = text()
		toast('Enter a number')
	}
	if (s().type === 'boolean') return <Switch label={p.name} on={!!s().value} onChange={v => put(p.id, v)} />
	if (list().length === 2 && list().every(o => o[0] === 'on' || o[0] === 'off')) return <Switch label={p.name} on={s().value === 'on'} onChange={v => put(p.id, v ? 'on' : 'off')} />
	if (STEPS.includes(p.id)) return <Steps label={p.name} list={list()} value={s().value} onChange={v => put(p.id, v)} />
	if (list().length && s().type !== 'array') return brief(p.id)
		? <Choice label={p.name} value={s().value} options={list().map(o => [o[0], o[1]] as [any, string])} onChange={v => put(p.id, v)} />
		: <Drop label={p.name} list={list()} value={s().value} shown={chosen(p.id)} onChange={v => put(p.id, v)} />
	return <input class="sx-text" classList={{ number: s().type === 'number' }} type={s().redacted || META[p.id]?.secret ? 'password' : 'text'} inputmode={s().type === 'number' ? 'decimal' : undefined} aria-label={p.name} placeholder={s().redacted ? 'Saved, not shown' : 'Not set'} value={s().redacted ? '' : text()} onChange={commit} autocomplete="off" spellcheck={false} />
}
/** A plain list of words is edited one per line; anything deeper as JSON. */
function ListEditor(p: { id: string; name: string }) {
	const v = () => val(p.id)
	const flat = () => state.settings![p.id].type === 'array' && (v() ?? []).every((x: unknown) => typeof x === 'string')
	const text = () => (flat() ? (v() ?? []).join('\n') : JSON.stringify(v() ?? {}, null, 2))
	const save = (t: string) => {
		if (flat()) return put(p.id, t.split('\n').map(x => x.trim()).filter(Boolean))
		try {
			put(p.id, JSON.parse(t))
		} catch {
			toast(`${p.name}: this is not valid JSON, so it was not saved`)
		}
	}
	return <label class="sx-list"><textarea rows={Math.min(Math.max(text().split('\n').length + 1, 3), 12)} aria-label={p.name} value={text()} onChange={e => save(e.currentTarget.value)} spellcheck={false} /><small>{flat() ? 'One per line.' : 'JSON.'}</small></label>
}

// ---- the app's own ----

const ACCENTS = ['', '#e8a33d', '#e5674f', '#d9659b', '#9d7bea', '#5b8def', '#3aa7b8', '#49a86b']
const FACES = [GREY, 'omp', 'dark-tokyo-night', 'dark-catppuccin', 'dark-gruvbox', 'dark-nord', 'light-solarized', 'alabaster']
export const SEGMENTS: [string, string][] = [['model', 'Model'], ['thinking', 'Thinking level'], ['path', 'Folder'], ['git', 'Git branch'], ['context', 'Context used'], ['cost', 'Cost'], ['speed', 'Speed']]
function Segments() {
	const ordered = () => [...prefs.segments.map(id => SEGMENTS.find(s => s[0] === id)!), ...SEGMENTS.filter(s => !prefs.segments.includes(s[0]))].filter(Boolean)
	const move = (id: string, by: number) => {
		const list = [...prefs.segments]
		const i = list.indexOf(id)
		if (i + by < 0 || i + by >= list.length) return
		;[list[i], list[i + by]] = [list[i + by], list[i]]
		setPref('segments', list)
	}
	return (
		<ul class="sx-order"><For each={ordered()}>{([id, name]) => (
			<li>
				<Switch label={name} on={prefs.segments.includes(id)} onChange={v => setPref('segments', v ? [...prefs.segments, id] : prefs.segments.filter(x => x !== id))} /><span>{name}</span>
				<Show when={prefs.segments.includes(id)}><IconButton icon="arrow-up" size={14} label={`Move ${name} up`} onClick={() => move(id, -1)} /><IconButton icon="arrow-down" size={14} label={`Move ${name} down`} onClick={() => move(id, 1)} /></Show>
			</li>
		)}</For></ul>
	)
}

// ---- models, agents and secrets: settings omp keeps as lists ----

const ROLE_SAY: Record<string, [string, string]> = {
	default: ['Main model', 'New sessions start with this one.'], smol: ['Quick jobs', 'Titles, summaries and small steps. A cheap, fast one fits.'], slow: ['Hard problems', 'When omp wants a second, deeper look.'], plan: ['Planning', 'Used in plan mode.'],
	task: ['Agents', 'For the agents omp sends out.'], advisor: ['Advisor’s model', 'Reads along when the advisor is on.'], vision: ['Looking at images', 'When your main model cannot see them.'], commit: ['Commit messages', 'Writes them for you.'],
}
const setRole = (key: string, role: string, to: string) => put(key, Object.fromEntries(Object.entries({ ...val(key), [role]: to }).filter(e => e[1])))
function ModelButton(p: { label: string; value?: string; none: string; onChange: (selector: string) => void }) {
	const [open, setOpen] = createSignal(false)
	const known = () => models()?.find(m => m.selector === p.value || m.selector === p.value?.replace(/:\w+$/, ''))
	const choices = (q: string) => [...(q ? [] : [undefined]), ...rank(models() ?? [], q.trim(), m => `${m.name} ${m.selector}`)]
	return (
		<>
			<button type="button" class="sx-drop" aria-label={p.label} aria-haspopup="dialog" onClick={() => setOpen(true)}><span>{p.value ? (known()?.name ?? p.value) : p.none}</span><Icon name="chevron-down" size={14} /></button>
			<Show when={open()}>
				<Picker<Listed | undefined> label={p.label} placeholder="Search models" items={choices} initial={Math.max(0, (models() ?? []).findIndex(m => m === known()) + 1)} onClose={() => setOpen(false)} onPick={m => (setOpen(false), p.onChange(m?.selector ?? ''))}
					row={m => <><b>{m?.name ?? p.none}</b><span class="grow" /><small>{m && twins(models() ?? []).has(`${m.provider} ${m.name}`) ? m.selector : m?.provider}</small><Show when={(m?.selector ?? '') === (known()?.selector ?? '')}><Icon name="check" size={14} /></Show></>} />
			</Show>
		</>
	)
}
const CREW: [string, string][] = [['task', 'Does any job it is given'], ['scout', 'Finds its way round a project fast'], ['sonic', 'Small changes, quickly'], ['reviewer', 'Reviews changes'], ['security-reviewer', 'Looks for security holes']]
function Crew() {
	const [own] = createResource(() => ask('ls', { path: `${state.home}${state.sep}.omp${state.sep}agent${state.sep}agents` }).then(r => r.entries.map((e: any) => e.name).filter((n: string) => n.endsWith('.md')).map((n: string) => [n.slice(0, -3), 'Your own'] as [string, string]), () => []))
	const everyone = () => [...CREW, ...(own() ?? []).filter((o: [string, string]) => !CREW.some(c => c[0] === o[0]))] as [string, string][]
	return (
		<ul class="sx-crew"><For each={everyone()}>{([id, text]) => (
			<li classList={{ off: list('task.disabledAgents').includes(id) }}>
				<Switch label={`Use ${id}`} on={!list('task.disabledAgents').includes(id)} onChange={v => put('task.disabledAgents', v ? list('task.disabledAgents').filter(x => x !== id) : [...list('task.disabledAgents'), id])} />
				<span><b>{big(human(id).toLowerCase())}</b><small>{text}</small></span>
				<ModelButton label={`Model for ${id}`} value={val('task.agentModelOverrides')?.[id]} none="Its own choice" onChange={m => setRole('task.agentModelOverrides', id, m)} />
			</li>
		)}</For></ul>
	)
}
function Secrets() {
	const [saved, { refetch }] = createResource(() => ask<{ name: string; at: string }[]>('secrets').catch(() => []))
	const [leaving, setLeaving] = createSignal('')
	const add = async (e: SubmitEvent) => {
		e.preventDefault()
		const form = e.currentTarget as HTMLFormElement
		const { name, value } = Object.fromEntries(new FormData(form)) as Record<string, string>
		await act(ask('secret-add', { name: name.trim(), value }).then(() => (form.reset(), refetch(), toast('Saved. omp can now use it by its name.', 'info'))))
	}
	return (
		<div class="sx-secrets">
			<ul><For each={saved.latest} fallback={<li><small>{saved.loading ? 'Asking omp…' : 'None saved.'}</small></li>}>{s => <li><Icon name="key-round" size={15} /><code><Long text={`@s:${s.name}`} /></code><small>{ago(Date.parse(s.at))}</small><Show when={leaving() === s.name} fallback={<IconButton icon="x" size={14} label={`Delete ${s.name}`} onClick={() => setLeaving(s.name)} />}><button type="button" class="link danger" autofocus onClick={() => act(ask('secret-remove', { name: s.name }).then(() => (setLeaving(''), refetch())))}>Delete for good</button><button type="button" class="link" onClick={() => setLeaving('')}>Keep</button></Show></li>}</For></ul>
			<form onSubmit={add}><input class="sx-text" name="name" type="text" required placeholder="Name" aria-label="Name of the secret" pattern="[A-Za-z0-9_][A-Za-z0-9_\-]*" title="Letters, digits, _ and -" autocomplete="off" spellcheck={false} /><input class="sx-text" name="value" type="password" required placeholder="Secret" aria-label="The secret itself" autocomplete="off" /><button class="button">Save</button></form>
		</div>
	)
}
const [recording, setRecording] = createSignal('')
function KeyButton(p: { id: string }) {
	const listen = (e: KeyboardEvent) => {
		if (recording() !== p.id) return
		e.preventDefault()
		e.stopImmediatePropagation()
		if (/^(Control|Shift|Alt|Meta)$/.test(e.key)) return
		if (e.key !== 'Escape') {
			if (!e.ctrlKey && !e.altKey && !e.metaKey && !/^F\d+$/.test(e.key)) return void toast('Use Ctrl, Alt or a function key', 'warning')
			rebind(p.id, describe(e))
		}
		setRecording('')
	}
	addEventListener('keydown', listen, true)
	onCleanup(() => removeEventListener('keydown', listen, true))
	return <button type="button" class="sx-key" classList={{ recording: recording() === p.id }} onClick={() => setRecording(p.id)}>{recording() === p.id ? 'Press keys…' : <For each={shortcutText(p.id).split(' ')}>{k => <kbd>{k || 'None'}</kbd>}</For>}</button>
}
const own = (id: string, key: keyof typeof prefs, cat: string, name: string, text: string, view: () => JSX.Element, below?: () => JSX.Element): Entry =>
	({ id: `app.${id}`, name, text, cat, group: 'This app', view, below, mine: () => JSON.stringify(prefs[key]) !== JSON.stringify(defaults[key]), reset: () => setPref(key, structuredClone(defaults[key])) })
const plain = (id: string, cat: string, name: string, text: string, view: () => JSX.Element, below?: () => JSX.Element): Entry => ({ id: `app.${id}`, name, text, cat, group: 'This app', view, below, mine: () => false, reset: () => {} })
const font = (key: 'sans' | 'mono', label: string, usual: string) => () => <input class="sx-text" type="text" placeholder={usual} aria-label={label} value={prefs[key]} onChange={e => setPref(key, e.currentTarget.value.replace(/["';{}]/g, ''))} />
const APP: Entry[] = [
	own('theme', 'theme', 'appearance', 'Theme', 'Colours of the whole app.', () => <button type="button" class="sx-drop" onClick={() => setOverlay('themes')}><span>All {allThemes().length + 1}</span><Icon name="chevron-right" size={14} /></button>, () => <div class="sx-faces"><Faces names={FACES.filter(n => n === 'omp' || allThemes().some(t => t.name === n))} /></div>),
	own('accent', 'accent', 'appearance', 'Accent colour', 'The first one belongs to the theme.', () => (
		<div class="accents" role="radiogroup" aria-label="Accent colour">
			<For each={ACCENTS}>{c => <button type="button" role="radio" aria-checked={prefs.accent === c} aria-label={c || "Theme's own"} title={c || "Theme's own"} style={{ '--c': c || 'var(--fg)' }} classList={{ none: !c }} onClick={() => setPref('accent', c)} />}</For>
			<label title="Any colour"><input type="color" aria-label="Any colour" value={prefs.accent || '#888888'} onInput={e => setPref('accent', e.currentTarget.value)} /></label>
		</div>
	)),
	own('size', 'size', 'appearance', 'Text size', 'Everything grows with it.', () => <Steps live label="Text size" list={[11, 12, 13, 14, 15, 16, 17, 18, 19, 20].map(n => [n, `${n} px`])} value={prefs.size} onChange={v => setPref('size', v as number)} />),
	own('density', 'density', 'appearance', 'Spacing', 'Space between things.', () => <Choice label="Spacing" value={prefs.density} options={[['compact', 'Tight'], ['comfortable', 'Normal'], ['roomy', 'Airy']]} onChange={v => setPref('density', v)} />),
	own('width', 'width', 'appearance', 'Chat width', 'How wide a conversation may get.', () => <Drop label="Chat width" list={[['narrow', 'Narrow'], ['medium', 'Medium'], ['wide', 'Wide'], ['full', 'Full']]} value={prefs.width} shown={big(prefs.width)} onChange={v => setPref('width', v as any)} />),
	own('motion', 'motion', 'appearance', 'Motion', 'Animations in the app.', () => <Choice label="Motion" value={prefs.motion} options={[['full', 'On'], ['auto', 'Like the system'], ['none', 'Off']]} onChange={v => setPref('motion', v)} />),
	own('sans', 'sans', 'appearance', 'Reading font', 'Any font on this device.', font('sans', 'Reading font', 'Instrument Sans')),
	own('mono', 'mono', 'appearance', 'Code font', 'Any font on this device.', font('mono', 'Code font', 'JetBrains Mono')),
	own('thinking', 'thinking', 'chat', 'Show thinking', 'omp’s thoughts above its answers.', () => <Choice label="Show thinking" value={prefs.thinking} options={[['open', 'Always'], ['live', 'While it thinks'], ['closed', 'No']]} onChange={v => setPref('thinking', v)} />),
	own('tools', 'tools', 'chat', 'Show steps', 'How omp’s work stands under its words.', () => <Choice label="Show steps" value={prefs.tools === 'open' ? 'open' : 'preview'} options={[['preview', 'In one line'], ['open', 'One by one']]} onChange={v => setPref('tools', v)} />),
	own('enter', 'enterSends', 'chat', 'Enter sends the message', 'Off: Enter starts a new line and Ctrl Enter sends.', () => <Switch label="Enter sends the message" on={prefs.enterSends} onChange={v => setPref('enterSends', v)} />),
	own('predict', 'predict', 'chat', 'Suggest the next words', 'Press Tab to accept.', () => <Switch label="Suggest the next words" on={prefs.predict} onChange={v => setPref('predict', v)} />),
	own('usage', 'usage', 'providers', 'Usage bar', 'How much of your plan is used, shown on the message box.', () => <Choice label="Usage bar" value={prefs.usage} options={[['first', 'Tightest limit'], ['all', 'All limits'], ['off', 'Off']]} onChange={v => setPref('usage', v)} />),
	own('segments', 'segments', 'chat', 'In the message box', 'What the box shows, and in which order.', () => null, () => <Segments />),
	plain('phone', 'general', isDesktop ? 'Your phone' : 'Your computers', isDesktop ? 'See the same sessions on your phone.' : 'Switch to another one, add one, or disconnect.', () => isDesktop ? <button type="button" class="button" onClick={() => setOverlay('phone')}>Connect a phone</button> : <button type="button" class="button" onClick={() => setOverlay('hosts')}>Computers</button>),
	plain('reset', 'general', 'Reset this app', 'Look, chat and shortcuts go back to how they came. omp’s settings stay.', () => <button type="button" class="button" onClick={() => (resetPrefs(), toast('The app is back to how it came', 'info'))}>Reset</button>),
	...ROLES.filter(r => r[0]).map(([role, name]): Entry => ({
		id: `role.${role}`, name: ROLE_SAY[role]?.[0] ?? name, text: ROLE_SAY[role]?.[1] ?? '', cat: 'model', group: 'Models for other jobs',
		view: () => <ModelButton label={ROLE_SAY[role]?.[0] ?? name} value={val('modelRoles')?.[role]} none={role === 'default' ? 'omp decides' : 'Same as main'} onChange={m => setRole('modelRoles', role, m)} />,
		mine: () => !!val('modelRoles')?.[role], reset: () => setRole('modelRoles', role, ''),
	})),
	plain('agents', 'agents', 'Your agents', 'Switch one off, or give it a model of its own.', () => null, () => <Crew />),
	plain('instructions', 'instructions', 'Files with instructions', 'AGENTS.md, APPEND_SYSTEM.md, RULES.md and others.', () => <button type="button" class="button" onClick={() => setPlace('instructions')}>Open</button>),
	plain('secrets', 'permissions', 'Saved secrets', 'omp can use them by name, and never sees more than the name.', () => null, () => <Secrets />),
	...ACTIONS.map((a): Entry => ({ id: `key.${a.id}`, name: a.label, text: '', cat: 'keys', group: 'Shortcuts', view: () => <KeyButton id={a.id} />, mine: () => prefs.keys[a.id] !== undefined && prefs.keys[a.id] !== (a.key ?? ''), reset: () => rebind(a.id, a.key ?? '') })),
]

const fromOmp = (id: string): Entry => {
	const [cat, group] = place(id)
	const s = state.settings![id]
	const name = SAY[id]?.[0] ?? META[id]?.label ?? human(id)
	const deep = /^(array|record)$/.test(s.type)
	const [open, setOpen] = createSignal(false)
	return {
		id, name, cat, group, text: SAY[id]?.[1] ?? (s.description ?? '').replaceAll('`', '').split(/(?<=\.) /)[0],
		view: () => deep ? <button type="button" class="sx-drop" aria-expanded={open()} onClick={() => setOpen(!open())}><span>{(n => (n ? `${n} item${n > 1 ? 's' : ''}` : 'Empty'))(Object.keys(val(id) ?? {}).length)}</span><Icon name="chevron-down" size={14} /></button> : <OmpControl id={id} name={name} />,
		below: () => <Show when={deep && open()}><ListEditor id={id} name={name} /></Show>,
		mine: () => !!state.settings?.[id]?.mine, reset: () => act(ask('reset', { key: id }).then(() => ask('settings')).then(all => set('settings', id, reconcile(all[id])))),
	}
}
const made = createRoot(() => createMemo(() => new Map([...APP.filter(e => e.cat !== 'keys' || isDesktop), ...Object.keys(state.settings ?? {}).map(fromOmp)].map(e => [e.id, e] as const))))
export const all = () => [...made().values()]
export const entry = (id: string) => made().get(id)
export const common = (c: Cat) => c.common.map(entry).filter(e => !!e)
/** What is left of a category, by group. */
export const rest = (c: Cat) => {
	const by = new Map<string, Entry[]>()
	for (const e of all()) if (e.cat === c.id && !c.common.includes(e.id)) by.set(e.group, [...(by.get(e.group) ?? []), e])
	return [...by].sort((a, b) => +(a[0] === 'Fine tuning') - +(b[0] === 'Fine tuning'))
}
export const count = (c: Cat) => new Set([...c.common, ...all().filter(e => e.cat === c.id).map(e => e.id)]).size
export const mine = () => all().filter(e => e.mine())
// Words people type that the names do not hold.
const ALSO: Record<string, string> = { 'app.theme': 'dark mode light mode colors night', 'app.accent': 'color blue', 'app.size': 'font zoom bigger smaller', 'app.density': 'compact', 'app.motion': 'animation effects', 'app.phone': 'mobile android pair qr', 'role.default': 'default model', 'app.agents': 'subagents', 'app.instructions': 'system prompt markdown md append rules claude personality watchdog', 'app.secrets': 'password key token', 'tools.approvalMode': 'approval permission confirm allow yolo', 'completion.notify': 'notification alert sound', defaultThinkingLevel: 'effort reasoning', 'compaction.enabled': 'compact context', 'retry.maxRetries': 'try again', 'memory.backend': 'memory' }
export const alsoCalled = (id: string) => ALSO[id]
const often = new Set(SHELVES.flatMap(s => s[1].flatMap(c => c.common)))
/** Every word must be there. The name counts most, then the ones people change often. */
export const find = (q: string) => {
	const words = q.toLowerCase().split(/\s+/).filter(Boolean)
	const hits = all().flatMap(e => {
		const [name, more] = [e.name.toLowerCase(), `${ALSO[e.id] ?? ''} ${e.id} ${META[e.id]?.label ?? ''} ${CATS.find(c => c.id === e.cat)?.name} ${e.text} ${state.settings?.[e.id]?.description ?? ''}`.toLowerCase()]
		if (!words.every(w => name.includes(w) || more.includes(w))) return []
		const starts = (t: string, w: string) => ` ${t}`.includes(` ${w}`)
		return [[words.reduce((n, w) => n + (starts(name, w) ? 6 : name.includes(w) ? 2 : starts(ALSO[e.id] ?? '', w) ? 6 : 0), 0) + (often.has(e.id) ? 5 : 0) - name.length / 100, e] as const]
	})
	return hits.length ? hits.sort((a, b) => b[0] - a[0]).map(h => h[1]) : rank(all(), q, e => `${e.name} ${e.id}`)
}
