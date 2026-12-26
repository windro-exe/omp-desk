// Choosing a model: a rail of providers, their models, and a print of dots that shows what the one you look at is like.
import { createEffect, createMemo, createResource, createSignal, For, on, onMount, Show } from 'solid-js'
import { Logo } from './dots'
import { springy } from './motion'
import { setBoxTab, setOverlay } from './panel'
import { LEVELS } from './parts'
import { prefs } from './prefs'
import { act, command, ensure, quietly, rpc, set, state, toast, wide, type View } from './store'
import { compact, Icon, Long, Menu, rank } from './ui'
import { beat, world } from './world'

type Model = { provider: string; id: string; name: string; thinking?: string[]; current?: boolean; overContext?: boolean; roles?: { label: string; auto: boolean }[]; room: number; price?: { input: number; output: number }; sees: boolean; used: number }
export const ROLES: [string, string][] = [['', 'This session'], ['default', 'Default'], ['smol', 'Fast work'], ['slow', 'Deep thinking'], ['plan', 'Planning'], ['task', 'Subagents'], ['advisor', 'Advisor'], ['vision', 'Images'], ['commit', 'Commits']]
const key = (m: { provider: string; id: string }) => `${m.provider}/${m.id}`

/** Gives a job its model. The session itself stays on the one it has. */
export async function giveRole(id: string, role: string, m: Model) {
	await quietly(id, `/desk-role ${role} ${key(m)}`)
	if (state.settings?.modelRoles) set('settings', 'modelRoles', (s: any) => ({ ...s, value: { ...s.value, [role]: key(m) }, mine: true }))
	toast(`${m.name} is now the ${ROLES.find(r => r[0] === role)![1].toLowerCase()} model`, 'info')
}

let last: Model[] = []
async function load(v: View): Promise<Model[]> {
	await ensure(v.id)
	const [{ rows, recent }, all] = await Promise.all([rpc(v.id, 'get_model_picker', { limit: 1000 }), rpc(v.id, 'get_available_models').catch(() => ({ models: [] }))])
	const more = new Map<string, any>(all.models.map((m: any) => [key(m), m]))
	return (last = rows.map((r: any, i: number): Model => {
		const m = more.get(key(r))
		return { ...r, room: m?.contextWindow ?? 0, price: m?.cost, sees: !!m?.input?.includes('image'), used: r.current ? -1 : i < recent ? i : Infinity } // omp puts what was used lately first
	}))
}

const usd = (n: number) => `$${n < 1 ? +n.toFixed(2) : +n.toFixed(1)}`
/** A model as `omp models` lists it. */
export type Listed = { provider: string; id: string; selector: string; name: string; contextWindow?: number; thinking?: string[]; input?: string[]; cost?: { input: number; output: number } }
/** The names one provider uses for several models; those need their id beside them. */
export const twins = (list: { provider: string; name: string }[]) => {
	const seen = new Set<string>()
	return new Set(list.map(m => `${m.provider} ${m.name}`).filter(k => seen.size === seen.add(k).size))
}
export const cost = (m: { price?: { input: number; output: number } }) => (!m.price ? 'Not known' : m.price.input + m.price.output ? `${usd(m.price.input)} in, ${usd(m.price.output)} out` : 'No price per token')
const deepest = (m: Model) => m.thinking?.filter(l => l !== 'auto' && l !== 'off').at(-1)
/** How much of each quality a model has, from 0 to 1: memory, thinking, low price. */
const traits = (m: Model): [number, number, number] => {
	const steps = ['minimal', 'low', 'medium', 'high', 'xhigh', 'max', 'persistent']
	return [
		Math.max(0.1, Math.min(1, Math.log2(Math.max(m.room, 8000) / 8000) / 7)),
		deepest(m) ? 0.3 + (0.7 * Math.max(0, steps.indexOf(deepest(m)!))) / 5 : 0.08,
		!m.price ? 0.08 : Math.max(0.08, Math.min(1, 1 - Math.log2(1 + m.price.input + m.price.output) / 7)),
	]
}

