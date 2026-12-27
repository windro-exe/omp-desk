// The start screen: omp's letter over a lake that answers to what you choose, and one box that turns into whatever is being picked.
// When a session starts, the parts travel to their places in the chat.
import { createEffect, createSignal, For, on, onCleanup, onMount, Show } from 'solid-js'
import { Attach, Attached, filesIn, onDropped, readImages, atMarks, Chips } from './Attach'
import { marks, strip as unmarked } from './marks'
import { Magic } from './parts'
import { Logo } from './dots'
import { lake } from './lake'
import { numbering } from './listing'
import { Lettering } from './line'
import { setOverlay } from './panel'
import { LEVELS } from './parts'
import { act, agents, fetchAgents, nameOf, recentFolders, short, state, wide } from './store'
import { Icon, IconButton } from './ui'
import { ripple, world } from './world'
import { agent, pickAgent, effort, extras, fetchModels, flick, images, levels, mode, MODES, model, ModelList, ready, setCwd, setExtras, setImages, setLevel, setMode, setText, start, switches, SWITCHES, text, where } from './setup'

/** Carries what was on the start screen over to its place in the chat. */
function carry(from: { at: DOMRect; to: () => Element | null | undefined; ms: number; grow?: boolean }[]) {
	if (!world.motion) return
	const css = getComputedStyle(document.documentElement)
	const ease = css.getPropertyValue('--out').trim() || 'ease-out'
	const began = performance.now()
	const look = () => {
		from = from.filter(f => {
			const el = f.to()
			if (!el) return true
			const r = el.getBoundingClientRect()
			if (!r.width) return true
			const x = f.at.x + f.at.width / 2 - r.x - r.width / 2
			const y = f.at.y + f.at.height / 2 - r.y - r.height / 2
			el.animate([{ transform: `translate(${x}px, ${y}px) scale(${f.grow ? f.at.width / r.width : 1}, 1)`, opacity: f.grow ? 1 : 0.4 }, { transform: 'none', opacity: 1 }], { duration: f.ms, easing: ease, fill: 'backwards' })
			return false
		})
		if (from.length && performance.now() - began < 900) requestAnimationFrame(look)
	}
	look()
}

export const N = 7
/** A small moon in halftone, lit as far as `k` says: 0 is new, 1 is full. */
export const moon = (k: number, lit: boolean) => Array.from({ length: N * N }, (_, i) => {
	const [x, y] = [((i % N) - 3) / 3.1, (Math.floor(i / N) - 3) / 3.1]
	if (Math.hypot(x, y) > 1.08) return ''
	const edge = Math.sqrt(Math.max(0, 1.1 - y * y))
	if (x > (1 - 2 * k) * edge - 1e-3 !== lit) return ''
	const r = lit ? 0.47 : 0.19
	return `M${(i % N) + 0.5 - r} ${Math.floor(i / N) + 0.5}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0`
}).join('')

/** Effort: a moon that fills. Point, drag or use the arrow keys; the word hands the choice to omp. */
function Effort() {
	let row!: HTMLDivElement
	const steps = () => levels().filter(l => l !== 'auto')
	const [over, setOver] = createSignal(-1)
	const auto = () => effort() === 'auto'
	const at = () => steps().indexOf(effort())
	const name = (l: string) => LEVELS[l] ?? l
	const near = (e: PointerEvent) => { const r = row.getBoundingClientRect(); return Math.max(0, Math.min(steps().length - 1, Math.floor(((e.clientX - r.x) / r.width) * steps().length))) }
	const go = (i: number) => setLevel(steps()[Math.max(0, Math.min(steps().length - 1, i))])
	return (
		<div class="st-effort">
			<button type="button" class="st-part" aria-pressed={auto()} title={auto() ? 'Back to choosing it yourself' : 'Let omp choose the effort'} onClick={() => setLevel(auto() ? 'high' : 'auto')}>{name(over() >= 0 ? steps()[over()] : effort())}</button>
			<div
				ref={row} class="st-moons" classList={{ auto: auto() }} role="slider" tabindex="0" aria-label="Effort" aria-valuemin={0} aria-valuemax={steps().length - 1} aria-valuenow={Math.max(0, at())} aria-valuetext={name(effort())}
				onPointerDown={e => (row.setPointerCapture(e.pointerId), go(near(e)))} onPointerMove={e => (e.pointerType === 'mouse' && setOver(near(e)), e.buttons && go(near(e)))} onPointerLeave={() => setOver(-1)}
				onKeyDown={e => { const by = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key]; if (by) (e.preventDefault(), go(at() + by)) }}
			>
				<For each={steps()}>{(_, i) => {
					const k = () => i() / Math.max(1, steps().length - 1)
					return <svg viewBox={`0 0 ${N} ${N}`} aria-hidden="true" classList={{ on: i() === at(), over: i() === over() }} style={{ '--i': i(), '--far': auto() ? 1 : Math.min(2, Math.abs(i() - at())) }}><path class="dark" d={moon(k(), false)} /><path d={moon(k(), true)} /></svg>
				}}</For>
			</div>
		</div>
	)
}

