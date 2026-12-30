import { createEffect, createSignal, For, onCleanup, onMount, Show, type JSX, type ParentProps } from 'solid-js'
import { Portal } from 'solid-js/web'

const files = import.meta.glob<string>(
	'../node_modules/lucide-static/icons/{trash-2,refresh-cw,arrow-right,scan-qr-code,pause,clock,mic-off,radio,video,crosshair,brush-cleaning,scale,git-commit-horizontal,bell,map,history,audio-lines,message-square,archive,arrow-down,arrow-up,at-sign,bot,brain,check,chevron-down,chevron-right,circle-alert,circle-dot,command,copy,corner-down-right,ellipsis,external-link,file,file-diff,file-pen,file-plus,file-search,quote,scissors,clipboard-paste,text-select,columns-2,files,folder,folder-open,folder-plus,folder-search,gauge,git-branch,git-fork,globe,hourglass,image,keyboard,key-round,layers,link,list-todo,list-tree,maximize-2,message-circle-question-mark,mic,minus,palette,panel-left,panel-right,paperclip,pencil,pin,pin-off,plug,plus,rotate-ccw,search,settings,shield-question-mark,square-slash,smartphone,sparkles,square,square-terminal,tag,target,terminal,triangle-alert,undo-2,wrench,x,zap,clipboard-list,turtle,user-round,wifi-off,repeat,eye,monitor,cpu,book-open,download,sliders-horizontal,hard-drive,puzzle,info,play,octagon-alert,lightbulb,scroll-text}.svg',
	{ query: '?raw', import: 'default', eager: true },
)
const icons = Object.fromEntries(Object.entries(files).map(([p, svg]) => [p.split('/').pop()!.slice(0, -4), svg.replace(/^[\s\S]*?<svg[^>]*>/, '').replace('</svg>', '')]))

/** An icon by name; the plug-in piece for one the app does not carry. */
export const iconOr = (name: unknown) => (typeof name === 'string' && Object.hasOwn(icons, name) ? name : 'puzzle')

export const Icon = (p: { name: string; size?: number; class?: string }) => (
	<svg class={`icon ${p.class ?? ''}`} width={p.size ?? 16} height={p.size ?? 16} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" innerHTML={icons[p.name] ?? ''} />
)

export const IconButton = (p: { icon: string; label: string; onClick: (e: MouseEvent) => void; active?: boolean; disabled?: boolean; class?: string; size?: number; tip?: 'up' | 'down' | 'right' }) => (
	<button type="button" class={`icon-button ${p.class ?? ''}`} classList={{ active: p.active }} aria-label={p.label} aria-pressed={p.active} data-tip={p.label} data-side={p.tip} disabled={p.disabled} onClick={p.onClick}>
		<Icon name={p.icon} size={p.size} />
	</button>
)

/** The one hover label of the app. It sits above everything, never leaves the window, and stays inside the open session list. */
export function Tip() {
	let el!: HTMLDivElement
	let on: HTMLElement | undefined
	let timer = 0
	const hide = () => (clearTimeout(timer), (on = undefined), el.matches(':popover-open') && el.hidePopover())
	const show = () => {
		if (!on?.isConnected || on.getAttribute('aria-expanded') === 'true') return
		// A row repeats its own name, so it only needs a label when the name is cut off.
		const cut = on.querySelector('b, span:not(:has(*))')
		if ('cut' in on.dataset && cut?.clientWidth && cut.scrollWidth <= cut.clientWidth) return
		const r = on.getBoundingClientRect()
		const home = on.closest('.side')?.getBoundingClientRect()
		const room = home && home.width > 160 ? home : { left: 0, right: innerWidth }
		el.textContent = on.dataset.tip!
		el.style.maxWidth = `${Math.min(340, room.right - room.left - 16)}px`
		el.showPopover()
		const [w, h] = [el.offsetWidth, el.offsetHeight]
		const side = on.dataset.side === 'right' && r.right + 9 + w < innerWidth ? 'right' : on.dataset.side === 'up' ? (r.top > h + 14 ? 'up' : 'down') : r.bottom + h + 14 < innerHeight ? 'down' : 'up'
		const x = side === 'right' ? r.right + 9 : Math.max(room.left + 8, Math.min(room.right - 8 - w, r.left + (r.width - w) / 2))
		const y = side === 'right' ? r.top + (r.height - h) / 2 : side === 'up' ? r.top - h - 7 : r.bottom + 7
		el.dataset.from = side
		el.style.translate = `${Math.round(x)}px ${Math.round(Math.max(8, Math.min(innerHeight - h - 8, y)))}px`
	}
	const at = (e: Event, wait: number) => {
		const b = (e.target as Element).closest?.<HTMLElement>('[data-tip]') ?? undefined
		if (b === on) return
		hide()
		if (b) ((on = b), (timer = window.setTimeout(show, wait)))
	}
	onMount(() => {
		const off = new AbortController()
		const listen = (name: string, f: (e: any) => void) => addEventListener(name, f, { capture: true, passive: true, signal: off.signal })
		listen('pointerover', e => e.pointerType !== 'touch' && at(e, 350))
		listen('focusin', e => e.target.matches?.(':focus-visible') && at(e, 0))
		for (const name of ['pointerdown', 'scroll', 'keydown', 'blur']) listen(name, hide)
		onCleanup(() => (off.abort(), hide()))
	})
	return <div ref={el} popover="manual" class="tip" aria-hidden="true" />
}

