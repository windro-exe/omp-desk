// The skills omp can use here, and the registry to get more from.
import { createResource, createSignal, For, Show } from 'solid-js'
import { Island } from './line'
import { setOverlay } from './panel'
import { reveal } from './Names'
import { act, ask, isDesktop, renew, setEditorText, state, toast, view, wide } from './store'
import { compact, Dialog, IconButton, Long, rank } from './ui'

type Skill = { name: string; description?: string; baseDir: string; source: string; hide?: boolean }
type Hit = { scope?: string; name: string; version: string; description?: string; weeklyDownloads: number; publisher: { username: string }; deprecated?: string }
const omp = (...args: string[]) => ask<string>('skill', { cwd: view()?.cwd, args })
const spec = (h: Hit) => (h.scope ? `@${h.scope.replace(/^@/, '')}/${h.name}` : h.name)
/** Where omp found it, as `from:reach`. */
const from = (s: string) => {
	const [where, reach] = s.split(':')
	return `From ${where === 'native' ? 'omp' : where}${reach === 'project' ? ', this project' : ''}`
}

export function Skills(p: { q: string }) {
	const [mine, { refetch }] = createResource(() => omp('list', '--json').then(t => JSON.parse(t).skills as Skill[]))
	const [found, setFound] = createSignal<{ q: string; hits: Hit[] }>()
	const [open, setOpen] = createSignal<Skill | Hit>()
	const [busy, setBusy] = createSignal(false)
	const [scripts, setScripts] = createSignal(false)
	const shown = () => rank(mine.error ? [] : (mine.latest ?? []), p.q, s => `${s.name} ${s.description ?? ''}`)
	const run = async (f: () => Promise<unknown>) => {
		setBusy(true)
		await act(f())
		setBusy(false)
	}
	const search = () => run(async () => {
		const q = p.q.trim()
		setFound({ q, hits: JSON.parse(await omp('search', q, '--json')).hits })
	})
	const change = (done: string, ...args: string[]) => run(async () => {
		let later = ''
		try {
			await omp(...args)
			later = await renew().catch(() => '')
		} catch (e: any) {
			// omp wants a yes before it takes a skill that brings programs along.
			if (/--yes|scripts?/i.test(e.message) && !scripts()) return void setScripts(true)
			throw e
		}
		toast(done + later, 'info')
		setOpen()
		await refetch()
	})
	const Card = (c: { of: Skill | Hit; note?: string }) => (
		<li class="emblem on">
			<button type="button" class="lit" onClick={() => (setScripts(false), setOpen(c.of))}>
				<Island seed={c.of.name} size={44} mood="idle" />
				<b><Long text={c.of.name} /></b>
				<small>{c.of.description}</small>
				<Show when={c.note}><small class="emblem-note">{c.note}</small></Show>
			</button>
		</li>
	)
	return (
		<>
			<ul class="emblems">
				<For each={shown()} fallback={<li class="empty">{mine.error ? mine.error.message : mine.loading ? 'Reading your skills…' : p.q ? 'None of your skills matches.' : 'No skills yet.'}</li>}>{s => <Card of={s} note={s.hide ? 'Hidden from omp' : undefined} />}</For>
			</ul>
			<Show when={p.q.trim()}>
				<Show when={found()?.q === p.q.trim()} fallback={<p class="more"><button type="button" class="button" disabled={busy()} onClick={search}>{busy() ? 'Looking…' : `Look for “${p.q.trim()}” in omp’s registry`}</button></p>}>
					<h3 class="more">From omp’s registry</h3>
					<ul class="emblems"><For each={found()!.hits} fallback={<li class="empty">The registry has nothing for “{found()!.q}”.</li>}>{h => <Card of={h} note={h.deprecated ? 'No longer kept up' : `${compact(h.weeklyDownloads)} a week`} />}</For></ul>
				</Show>
			</Show>
			<Show when={open()} keyed>
				{s => (
					<Dialog label={s.name} onClose={() => setOpen()} class="plugin">
						<header>
							<Island seed={s.name} size={wide() ? 104 : 72} mood="done" />
							<h2>{s.name}</h2>
							<small>{'baseDir' in s ? from(s.source) : `${s.version} by ${s.publisher.username}`}</small>
							<IconButton icon="x" label="Close" onClick={() => setOpen()} />
							<p class="long">{s.description}</p>
						</header>
						<Show when={scripts()}><p class="trust">This skill brings programs that run on this computer. Install it only if you trust who made it.</p></Show>
						<footer class="row-buttons">
							<Show when={'baseDir' in s && s} fallback={<button type="button" class="button primary" disabled={busy()} onClick={() => change('Installed', 'install', '-g', ...(scripts() ? ['-y'] : []), spec(s as Hit))}>{busy() ? 'Installing…' : scripts() ? 'Yes, install it' : 'Install'}</button>}>
								{mine => (
									<>
										<Show when={view()}><button type="button" class="button primary" onClick={() => (setOpen(), setOverlay(''), setEditorText({ view: view()!.id, join: 'before', text: `/skill:${s.name} ` }))}>Use it now</button></Show>
										<Show when={isDesktop}><button type="button" class="button" onClick={() => reveal(mine().baseDir)}>Open in {state.explorer}</button></Show>
										<Show when={mine().source.startsWith('skillshare')}><button type="button" class="button danger" disabled={busy()} onClick={() => change('Removed', 'uninstall', '-g', s.name)}>Remove</button></Show>
									</>
								)}
							</Show>
						</footer>
					</Dialog>
				)}
			</Show>
		</>
	)
}