/** One print of dots per model. Each of its three arms reaches as far as the model does. */
function Print(p: { m: Model; hit: number }) {
	let canvas!: HTMLCanvasElement
	const arms = [0, 0, 0]
	let burst = 0
	const draw = (t: number) => {
		const c = canvas.getContext('2d')!
		const dpr = Math.min(devicePixelRatio || 1, 2)
		const [w, h] = [canvas.clientWidth, canvas.clientHeight]
		if (canvas.width !== Math.round(w * dpr)) Object.assign(canvas, { width: Math.round(w * dpr), height: Math.round(h * dpr) })
		const css = getComputedStyle(canvas)
		const [fg, accent] = [css.getPropertyValue('--fg'), css.getPropertyValue('--accent')]
		c.setTransform(dpr, 0, 0, dpr, 0, 0)
		c.clearRect(0, 0, w, h)
		c.fillStyle = p.m.current ? accent : fg
		burst *= 0.93
		const full = Math.min(w, h) / 2
		const cell = full / 9.5
		for (let j = -9; j <= 9; j++) for (let i = -9; i <= 9; i++) {
			const [x, y] = [i * cell, j * cell]
			const d = Math.hypot(x, y) / full
			if (d > 0.98) continue
			const a = Math.atan2(y, x)
			const arm = (k: number) => Math.max(0, Math.cos(a - (-Math.PI / 2 + (k * 2 * Math.PI) / 3))) ** 2.6
			const share = [0, 1, 2].map(arm)
			const reach = 0.2 + share[0] * arms[0] * 0.76 + share[1] * arms[1] * 0.76 + share[2] * arms[2] * 0.76 + burst * 0.5
			const most = 0.2 + Math.max(...share) * 0.76
			const wave = world.motion ? 0.07 * Math.sin(t * 2.1 - d * 7) : 0
			const fill = Math.max(0, Math.min(1, (reach - d) * 3.4 + wave * (reach > d ? 1 : 0)))
			if (!fill && d > most) continue
			c.globalAlpha = fill ? 0.4 + 0.6 * fill : 0.2
			c.beginPath()
			c.arc(w / 2 + x, h / 2 + y, fill ? cell * (0.14 + 0.32 * fill) : cell * 0.09, 0, 7)
			c.fill()
		}
	}
	let now = 0
	const springs = arms.map((_, k) => springy(0, v => ((arms[k] = v), world.motion || draw(now)), 190, 17))
	onMount(() => {
		createEffect(() => traits(p.m).forEach((v, k) => springs[k].set(v)))
		createEffect(on(() => p.hit, () => (burst = 1), { defer: true }))
		createEffect(() => (prefs.accent, prefs.theme, p.m.current, requestAnimationFrame(() => draw(now))))
		beat(() => true, t => draw((now = t)))
	})
	return <canvas ref={canvas} aria-hidden="true" />
}