/** Someone is writing: nothing that appears may take the keyboard, or their next key would answer it. */
export const typing = () => !!document.activeElement?.matches('textarea, input')

/** How omp's messages refer to a project file. */
export const mention = (path: string) => `@${/\s/.test(path) ? `"${path}"` : path} `

/** A modal built on the platform dialog, which brings focus trapping and Escape with it. */
export function Dialog(p: ParentProps<{ label: string; onClose: () => void; class?: string }>) {
	let el!: HTMLDialogElement
	onMount(() => {
		el.tabIndex = -1
		el.showModal()
		if (!el.querySelector('[autofocus]')) el.focus() // not the close button, which comes first
	})
	return (
		<Portal>
			<dialog
				ref={el}
				aria-label={p.label}
				class={p.class}
				onCancel={e => (e.preventDefault(), p.onClose())}
				onPointerDown={e => e.target === el && p.onClose()}
			>
				<div class="dialog-body">{p.children}</div>
			</dialog>
		</Portal>
	)
}

export type Choice = { label: string; hint?: string; icon?: string; checked?: boolean; danger?: boolean; /** A line stands above it: another kind of thing begins. */ apart?: boolean; run: () => void } | false | undefined

/** Where a menu opens from a point: towards the middle of the window. */
export const placeAt = (left: number, top: number, right = left, bottom = top) => {
	const [up, end] = [top > innerHeight / 2, left > innerWidth / 2]
	return { [end ? 'right' : 'left']: `${end ? innerWidth - right : left}px`, [up ? 'bottom' : 'top']: `${up ? innerHeight - top + 6 : bottom + 6}px` }
}

/** The open list of a menu; arrow keys move, Escape closes. */
export function MenuAt(p: { label: string; at: JSX.CSSProperties; choices: Choice[]; by?: HTMLElement; onClose: () => void }) {
	let list!: HTMLDivElement
	const before = document.activeElement
	const close = (refocus = true) => (p.onClose(), refocus && ((p.by ?? before) as HTMLElement | null)?.focus({ preventScroll: true }))
	const outside = (e: PointerEvent) => !list.contains(e.target as Node) && !p.by?.contains(e.target as Node) && close(false)
	document.addEventListener('pointerdown', outside)
	onCleanup(() => document.removeEventListener('pointerdown', outside))
	onMount(() => queueMicrotask(() => (list.querySelector<HTMLElement>('[aria-checked=true]') ?? list.querySelector<HTMLElement>('button'))?.focus()))
	const keys = (e: KeyboardEvent) => {
		const all = [...list.querySelectorAll('button')]
		const i = all.indexOf(document.activeElement as HTMLButtonElement)
		if (e.key === 'ArrowDown') all[(i + 1) % all.length].focus()
		else if (e.key === 'ArrowUp') all[(i - 1 + all.length) % all.length].focus()
		else if (e.key === 'Escape') close()
		else return
		e.preventDefault()
		e.stopPropagation()
	}
	return (
		<Portal mount={p.by?.closest('dialog') ?? document.body}>
			<div ref={list} class="menu" role="menu" aria-label={p.label} onKeyDown={keys} style={p.at}>
				<For each={p.choices.filter(c => !!c)}>
					{c => (
						<button type="button" role={c.checked === undefined ? 'menuitem' : 'menuitemradio'} aria-checked={c.checked} classList={{ danger: c.danger, apart: c.apart }} onClick={() => (close(), c.run())}>
							<Show when={c.icon}>
								<Icon name={c.icon!} size={15} />
							</Show>
							<span>{c.label}</span>
							<Show when={c.hint}>
								<small>{c.hint}</small>
							</Show>
							<Show when={c.checked}>
								<Icon name="check" size={14} />
							</Show>
						</button>
					)}
				</For>
			</div>
		</Portal>
	)
}

