// omp's plugins: what is installed and what it adds, its switches and settings, and where to get more.
import { createEffect, createMemo, createResource, createSignal, For, Match, on, onCleanup, Show, Switch as Pick } from 'solid-js'
import { addedBy, setAdded } from './addons'
import { Island, Lettering } from './line'
import { setShelf, shelf } from './panel'
import { Choice, stand } from './parts'
import { Skills } from './Skills'
import { reveal } from './Names'
import { act, ask, isDesktop, renew, short, state, toast, view, wide } from './store'
import { ago, compact, Copy, Dialog, Icon, IconButton, Long, Menu, rank, strip, Switch } from './ui'

type Parts = { skills: string[]; commands: string[]; agents: string[]; servers: string[]; about?: string; desk?: any; hooks?: boolean; extensions?: number; plugins?: string[] }
type Plugin = {
	id: string; name: string; from: string; version: string; text?: string; on: boolean; path: string; parts: Parts; extensions: number; scope?: string
	features: Record<string, { description?: string; default?: boolean }>; picked: string[]; settings: boolean
}
/** Something the open sites have, not installed yet. */
type Hit = { id: string; kind: 'omp' | 'pi' | 'market'; name: string; text?: string; count?: number }
type About = { name: string; from: string; text?: string; version?: string; by?: string; license?: string; url?: string; stars?: number; weekly?: number; updated?: string; made?: { for: string; extensions: number }; parts?: Parts; missed?: string; args: string[]; line: string; market?: string; plugins?: string[] }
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
	const [from, setFrom] = createSignal('') // the part of the store that is open on its own: `own`, `omp`, `pi`, `market`, or `@` and a marketplace
	const [many, setMany] = createSignal(60)
	const [asked, setAsked] = createSignal('')
	// The open sites are asked once the typing pauses.
	createEffect(on(q, q => {
		const t = setTimeout(() => setAsked(q.trim()), q ? 500 : 0)
		onCleanup(() => clearTimeout(t))
	}))
	createEffect(on([q, from], () => setMany(60)))
	const [removing, setRemoving] = createSignal('')
	const [checks, setChecks] = createSignal<any[]>()
	const [data, { refetch }] = createResource(() => ask('plugins', { cwd: cwd() }).then(raw => (setAdded(addedBy(raw)), raw)))
	const all = createMemo(() => (data.error || !data.latest ? [] : installedPlugins(data.latest)))
	const shown = createMemo(() => rank(all(), q(), p => `${p.name} ${p.id} ${p.text ?? ''}`))
	const offers = createMemo<Offer[]>(() => (data.error ? [] : (data.latest?.sources ?? []).flatMap((s: any) => s.plugins.map((p: any) => ({ ...p, id: `${p.name}@${s.name}`, source: s.name })))))
	const market = () => (from()[0] === '@' ? from().slice(1) : undefined)
	const source = (name?: string) => data.latest?.sources.find((s: any) => s.name === name)
	const [shop] = createResource(() => tab() === 'browse' && !market() && { q: asked() }, a => ask<{ hits: Hit[]; missed: string[] }>('shop', a))
	const hits = () => (shop.error ? [] : (shop.latest?.hits ?? []))
	const found = createMemo(() => rank(offers().filter(o => !market() || o.source === market()), q(), p => `${p.name} ${p.category ?? ''} ${p.description ?? ''}`))
	const have = (id: string) => all().some(p => p.id === id || `npm:${p.id}` === id)
	const added = (id: string) => id.startsWith('github:') && (data.latest?.sources ?? []).some((s: any) => s.from.replace(/\.git$/, '').toLowerCase().endsWith(id.slice(7).toLowerCase()))
	const shelves = createMemo(() => {
		const own = found().map(p => ({ id: p.id, name: p.name, text: p.description, note: have(p.id) ? 'Installed' : market() ? p.category : p.source }))
		const open = (kind: string) => hits().filter(h => h.kind === kind).map(h => ({ id: h.id, name: h.name, text: h.text, note: have(h.id) ? 'Installed' : added(h.id) ? 'Added' : `${compact(h.count ?? 0)} ${kind === 'market' ? 'stars' : 'a week'}` }))
		return [{ kind: 'own', title: 'Your marketplaces', cards: own }, ...(market() ? [] : [{ kind: 'omp', title: 'Made for omp', cards: open('omp') }, { kind: 'pi', title: 'Made for Pi', cards: open('pi') }, { kind: 'market', title: 'More marketplaces', cards: open('market') }])]
			.filter(s => s.cards.length && (!from() || market() || from() === s.kind))
	})

	/** One change at a time: omp keeps all of this in shared files. */
	const run = async (id: string, args: string[], done?: string) => {
		if (busy()) return
		setBusy(id)
		let later = ''
		const ok = await act(omp(...args).then(async () => {
			if (args[0] !== 'marketplace') later = await renew().catch(() => '')
			return true
		}))
		// Its window goes before the plugin leaves the list, or the shop is asked for something that is not there.
		if (ok && args[0] === 'uninstall') setOpen('')
		await refetch()
		setBusy('')
		if (!ok) return
		if (done || later) toast(`${done ?? 'Changed'}${later}`, 'info')
		return true
	}
	const [typed, setTyped] = createSignal('')
	const look = (name: string) => (setFrom(`@${name}`), setQ(''), setTab('browse'), setOpen(''))
	const install = async (a: About) => {
		const market = a.args[0] === 'marketplace'
		if (!(market && source(a.market)) && !(await run(open(), a.args, `${a.market ?? a.name} is ${market ? 'added' : 'installed'}`))) return
		setTyped('')
		setOpen('')
		if (market) a.market ? look(a.market) : (setFrom('own'), setTab('browse'))
		else if (tab() === 'sources') setTab('installed')
	}
	const Adds = (p: { of: Partial<Parts> }) => {
		const rows = (): [string, string, string[]][] => [['book-open', 'Skills', p.of.skills ?? []], ['command', 'Commands', (p.of.commands ?? []).map(c => `/${c}`)], ['bot', 'Agents', p.of.agents ?? []], ['plug', 'MCP servers', p.of.servers ?? []], ['panel-left', 'In this app', ['switches', 'buttons', 'panels'].flatMap(k => (p.of.desk?.[k] ?? []).map((x: any) => String(x?.name ?? '')))], ['puzzle', 'Plugins', p.of.plugins ?? []]]
		return (
			<dl class="adds">
				<For each={rows().filter(r => r[2].length)}>
					{([icon, label, list]) => (
						<div>
							<dt><Icon name={icon} size={14} /> {label}</dt>
							<dd>
								<For each={list.slice(0, 40)}>{x => <span class="tag">{x}</span>}</For>
								<Show when={list.length > 40}><span class="tag">{list.length - 40} more</span></Show>
							</dd>
						</div>
					)}
				</For>
				<Show when={p.of.extensions}>
					<div>
						<dt><Icon name="puzzle" size={14} /> Extension</dt>
						<dd>Runs inside omp, and can add commands, tools and status.</dd>
					</div>
				</Show>
				<Show when={p.of.hooks}>
					<div>
						<dt><Icon name="zap" size={14} /> Hooks</dt>
						<dd>Runs its own commands at certain moments.</dd>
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
	const mine = () => all().find(p => p.id === open() || `npm:${p.id}` === open())
	const card = () => shelves().flatMap(s => s.cards).find(c => c.id === open()) ?? { name: open(), text: '' }
	const [about] = createResource(() => (data.latest && open() && !mine() ? open() : undefined), what => ask<About>('shop-about', { what }))
	const told = () => (about.error || about.loading ? undefined : about())
	return (
		<section class="page plugins" aria-label="Plugins">
			<header class="page-head">
				<Lettering as="h1" text="plugins" size={wide() ? 42 : 36} draw />
				<Choice label="Show" value={tab()} options={[['installed', `Installed ${all().length || ''}`], ['browse', 'Browse'], ['skills', 'Skills'], ['sources', wide() ? 'Add your own' : 'Add']]} onChange={t => (setTab(t), setQ(''), setFrom(''))} />
				<Show when={tab() !== 'sources'} fallback={<span class="find" />}>
					<label class="find big">
						<Icon name="search" size={17} />
						<input type="search" placeholder={tab() === 'browse' ? `Search ${market() ?? 'every plugin'}` : tab() === 'skills' ? 'Search skills' : 'Search installed'} aria-label="Search plugins" value={q()} onInput={e => setQ(e.currentTarget.value)} />
					</label>
				</Show>
			</header>
			<div class="plugin-body" ref={stand(() => ({ quiet: 0.96, radius: 40 }))}>
				<Pick>
					<Match when={tab() === 'skills'}><Skills q={q()} /></Match>
					<Match when={data.error}><p class="empty">{data.error.message}</p></Match>
					<Match when={!data.latest}><p class="empty">Reading your plugins…</p></Match>
					<Match when={tab() === 'installed'}>
						<ul class="emblems">
							<For each={shown().map(p => p.id)} fallback={<li class="empty">{q() ? 'No plugin matches.' : 'Nothing installed yet. Browse has plenty to choose from.'}</li>}>
								{id => {
									const p = () => all().find(x => x.id === id)
									return <Show when={p()}>{p => <Card id={id} name={p().name} text={p().text ?? p().id} on={p().on} note={p().on ? undefined : 'Off'} />}</Show>
								}}
							</For>
						</ul>
					</Match>
					<Match when={tab() === 'browse'}>
						<Show when={from()}>
							<div class="shop-head">
								<button type="button" class="link" onClick={() => setFrom('')}><Icon name="chevron-right" size={14} class="back" /> All</button>
								<h2>{market() ?? shelves()[0]?.title}</h2>
								<Show when={source(market())}>
									{s => (
										<>
											<small>{s().plugins.length} plugins, {short(s().from)}</small>
											<button type="button" class="button small" disabled={!!busy()} onClick={() => run(s().name, ['marketplace', 'update', s().name], 'List refreshed')}>{busy() === s().name ? '…' : 'Refresh'}</button>
										</>
									)}
								</Show>
							</div>
						</Show>
						<For each={shelves().map(s => s.kind)}>
							{kind => {
								const s = () => shelves().find(s => s.kind === kind)
								const few = () => (from() ? many() : wide() ? 8 : 4)
								return (
									<Show when={s()}>
										{s => (
											<section class="shop">
												<Show when={!from()}>
													<h2>
														{s().title}
														<Show when={s().cards.length > few()}><button type="button" class="link" onClick={() => setFrom(kind)}>See all {s().cards.length}</button></Show>
													</h2>
												</Show>
												<ul class="emblems"><For each={s().cards.slice(0, few())}>{c => <Card {...c} on />}</For></ul>
												<Show when={from() && s().cards.length > few()}><button type="button" class="button small" onClick={() => setMany(many() + 60)}>Show more, {s().cards.length - few()} left</button></Show>
											</section>
										)}
									</Show>
								)
							}}
						</For>
						<Show when={!market() && from() !== 'own'}>
							<Show when={!shop.error} fallback={<p class="empty">{shop.error.message}</p>}>
								<Show when={shop.loading}><p class="empty">Looking on npm and GitHub…</p></Show>
								<For each={shop.latest?.missed}>{m => <p class="empty">{m}</p>}</For>
							</Show>
						</Show>
						<Show when={!shelves().length && !shop.loading}><p class="empty">No plugin matches.</p></Show>
					</Match>
					<Match when={tab() === 'sources'}>
						<form class="plugin-add" onSubmit={e => (e.preventDefault(), typed().trim() && setOpen(typed().trim()))}>
							<label>
								Install from anywhere
								<input type="text" value={typed()} onInput={e => setTyped(e.currentTarget.value)} placeholder="A link, a name, a folder, or a line from a README" autocomplete="off" autocapitalize="off" spellcheck={false} />
							</label>
							<div class="row-buttons">
								<button class="button primary" disabled={!!busy() || !typed().trim()}>Install</button>
							</div>
						</form>
						<section>
							<h3>Marketplaces</h3>
							<ul class="mode-list">
								<For each={data.latest!.sources} fallback={<li class="empty">None yet.</li>}>
									{(s: any) => (
										<li class="mode-row" classList={{ wait: busy() === s.name }}>
											<Icon name="globe" />
											<button type="button" class="market" onClick={() => look(s.name)}>
												<b>{s.name}</b>
												<p class="file-path" title={s.from}>{s.plugins.length} plugins · updated {ago(Date.parse(s.updated))} · {short(s.from)}</p>
											</button>
											<button type="button" class="button small" onClick={() => look(s.name)}>Browse</button>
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
			<p class="trust">A plugin runs on {isDesktop ? 'this computer' : 'your computer'} with your permissions. Install only what you trust.</p>
			<Show when={open() && data.latest && tab() !== 'skills'}>
				<Dialog label={mine()?.name ?? told()?.name ?? card().name} onClose={() => setOpen('')} class="plugin">
					<header>
						<Island seed={mine()?.name ?? told()?.name ?? card().name} size={wide() ? 104 : 72} mood={busy() === open() || about.loading ? 'busy' : mine()?.on ? 'done' : 'idle'} />
						<h2>{mine()?.name ?? told()?.name ?? card().name}</h2>
						<small>{mine() ? [mine()!.version, mine()!.scope === 'project' ? `${mine()!.from}, this project only` : mine()!.from].join(' from ') : [told()?.version, told()?.by && `by ${told()!.by}`, told()?.from && `from ${told()!.from}`].filter(Boolean).join(' ')}</small>
						<IconButton icon="x" label="Close" onClick={() => setOpen('')} />
						<p>{mine()?.text ?? told()?.text ?? card().text}</p>
					</header>
					<Show when={mine()} fallback={
						<Show when={told()} fallback={<p class="empty">{about.error?.message ?? 'Looking what is in it…'}</p>}>
							{a => (
								<>
									<p class="facts">{[a().stars != null && `${compact(a().stars)} stars`, a().weekly != null && `${compact(a().weekly)} downloads a week`, a().updated && `changed ${ago(Date.parse(a().updated!)).replace('now', 'a moment')} ago`, a().license && a().license !== 'NOASSERTION' && `${a().license} licence`].filter(Boolean).join(' · ')}</p>
									<Adds of={{ ...a().parts, extensions: a().made?.extensions, plugins: a().plugins }} />
									<Show when={a().missed}><p class="facts">{a().missed}</p></Show>
									<Show when={a().made?.for === 'pi'}><p>Made for Pi. omp reads Pi’s plugins too, but some parts may not work.</p></Show>
									<div class="install-line"><code>{a().line}</code><Copy text={() => a().line} label="Copy the command" /></div>
									<p class="facts">It runs on {isDesktop ? 'this computer' : 'your computer'} with your permissions. Install only what you trust.</p>
									<footer class="row-buttons">
										<button type="button" class="button primary" disabled={!!busy()} onClick={() => install(a())}>
											{a().args[0] !== 'marketplace' ? (busy() === open() ? 'Installing…' : 'Install') : source(a().market) ? 'Browse its plugins' : busy() === open() ? 'Adding…' : 'Add and browse'}
										</button>
										<Show when={a().url}><a class="button" href={a().url} target="_blank" rel="noreferrer">See its source</a></Show>
									</footer>
								</>
							)}
						</Show>
					}>
						{p => (
							<>
								<div class="setting">
									<span>Use this plugin</span>
									<Switch label={`Use ${p().name}`} on={p().on} onChange={on => run(p().id, [on ? 'enable' : 'disable', p().id, ...(p().scope ? ['--scope', p().scope!] : [])])} />
								</div>
								<Adds of={{ ...p().parts, extensions: p().extensions }} />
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
									<button type="button" class="button danger" classList={{ primary: removing() === p().id }} disabled={!!busy()} onClick={() => (removing() === p().id ? run(p().id, ['uninstall', p().id, ...(p().scope ? ['--scope', p().scope!] : [])], 'Removed') : setRemoving(p().id))}>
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