export function Start() {
	let box!: HTMLFormElement
	let area!: HTMLTextAreaElement
	let row!: HTMLDivElement
	let line!: HTMLDivElement
	let picker!: HTMLInputElement
	type Page = 'model' | 'folder' | 'agent' | 'attach'
	const [open, setOpen] = createSignal<'' | Page>('')
	const [hint, setHint] = createSignal('')
	const glow = () => { const l = levels().filter(x => x !== 'auto'); return !l.length ? 0.6 : effort() === 'auto' ? 0.55 + 0.3 * Math.sin(performance.now() / 900) : l.indexOf(effort()) / Math.max(1, l.length - 1) }
	let away = false

	createEffect(() => state.link === 'open' && (act(fetchModels()), act(fetchAgents())))
	onMount(() => {
		const stop = lake(document.querySelector<HTMLElement>('.home')!, () => [mode().id, ...switches()], glow)
		onCleanup(() => stop(away))
		wide() && area.focus({ preventScroll: true })
	})

	// The box takes the shape of what is in it.
	let tall = 0
	const shape = (v: '' | Page) => {
		tall = box.offsetHeight
		setOpen(v)
		if (world.motion) box.animate([{ height: `${tall}px` }, { height: `${box.offsetHeight}px` }], { duration: 460, easing: getComputedStyle(box).getPropertyValue('--spring') })
		if (v) box.querySelector<HTMLElement>('[aria-pressed=true]')?.focus({ preventScroll: true })
		else area.focus({ preventScroll: true })
	}
	const flip = (v: Page) => shape(open() === v ? '' : v)
	const outside = (e: PointerEvent) => open() && !(e.target as Element).closest('.st-desk') && shape('')
	document.addEventListener('pointerdown', outside)
	onCleanup(() => document.removeEventListener('pointerdown', outside))

	const plate = () => {
		const el = row.querySelector<HTMLElement>('[aria-checked=true]')!
		row.style.setProperty('--x', `${el.offsetLeft}px`)
		row.style.setProperty('--w', `${el.offsetWidth}px`)
		row.scrollTo({ left: el.offsetLeft + el.offsetWidth / 2 - row.clientWidth / 2, behavior: world.motion ? 'smooth' : 'auto' })
	}
	onMount(() => {
		createEffect(on(mode, plate))
		document.fonts.ready.then(plate)
	})
	const keys = (e: KeyboardEvent) => {
		const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
		if (!by) return
		e.preventDefault()
		setMode(MODES[(MODES.indexOf(mode()) + by + MODES.length) % MODES.length])
		row.querySelector<HTMLElement>('[aria-checked=true]')!.focus()
	}

	onDropped(where, () => box, i => setImages(l => [...l, i]), x => setExtras(l => (l.some(y => y.value === x.value) ? l : [...l, x])))
	const take = (list: Iterable<File>) => act(readImages(list, i => setImages(l => [...l, i])))
	const put = (t: string, at: number) => (setText(t), (area.value = t), area.setSelectionRange(at, at), area.focus())
	// Pictures do not outlast the page, so neither do the marks they left.
	if (!images().length && marks(text()).length) setText(unmarked(text()))
	const pics = atMarks(() => area, text, put, images)
	const send = (e?: Event) => {
		e?.preventDefault()
		if (!ready()) return
		const spot = (q: string) => line.querySelector(q)!.getBoundingClientRect()
		const tab = (id: string) => () => document.querySelector(`.tab-${id}`)
		const moons = line.querySelector('.st-effort')
		const from = [
			{ at: box.getBoundingClientRect(), to: () => document.querySelector('.composer:not(.home *)'), ms: 620, grow: true },
			{ at: area.getBoundingClientRect(), to: () => document.querySelector('.user'), ms: 760 },
			{ at: spot('.st-model'), to: tab('model'), ms: 700 },
			...(moons ? [{ at: moons.getBoundingClientRect(), to: tab('effort'), ms: 760 }] : []),
			{ at: row.querySelector('[aria-checked=true]')!.getBoundingClientRect(), to: tab('modes'), ms: 820 },
		]
		away = true
		// The chat's own welcome would flash by before the message is in.
		document.body.classList.add('st-going')
		setTimeout(() => document.body.classList.remove('st-going'), 1200)
		const r = box.getBoundingClientRect()
		ripple(r.right - 28, r.bottom - 28, 1)
		start(() => carry(from))
	}
	return (
		<div class="st-desk">
			<div class="st-title"><Show when={mode()} keyed>{m => <Lettering as="h1" text={m.ask} size={wide() ? 40 : 29} draw />}</Show></div>
			<div ref={row} class="st-modes" role="radiogroup" aria-label="Way of working" onKeyDown={keys}>
				<For each={MODES}>{m => (
					<button type="button" role="radio" aria-checked={m === mode()} tabindex={m === mode() ? 0 : -1} aria-label={`${m.name}. ${m.say}`} onClick={() => setMode(m)} onPointerEnter={e => e.pointerType === 'mouse' && setHint(m.say)} onPointerLeave={() => setHint('')}>{m.name}</button>
				)}</For>
			</div>
			<form ref={box} class="st-box" classList={{ open: !!open() }} onSubmit={send} onKeyDown={e => e.key === 'Escape' && open() && (e.preventDefault(), e.stopPropagation(), shape(''))} onDragOver={e => e.preventDefault()} onDrop={e => (e.preventDefault(), take(e.dataTransfer?.files ?? []))}>
				<Show when={open() === 'model'}><ModelList done={() => shape('')} /></Show>
				<Show when={open() === 'folder'}>
					<ul class="st-folders">
						<For each={recentFolders().slice(0, 8)}>{f => <li><button type="button" aria-pressed={f === where()} onClick={() => (setCwd(f), shape(''))}><Icon name="folder" size={15} /><b>{nameOf(f)}</b><small>{short(f)}</small></button></li>}</For>
						<li><button type="button" onClick={() => (shape(''), setOverlay('folder'))}><Icon name="folder-open" size={15} /><b>Another folder…</b></button></li>
					</ul>
				</Show>
				<Show when={open() === 'agent'}>
					<ul class="st-folders">
						<li><button type="button" aria-pressed={!agent()} onClick={() => (pickAgent(''), shape(''))}><Icon name="user-round" size={15} /><b>omp</b><small>Its own role and style</small></button></li>
						<For each={agents()}>{a => <li><button type="button" aria-pressed={a.name === agent()} onClick={() => (pickAgent(a.name), shape(''))}><Icon name="user-round" size={15} /><b>{a.name}</b><small>{a.description || a.text.split('\n')[0]}</small></button></li>}</For>
					</ul>
				</Show>
				<Show when={open() === 'attach'}>
					<Attach cwd={where()} files={() => filesIn(where())} extras={extras()} onImages={() => picker.click()} onToggle={x => setExtras(l => (l.some(y => y.value === x.value) ? l.filter(y => y.value !== x.value) : [...l, x]))} />
				</Show>
				<Attached extras={extras()} onExtra={x => setExtras(l => l.filter(y => y !== x))} />
				<div class="st-entry" hidden={!!open()}>
				<Show when={marks(text()).some(m => m.n < images().length)}><div class="ghost"><Chips text={text()} images={images()} write={put} plain={t => <Magic text={t} />} /></div></Show>
				<textarea ref={area} rows="1" aria-label="First message" placeholder={hint() || mode().say} value={text()} on:beforeinput={e => (numbering(e), pics.whole(e))} onScroll={e => e.currentTarget.previousElementSibling?.scrollTo(0, e.currentTarget.scrollTop)} onInput={e => setText(e.currentTarget.value)} onKeyDown={e => e.key === 'Enter' && !e.shiftKey && !e.isComposing && wide() && send(e)} onPaste={e => { const f = [...(e.clipboardData?.files ?? [])]; if (f.length) (e.preventDefault(), take(f)) }} />
				</div>
				<div class="st-row">
					<input ref={picker} type="file" accept="image/*" multiple hidden onChange={e => (take([...(e.currentTarget.files ?? [])]), (e.currentTarget.value = ''))} />
					<IconButton icon="paperclip" label="Attach a file, folder, image or link" tip="up" active={open() === 'attach'} onClick={() => flip('attach')} />
					<div class="st-switches" role="group" aria-label="Goes with any way of working">
						<For each={SWITCHES()}>{s => (
							<button type="button" role="switch" aria-checked={switches().includes(s.id)} aria-label={`${s.name}. ${s.say}`} onClick={() => flick(s)} onPointerEnter={e => e.pointerType === 'mouse' && setHint(s.say)} onPointerLeave={() => setHint('')}><i aria-hidden="true" />{s.name}</button>
						)}</For>
					</div>
					<button class="send" classList={{ ready: ready() }} aria-label="Start" title="Start" disabled={!ready()}><Icon name="arrow-up" /></button>
				</div>
			</form>
			<div ref={line} class="st-line">
				<button type="button" class="st-part st-folder" aria-label={`Project: ${nameOf(where())}`} title="Project" aria-expanded={open() === 'folder'} onClick={() => flip('folder')}><Icon name="folder" size={16} /><span>{nameOf(where())}</span></button>
				<Show when={agents().length}><button type="button" class="st-part st-agent" classList={{ own: !!agent() }} aria-label={`Agent: ${agent() || 'omp'}`} title="Agent" aria-expanded={open() === 'agent'} onClick={() => flip('agent')}><Icon name="user-round" size={16} /><span>{agent() || 'omp'}</span></button></Show>
				<button type="button" class="st-part st-model" aria-label={`Model: ${model()?.name ?? 'omp decides'}`} title="Model" aria-expanded={open() === 'model'} onClick={() => flip('model')}><Show when={model()?.provider} keyed>{id => <Logo id={id} size={19} />}</Show><span>{model()?.name.replace(/^Claude /, '') ?? 'Default model'}</span></button>
				<Show when={levels().length}><Effort /></Show>
			</div>
		</div>
	)
}
