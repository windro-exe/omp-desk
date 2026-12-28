// What a session starts with.
import { createMemo, createSignal, For, Show } from 'solid-js'
import { added } from './addons'
import { asText, type Extra } from './Attach'
import { Logo, logoOf } from './dots'
import { openTyped } from './Commands'
import { settle } from './marks'
import { twins, type Listed } from './Models'
import { prefs, setPref, type Prefs } from './prefs'
import { act, agents, ask, command, newSession, prompt, quietly, recentFolders, setEditorText, setView, state, toast, toggleVibe, useAgent, type Image } from './store'
import { compact, Icon, rank } from './ui'
import { opens } from './views'

/** The ways of working exclude each other in omp, so one is chosen. `ask` is the headline. */
export type Mode = { id: string; name: string; say: string; ask: string }
export const MODES: Mode[] = [
	{ id: 'build', name: 'Build', say: 'omp gets going right away and edits as it goes.', ask: 'what should we build?' },
	{ id: 'plan', name: 'Plan', say: 'omp writes a plan first and waits for your yes.', ask: 'what should we plan?' },
	{ id: 'vibe', name: 'Vibe', say: 'You give directions. omp hands the work to its own workers.', ask: 'where to next?' },
	{ id: 'precise', name: 'Precise', say: 'omp checks its own work for cut corners after each answer.', ask: 'what must be right?' },
	{ id: 'goal', name: 'Goal', say: 'omp keeps going until what you describe is true.', ask: 'what should be true?' },
]
/** These go with any way of working, and with each other. */
type Side = { id: string; name: string; say: string; not?: string; on: (id: string) => Promise<unknown> }
const OWN: Side[] = [
	{ id: 'advisor', name: 'Advisor', say: 'A second model reads along and passes notes to the first.', on: id => quietly(id, '/advisor on') },
	{ id: 'loop', name: 'Loop', say: 'Your message is sent again after each reply, five times.', on: id => quietly(id, '/loop 5') },
	{ id: 'fast', name: 'Fast', say: 'Quicker replies at a higher price, if the model offers it.', not: 'slow', on: id => command(id, 'set_fast_mode', { enabled: true }) },
	{ id: 'slow', name: 'Slow', say: 'Cheaper and takes its time, if the model offers it.', not: 'fast', on: id => command(id, 'set_slow_mode', { enabled: true }) },
	{ id: 'computer', name: 'Computer', say: 'omp sees the screen and uses the mouse and keyboard.', on: id => quietly(id, '/computer') },
]
/** The app's own, then those of plugins. */
export const SWITCHES = (): Side[] => [...OWN, ...added().switches.map(s => ({ id: s.id, name: s.name, say: s.say || `From ${s.from}.`, on: (id: string) => quietly(id, s.on) }))]
export const [mode, setMode] = createSignal(MODES[0])
export const [switches, setSwitches] = createSignal<string[]>([])
export const flick = (s: Side) => setSwitches(l => (l.includes(s.id) ? l.filter(x => x !== s.id) : [...l.filter(x => x !== s.not), s.id]))
export const [cwd, setCwd] = createSignal('')
export const [text, setText] = [() => prefs.drafts[''] ?? '', (t: string) => setPref('drafts', { '': t || undefined } as Prefs['drafts'])]
export const [images, setImages] = createSignal<Image[]>([])
export const [extras, setExtras] = createSignal<Extra[]>([])
export const [models, setModels] = createSignal<Listed[]>([])
/** Empty until chosen here: then omp starts with its own default. */
const [picked, setPicked] = createSignal('')
export const [level, setLevel] = createSignal('')
const usual = () => String(state.settings?.modelRoles?.value?.default ?? '')
export const model = () => models().find(m => m.selector === picked()) ?? models().find(m => m.selector === usual() || usual().startsWith(`${m.selector}:`))
export const levels = () => { const l = (model()?.thinking ?? []).filter(x => x !== 'auto' && x !== 'off'); return l.length ? ['auto', 'off', ...l] : model() ? [] : ['auto', 'off', 'low', 'medium', 'high', 'xhigh'] }
/** The level this model can do that comes nearest to the wanted one. */
export const effort = () => { const want = level() || String(state.settings?.defaultThinkingLevel?.value ?? 'high'); return levels().includes(want) ? want : levels().at(-1) ?? 'off' }
export const where = () => cwd() || recentFolders()[0] || state.home
/** Empty for omp itself. */
export const [agent, setAgent] = createSignal('')
/** An agent's model and effort show here and can still be changed; those of the agent before go with it. */
export const pickAgent = (name: string) => {
	const [old, now] = [agent(), name].map(n => agents().find(a => a.name === n))
	if (now?.model || picked() === (old?.model ?? '')) setPicked(now?.model ?? '')
	if (now?.effort || level() === (old?.effort ?? '')) setLevel(now?.effort ?? '')
	setAgent(name)
}
export const pickModel = (m: Listed) => setPicked(m.selector)
export const fetchModels = async () => models().length || setModels(((await ask('models')) as (Listed & { kind?: string })[]).filter(m => m.kind === 'chat'))

