// What the paperclip opens: files and folders on the computer, images from this device, and links.
import { createEffect, createMemo, createResource, createSignal, For, on, onCleanup, onMount, Show, type JSX } from 'solid-js'
import { mark, marks } from './marks'
import { setLooking } from './panel'
import { Choice } from './parts'
import { act, ask, isDesktop, nameOf, short, state, toast, wide, type Image } from './store'
import { Icon, IconButton, mention, rank } from './ui'

export type Extra = { kind: 'file' | 'folder' | 'link'; value: string }
/** omp reads what is mentioned with @, and opens a web address by itself. */
export const asText = (x: Extra) => (x.kind === 'link' ? x.value : mention(x.value).trim())
/** A web address as it was meant, or nothing. */
export const asLink = (text: string) => {
	const t = text.trim()
	try {
		const url = new URL(/^https?:\/\//i.test(t) ? t : `https://${t}`)
		return !/\s/.test(t) && (url.hostname.includes('.') || url.hostname === 'localhost') ? url.href : undefined
	} catch {}
}

/** Stands where a folder would, for the files that were changed last. */
const RECENT = '\0recent'
const fileLists = new Map<string, Promise<string[]>>()
export const filesIn = (cwd: string) => {
	if (!fileLists.has(cwd)) {
		fileLists.set(cwd, ask<string[]>('files', { cwd }).catch(() => []))
		setTimeout(() => fileLists.delete(cwd), 30_000)
	}
	return fileLists.get(cwd)!
}
/** Pictures from a drop, a paste or the picker. Other files come without their place on disk, so omp could not read them. */
export async function readImages(list: Iterable<File>, add: (i: Image) => void) {
	for (const f of list) {
		if (!f.type.startsWith('image/')) {
			toast(`${f.name}: dropped files come without their place on disk. Add it with the paperclip.`, 'warning')
			continue
		}
		const data = await new Promise<string>(ok => {
			const r = new FileReader()
			r.onload = () => ok((r.result as string).split(',')[1])
			r.readAsDataURL(f)
		})
		add({ type: 'image', data, mimeType: f.type })
	}
}

const PICTURE = /\.(png|jpe?g|gif|webp)$/i
const TYPE: Record<string, string> = { jpg: 'image/jpeg', jpeg: 'image/jpeg' }
/**
 * Files and folders let go over the window. The page itself would only get their contents; the window knows where they are,
 * so pictures go in as pictures and the rest by their place on disk. `box` says which conversation they are meant for.
 */
export function onDropped(cwd: () => string, box: () => HTMLElement, image: (i: Image) => void, extra: (x: Extra) => void) {
	const events = isDesktop && (window as any).__TAURI__?.event
	if (!events) return
	const meant = (p: { x: number; y: number }) => {
		const chat = document.elementFromPoint(p.x / devicePixelRatio, p.y / devicePixelRatio)?.closest('.chat') ?? document.querySelector('.chat')
		return !chat || chat.contains(box())
	}
	const take = async (paths: string[]) => {
		const found = await ask<({ path: string; dir: boolean } | null)[]>('find', { cwd: cwd(), names: paths })
		for (const [i, path] of paths.entries()) {
			const data = !found[i]?.dir && PICTURE.test(path) && (await ask('file', { path }))
			const end = path.split('.').at(-1)!.toLowerCase()
			if (data && data.base64) image({ type: 'image', data: data.base64, mimeType: TYPE[end] ?? `image/${end}` })
			else extra({ kind: found[i]?.dir ? 'folder' : 'file', value: inside(cwd(), path) })
		}
	}
	const show = (on: boolean) => box()?.classList.toggle('dropping', on)
	const hear = [
		events.listen('tauri://drag-over', (e: any) => show(meant(e.payload.position))),
		events.listen('tauri://drag-leave', () => show(false)),
		events.listen('tauri://drag-drop', (e: any) => (show(false), meant(e.payload.position) && act(take(e.payload.paths.slice(0, 50))))),
	]
	onCleanup(() => hear.forEach(h => h.then((off: () => void) => off())))
}
/** Inside the project the short path is enough. */
function inside(cwd: string, path: string) {
	const root = cwd.replace(/[\\/]$/, '') + state.sep
	return path.toLowerCase().startsWith(root.toLowerCase()) ? path.slice(root.length).replaceAll('\\', '/') : path
}

/** Keeps the pictures of a message box at their marks in its text. */
export function atMarks(area: () => HTMLTextAreaElement, text: () => string, write: (text: string, caret: number) => void, images: () => Image[]) {
	let seen = 0
	const place = () => {
		const [n, there] = [images().length, marks(text()).map(m => m.n)]
		for (let i = seen; i < n; i++) {
			if (there.includes(i)) continue
			const [t, at] = [text(), area().selectionStart]
			const put = `${/\S$/.test(t.slice(0, at)) ? ' ' : ''}${mark(i)}${/^\s/.test(t.slice(at)) ? '' : ' '}`
			write(t.slice(0, at) + put + t.slice(at), at + put.length)
		}
		seen = n
	}
	onMount(() => createEffect(on(() => images().length, place)))
	const mine = () => marks(area().value).filter(m => m.n < images().length)
	// The caret never stands inside a mark.
	let last = 0
	const over = () => {
		const el = area()
		if (document.activeElement !== el) return
		const [a, b] = [el.selectionStart, el.selectionEnd]
		const m = mine().find(m => (m.from < a && a < m.to) || (m.from < b && b < m.to))
		if (m) a === b ? el.setSelectionRange(last === m.to ? m.from : m.to, last === m.to ? m.from : m.to) : el.setSelectionRange(Math.min(a, m.from < a && a < m.to ? m.from : a), m.from < b && b < m.to ? m.to : b, el.selectionDirection)
		last = el.selectionStart
	}
	document.addEventListener('selectionchange', over)
	onCleanup(() => document.removeEventListener('selectionchange', over))
	return {
		/** Every picture without a mark gets one, also those that had theirs before. */
		again: () => ((seen = 0), place()),
		/** Deleting beside a mark takes all of it. */
		whole: (e: InputEvent) => {
			const el = area()
			const at = el.selectionStart
			const m = at === el.selectionEnd && mine().find(m => (e.inputType === 'deleteContentBackward' && m.to === at) || (e.inputType === 'deleteContentForward' && m.from === at))
			if (!m) return
			e.preventDefault()
			el.setSelectionRange(m.from, m.to)
			document.execCommand('delete')
		},
	}
}

/** Lies over a message box: a chip on the mark of each picture. A press shows the picture; only the cross takes it out. */
export function Chips(p: { text: string; images: Image[]; write: (text: string, caret: number) => void; plain: (text: string) => JSX.Element }) {
	const parts = createMemo(() => {
		const here = marks(p.text).filter(m => m.n < p.images.length)
		return here.map((m, i) => ({ ...m, before: p.text.slice(here[i - 1]?.to ?? 0, m.from) }))
	})
	const out = (m: { from: number; to: number }) => p.write(p.text.slice(0, m.from) + p.text.slice(m.to).replace(/^ /, ''), m.from)
	return (
		<>
			<For each={parts()}>
				{m => (
					<>
						<span>{p.plain(m.before)}</span>
						<span class="pic">
							{p.text.slice(m.from, m.to)}
							<span class="pic-chip">
								<button type="button" aria-label="Show image" onClick={() => setLooking(p.images[m.n])}><img src={`data:${p.images[m.n].mimeType};base64,${p.images[m.n].data}`} alt="" />Image</button>
								<button type="button" aria-label="Remove image" onPointerDown={e => e.preventDefault()} onClick={() => out(m)}><Icon name="x" size={11} /></button>
							</span>
						</span>
					</>
				)}
			</For>
			<span>{p.plain(p.text.slice(parts().at(-1)?.to ?? 0))}</span>
		</>
	)
}

/** The files, folders and links that go along with the message; a press takes one out again. */
export const Attached = (p: { extras: Extra[]; onExtra: (x: Extra) => void }) => (
	<Show when={p.extras.length}>
		<div class="attached">
			<For each={p.extras}>
				{x => (
					<button type="button" class="extra" aria-label={`Remove ${x.value}`} title={x.value} onClick={() => p.onExtra(x)}>
						<Icon name={x.kind} size={14} />
						<span>{x.kind === 'link' ? x.value.replace(/^https?:\/\/(www\.)?|\/$/g, '') : nameOf(x.value)}</span>
						<Icon name="x" size={12} />
					</button>
				)}
			</For>
		</div>
	</Show>
)

export function Attach(p: { cwd: string; files: () => Promise<string[]>; extras: Extra[]; onToggle: (x: Extra) => void; onImages: () => void }) {
	const [kind, setKind] = createSignal<'file' | 'folder' | 'image' | 'link'>('file')
	const [at, setAt] = createSignal(p.cwd)
	const [q, setQ] = createSignal('')
	const [here] = createResource(() => (at() === RECENT ? false : { path: at() }), ({ path }) => ask('ls', { path }).catch(e => ({ error: e.message, entries: [] })))
	const [places] = createResource(() => ask<{ name: string; path: string }[]>('places').catch(() => []))
	const [recent] = createResource(() => at() === RECENT, () => ask<string[]>('recent', { cwd: p.cwd }).catch(() => []))
	/** Everything below the place that is open; the computer as a whole and the recent files only have their own list. */
	const below = createMemo(() => (at() === RECENT || !at() ? p.cwd : at()))
	const [project] = createResource(() => (q().trim() ? below() : ''), dir => (dir === p.cwd ? p.files() : filesIn(dir)))
	/** In the folder that is listed, which is not yet the one asked for while that loads. */
	const full = (name: string) => { const dir = here.latest?.path ?? at(); return dir ? dir.replace(/[\\/]$/, '') + state.sep + name : name }
	const brief = (path: string) => inside(p.cwd, path)
	const place = () => (at() === RECENT ? 'Recent' : below() === p.cwd ? nameOf(p.cwd) : (places() ?? []).find(x => x.path === at())?.name ?? nameOf(at()))
	const folders = createMemo(() => [...new Set((project() ?? []).flatMap(f => f.split('/').slice(0, -1).map((_, i, all) => all.slice(0, i + 1).join('/'))))])
	type Entry = { value: string; name: string; dir: boolean; hint?: string }
	const rows = createMemo((): Entry[] => {
		const line = (value: string, dir = false) => ({ value, name: nameOf(value), dir, hint: value.split(/[\\/]/).slice(0, -1).join('/') })
		const last = () => (recent.latest ?? []).map(f => line(brief(f)))
		if (at() === RECENT) return q().trim() ? rank(last(), q().trim(), f => f.value) : last()
		if (q().trim()) return rank(kind() === 'folder' ? folders() : project() ?? [], q().trim(), f => f).slice(0, 60).map(f => ({ ...line(f, kind() === 'folder'), value: brief(below().replace(/[\\/]$/, '') + state.sep + f.replaceAll('/', state.sep)) }))
		return (here.latest?.entries ?? []).filter((e: any) => e.dir || kind() === 'file').map((e: any) => ({ value: brief(full(e.name)), name: e.name, dir: e.dir }))
	})
	const has = (value: string) => p.extras.some(x => x.value === value)
	const take = (e: Entry) => p.onToggle({ kind: e.dir ? 'folder' : 'file', value: e.value })
	const enter = (e: Entry) => (setAt(full(e.name)), setQ(''))
	const Field = (f: { icon: string; label: string; onEnter: (el: HTMLInputElement) => void; onInput?: (v: string) => void; value?: string; children?: JSX.Element }) => (
		<label class="find">
			<Icon name={f.icon} size={15} />
			<input ref={el => wide() && onMount(() => el.focus({ preventScroll: true }))} type="text" aria-label={f.label} placeholder={f.label} value={f.value ?? ''} spellcheck={false} autocomplete="off" onInput={e => f.onInput?.(e.currentTarget.value)} onKeyDown={e => e.key === 'Enter' && !e.isComposing && (e.preventDefault(), f.onEnter(e.currentTarget))} />
			{f.children}
		</label>
	)
	const [link, setLink] = createSignal('')
	const addLink = () => {
		const value = asLink(link())
		if (value) (has(value) || p.onToggle({ kind: 'link', value }), setLink(''))
	}
	return (
		<div class="attach">
			<Choice label="What to attach" value={kind()} options={([['file', 'file', 'File'], ['folder', 'folder', 'Folder'], ['image', 'image', 'Image'], ['link', 'link', 'Link']] as const).map(([id, icon, name]) => [id, <><Icon name={icon} size={15} />{name}</>])} onChange={k => (setKind(k), setQ(''), k === 'folder' && at() === RECENT && setAt(p.cwd))} />
			<Show when={kind() === 'file' || kind() === 'folder'}>
				<div class="attach-places" role="group" aria-label="Places">
					<For each={[{ name: 'Project', path: p.cwd }, ...(kind() === 'file' ? [{ name: 'Recent', path: RECENT }] : []), ...(places() ?? [])]}>
						{x => <button type="button" aria-pressed={at() === x.path} title={x.path === RECENT ? 'Changed last, here and in your own folders' : x.path} onClick={() => (setAt(x.path), setQ(''))}>{x.name}</button>}
					</For>
				</div>
				<Field icon="search" label={`Find a ${kind()} in ${place()}`} value={q()} onInput={setQ} onEnter={() => rows()[0] && q().trim() && take(rows()[0])} />
				<Show when={!q().trim() && at() !== RECENT}>
					<div class="attach-at">
						<IconButton icon="arrow-up" size={14} label="Up one folder" onClick={() => setAt(here.latest?.parent ?? '')} />
						<code>{short(at()) || 'Computer'}</code>
						<Show when={kind() === 'folder' && at()}><button type="button" class="link" onClick={() => p.onToggle({ kind: 'folder', value: brief(at()) })}>{has(brief(at())) ? 'Attached' : 'Attach this folder'}</button></Show>
					</div>
				</Show>
				<ul class="attach-list">
					<For each={rows()} fallback={<li class="empty">{here.latest?.error ?? (here.loading || project.loading || recent.loading ? 'Loading…' : q() ? 'Nothing here has that name.' : 'Nothing in here.')}</li>}>
						{e => (
							<li classList={{ on: has(e.value) }}>
								<button type="button" title={e.value} aria-pressed={e.dir && !q().trim() ? undefined : has(e.value)} onClick={() => (e.dir && !q().trim() ? enter(e) : take(e))}>
									<Icon name={e.dir ? 'folder' : 'file'} size={15} /><span>{e.name}</span><small>{e.hint}</small>
									<Show when={has(e.value)} fallback={<Show when={e.dir && !q().trim()}><Icon name="chevron-right" size={13} /></Show>}><Icon name="check" size={14} /></Show>
								</button>
								<Show when={kind() === 'folder' && !q().trim()}><button type="button" class="link" onClick={() => take(e)}>{has(e.value) ? 'Remove' : 'Attach'}</button></Show>
							</li>
						)}
					</For>
				</ul>
			</Show>
			<Show when={kind() === 'image'}>
				<button type="button" class="attach-drop" onClick={p.onImages}><Icon name="image" size={22} /><b>Choose images</b><small>{wide() ? 'Or paste them, or drop them on the box' : 'From your photos or the camera'}</small></button>
			</Show>
			<Show when={kind() === 'link'}>
				<Field icon="link" label="Paste a web address" value={link()} onInput={setLink} onEnter={addLink}><button type="button" class="button small" disabled={!asLink(link())} onClick={addLink}>Add</button></Field>
				<p class="hint">omp opens the page and reads it: docs, an issue, a pull request, a gist.</p>
			</Show>
		</div>
	)
}
