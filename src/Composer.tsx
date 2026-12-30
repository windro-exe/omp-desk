// The message box: what you say, what omp will use for it, and a tray for each choice.
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show, type JSX } from 'solid-js'
import { added } from './addons'
import { asText, atMarks, Attach, Attached, Chips, filesIn, onDropped, readImages, type Extra } from './Attach'
import { opens } from './views'
import { AddedRows, AgentChoice, ModeRow, openTyped, PreciseRow, VibeRow } from './Commands'
import { Models } from './Models'
import { Limits } from './Overlays'
import { animate, Presence } from './motion'
import { talk } from './Beside'
import { boxTab, setBoxTab, setChosen, setOverlay, setPanel, type BoxTab } from './panel'
import { Dial, Dots, Halftone, LEVELS, MAGIC, Magic, share, TRAY, wordDoes } from './parts'
import { numbering } from './listing'
import { marks, settle, shift, strip as unmarked } from './marks'
import { prefs, setPref, type Prefs } from './prefs'
import { act, agentOf, busy, command, deskOf, dictation, editorText, ensure, nameOf, prompt, rpc, set, setDictation, setEditorText, setView, state, toast, DESK, VIBE, vibeOn, wide, type Image, type View } from './store'
import { canPaste, compact, Icon, IconButton, mention, money, phonePaste, rank, strip } from './ui'
import { keepUp, lookUp, planFor, polling, reports, span, spent } from './usage'
import { press, vim, type Vim } from './vim'
import { rippleFrom } from './world'

const usedOf = (v: View) => v.st?.contextUsage?.percent ?? 0
const modesOf = (v: View) => {
	const s = v.st ?? {}
	// Goal and loop have a line of their own above the box.
	return [[vibeOn(v), 'Vibe'], [s.planModeEnabled, 'Plan'], [deskOf(v).precise, 'Precise'], [s.advisorEnabled, 'Advisor'], [s.fastModeActive ?? s.fastModeEnabled, 'Fast'], [s.slowModeEnabled, 'Slow'], [s.computerActive, 'Computer'], [agentOf(v), agentOf(v)], ...added().switches.map(x => [v.status[x.status], x.name])].filter(m => m[0]).map(m => m[1] as string)
}

/** The plan behind the model of this session, when its provider reports one. */
const planOf = (v: View) => {
	const said = v.items.findLast(i => i.k === 'assistant' && i.model) as any
	return planFor(reports(), v.st?.model?.provider ?? said?.provider, v.st?.model?.id ?? said?.model)
}

