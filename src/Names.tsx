// Files, folders, commands and local addresses in a conversation: pointing at one underlines it, a click shows what can be done with it.
import { createSignal, onCleanup, Show } from 'solid-js'
import { strip as unmarked } from './marks'
import { askText, see, setPanel } from './panel'
import { download } from './save'
import { command, pathIn, spotAt, spotIn, type Spot } from './spot'
import { act, ask, copyPath, isDesktop, nameOf, newSession, setEditorText, state, toast, wide, type View } from './store'
import { copyText, mention, MenuAt, placeAt, type Choice } from './ui'

type Found = { path: string; dir: boolean; opens: boolean }
type Hit = { v: View; spot: Spot; range: Range; key: string }

export const plain = (p: string) => p.replace(/\\/g, '/').replace(/\/$/, '')
/** A path from the project's folder on; whole when it lies elsewhere. */
export const within = (cwd: string, path: string) => (plain(path).toLowerCase().startsWith(`${plain(cwd).toLowerCase()}/`) ? plain(path).slice(plain(cwd).length + 1) : undefined)
/** What a right click, or a finger that stays, can do with a part of the page. The nearest part that has something to offer answers. */
const offers = new WeakMap<Element, () => Choice[]>()
export const offer = (el: Element, choices: () => Choice[]) => void offers.set(el, choices)
const viewAt = (el: Element) => state.views[el.closest<HTMLElement>('[data-view]')?.dataset.view ?? ''] as View | undefined

/** Puts words of the conversation before what you are about to write. */
export const quote = (v: View, text: string): Choice => ({ label: 'Quote in message', icon: 'quote', run: () => setEditorText({ view: v.id, join: 'after', text: `${unmarked(text).trim().split('\n').map(l => `> ${l}`.trimEnd()).join('\n')}\n\n` }) })
export const copying = (label: string, text: string): Choice => ({ label, icon: 'copy', run: () => copy(text) })
/** On a phone a finger that stays opens the menu, so selecting by letters starts there. */
export const selecting = (el: Element): Choice => !wide() && {
	label: 'Select text',
	icon: 'text-select',
	apart: true,
	run: () => {
		el.classList.add('selecting')
		getSelection()?.selectAllChildren(el)
		const end = (e: Event) => {
			if (el.contains(e.target as Node)) return
			el.classList.remove('selecting')
			document.removeEventListener('pointerdown', end, true)
		}
		document.addEventListener('pointerdown', end, true)
	},
}
/** The words of a reply as they are read, without the bars of its code. */
export function wordsOf(el: Element) {
	const box = document.createElement('div')
	box.style.cssText = 'position:fixed;left:-9999px;width:800px'
	for (const md of el.querySelectorAll(':scope > .md')) box.append(md.cloneNode(true))
	box.querySelectorAll('figcaption').forEach(c => c.remove())
	document.body.append(box)
	const text = box.innerText.trim()
	box.remove()
	return text
}
function offered(at: Element): Choice[] {
	const v = viewAt(at)
	for (let el: Element | null = at; el; el = el.parentElement) {
		if (v && el.matches('figure.code')) {
			const text = el.querySelector('code')!.textContent!
			const line = isDesktop && el.querySelector('[data-run]') && command(text)
			return [copying('Copy code', text), !!line && { label: 'Run in terminal…', icon: 'terminal', run: () => run(v, line) }, quote(v, text), selecting(el.querySelector('pre')!)]
		}
		const list = offers.get(el)?.().filter(c => !!c)
		if (list?.length) return list
	}
	return []
}
export const refer = (v: View, path: string) => setEditorText({ view: v.id, join: 'after', text: mention(within(v.cwd, path) ?? path) })