export function Models(p: { v: View }) {
	const [role, setRole] = createSignal('')
	const [q, setQ] = createSignal('')
	const [shelf, setShelf] = createSignal('')
	const [way, setWay] = createSignal(1)
	const [at, setAt] = createSignal(0)
	const [hit, setHit] = createSignal(0)
	const [fetched] = createResource(() => load(p.v))
	const all = (): Model[] => (fetched.error ? last : fetched() ?? last)
	const providers = createMemo(() => [...Map.groupBy(all(), m => m.provider)].map(([name, list]) => ({ name, count: list.length })).sort((a, b) => b.count - a.count || a.name.localeCompare(b.name)))
	const recent = createMemo(() => all().filter(m => m.used < Infinity).sort((a, b) => a.used - b.used).slice(0, 8))
	const shelves = createMemo(() => [...(recent().length > 1 ? [{ name: 'recent', count: 0 }] : []), ...(providers().length > 1 ? [{ name: 'all', count: all().length }] : []), ...providers()])
	const here = () => (shelves().some(s => s.name === shelf()) ? shelf() : shelves()[0]?.name ?? '')
	const shown = createMemo(() => {
		const list = q().trim() || here() === 'all' ? all() : here() === 'recent' ? recent() : all().filter(m => m.provider === here())
		return q().trim() ? rank(list, q().trim(), m => `${m.name} ${key(m)} ${m.sees ? 'images' : ''}`) : here() === 'all' ? providers().flatMap(s => list.filter(m => m.provider === s.name)) : list
	})
	const same = createMemo(() => twins(all()))
	const now = () => shown()[Math.min(at(), shown().length - 1)]
	let list!: HTMLDivElement
	let shelfRow!: HTMLDivElement
	createEffect(on([shown], () => setAt(Math.max(0, q() ? 0 : shown().findIndex(m => m.current)))))
	const show = () => queueMicrotask(() => list?.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest' }))
	const turn = (to: string) => {
		const names = shelves().map(s => s.name)
		setWay(names.indexOf(to) >= names.indexOf(here()) ? 1 : -1)
		setQ('')
		setShelf(to)
		queueMicrotask(() => shelfRow.querySelector('[aria-selected=true]')?.scrollIntoView({ block: 'nearest', inline: 'center', behavior: world.motion ? 'smooth' : 'auto' }))
	}
	const pick = (m: Model) => {
		setHit(hit() + 1)
		act(role() ? giveRole(p.v.id, role(), m) : command(p.v.id, 'set_model', { provider: m.provider, modelId: m.id }))
		setTimeout(setBoxTab, world.motion ? 320 : 0)
	}
	const keys = (e: KeyboardEvent) => {
		const n = shown().length
		const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 6, PageUp: -6 }[e.key]
		const side = !q() && { ArrowRight: 1, ArrowLeft: -1 }[e.key]
		if (step && n) (setAt(Math.abs(step) === 1 ? (at() + step + n) % n : Math.max(0, Math.min(n - 1, at() + step))), show())
		else if (side) turn(shelves()[(shelves().findIndex(s => s.name === here()) + side + shelves().length) % shelves().length].name)
		// The buttons in here, and the menu they open, keep their own Enter.
		else if (e.key === 'Enter' && now() && !(e.target as Element).closest('.chip, .add, .menu')) pick(now())
		else return
		e.preventDefault()
	}
	return (
		<div class="models" onKeyDown={keys}>
			<div class="models-top">
				<label class="find"><Icon name="search" size={15} /><input ref={el => wide() && onMount(() => el.focus({ preventScroll: true }))} type="text" role="combobox" aria-expanded="true" aria-controls="models" aria-activedescendant={now() ? `model-${at()}` : undefined} aria-label="Search models" placeholder={all().length ? `Search ${all().length} models` : 'Search models'} value={q()} onInput={e => setQ(e.currentTarget.value)} spellcheck={false} /></label>
				<Menu label="Use the model for" class="chip" choices={() => ROLES.map(([id, label]) => ({ label, checked: role() === id, run: () => setRole(id) }))}><span>For</span>{ROLES.find(r => r[0] === role())![1]}<Icon name="chevron-down" size={13} /></Menu>
			</div>
			<div ref={shelfRow} class="shelf" classList={{ off: !!q().trim() }} role="tablist" aria-label="Providers">
				<For each={shelves()}>{s => (
					<button type="button" role="tab" tabindex={s.name === here() ? 0 : -1} aria-selected={!q().trim() && s.name === here()} onClick={() => turn(s.name)}>
						<Show when={s.name === 'recent'} fallback={<Show when={s.name === 'all'} fallback={<><Logo id={s.name} size={22} /><span>{s.name}</span></>}>All</Show>}>Recent</Show>
						<Show when={s.count}><small>{s.count}</small></Show>
					</button>
				)}</For>
				<button type="button" class="add" onClick={() => setOverlay('providers')}><Icon name="plus" size={15} />Add a provider</button>
			</div>
			<div class="models-in">
				<Show when={now()} fallback={<p class="empty">{fetched.loading ? 'Loading models…' : fetched.error ? fetched.error.message : q() ? `No model matches “${q()}”.` : 'Sign in to a provider to get models.'}</p>}>
					<Show when={`${here()} ${!!q().trim()}`} keyed>{_ => (
						<div ref={el => ((list = el), show())} class="model-list" id="models" role="listbox" aria-label="Models" style={{ '--from': `${way() * 28}px` }}>
							<For each={shown()}>{(m, i) => (
								<>
									<Show when={here() === 'all' && !q().trim() && shown()[i() - 1]?.provider !== m.provider}><h4>{m.provider}</h4></Show>
									<div role="option" id={`model-${i()}`} aria-selected={i() === at()} class="model" classList={{ current: m.current }} title={key(m)} onPointerMove={() => setAt(i())} onClick={() => pick(m)}>
										<b><Long text={m.name} /></b>
										<Show when={same().has(`${m.provider} ${m.name}`)}><small class="id">{m.id}</small></Show>
										<Show when={q().trim() || here() === 'recent'}><small>{m.provider}</small></Show>
										<span class="spacer" />
										<Show when={m.overContext} fallback={<For each={m.roles?.filter(r => !r.auto).slice(0, 2)}>{r => <small class="role">{r.label.toLowerCase()}</small>}</For>}><small class="warn">Too small for this session</small></Show>
										<Show when={m.current} fallback={<Show when={m.room}><small class="room">{compact(m.room).replace('.0', '')}</small></Show>}><Icon name="check" /></Show>
									</div>
								</>
							)}</For>
						</div>
					)}</Show>
					<aside class="print" aria-live="polite">
						<Print m={now()} hit={hit()} />
						<dl>
							<div><dt>Memory</dt><dd>{now().room ? `${compact(now().room).replace('.0', '')} tokens` : 'Not known'}</dd></div>
							<div><dt>Thinking</dt><dd>{deepest(now()) ? `Up to ${(LEVELS[deepest(now())!] ?? deepest(now())!).toLowerCase()}` : 'None'}</dd></div>
							<div><dt>Price</dt><dd>{cost(now())}</dd></div>
							<div><dt>Images</dt><dd>{now().sees ? 'Can see them' : 'Text only'}</dd></div>
						</dl>
					</aside>
				</Show>
			</div>
		</div>
	)
}