/** Tabs on the edge of the box say what omp will use; the open one flows into it. */
function Tabs(p: { v: View; tab?: BoxTab }) {
	const st = () => p.v.st ?? {}
	const level = () => st().configuredThinkingLevel ?? st().thinkingLevel ?? 'off'
	const saved = () => p.v.items.findLast(i => i.k === 'assistant' && i.model) as any
	const changes = () => p.v.git?.status.split('\n').filter(Boolean).length ?? 0
	const facts: Record<string, () => string | undefined | 0 | false> = {
		path: () => nameOf(p.v.cwd),
		git: () => p.v.git?.branch && p.v.git.branch + (changes() ? ` ±${changes()}` : ''),
		context: () => st().contextUsage && `${wide() ? 'Context ' : ''}${Math.round(usedOf(p.v))}%`,
		cost: () => p.v.stats?.cost && money(p.v.stats.cost),
		speed: () => st().tokensPerSecond && `${Math.round(st().tokensPerSecond)} tok/s`,
	}
	const told = () => prefs.segments.map(s => facts[s]?.()).filter(Boolean).join('  ')
	const Tab = (t: { id: BoxTab; label: string; children: JSX.Element }) => (
		<button type="button" role="tab" class={`tab-${t.id}`} aria-label={t.label} aria-selected={p.tab === t.id} onClick={() => (set('current', p.v.id), setBoxTab(p.tab === t.id ? undefined : t.id), ensure(p.v.id).catch(e => toast(e.message)))}>{t.children}</button>
	)
	const bars = createMemo(() => {
		const all = [...(planOf(p.v)?.limits ?? [])].sort((a, b) => spent(b) - spent(a))
		return prefs.usage === 'off' || !polling() ? [] : prefs.usage === 'first' || !wide() ? all.slice(0, 1) : all.slice(0, 3)
	})
	const Bar = (b: { l: any }) => {
		const used = () => Math.round(spent(b.l) * 100)
		return <span class="use" classList={{ high: used() > 80 }}><small>{span(b.l)}</small><i class="gauge" classList={{ high: used() > 80 }}><i style={{ width: `${Math.min(used(), 100)}%` }} /></i><small>{used()}%</small></span>
	}
	keepUp()
	const model = () => (st().model?.name ?? saved()?.model ?? 'Model').replace(/^Claude /, '')
	const effort = () => (LEVELS[level()] ?? level()) + (level() === 'auto' && st().thinkingLevel && st().thinkingLevel !== 'auto' ? `, ${(LEVELS[st().thinkingLevel] ?? st().thinkingLevel).toLowerCase()}` : '')
	return (
		<div class="tabs" role="tablist" aria-label="What omp uses here" onKeyDown={e => {
			const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
			if (!step) return
			const all = [...e.currentTarget.querySelectorAll('button')]
			all[(all.indexOf(document.activeElement as HTMLButtonElement) + step + all.length) % all.length].focus()
		}}>
			<Show when={prefs.segments.includes('model')}><Tab id="model" label={`Model: ${model()}`}><span>{model()}</span></Tab></Show>
			<Show when={prefs.segments.includes('thinking') && st().thinkingLevels?.length}>
				<Tab id="effort" label={`Effort: ${effort()}`}>
					<Halftone value={() => 0.12 + share(st().thinkingLevels, st().thinkingLevel) * 0.88} auto={() => level() === 'auto'} cell={4} live={() => busy(p.v) || p.tab === 'effort'} />
					<span>{effort()}</span>
				</Tab>
			</Show>
			<Tab id="modes" label="Modes"><Show when={modesOf(p.v).length} fallback="Modes"><em>{modesOf(p.v).length === 1 ? modesOf(p.v)[0] : `${modesOf(p.v).length} modes`}</em></Show></Tab>
			<Show when={bars().length}><Tab id="usage" label={`Plan limits: ${bars().map(l => `${l.label} ${Math.round(spent(l) * 100)}% used`).join(', ')}`}><For each={bars()}>{l => <Bar l={l} />}</For></Tab></Show>
			<Tab id="session" label={`Session: ${Math.round(usedOf(p.v))}% of the context used`}><span classList={{ high: usedOf(p.v) > 80 }}>{told() || 'Session'}</span></Tab>
		</div>
	)
}