export const ready = () => state.link === 'open' && (!!text().trim() || (mode().id !== 'goal' && extras().length > 0))
export function start(carry: () => void) {
	if (!ready()) return
	const [said, i] = settle(text().trim(), images())
	const [x, m, how, to, extra] = [extras(), picked() && model(), mode().id, level() && effort(), SWITCHES().filter(s => switches().includes(s.id))]
	const who = agent()
	const up = newSession(where())
	const id = state.current
	carry()
	setText(''), setImages([]), setExtras([]), setSwitches([]), setMode(MODES[0]), pickAgent('')
	act((async () => {
		try {
			await up
			// First, so that a model or an effort chosen here goes before the agent's.
			if (who) await useAgent(id, who)
			if (m) await command(id, 'set_model', { provider: m.provider, modelId: m.id })
			if (to) await command(id, 'set_thinking_level', { level: to })
			if (how === 'vibe') await toggleVibe(id)
			else if (how === 'plan') await quietly(id, '/plan on')
			else if (how === 'precise') await quietly(id, '/precise')
			// A switch the model does not offer is no reason to hold the message back.
			for (const s of extra) await s.on(id).catch(e => toast(`${s.name}: ${e.message}`))
			if (how !== 'goal' && !x.length && !i.length && opens(said)) return void openTyped(state.views[id], said)
			await prompt(id, [how === 'goal' ? `/goal ${said}` : said, x.map(asText).join(' ')].filter(Boolean).join(how === 'goal' ? ' ' : '\n\n'), i)
		} catch (e) {
			// Nothing typed is ever lost to a failed start.
			if (state.views[id]) (setEditorText({ view: id, text: said }), setView(id, 'images', i), setView(id, 'extras', x))
			throw e
		}
	})())
}

export function ModelList(p: { done: () => void }) {
	const [q, setQ] = createSignal('')
	const makers = createMemo(() => [...Map.groupBy(models(), m => m.provider).keys()].sort((a, b) => +!!logoOf(b) - +!!logoOf(a)))
	const [chosen, setMaker] = createSignal('')
	const maker = () => chosen() || model()?.provider || makers()[0]
	const same = createMemo(() => twins(models()))
	const shown = () => (q().trim() ? rank(models(), q().trim(), m => `${m.name} ${m.selector}`).slice(0, 40) : models().filter(m => m.provider === maker()))
	return (
		<div class="st-models">
			<div class="st-makers" ref={el => (el.addEventListener('wheel', e => { if (!e.deltaX) (e.preventDefault(), el.scrollBy({ left: e.deltaY })) }, { passive: false }), queueMicrotask(() => el.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest', inline: 'center' })))}>
				<For each={makers()}>{id => <button type="button" aria-pressed={!q() && id === maker()} onClick={() => (setQ(''), setMaker(id))}><Logo id={id} size={26} /><span>{id}</span></button>}</For>
			</div>
			<label class="find"><Icon name="search" size={15} /><input type="text" aria-label="Search models" placeholder={`Search ${models().length} models`} value={q()} onInput={e => setQ(e.currentTarget.value)} /></label>
			<ul>
				<For each={shown()} fallback={<li class="st-none">{q().trim() ? `No model matches “${q()}”.` : models().length ? 'No models here.' : 'No models yet.'}</li>}>{m => (
					<li><button type="button" aria-pressed={m === model()} onClick={() => (pickModel(m), p.done())}>
						<b>{m.name}</b><Show when={same().has(`${m.provider} ${m.name}`)}><small class="id">{m.id}</small></Show><Show when={q()}><small>{m.provider}</small></Show><span class="spacer" />
						<small>{m.contextWindow ? `${compact(m.contextWindow).replace('.0', '')} memory` : ''}</small>
						<Show when={m === model()}><Icon name="check" size={15} /></Show>
					</button></li>
				)}</For>
			</ul>
		</div>
	)
}
