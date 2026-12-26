// omp's plugins: what is installed and what it adds, its switches and settings, and where to get more.
import { createMemo, createResource, createSignal, For, Match, Show, Switch as Pick } from 'solid-js'
import { addedBy, setAdded } from './addons'
import { Island, Lettering } from './line'
import { setOverlay, setShelf, shelf } from './panel'
import { Choice, stand } from './parts'
import { Skills } from './Skills'
import { reveal } from './Names'
import { act, ask, isDesktop, restart, short, state, toast, view, wide } from './store'
import { ago, Dialog, Icon, IconButton, Long, Menu, rank, strip, Switch } from './ui'

type Parts = { skills: string[]; commands: string[]; agents: string[]; servers: string[]; about?: string; desk?: any }
type Plugin = {
	id: string; name: string; from: string; version: string; text?: string; on: boolean; path: string; parts: Parts; extensions: number; scope?: string
	features: Record<string, { description?: string; default?: boolean }>; picked: string[]; settings: boolean
}
type Offer = { id: string; name: string; source: string; description?: string; category?: string; homepage?: string }

const cwd = () => view()?.cwd
const omp = (...args: string[]) =>
	ask<string>('plugin', { cwd: cwd(), args }).catch(e => {
		throw new Error(strip(e.message).replace(/^\W*(Failed to [^:]*: )?(Error: )?/, ''))
	})

/** omp's two kinds of plugin, npm packages and marketplace bundles, as one list. */
export function installedPlugins(raw: any): Plugin[] {
	const npm = raw.npm.map((p: any): Plugin => {
		const features = p.manifest.features ?? {}
		return {
			id: p.name, name: p.manifest.name ?? p.name, from: 'Package', version: p.version, text: p.manifest.description ?? p.parts.about, on: p.enabled, path: p.path, parts: p.parts,
			extensions: p.manifest.extensions?.length ?? 0, features, picked: p.enabledFeatures ?? Object.keys(features).filter(f => features[f].default), settings: !!Object.keys(p.manifest.settings ?? {}).length,
		}
	})
	const market = raw.marketplace.map((p: any): Plugin => {
		const [name, from] = [p.id.slice(0, p.id.lastIndexOf('@')), p.id.slice(p.id.lastIndexOf('@') + 1)]
		const offer = raw.sources.find((s: any) => s.name === from)?.plugins.find((x: any) => x.name === name)
		return { id: p.id, name, from, version: p.entries[0].version, text: p.parts.about ?? offer?.description, on: p.entries[0].enabled !== false, path: p.entries[0].installPath, parts: p.parts, extensions: 0, scope: p.scope, features: {}, picked: [], settings: false }
	})
	return [...npm, ...market].sort((a, b) => a.name.localeCompare(b.name))
}
/** omp forgets the defaults when one feature is switched, and ignores an empty list, so the whole choice is always sent. */
export const featureArgs = (p: Choices, name: string, on: boolean) => {
	const next = on ? [...p.picked, name] : p.picked.filter(f => f !== name)
	return ['features', p.id, ...(next.length ? ['--set', next.join(',')] : ['--disable', Object.keys(p.features).join(',')])]
}
type Choices = { id: string; features: object; picked: string[] }

function PluginSettings(p: { id: string }) {
	const [data, { refetch }] = createResource(() => ask('plugin-settings', { cwd: cwd(), name: p.id }))
	const save = (key: string, value: string) => act(omp('config', 'set', p.id, key, '--', value).finally(refetch))
	return (
		<Show when={!data.error} fallback={<p class="empty">{data.error.message}</p>}>
			<For each={Object.entries<any>(data.latest?.schema ?? {})}>
				{([key, s]) => {
					const saved = () => data.latest!.settings[key]
					const value = () => saved() ?? s.default
					return (
						<div class="setting">
							<span>
								{key}
								<small>{s.description}</small>
							</span>
							<div class="control">
								<Pick
									fallback={
										<input
											type={s.secret ? 'password' : s.type === 'number' ? 'number' : 'text'} min={s.min} max={s.max} step={s.step ?? 'any'} aria-label={key} autocomplete="off" spellcheck={false}
											placeholder={s.secret && saved() === null ? 'Saved, not shown' : s.env ? `Or set ${s.env}` : 'Not set'} value={s.secret ? '' : (value() ?? '')}
											onChange={e => (e.currentTarget.value === '' ? act(omp('config', 'delete', p.id, key).finally(refetch)) : save(key, e.currentTarget.value))}
										/>
									}
								>
									<Match when={s.type === 'boolean'}>
										<Switch label={key} on={!!value()} onChange={v => save(key, String(v))} />
									</Match>
									<Match when={s.type === 'enum'}>
										<Menu label={key} class="select" choices={() => s.values.map((v: string) => ({ label: v, checked: v === value(), run: () => save(key, v) }))}>
											<span>{value() ?? 'Not set'}</span>
											<Icon name="chevron-down" size={13} />
										</Menu>
									</Match>
								</Pick>
								<IconButton icon="rotate-ccw" size={13} label="Back to the plugin's default" class={`reset ${saved() === undefined ? 'unset' : ''}`} onClick={() => act(omp('config', 'delete', p.id, key).finally(refetch))} />
							</div>
						</div>
					)
				}}
			</For>
		</Show>
	)
}