/** The box opens upwards and becomes the panel. */
function Well(p: { v: View; tab?: BoxTab; attach: () => JSX.Element }) {
	let well!: HTMLDivElement
	let inner!: HTMLDivElement
	const [shown, setShown] = createSignal<BoxTab>()
	const [tall, setTall] = createSignal(0)
	createEffect(on(() => p.tab, t => {
		if (t) return void setShown(t)
		// The page stays until the box has closed over it.
		const end = setTimeout(() => setShown(), 520)
		onCleanup(() => clearTimeout(end))
	}))
	onMount(() => {
		const r = new ResizeObserver(() => setTall(inner.offsetHeight))
		r.observe(inner)
		onCleanup(() => r.disconnect())
	})
	createEffect(on(() => p.tab, open => {
		if (!open) return
		const f = (e: Event) => {
			if (e instanceof KeyboardEvent ? e.key !== 'Escape' : (e.target as Element).closest('.composer-dock, .menu, dialog, .toasts')) return
			if (e.type === 'keydown') {
				if (document.querySelector('.menu, dialog[open]')) return
				e.preventDefault(), e.stopPropagation() // this Escape must not also stop omp
				well.closest('.composer')?.querySelector('textarea')?.focus()
			}
			setBoxTab()
		}
		for (const t of ['keydown', 'pointerdown']) addEventListener(t, f, true)
		onCleanup(() => { for (const t of ['keydown', 'pointerdown']) removeEventListener(t, f, true) })
	}))
	const st = () => p.v.st ?? {}
	const slash = (line: string) => prompt(p.v.id, line, [])
	const notes = () => Object.entries(p.v.status).filter(([k]) => k !== VIBE && k !== DESK && k !== 'main-agents' && !added().switches.some(s => s.status === k)).map(([, t]) => strip(t ?? '').trim()).filter(Boolean)
	const Pages: Record<BoxTab, () => JSX.Element> = {
		attach: () => p.attach(),
		model: () => <Models v={p.v} />,
		effort: () => <Dial levels={st().thinkingLevels ?? ['off']} value={st().configuredThinkingLevel ?? st().thinkingLevel ?? 'off'} now={st().thinkingLevel} onPick={level => act(command(p.v.id, 'set_thinking_level', { level }))} />,
		modes: () => (
			<>
				<AgentChoice v={p.v} />
				<ul class="mode-grid">
					<ModeRow icon="clipboard-list" name="Plan" text="Read only until you approve" off={vibeOn(p.v) ? 'Not while Vibe is on' : deskOf(p.v).precise ? 'Not while Precise is on' : undefined} on={!!st().planModeEnabled} onChange={on => slash(`/plan ${on ? 'on' : 'off'}`)} />
					<VibeRow v={p.v} text="omp directs, its workers do the work" />
					<PreciseRow v={p.v} text="Checks itself for cut corners" />
					<ModeRow icon="eye" name="Advisor" text="A second model reads along" on={!!st().advisorEnabled} onChange={on => slash(`/advisor ${on ? 'on' : 'off'}`)} />
					<Show when={st().fastModeSupported || st().fastModeEnabled}><ModeRow icon="zap" name="Fast" text="Quicker, at a higher price" on={!!st().fastModeEnabled} onChange={enabled => command(p.v.id, 'set_fast_mode', { enabled })} /></Show>
					<Show when={st().slowModeSupported}><ModeRow icon="turtle" name="Slow" text="Cheaper, takes its time" on={!!st().slowModeEnabled} onChange={enabled => command(p.v.id, 'set_slow_mode', { enabled })} /></Show>
					<ModeRow icon="monitor" name="Computer" text="Sees and uses your screen" on={!!st().computerActive} onChange={() => slash('/computer')} />
					<AddedRows v={p.v} />
				</ul>
				<footer class="well-foot">
					<button type="button" class="link" onClick={() => (setBoxTab(), setOverlay('modes'))}>All modes and approvals</button>
					<button type="button" class="link" onClick={() => (setBoxTab(), setPanel('aside'))}>Ask on the side</button>
					<button type="button" class="link" onClick={() => (setBoxTab(), setChosen({ name: 'schedule' }))}>Send later</button>
					<button type="button" class="link" onClick={() => (setBoxTab(), talk(p.v))}>{p.v.live ? 'End the talk' : 'Talk to omp'}</button>
				</footer>
			</>
		),
		usage: () => (
			<Show when={planOf(p.v)} fallback={<p class="empty">This provider reports no limits.</p>}>{plan => (
				<div class="use-page">
					<h3>{plan().report.metadata?.email ?? plan().report.provider} <Show when={plan().report.metadata?.planType}><span class="tag">{plan().report.metadata.planType}</span></Show></h3>
					<Show when={reports().filter(r => r.provider === plan().report.provider).length > 1}><small>The account with the most room.</small></Show>
					<Limits report={{ limits: plan().limits }} />
					<footer class="well-foot">
						<button type="button" class="link" onClick={() => act(lookUp())}>Look again</button>
						<button type="button" class="link" onClick={() => (setBoxTab(), setOverlay('usage'))}>All providers</button>
					</footer>
				</div>
			)}</Show>
		),
		session: () => (
			<div class="session-page">
				<div class="used"><b>{Math.round(usedOf(p.v))}% of the context used</b><Show when={st().contextUsage?.contextWindow}><small>{compact(st().contextUsage.tokens ?? 0)} of {compact(st().contextUsage.contextWindow)} tokens</small></Show><Dots at={Math.min(1, usedOf(p.v) / 100)} /></div>
				<dl class="facts">
					<div><dt>Folder</dt><dd><button type="button" title={p.v.cwd} onClick={() => setPanel('files')}>{nameOf(p.v.cwd)}</button></dd></div>
					<Show when={p.v.git?.branch}><div><dt>Branch</dt><dd><button type="button" title="Show the changes" onClick={() => setPanel('changes')}>{p.v.git!.branch}</button></dd></div></Show>
					<Show when={p.v.stats?.cost}><div><dt>Cost so far</dt><dd>{money(p.v.stats.cost)}</dd></div></Show>
					<Show when={st().tokensPerSecond}><div><dt>Speed</dt><dd>{Math.round(st().tokensPerSecond)} tokens a second</dd></div></Show>
				</dl>
				<Show when={notes().length}>
					<dl class="facts" aria-label="From your extensions"><For each={notes()}>{n => {
						const [, name, value] = /^(.{1,24}?):\s+(.+)$/s.exec(n) ?? []
						return <div title={n}><dt>{name ?? 'Extension'}</dt><dd>{value ?? n}</dd></div>
					}}</For></dl>
				</Show>
				<footer class="well-foot">
					<button type="button" class="link" onClick={() => (setBoxTab(), setOverlay('compact'))}>Make room</button>
					<button type="button" class="link" onClick={() => (setBoxTab(), setPanel('info'))}>More about this session</button>
				</footer>
			</div>
		),
	}
	return (
		<div ref={well} class="well" style={{ height: `${p.tab ? tall() : 0}px` }} inert={!p.tab} role="tabpanel">
			<div ref={inner}><Show when={shown()} keyed>{t => <div class="well-page">{Pages[t]()}</div>}</Show></div>
		</div>
	)
}