type Known = { at: number; found: Promise<Found | null>; now?: Found | null }
const known = new Map<string, Known>()
function look(h: Hit): Known {
	const old = known.get(h.key)
	// Files come and go while omp works.
	if (old && Date.now() - old.at < 5000) return old
	if (known.size > 2000) known.clear()
	const name = (h.spot as { name: string }).name
	const one: Known = { at: Date.now(), now: old?.now, found: ask<(Found | null)[]>('find', { cwd: h.v.cwd, names: [state.sep === '\\' ? name.replace(/^\/([a-z])\//i, '$1:/') : name] }).then(r => (one.now = r[0]), () => (one.now = null)) }
	known.set(h.key, one)
	return one
}

/** What the pointer, or the focus, is on. */
function under(el: Element, x: number, y: number): Hit | undefined {
	const v = state.views[el.closest<HTMLElement>('[data-view]')?.dataset.view ?? '']
	if (!v) return
	const range = document.createRange()
	const hit = (spot?: Spot) => spot && { v, spot, range, key: `${v.cwd}\n${JSON.stringify(spot)}` }
	const named = el.closest<HTMLElement>('[data-name]') ?? (el.matches('button') && el.querySelector<HTMLElement>('[data-name]'))
	if (named) {
		range.selectNodeContents(named)
		return hit(pathIn(named.dataset.name!))
	}
	const link = el.closest('.md a')
	if (link) {
		range.selectNodeContents(link)
		const href = link.getAttribute('href') ?? ''
		if (/^(https?|mailto|#)/i.test(href)) return hit(spotIn(href)?.kind === 'site' ? spotIn(href) : undefined)
		try {
			return hit(pathIn(decodeURI(href)))
		} catch {
			return
		}
	}
	const pre = el.closest('pre')
	const code = !pre && el.closest('.md code')
	if (code) {
		range.selectNodeContents(code)
		return hit(spotIn(code.textContent!))
	}
	const caret = pre && document.caretRangeFromPoint(x, y)
	if (!caret || caret.startContainer.nodeType !== 3 || !pre.contains(caret.startContainer)) return
	const text = (caret.startContainer as Text).data
	const start = text.lastIndexOf('\n', caret.startOffset - 1) + 1
	const line = text.slice(start, start + 2000).split('\n')[0]
	const at = spotAt(line, caret.startOffset - start)
	if (!at) return
	range.setStart(caret.startContainer, start + at.from)
	range.setEnd(caret.startContainer, start + at.to)
	// Beside a line the nearest letter counts as pointed at; it is not.
	if ([...range.getClientRects()].some(r => x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)) return hit(at.spot)
}

async function run(v: View, text: string) {
	const line = await askText(`Run this in ${nameOf(v.cwd)}?`, text, 'Run')
	if (line?.trim()) await act(ask('console', { cwd: v.cwd, run: line.trim() }))
}

const copy = (text: string) => act(copyText(text).then(() => toast('Copied', 'info')))
/** The panel opens before it is told what to show: the one that is open now would take it. */
function choices({ v, spot }: Hit, f?: Found | null): Choice[] {
	if (spot.kind === 'site') return [isDesktop && { label: 'Open in browser', icon: 'globe', run: () => act(ask('browse', { url: spot.url })) }, { label: 'Copy', icon: 'copy', run: () => copy(spot.url) }]
	if (spot.kind === 'command') return [isDesktop && { label: 'Run in terminal…', icon: 'terminal', run: () => run(v, spot.command) }, { label: 'Copy', icon: 'copy', run: () => copy(spot.command) }]
	if (!f) return []
	const changed = !f.dir && v.git?.status.split('\n').some(l => l && plain(f.path).endsWith(`/${l.slice(3).split(' -> ').pop()!.replace(/^"|"$/g, '')}`))
	return [
		isDesktop && { label: `Open in ${state.explorer}`, icon: 'folder-open', hint: 'Ctrl click', run: () => reveal(f.path) },
		isDesktop && f.opens && { label: 'Open file', icon: 'external-link', run: () => act(ask('open-file', { path: f.path })) },
		!isDesktop && !f.dir && { label: 'Download', icon: 'download', run: () => act(download(f.path)) },
		{ label: 'View here', icon: 'eye', hint: spot.line ? `line ${spot.line}` : undefined, run: () => (setPanel('files'), see({ path: f.path, dir: f.dir, line: spot.line })) },
		isDesktop && changed && { label: 'See changes', icon: 'file-diff', run: () => (setPanel('changes'), see({ path: f.path, dir: false })) },
		isDesktop && f.dir && { label: 'Open terminal here', icon: 'terminal', run: () => act(ask('console', { cwd: f.path })) },
		isDesktop && f.dir && { label: 'New session here', icon: 'plus', run: () => act(newSession(f.path)) },
		{ label: 'Add to message', icon: 'at-sign', run: () => refer(v, f.path) },
		{ label: 'Copy path', icon: 'copy', run: () => copyPath(f.path) },
	]
}
/** In the program the user has set for folders. */
export const reveal = (path: string) => act(ask('reveal', { path }))

export function Names() {
	const [menu, setMenu] = createSignal<{ at: ReturnType<typeof placeAt>; label: string; choices: Choice[] }>()
	let on = ''
	const mark = (h?: Hit) => {
		if (h) CSS.highlights?.set('name', new Highlight(h.range))
		else CSS.highlights?.delete('name')
		document.documentElement.classList.toggle('on-name', !!h)
	}
	const real = async (h: Hit) => h.spot.kind !== 'path' || !!(await look(h).found)
	const leave = () => on && ((on = ''), mark())
	const move = async (e: PointerEvent) => {
		if (e.pointerType !== 'mouse' || e.buttons || !(e.target instanceof Element)) return
		const h = under(e.target, e.clientX, e.clientY)
		// A row that is itself named does its own thing on a click; its menu is on the right button.
		if (!h || e.target.closest('button[data-name]')) return leave()
		const at = h.key + h.range.startOffset
		if (at === on) return
		leave()
		on = at
		if ((await real(h)) && on === at) mark(h)
	}
	const show = async (h: Hit, x: number, y: number) => {
		const f = h.spot.kind === 'path' ? await look(h).found : undefined
		if (h.spot.kind === 'path' && !f) return
		// Under the words, not over them.
		const r = [...h.range.getClientRects()].find(r => y >= r.top - 4 && y <= r.bottom + 4)
		setMenu({ at: r ? placeAt(x, r.top, x, r.bottom) : placeAt(x, y), label: h.spot.kind === 'path' ? nameOf(f!.path) : h.spot.kind === 'site' ? h.spot.url : h.spot.command, choices: choices(h, f) })
	}
	const click = (e: MouseEvent) => {
		if (held) return ((held = false), e.preventDefault(), e.stopPropagation())
		const el = e.target
		if (!(el instanceof Element) || e.button || !getSelection()?.isCollapsed) return
		const v = state.views[el.closest<HTMLElement>('[data-view]')?.dataset.view ?? '']
		if (v && el.closest('[data-run]')) {
			const text = command(el.closest('figure')!.querySelector('code')!.textContent!)
			return void (text && run(v, text))
		}
		const h = under(el, e.clientX, e.clientY)
		if (!h) return
		const straight = (e.ctrlKey || e.metaKey) && isDesktop && h.spot.kind === 'path'
		// A link to an address opens it; on a finger's tap a row folds, and holding it shows the menu.
		if (!straight && (el.closest('button[data-name], .md a[href^=http i]') || (el.closest('button') && (e as PointerEvent).pointerType !== 'mouse'))) return
		if (h.spot.kind === 'path' && !look(h).now) {
			// Not known yet, as on a phone: nothing else happens on these, so it can wait for the answer.
			if (!el.closest('button')) show(h, e.clientX, e.clientY)
			return
		}
		e.preventDefault()
		e.stopPropagation()
		straight ? reveal(look(h).now!.path) : show(h, e.clientX, e.clientY)
	}
	/** Whether there is a menu for this place. A name that leads nowhere leaves it to what the name stands in. */
	const press = (el: Element, x: number, y: number) => {
		if (!getSelection()?.isCollapsed || el.closest('textarea, input, .selecting, .menu')) return false
		const h = under(el, x, y)
		const own = offered(el)
		if (!h && !own.length) return false
		const r = (h?.range ?? el).getBoundingClientRect()
		// From the keyboard there is no pointer to open it at.
		const [a, b] = [x || r.left, y || r.bottom]
		const rest = () => void (own.length && setMenu({ at: placeAt(a, b), label: 'Actions', choices: own }))
		if (h) real(h).then(yes => (yes ? show(h, a, b) : rest()))
		else rest()
		return true
	}
	/** A finger that stays where it is. What its end would press is not meant. */
	let finger: { x: number; y: number; timer: number } | undefined
	let held = false
	const lift = () => (clearTimeout(finger?.timer), (finger = undefined))
	const down = (e: PointerEvent) => {
		lift()
		held = false
		if (e.pointerType === 'mouse' || !e.isPrimary || !(e.target instanceof Element)) return
		const el = e.target
		const [x, y] = [e.clientX, e.clientY]
		finger = { x, y, timer: window.setTimeout(() => (held = press(el, x, y)), 450) }
	}
	const drift = (e: PointerEvent) => finger && Math.hypot(e.clientX - finger.x, e.clientY - finger.y) > 10 && lift()
	const context = (e: MouseEvent) => {
		if (!(e.target instanceof Element) || (!held && !press(e.target, e.clientX, e.clientY))) return
		if (finger) (lift(), (held = true))
		e.preventDefault()
	}
	const key = (e: KeyboardEvent) => {
		const el = e.target
		if (e.key !== 'Enter' || !(el instanceof Element) || !el.matches('.md code')) return
		const h = under(el, 0, 0)
		if (!h) return
		const r = el.getBoundingClientRect()
		real(h).then(yes => void (yes ? show(h, r.left, r.bottom + 4) : toast('This is not on the computer', 'info')))
	}
	const all = [['pointermove', move], ['click', click], ['contextmenu', context], ['keydown', key], ['scroll', leave], ['pointerdown', down], ['pointermove', drift], ['pointerup', lift], ['pointercancel', lift]] as [string, EventListener][]
	for (const [name, f] of all) document.addEventListener(name, f, true)
	onCleanup(() => all.forEach(([name, f]) => document.removeEventListener(name, f, true)))
	return <Show when={menu()} keyed>{m => <MenuAt label={m.label} at={m.at} choices={m.choices} onClose={() => setMenu()} />}</Show>
}
