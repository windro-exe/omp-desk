// The Markdown files omp takes its instructions from, and those of a project, to read and change.
import { createEffect, createResource, createSignal, For, on, Show } from 'solid-js'
import { place, setOverlay, setPlace } from '../panel'
import { act, ask, nameOf, recentFolders, short, state, toast, view } from '../store'
import { Icon, Long, Menu } from '../ui'

type Note = { group: string; name: string; text: string; path: string; at: number | null }
type Draft = { text: string; at: number | null }
/** What was typed and not saved yet, by its file. It waits here while you look elsewhere. */
const [drafts, setDrafts] = createSignal<Record<string, Draft>>({})
const keep = (path: string, d?: Draft) => setDrafts(({ [path]: _, ...rest }) => (d ? { ...rest, [path]: d } : rest))
const [chosen, setChosen] = createSignal<string>()
/** Asked for from the project: its files stand first. */
const [first, setFirst] = createSignal(false)
export const instruct = (cwd: string) => (setChosen(cwd), setFirst(true), setPlace('instructions'), setOverlay('settings'))
const project = () => (c => (c === state.home ? '' : c))(chosen() ?? view()?.cwd ?? recentFolders().find(f => f !== state.home) ?? '')

export function Instructions() {
	const [notes, { refetch }] = createResource(project, cwd => ask<Note[]>('notes', { cwd }), { initialValue: [] })
	const all = () => (notes.error ? [] : (notes.latest ?? []))
	const open = () => place().slice('instructions/'.length)
	const late = (g: string) => +(first() && /^(Everywhere|Your agents)$/.test(g))
	const groups = () => [...new Set(all().map(n => n.group))].sort((a, b) => late(a) - late(b))
	createEffect(on(open, o => o || refetch(), { defer: true }))
	return (
		<Show when={open() ? all().find(n => n.path === open()) : undefined} keyed fallback={
			<div class="notes">
				<Show when={notes.error}><p class="empty">{notes.error.message}</p></Show>
				<For each={groups()} fallback={<Show when={notes.loading}><p class="empty">Looking for files…</p></Show>}>{g => (
					<section>
						<header>
							<h3>{g}</h3>
							<Show when={g === 'This project'}>
								<Menu class="sx-drop" label="Project" choices={() => recentFolders().filter(f => f !== state.home).slice(0, 12).map(f => ({ label: nameOf(f), checked: f === project(), run: () => setChosen(f) }))}><span>{nameOf(project())}</span><Icon name="chevron-down" size={14} /></Menu>
							</Show>
						</header>
						<ul><For each={all().filter(n => n.group === g)}>{n => (
							<li><button type="button" onClick={() => setPlace(`instructions/${n.path}`)}>
								<Icon name={n.at ? 'file' : 'file-plus'} size={17} />
								<span><b><Long text={n.name} /></b><Show when={n.text}><small>{n.text}</small></Show></span>
								<Show when={drafts()[n.path]} fallback={<Show when={!n.at}><em>Not there yet</em></Show>}><em class="unsaved">Not saved</em></Show>
								<Icon name="chevron-right" size={15} />
							</button></li>
						)}</For></ul>
					</section>
				)}</For>
			</div>
		}>{n => <Editor n={n} cwd={project()} />}</Show>
	)
}

function Editor(p: { n: Note; cwd: string }) {
	const [file, { mutate }] = createResource(() => ask<Draft>('note', { cwd: p.cwd, path: p.n.path }))
	const [busy, setBusy] = createSignal(false)
	const draft = () => drafts()[p.n.path]
	const text = () => draft()?.text ?? (file.error ? '' : (file()?.text ?? ''))
	const type = (text: string) => keep(p.n.path, text === file()!.text ? undefined : { text, at: draft()?.at ?? file()!.at })
	const save = async () => {
		const d = draft()
		if (!d || busy()) return
		setBusy(true)
		await act(ask<Draft>('note-save', { cwd: p.cwd, path: p.n.path, ...d }).then(now => {
			mutate(now)
			// What was typed meanwhile goes on from the saved one.
			keep(p.n.path, draft() && draft()!.text !== d.text ? { text: draft()!.text, at: now.at } : undefined)
			toast(now.at ? (p.n.text ? 'Saved. New sessions use it.' : 'Saved') : 'Emptied, so the file is in the Recycle Bin.', 'info')
		}))
		setBusy(false)
	}
	const undo = () => { keep(p.n.path); act(ask<Draft>('note', { cwd: p.cwd, path: p.n.path }).then(mutate)) }
	return (
		<div class="note-page">
			<h1><Long text={p.n.name} /></h1>
			<Show when={p.n.text}><p>{p.n.text}</p></Show>
			<Show when={!file.error} fallback={<p class="empty">{file.error.message}</p>}>
				<textarea aria-label={p.n.name} placeholder="Nothing in it yet. Write here." spellcheck={false} disabled={!file()} value={text()} onInput={e => type(e.currentTarget.value)} onKeyDown={e => (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's' && (e.preventDefault(), save())} />
				<footer>
					<small><Long text={short(p.n.path)} /></small>
					<Show when={draft()}><button type="button" class="button" disabled={busy()} onClick={undo}>Undo changes</button></Show>
					<button type="button" class="button primary" disabled={!draft() || busy()} onClick={save}>{busy() ? 'Saving…' : 'Save'}</button>
				</footer>
			</Show>
		</div>
	)
}