/** Opens under its button. */
export function Menu(p: { label: string; choices: () => Choice[]; class?: string; children: JSX.Element; disabled?: boolean }) {
	const [at, setAt] = createSignal<JSX.CSSProperties>()
	let button!: HTMLButtonElement
	const open = () => {
		const r = button.getBoundingClientRect()
		setAt(placeAt(r.left, r.top, r.right, r.bottom))
	}
	return (
		<>
			<button ref={button} type="button" class={p.class} aria-label={p.label} title={p.label} aria-haspopup="menu" aria-expanded={!!at()} disabled={p.disabled} onClick={e => (e.stopPropagation(), at() ? setAt() : open())}>
				{p.children}
			</button>
			<Show when={at()}>{a => <MenuAt label={p.label} at={a()} choices={p.choices()} by={button} onClose={() => setAt()} />}</Show>
		</>
	)
}

/** A search box over a list, driven entirely from the keyboard if you like. */
export function Picker<T>(p: {
	label: string
	placeholder: string
	items: (query: string) => T[]
	row: (item: T) => JSX.Element
	/** The name of the group an entry belongs to; it stands over the first of them. */
	group?: (item: T) => string
	onPick: (item: T, e: Event) => void
	onClose: () => void
	onMove?: (item: T) => void
	empty?: string
	footer?: JSX.Element
	initial?: number
}) {
	const [q, setQ] = createSignal('')
	const [i, setI] = createSignal(p.initial ?? 0)
	const items = () => p.items(q())
	let list!: HTMLDivElement
	createEffect(() => {
		const item = items()[i()]
		const n = i()
		// The first run comes before the dialog is on screen, where nothing can scroll.
		requestAnimationFrame(() => (n ? list?.querySelector(`#pick-${n}`)?.scrollIntoView({ block: 'nearest' }) : list?.scrollTo(0, 0)))
		if (item !== undefined) p.onMove?.(item)
	})
	const keys = (e: KeyboardEvent) => {
		const n = items().length
		if (e.key === 'ArrowDown') setI(v => (v + 1) % Math.max(n, 1))
		else if (e.key === 'ArrowUp') setI(v => (v - 1 + n) % Math.max(n, 1))
		else if (e.key === 'PageDown') setI(v => Math.min(v + 8, n - 1))
		else if (e.key === 'PageUp') setI(v => Math.max(v - 8, 0))
		else if (e.key === 'Enter' && items()[i()] !== undefined) p.onPick(items()[i()], e)
		else return
		e.preventDefault()
	}
	return (
		<Dialog label={p.label} onClose={p.onClose} class="picker">
			<label class="picker-search">
				<Icon name="search" />
				<input autofocus type="text" role="combobox" aria-expanded="true" aria-controls="picker-list" aria-activedescendant={`pick-${i()}`} aria-label={p.label} placeholder={p.placeholder} value={q()} onKeyDown={keys} onInput={e => (setQ(e.currentTarget.value), setI(0))} spellcheck={false} />
			</label>
			<div ref={list} class="picker-list" id="picker-list" role="listbox" aria-label={p.label}>
				<For each={items()} fallback={<p class="empty">{p.empty ?? 'Nothing matches.'}</p>}>
					{(item, n) => (
						<>
							<Show when={p.group && (!n() || p.group(items()[n() - 1]) !== p.group(item))}><h3 role="presentation">{p.group!(item)}</h3></Show>
							<div id={`pick-${n()}`} role="option" aria-selected={n() === i()} class="pick" onPointerMove={() => setI(n())} onClick={e => p.onPick(item, e)}>
								{p.row(item)}
							</div>
						</>
					)}
				</For>
			</div>
			{p.footer}
		</Dialog>
	)
}