type Suggestion = { insert: string; label: string; hint?: string; tag?: string }
export function Composer(p: { v: View }) {
	let box!: HTMLDivElement
	let area!: HTMLTextAreaElement
	const id = p.v.id
	const tab = () => (state.current === id ? boxTab() : undefined)
	onMount(() => animate(box, [{ opacity: 0, transform: 'translateY(26px) scale(.985)' }, { opacity: 1, transform: 'none' }], 620))
	let picker!: HTMLInputElement
	const draftKey = () => p.v.path ?? p.v.cwd
	const [text, setText] = createSignal(unmarked(prefs.drafts[draftKey()] ?? '', p.v.images.length))
	const images = () => p.v.images
	const extras = () => p.v.extras
	// Read here and not in the setter, which hands out bare objects that never equal the ones on screen.
	const setImages = (f: (l: Image[]) => Image[]) => state.views[id] && setView(id, 'images', f(state.views[id].images))
	const setExtras = (f: (l: Extra[]) => Extra[]) => state.views[id] && setView(id, 'extras', f(state.views[id].extras))
	const [sug, setSug] = createSignal<Suggestion[]>([])
	const [at, setAt] = createSignal(0)
	const [ghost, setGhost] = createSignal('')
	let past = -1
	/** omp's own switch for Vim keys; a phone has no Escape to leave them with. */
	const [vi, setVi] = createSignal<Vim>()
	createEffect(on(() => wide() && state.settings?.['tui.vimMode']?.value === true, use => setVi(use ? vim(state.settings!['tui.vimStartMode']?.value === 'normal') : undefined)))
	const vimKey = (e: KeyboardEvent) => {
		const v = vi()
		if (!v || e.ctrlKey || e.metaKey || e.altKey) return
		if (!v.on) return e.key === 'Escape' && (setVi({ ...v, on: true, wait: '' }), area.setSelectionRange(area.selectionStart, area.selectionStart), true)
		const at = area.selectionStart
		const r = press(v, e.key, area.value, at)
		if (!r) return e.key === 'Escape' && !!v.wait && (setVi({ ...v, wait: '' }), true)
		setVi({ ...v })
		r.text === area.value ? area.setSelectionRange(r.at, r.at) : write(r.text, r.at)
		setGhost('')
		return true
	}

	const write = (value: string, caret = value.length) => {
		setText(value)
		area.value = value
		area.setSelectionRange(caret, caret)
		grow()
	}
	const grow = () => {
		area.style.height = 'auto'
		area.style.height = `${Math.min(area.scrollHeight, innerHeight * 0.45)}px`
	}
	const pics = atMarks(() => area, text, write, images)
	createEffect(on(editorText, e => e?.view === id && (write(e.join === 'after' ? text() + (/\S$/.test(text()) ? (e.text[0] === '>' ? '\n\n' : ' ') : '') + e.text : e.join ? e.text + text() : e.text), pics.again(), area.focus(), setEditorText())))
	// The key changes from the folder to the file once omp names one, and the draft moves with it.
	createEffect(on([text, draftKey], ([t, key], was) => setPref('drafts', { ...(was && was[1] !== key && { [was[1]]: undefined }), [key]: t || undefined } as Prefs['drafts']), { defer: true }))
	queueMicrotask(() => {
		grow()
		if (wide()) area.focus()
	})

	// Text from the caret back to the `/` or `@` being typed.
	const token = () => {
		const before = area.value.slice(0, area.selectionStart)
		return before.match(/^\/\S*$/)?.[0] ?? before.match(/^\/\S+ \S*$/)?.[0] ?? before.match(/(?:^|\s)(@[^\s]*)$/)?.[1] ?? ''
	}
	let lookup = 0
	const suggest = async () => {
		const run = ++lookup
		const t = token()
		let found: Suggestion[] = []
		if (t.startsWith('/')) {
			const [name, sub] = t.slice(1).split(' ')
			const parent = sub !== undefined && p.v.commands.find(c => c.name === name)
			if (parent) found = rank(parent.subcommands ?? [], sub, (s: any) => s.name).map((s: any) => ({ insert: `/${name} ${s.name} `, label: s.name, hint: s.description ?? s.usage }))
			else if (sub === undefined) found = rank(p.v.commands, name, c => `${c.name} ${(c.aliases ?? []).join(' ')}`).map(c => ({ insert: `/${c.name} `, label: `/${c.name}`, hint: c.description, tag: c.source === 'builtin' ? undefined : c.source }))
		} else if (t.startsWith('@')) {
			const files = await filesIn(p.v.cwd)
			found = rank(files, t.slice(1), f => f).map(f => ({ insert: mention(f), label: nameOf(f), hint: f }))
		}
		if (run !== lookup) return
		setSug(found.slice(0, 60))
		setAt(0)
	}
	const take = (s: Suggestion) => {
		const end = area.selectionStart
		const start = end - token().length
		write(area.value.slice(0, start) + s.insert + area.value.slice(end), start + s.insert.length)
		setSug([])
		area.focus()
		suggest()
	}

	let guess = 0
	const predict = () => {
		setGhost('')
		clearTimeout(guess)
		if (!prefs.predict || !p.v.tab || !p.v.st?.sessionId || !area.value.trim() || area.selectionStart !== area.value.length || area.value[0] === '/') return
		const typed = area.value
		guess = window.setTimeout(() => rpc(id, 'predict_word', { text: typed, cursor: typed.length }).then(r => area.value === typed && setGhost(r.suffix ?? ''), () => { }), 90)
	}
	onCleanup(() => clearTimeout(guess))

	const input = () => {
		setText(area.value)
		grow()
		past = -1
		// omp takes a few seconds to start; typing is the first sign it will be needed.
		if (!p.v.tab && !p.v.starting) ensure(id).catch(e => toast(e.message))
		suggest()
		predict()
	}

	const addFiles = (list: Iterable<File>) => readImages(list, i => setImages(l => [...l, i]))
	onDropped(() => p.v.cwd, () => box, i => setImages(l => [...l, i]), x => setExtras(l => (l.some(y => y.value === x.value) ? l : [...l, x])))

	const running = () => !!p.v.st?.isStreaming
	const shell = () => text().startsWith('!')
	const canSend = () => !!text().trim() || extras().length > 0
	const send = (how?: 'steer' | 'followUp') => {
		if (!canSend()) return
		const line = text().trim()
		// The box is emptied first: a page that opens takes it away, and what it held would stay as a draft.
		if (!images().length && !extras().length && opens(line)) return write(''), setSug([]), setGhost(''), openTyped(p.v, line)
		const all = settle(text().trim(), images())
		// A shell command cannot take attachments, so they stay for the next message.
		const [t, i, x] = shell() ? [unmarked(all[0]), [], []] : [...all, extras()]
		const stay = shell() ? all[1] : []
		write('')
		setImages(() => [])
		setImages(() => stay)
		setExtras(l => l.filter(y => !x.includes(y)))
		setSug([])
		setGhost('')
		setBoxTab()
		prompt(id, [t, x.map(asText).join(' ')].filter(Boolean).join(t[0] === '/' ? ' ' : '\n\n'), i, how).catch(e => {
			toast(e.message)
			// Nothing typed is ever lost to a failed send.
			back([{ text: t, images: i }], true)
			setExtras(l => [...x, ...l])
		})
	}
	/** Puts messages back into the box. Their pictures are counted after those that are there, and keep to their marks. */
	const back = (list: { text: string; images?: Image[] }[], first?: boolean) => {
		const all = [...images()]
		const said = list.map(m => {
			const t = shift(m.text, all.length)
			all.push(...(m.images ?? []))
			return t
		})
		write((first ? [...said, text()] : [text(), ...said]).filter(Boolean).join('\n\n'))
		setImages(() => all)
	}
	const stop = async () => {
		const r = await rpc(id, 'abort_and_restore_queue')
		const queued: any[] = [...r.steering, ...r.followUp]
		back(queued, true)
	}

	const keys = (e: KeyboardEvent) => {
		if (e.isComposing) return
		if (sug().length) {
			if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
				e.preventDefault()
				return setAt((at() + (e.key === 'ArrowDown' ? 1 : -1) + sug().length) % sug().length)
			}
			if (e.key === 'Tab' || (e.key === 'Enter' && !e.shiftKey && token() !== sug()[at()].insert.trim())) {
				e.preventDefault()
				return take(sug()[at()])
			}
			if (e.key === 'Escape') {
				e.stopPropagation()
				return setSug([])
			}
		}
		if (vimKey(e)) return (e.preventDefault(), e.stopPropagation())
		if (e.key === 'Tab' && ghost()) {
			e.preventDefault()
			rpc(id, 'predict_word_feedback', { text: text(), cursor: text().length, suggestion: ghost(), accepted: true }).catch(() => { })
			write(text() + ghost())
			return predict()
		}
		// On a phone Enter is a new line; the button sends.
		if (e.key === 'Enter' && !e.shiftKey && (e.ctrlKey || e.metaKey || (prefs.enterSends && wide()))) {
			e.preventDefault()
			return send(e.altKey || (e.ctrlKey && running()) ? 'followUp' : undefined)
		}
		if (e.key === 'Escape' && running()) return void act(stop())
		if (e.key === 'ArrowUp' && (past >= 0 || !text()) && prefs.history[past + 1] !== undefined) {
			e.preventDefault()
			return write(prefs.history[++past])
		}
		if (e.key === 'ArrowDown' && past >= 0) {
			e.preventDefault()
			return write(prefs.history[--past] ?? '')
		}
	}

	const dictate = async () => {
		if (dictation()) {
			await rpc(id, 'dictation_stop')
			return
		}
		const before = text()
		setDictation(() => (t: string) => write([before, t].filter(Boolean).join(' ')))
		await rpc(id, 'dictation_start', { captureId: `d${Date.now()}` }).catch(e => {
			setDictation(() => undefined)
			throw e
		})
	}

	const queued = createMemo(() => [
		...p.v.queue.steering.map((t, i) => ({ t, q: 'steering' as const, fixed: i < (p.v.queue.liveSteered ?? 0) })),
		...p.v.queue.followUp.map(t => ({ t, q: 'followUp' as const, fixed: false })),
	])
	const unqueue = async (m: { t: string; q: string }) => {
		const r = await rpc(id, 'remove_queued_message', { message: m.t, queue: m.q })
		if (r.removed) {
			back([{ text: m.t, images: r.images }])
		}
	}
	const widgets = () => Object.entries(p.v.widgets).filter(([k, l]) => l?.length && !added().panels.some(x => x.widget === k))

	return (
		<div class="composer-dock">
			<For each={widgets()}>{([, lines]) => <pre class="widget">{strip(lines.join('\n'))}</pre>}</For>
			<Show when={queued().length}>
				<ul class="queue" aria-label="Queued messages">
					<For each={queued()}>
						{m => (
							<li>
								<small>{m.q === 'steering' ? 'Next step' : 'After this'}</small>
								<span>{m.t}</span>
								<Show when={!m.fixed}>
									<Show when={m.q === 'followUp'}>
										<IconButton icon="arrow-up" size={13} label="Send at the next step instead" onClick={() => act(rpc(id, 'promote_queued_message', { message: m.t }))} />
									</Show>
									<IconButton icon="pencil" size={13} label="Take back and edit" onClick={() => act(unqueue(m))} />
								</Show>
							</li>
						)}
					</For>
				</ul>
			</Show>
			<Tabs v={p.v} tab={tab()} />
			<div ref={box} class="composer" classList={{ shell: shell() }} onDragOver={e => e.preventDefault()} onDrop={e => (e.preventDefault(), act(addFiles(e.dataTransfer?.files ?? [])))}>
				<Well v={p.v} tab={tab()} attach={() => (
					<Attach cwd={p.v.cwd} files={() => filesIn(p.v.cwd)} extras={extras()} onImages={() => picker.click()} onToggle={x => setExtras(l => (l.some(y => y.value === x.value) ? l.filter(y => y.value !== x.value) : [...l, x]))} />
				)} />
				<Presence when={sug().length} in={TRAY.in} out={TRAY.out}>
					<div class="tray suggest" role="listbox" aria-label="Suggestions" id="suggest">
						<For each={sug()}>
							{(s, i) => (
								<div id={`sug-${i()}`} role="option" aria-selected={i() === at()} ref={el => createEffect(() => i() === at() && el.scrollIntoView({ block: 'nearest' }))} onPointerMove={() => setAt(i())} onPointerDown={e => (e.preventDefault(), take(s))}>
									<b>{s.label}</b>
									<span>{s.hint}</span>
									<Show when={s.tag}>
										<small>{s.tag}</small>
									</Show>
								</div>
							)}
						</For>
					</div>
				</Presence>
				<Attached extras={extras()} onExtra={x => setExtras(l => l.filter(y => y !== x))} />
				<div class="entry" classList={{ vim: vi()?.on }}>
					<Show when={ghost() || MAGIC.test(text()) || marks(text()).some(m => m.n < images().length)}>
						<div class="ghost" ref={el => onMount(() => (el.scrollTop = area.scrollTop))}>
							<Chips text={text()} images={images()} write={(t, at) => (write(t, at), area.focus())} plain={t => <Magic text={t} />} />
							<i aria-hidden="true">{ghost()}</i>
						</div>
					</Show>
					<textarea
						ref={area}
						rows="1"
						value={text()}
						aria-label="Message omp"
						aria-controls="suggest"
						aria-activedescendant={sug().length ? `sug-${at()}` : undefined}
						placeholder={p.v.asks.length ? 'Answer above, or say it here' : running() ? wide() ? 'Add something, or press Esc to stop' : 'Add something while omp works' : vibeOn(p.v) ? 'Give a direction' : p.v.st?.planModeEnabled ? 'What should be planned?' : 'What next?'}
						onInput={input}
						onKeyDown={keys}
						on:beforeinput={e => (numbering(e), pics.whole(e))}
						onBlur={() => setTimeout(() => setSug([]), 150)}
						onScroll={e => e.currentTarget.previousElementSibling?.scrollTo(0, e.currentTarget.scrollTop)}
						onPaste={e => {
							const files = [...(e.clipboardData?.files ?? [])]
							if (files.length) {
								e.preventDefault()
								act(addFiles(files))
							}
						}}
					/>
				</div>
				<div class="composer-row">
					<input ref={picker} type="file" accept="image/*" multiple hidden onChange={e => (act(addFiles([...(e.currentTarget.files ?? [])])), (e.currentTarget.value = ''))} />
					<IconButton icon="paperclip" label="Attach a file, folder, image or link" tip="up" active={tab() === 'attach'} onClick={() => (set('current', id), setBoxTab(tab() === 'attach' ? undefined : 'attach'))} />
					<Show when={canPaste()}>
						<IconButton icon="clipboard-paste" label="Paste" tip="up" onClick={() => { const t = phonePaste(); if (!t) return toast('Nothing to paste. Copy something first.'); const [a, b] = [area.selectionStart, area.selectionEnd]; write(text().slice(0, a) + t + text().slice(b), a + t.length); area.focus() }} />
					</Show>
					<IconButton icon="square-slash" label="Commands (/)" tip="up" onClick={() => (ensure(id).then(suggest, e => toast(e.message)), !text() && write('/'), area.focus(), suggest())} />
					<For each={added().buttons}>{b => <IconButton icon={b.icon} label={`${b.name} (${b.from})`} tip="up" onClick={() => act(prompt(id, b.run, []))} />}</For>
					<Show when={p.v.st?.dictationAvailable}>
						<IconButton icon="mic" label={dictation() ? 'Stop dictation' : "Dictate with the computer's microphone"} active={!!dictation()} onClick={() => act(dictate())} />
					</Show>
					<Show when={vi()}>{v => <span class="vim-mode" role="status">{v().on ? 'NORMAL' : 'INSERT'} <b>{v().wait}</b></span>}</Show>
					<span class="spacer" />
					<Show when={wordDoes(MAGIC.exec(text())?.[1] ?? '')} keyed>{does => <span class="chip word" role="status"><i class="spark" aria-hidden="true" />{does}</span>}</Show>
					<Show when={running() && canSend()}>
						<button type="button" class="later" onClick={() => send('followUp')}>After this run</button>
					</Show>
					<Show when={running() && !canSend()} fallback={
						<button type="button" class="send" classList={{ ready: canSend() }} aria-label={running() ? 'Send now' : 'Send'} title={running() ? 'Send now, at the next step' : 'Send'} disabled={!canSend() || state.link !== 'open'} onClick={e => (rippleFrom(e.currentTarget), send())}>
							<Icon name="arrow-up" />
						</button>
					}>
						<button type="button" class="send halt" aria-label="Stop" title="Stop (Esc)" onClick={() => act(stop())}>
							<Icon name="square" size={12} />
						</button>
					</Show>
				</div>
			</div>
		</div>
	)
}