export function Plugins() {
	const [tab, setTab] = [shelf, setShelf]
	const [q, setQ] = createSignal('')
	const [open, setOpen] = createSignal('')
	const [busy, setBusy] = createSignal('')
	const [changed, setChanged] = createSignal(false)
	const [removing, setRemoving] = createSignal('')
	const [checks, setChecks] = createSignal<any[]>()
	const [data, { refetch }] = createResource(() => ask('plugins', { cwd: cwd() }).then(raw => (setAdded(addedBy(raw)), raw)))
	const all = createMemo(() => (data.error || !data.latest ? [] : installedPlugins(data.latest)))
	const shown = createMemo(() => rank(all(), q(), p => `${p.name} ${p.id} ${p.text ?? ''}`))
	const offers = createMemo<Offer[]>(() => (data.error ? [] : (data.latest?.sources ?? []).flatMap((s: any) => s.plugins.map((p: any) => ({ ...p, id: `${p.name}@${s.name}`, source: s.name })))))
	const found = createMemo(() => rank(offers(), q(), p => `${p.name} ${p.category ?? ''} ${p.description ?? ''}`))
	const have = (id: string) => all().some(p => p.id === id)

	/** One change at a time: omp keeps all of this in shared files. */
	const run = async (id: string, args: string[], done?: string) => {
		if (busy()) return
		setBusy(id)
		const ok = await act(omp(...args).then(() => true))
		await refetch()
		setBusy('')
		if (!ok) return
		if (args[0] !== 'marketplace') setChanged(true)
		if (done) toast(done, 'info')
		return true
	}
	const add = async (e: SubmitEvent & { currentTarget: HTMLFormElement }) => {
		e.preventDefault()
		const form = e.currentTarget
		const what = String(new FormData(form).get('source')).trim()
		const market = (e.submitter as HTMLButtonElement).value === 'market'
		if (what && (await run('new', market ? ['marketplace', 'add', what] : ['install', what], market ? 'Marketplace added' : 'Installed'))) {
			form.reset()
			if (!market) setTab('installed')
		}
	}
	const Adds = (p: { of: Plugin }) => {
		const rows = (): [string, string, string[]][] => [['book-open', 'Skills', p.of.parts.skills], ['command', 'Commands', p.of.parts.commands.map(c => `/${c}`)], ['bot', 'Agents', p.of.parts.agents], ['plug', 'MCP servers', p.of.parts.servers], ['panel-left', 'In this app', ['switches', 'buttons', 'panels'].flatMap(k => (p.of.parts.desk?.[k] ?? []).map((x: any) => String(x?.name ?? '')))]]
		return (
			<dl class="adds">
				<For each={rows().filter(r => r[2].length)}>
					{([icon, label, list]) => (
						<div>
							<dt><Icon name={icon} size={14} /> {label}</dt>
							<dd><For each={list}>{x => <span class="tag">{x}</span>}</For></dd>
						</div>
					)}
				</For>
				<Show when={p.of.extensions}>
					<div>
						<dt><Icon name="puzzle" size={14} /> Extension</dt>
						<dd>Runs inside omp, and can add commands, tools and status.</dd>
					</div>
				</Show>
			</dl>
		)
	}
	/** A plugin as its emblem: dots drawn from its name. */
	const Card = (c: { id: string; name: string; text?: string; on?: boolean; note?: string }) => (
		<li class="emblem" classList={{ on: c.on }}>
			<button type="button" class="lit" onClick={() => (setRemoving(''), setOpen(c.id))}>
				<Island seed={c.name} size={44} mood={busy() === c.id ? 'busy' : 'idle'} />
				<b><Long text={c.name} /></b>
				<small>{c.text}</small>
				<Show when={c.note}><small class="emblem-note">{c.note}</small></Show>
			</button>
		</li>
	)
	const mine = () => all().find(p => p.id === open())
	const offer = () => offers().find(p => p.id === open())
	return (
		<section class="page plugins" aria-label="Plugins">
			<header class="page-head">
				<Lettering as="h1" text="plugins" size={wide() ? 42 : 36} draw />
				<Choice label="Show" value={tab()} options={[['installed', `Installed ${all().length || ''}`], ['browse', 'Browse'], ['skills', 'Skills'], ['sources', wide() ? 'Add your own' : 'Add']]} onChange={t => (setTab(t), setQ(''))} />
				<Show when={tab() !== 'sources'} fallback={<span class="find" />}>
					<label class="find big">
						<Icon name="search" size={17} />
						<input type="search" placeholder={tab() === 'browse' ? `Search ${offers().length} plugins` : tab() === 'skills' ? 'Search skills' : 'Search installed'} aria-label="Search plugins" value={q()} onInput={e => setQ(e.currentTarget.value)} />
					</label>
				</Show>
			</header>
			<Show when={changed()}>
				<p class="restart">
					<span>Sessions already open keep the old plugins.</span>
					<Show when={view()?.tab}>
						<button type="button" class="button small" disabled={!!view()!.st?.isStreaming || !!busy()} onClick={() => act(restart(view()!.id).then(() => setOverlay('')))}>Restart this session</button>
					</Show>
				</p>
			</Show>
			<div class="plugin-body" ref={stand(() => ({ quiet: 0.96, radius: 40 }))}>
				<Pick>
					<Match when={tab() === 'skills'}><Skills q={q()} /></Match>
					<Match when={data.error}><p class="empty">{data.error.message}</p></Match>
					<Match when={!data.latest}><p class="empty">Reading your plugins…</p></Match>
					<Match when={tab() === 'installed'}>
						<ul class="emblems">
							<For each={shown().map(p => p.id)} fallback={<li class="empty">{q() ? 'No plugin matches.' : 'Nothing installed yet. Browse has the marketplaces you added.'}</li>}>
								{id => {
									const p = () => all().find(x => x.id === id)
									return <Show when={p()}>{p => <Card id={id} name={p().name} text={p().text ?? p().id} on={p().on} note={p().on ? undefined : 'Off'} />}</Show>
								}}
							</For>
						</ul>
					</Match>
					<Match when={tab() === 'browse'}>
						<ul class="emblems">
							<For each={found().slice(0, 60)} fallback={<li class="empty">{offers().length ? 'No plugin matches.' : 'No marketplace added yet. Add one under “Add your own”.'}</li>}>
								{p => <Card id={p.id} name={p.name} text={p.description} on={have(p.id)} note={have(p.id) ? 'Installed' : undefined} />}
							</For>
						</ul>
						<Show when={found().length > 60}><p class="empty">{found().length - 60} more. Search to narrow the list.</p></Show>
					</Match>
					<Match when={tab() === 'sources'}>
						<form class="plugin-add" onSubmit={add}>
							<label>
								Package, GitHub repository or folder
								<input type="text" name="source" autofocus placeholder="@scope/name, github:user/repo or C:\path" autocomplete="off" spellcheck={false} />
							</label>
							<div class="row-buttons">
								<button class="button primary" value="plugin" disabled={!!busy()}>{busy() === 'new' ? 'Adding…' : 'Install plugin'}</button>
								<button class="button" value="market" disabled={!!busy()}>Add as marketplace</button>
							</div>
						</form>
						<section>
							<h3>Marketplaces</h3>
							<ul class="mode-list">
								<For each={data.latest!.sources} fallback={<li class="empty">None yet.</li>}>
									{(s: any) => (
										<li class="mode-row" classList={{ wait: busy() === s.name }}>
											<Icon name="globe" />
											<div>
												<b>{s.name}</b>
												<p class="file-path" title={s.from}>{s.plugins.length} plugins · updated {ago(Date.parse(s.updated))} · {short(s.from)}</p>
											</div>
											<button type="button" class="button small" disabled={!!busy()} onClick={() => run(s.name, ['marketplace', 'update', s.name], 'List refreshed')}>Refresh</button>
											<button type="button" class="button small danger" classList={{ primary: removing() === s.name }} disabled={!!busy()} onClick={() => (removing() === s.name ? run(s.name, ['marketplace', 'remove', s.name]) : setRemoving(s.name))}>{removing() === s.name ? 'Yes, remove it' : 'Remove'}</button>
										</li>
									)}
								</For>
							</ul>
						</section>
						<section>
							<h3>Health</h3>
							<Show when={checks()} fallback={<button type="button" class="button small" onClick={() => act(omp('doctor', '--json').then(t => setChecks(JSON.parse(t))))}>Check for problems</button>}>
								<ul class="checks">
									<For each={checks()}>
										{c => (
											<li class={c.status}>
												<Icon name={c.status === 'ok' ? 'check' : 'triangle-alert'} size={14} />
												<span><b>{c.name.replace(/^plugin:/, '').replaceAll('_', ' ')}</b> {c.message}</span>
											</li>
										)}
									</For>
								</ul>
							</Show>
						</section>
					</Match>
				</Pick>
			</div>
			<p class="trust">A plugin runs on this computer with your permissions. Install only what you trust.</p>
			<Show when={mine() ?? offer()}>
				<Dialog label={(mine() ?? offer())!.name} onClose={() => setOpen('')} class="plugin">
					<header>
						<Island seed={(mine() ?? offer())!.name} size={wide() ? 104 : 72} mood={busy() === open() ? 'busy' : mine()?.on ? 'done' : 'idle'} />
						<h2>{(mine() ?? offer())!.name}</h2>
						<small>{mine() ? [mine()!.version, mine()!.scope === 'project' ? `${mine()!.from}, this project only` : mine()!.from].join(' from ') : [offer()!.category, offer()!.source].filter(Boolean).join(' from ')}</small>
						<IconButton icon="x" label="Close" onClick={() => setOpen('')} />
						<p>{mine()?.text ?? offer()?.description}</p>
					</header>
					<Show when={mine()} fallback={
						<footer class="row-buttons">
							<button type="button" class="button primary" disabled={!!busy()} onClick={() => run(open(), ['install', open()], `${offer()!.name} is installed`)}>{busy() === open() ? 'Installing…' : 'Install'}</button>
						</footer>
					}>
						{p => (
							<>
								<div class="setting">
									<span>Use this plugin</span>
									<Switch label={`Use ${p().name}`} on={p().on} onChange={on => run(p().id, [on ? 'enable' : 'disable', p().id, ...(p().scope ? ['--scope', p().scope!] : [])])} />
								</div>
								<Adds of={p()} />
								<Show when={Object.keys(p().features).length}>
									<section>
										<h3>Features</h3>
										<For each={Object.entries(p().features)}>
											{([name, f]) => (
												<div class="setting">
													<span>{name}<small>{f.description}</small></span>
													<Switch label={name} on={p().picked.includes(name)} onChange={on => run(p().id, featureArgs(p(), name, on))} />
												</div>
											)}
										</For>
									</section>
								</Show>
								<Show when={p().settings}>
									<section>
										<h3>Settings</h3>
										<PluginSettings id={p().id} />
									</section>
								</Show>
								<footer class="row-buttons">
									<Show when={isDesktop}>
										<button type="button" class="button" onClick={() => reveal(p().path)}>Open in {state.explorer}</button>
									</Show>
									<button type="button" class="button" disabled={!!busy()} onClick={() => run(p().id, ['upgrade', p().id], `${p().name} is up to date`)}>Update</button>
									<button type="button" class="button danger" classList={{ primary: removing() === p().id }} disabled={!!busy()} onClick={() => (removing() === p().id ? run(p().id, ['uninstall', p().id, ...(p().scope ? ['--scope', p().scope!] : [])], 'Removed').then(ok => ok && setOpen('')) : setRemoving(p().id))}>
										{removing() === p().id ? 'Yes, remove it' : 'Remove'}
									</button>
								</footer>
							</>
						)}
					</Show>
				</Dialog>
			</Show>
		</section>
	)
}