/** Characters of `q` in order; earlier and tighter matches score higher. 0 means no match. */
export function score(text: string, q: string) {
	if (!q) return 1
	const t = text.toLowerCase()
	const query = q.toLowerCase()
	const whole = t.indexOf(query)
	if (whole >= 0) return 1000 - whole - t.length / 100
	let at = -1
	let gaps = 0
	for (const c of query) {
		if (c === ' ') continue
		const next = t.indexOf(c, at + 1)
		if (next < 0) return 0
		gaps += next - at - 1
		at = next
	}
	return Math.max(1, 500 - gaps * 4 - t.length / 100)
}
/** Puts what was found under its groups, the group with the best find first, and takes `most` of each. */
export const byGroup = <T extends { group: string }>(list: T[], most: number) =>
	[...new Set(list.map(x => x.group))].flatMap(g => list.filter(x => x.group === g).slice(0, most))
/** Best first. Letters found here and there only count when nothing has the words themselves. */
export const rank = <T,>(list: T[], q: string, text: (t: T) => string) => {
	if (!q) return list
	const whole = list.filter(x => text(x).toLowerCase().includes(q.toLowerCase()))
	return (whole.length ? whole : list).map(x => [score(text(x), q), x] as const).filter(x => x[0] > 0).sort((a, b) => b[0] - a[0]).map(x => x[1])
}

export const Switch = (p: { label: string; on: boolean; onChange: (v: boolean) => void }) => (
	<button type="button" class="switch" role="switch" aria-checked={p.on} aria-label={p.label} onClick={() => p.onChange(!p.on)}>
		<i />
	</button>
)

export function Copy(p: { text: () => string; label?: string }) {
	const [done, setDone] = createSignal(false)
	const copy = async () => {
		await copyText(p.text())
		setDone(true)
		setTimeout(() => setDone(false), 1200)
	}
	return <IconButton icon={done() ? 'check' : 'copy'} label={done() ? 'Copied' : (p.label ?? 'Copy')} size={14} onClick={copy} />
}
/** The phone app's clipboard reader, handed in by the WebView (Shelf.java); a browser has none and keeps its own paste menu. */
const clipboardShelf = (globalThis as { ompShelf?: { paste?: () => string } }).ompShelf
export const canPaste = () => !!clipboardShelf?.paste
export const phonePaste = () => clipboardShelf?.paste?.() ?? ''

export async function copyText(text: string) {
	if (navigator.clipboard && isSecureContext) return navigator.clipboard.writeText(text)
	// The phone's browser route is plain HTTP, where the clipboard API is off.
	const t = Object.assign(document.createElement('textarea'), { value: text })
	document.body.append(t)
	t.select()
	document.execCommand('copy')
	t.remove()
}

export const compact = (n = 0) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e4 ? `${Math.round(n / 1e3)}k` : n >= 1e3 ? `${(n / 1e3).toFixed(1)}k` : `${Math.round(n)}`)
export const money = (n = 0) => `$${n < 1 ? n.toFixed(3) : n.toFixed(2)}`
export const duration = (ms = 0) => (ms < 1000 ? `${Math.round(ms)}ms` : ms < 60_000 ? `${(ms / 1000).toFixed(1)}s` : `${Math.floor(ms / 60_000)}m ${Math.round((ms % 60_000) / 1000)}s`)
export function ago(t: number) {
	const s = (Date.now() - t) / 1000
	return s < 60 ? 'now' : s < 3600 ? `${Math.floor(s / 60)}m` : s < 86400 ? `${Math.floor(s / 3600)}h` : s < 86400 * 30 ? `${Math.floor(s / 86400)}d` : new Date(t).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}
/** Terminal colour codes mean nothing here. */
export const strip = (s = '') => s.replace(/\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07]*(?:\x07|\x1b\\)/g, '').replace(/\r(?!\n)/g, '\n')

/** Long names, paths and addresses may only break where a new part starts, never inside a word. */
const JOINTS = /(?<=[./\\_:=@-])(?=\w)|(?<=[a-z\d])(?=[A-Z])/
export const Long = (p: { text?: string }) => <For each={(p.text ?? '').split(/(\S{10,})/).flatMap((x, i) => (i % 2 ? x.split(JOINTS).flatMap(y => [null, y]) : x))}>{x => x ?? <wbr />}</For>
