// Providers in the settings: who is connected, how much is left, and everything omp lets you set for one of them.
import { createEffect, createMemo, createResource, createSignal, For, on, onCleanup, onMount, Show, type JSX } from 'solid-js'
import { Asks } from '../Asks'
import { saveSetting } from '../Commands'
import { Logo } from '../dots'
import { cost, ROLES, type Listed } from '../Models'
import { Limits } from '../Overlays'
import { place, setPlace } from '../panel'
import { Choice, LEVELS } from '../parts'
import { act, ask, closeView, ensure, rpc, SERVICE, service, setView, state, toast } from '../store'
import { compact, Icon, Long, Menu, rank, Switch } from '../ui'
import { lookUp, spent } from '../usage'
import { all, CATS, list, models, ownerOf, reloadModels, val } from './catalogue'
import { Row, Rows } from './rows'

/** "Anthropic (Claude Pro/Max)" reads better as a name and a detail. */
const named = (name: string) => /^(.*?) \((.*)\)$/.exec(name.replaceAll(') (', ', '))?.slice(1) ?? [name, '']
type Known = { id: string; name: string; login: boolean; ready: boolean; models: Listed[] }
const POPULAR = ['anthropic', 'openai-codex', 'google', 'openrouter', 'github-copilot', 'xai', 'deepseek', 'ollama-cloud']
const KINDS: [string, string][] = [['openai', 'OpenAI style'], ['anthropic', 'Anthropic style'], ['ollama', 'Ollama'], ['lm-studio', 'LM Studio'], ['llama.cpp', 'llama.cpp']]
/** What omp's models.yml wants for a server of each kind. Without a list of models, omp asks the server for one. */
export const entryFor = (kind: string, url: string, key: string, names: string[]) => ({
	baseUrl: url,
	...(kind === 'openai' || kind === 'anthropic' ? { api: kind === 'openai' ? 'openai-completions' : 'anthropic-messages' } : { type: kind }),
	...(key ? { apiKey: key } : { auth: 'none' }),
	...(names.length ? { models: names.map(id => ({ id })) } : { discovery: { type: kind === 'openai' || kind === 'anthropic' ? 'openai-models-list' : kind } }),
})
const paused = (id: string) => list('disabledProviders').includes(id)
const without = (id: string, key: string) => list(key).filter(x => x !== id)

export function Providers() {
	const [known, { refetch }] = createResource(async () => {
		await service()
		return (await rpc(SERVICE, 'get_login_providers')).providers as { id: string; name: string; authenticated: boolean; available: boolean }[]
	})
	const [usage, { refetch: recount }] = createResource(() => lookUp().then(u => u.reports as any[], () => []))
	const [own, { refetch: reown }] = createResource(() => ask<{ id: string; url: string; keyed: boolean }[]>('services').catch(() => []))
	onCleanup(() => state.views[SERVICE] && closeView(SERVICE))

	const everyone = createMemo((): Known[] => {
		const by = Map.groupBy(models() ?? [], m => m.provider)
		const signed = known.error ? [] : (known.latest ?? [])
		const rest = [...new Set([...by.keys(), ...(own.latest ?? []).map(o => o.id)])].filter(id => !signed.some(k => k.id === id)) // your own server stays in sight while it gives no models
		return [
			...signed.map(k => ({ id: k.id, name: k.name, login: k.available, ready: k.authenticated || by.has(k.id), models: by.get(k.id) ?? [] })),
			...rest.map(id => ({ id, name: id, login: false, ready: true, models: by.get(id) ?? [] })),
		]
	})
	const ready = createMemo(() => everyone().filter(p => p.ready || paused(p.id)))
	const [q, setQ] = createSignal('')
	const [more, setMore] = createSignal(false)
	const others = createMemo(() => {
		const left = everyone().filter(p => p.login && !p.ready && !paused(p.id))
		return q().trim() ? rank(left, q().trim(), p => `${p.name} ${p.id}`) : more() ? [...left].sort((a, b) => a.name.localeCompare(b.name)) : POPULAR.map(id => left.find(p => p.id === id)).filter(p => !!p)
	})
	const at = () => place().split('/')[1]
	const left = (id: string) => {
		const used = (usage.latest ?? []).filter(r => r.provider === id).flatMap(r => r.limits).map(spent).filter(Number.isFinite)
		return used.length ? Math.max(0, 1 - Math.max(...used)) : undefined
	}
	const after = () => Promise.all([refetch(), reloadModels(), recount()])
	return (
		<Show when={everyone().find(p => p.id === at())} keyed={false} fallback={
			<>
				<section class="pv-part" aria-labelledby="pv-on">
					<h3 id="pv-on">Connected</h3>
					<ul class="pv-list">
						<For each={ready()} fallback={<li class="pv-none">{known.loading ? 'Asking omp…' : known.error ? known.error.message : 'Nobody yet. Pick one below to get your first models.'}</li>}>{p => (
							<li classList={{ off: paused(p.id) }}>
								<button type="button" class="pv-open" onClick={() => setPlace(`providers/${p.id}`)}>
									<Logo id={p.id} size={36} />
									<span><b><Long text={named(p.name)[0]} /></b><small>{named(p.name)[1] && `${named(p.name)[1]}, `}{paused(p.id) ? 'Switched off' : p.models.length ? `${p.models.length} model${p.models.length > 1 ? 's' : ''}` : own()?.some(o => o.id === p.id) ? (models() ? 'No models yet' : 'Asking omp…') : 'Signed in'}<Show when={own()?.find(o => o.id === p.id)}>{o => <>, {o().url.replace(/^https?:\/\//, '')}</>}</Show></small></span>
									<Show when={left(p.id) !== undefined}><Used of={1 - left(p.id)!} /></Show>
									<Icon name="chevron-right" size={16} />
								</button>
								<Switch label={`Use ${p.name}`} on={!paused(p.id)} onChange={v => act(saveSetting('disabledProviders', v ? without(p.id, 'disabledProviders') : [...list('disabledProviders'), p.id]))} />
							</li>
						)}</For>
					</ul>
				</section>
				<section class="pv-part" aria-labelledby="pv-add">
					<header><h3 id="pv-add">Add a provider</h3><label class="sx-search"><Icon name="search" size={15} /><input type="search" placeholder={`Search ${everyone().filter(p => p.login).length || ''} providers`} aria-label="Search providers" value={q()} onInput={e => setQ(e.currentTarget.value)} /></label></header>
					<ul class="pv-grid" aria-live="polite">
						<For each={others()} fallback={<Show when={q()}><li class="pv-none">No provider matches “{q()}”. A server of your own goes below.</li></Show>}>{p => (
							<li><button type="button" onClick={() => setPlace(`providers/${p.id}`)}><Logo id={p.id} size={30} /><span><b>{named(p.name)[0]}</b><small>{named(p.name)[1].replaceAll('-', '\u2011')}</small></span></button></li>
						)}</For>
					</ul>
					<Show when={!q() && everyone().length > POPULAR.length}><button type="button" class="link" onClick={() => setMore(!more())}>{more() ? 'Show the best known' : 'Show all of them'}</button></Show>
				</section>
				<section class="pv-part" aria-labelledby="pv-own"><h3 id="pv-own">A server of your own</h3><OwnServer onAdd={async id => (await Promise.all([reown(), after()]), setPlace(`providers/${id}`))} /></section>
				<Rows c={CATS.find(c => c.id === 'providers')!} title="For all providers" />
			</>
		}>{p => <One p={p()} own={!!own()?.some(o => o.id === p().id)} reports={(usage.latest ?? []).filter(r => r.provider === p().id)} after={after} reown={reown} />}</Show>
	)
}

/** How much of the tightest limit is left. */
const Used = (p: { of: number }) => <span class="pv-used" classList={{ high: p.of > 0.8 }}><i style={{ '--of': p.of }} aria-hidden="true" /><small>{Math.round(p.of * 100)}% used</small></span>

const Part = (p: { title: string; aside?: JSX.Element; children: JSX.Element }) => <section class="pv-part"><header><h3>{p.title}</h3>{p.aside}</header>{p.children}</section>

function One(p: { p: Known; own: boolean; reports: any[]; after: () => Promise<unknown>; reown: () => unknown }) {
	const id = p.p.id
	let head!: HTMLHeadingElement
	onMount(() => head.focus({ preventScroll: true }))
	const [accounts, { refetch }] = createResource(() => p.p.login && p.p.ready, () => rpc(SERVICE, 'get_logout_accounts', { providerId: id }).then(r => r.accounts as any[], () => []))
	const [step, setStep] = createSignal<'' | 'busy' | 'done'>('')
	const [wrong, setWrong] = createSignal('')
	const [url, setUrl] = createSignal('')
	const v = () => state.views[SERVICE]
	createEffect(on(() => v()?.asks[0], a => a?.method === 'open_url' && setUrl(a.url)))
	let live = true
	onCleanup(() => (live = false))
	const signIn = async () => {
		setWrong('')
		setUrl('')
		setStep('busy')
		try {
			await ensure(SERVICE)
			await rpc(SERVICE, 'login', { providerId: id })
			if (!live) return
			await p.after()
			refetch()
			setStep('done')
		} catch (e: any) {
			setStep('')
			setWrong(e.message)
		} finally {
			if (state.views[SERVICE]) setView(SERVICE, { asks: [], activity: '' })
		}
	}
	const stop = async () => {
		live = false
		setStep('')
		await closeView(SERVICE)
		await service()
		live = true
	}
	const signOut = async (a: any) => {
		const r = await rpc(SERVICE, 'logout', { providerId: a.provider, credentialId: a.credentialId })
		toast(r.remainingSource ? `Signed out. Still signed in through ${r.remainingSource}.` : 'Signed out', 'info')
		await p.after()
		refetch()
	}
	const [q, setQ] = createSignal('')
	const shown = createMemo(() => rank(p.p.models, q().trim(), m => `${m.name} ${m.id}`))
	const roleOf = (m: Listed) => ROLES.filter(([r]) => r && (val('modelRoles')?.[r] ?? '').split(':')[0] === m.selector).map(r => r[1])
	const atOnce = () => val('providers.maxInFlightRequests')?.[id] ?? 0
	const special = () => all().filter(e => ownerOf(e.id)?.test(id))
	const first = () => list('modelProviderOrder')[0] === id
	return (
		<div class="pv-one">
			<header class="pv-head">
				<Logo id={id} size={64} on={step() === 'busy'} />
				<div><h2 ref={head} tabindex="-1">{named(p.p.name)[0]}</h2><p>{named(p.p.name)[1] && `${named(p.p.name)[1]}. `}{paused(id) ? 'Switched off. omp does not use it.' : p.p.ready ? 'Connected' : 'Not connected yet'}</p></div>
				<Show when={p.p.ready || paused(id)}><Switch label={`Use ${p.p.name}`} on={!paused(id)} onChange={on => act(saveSetting('disabledProviders', on ? without(id, 'disabledProviders') : [...list('disabledProviders'), id]))} /></Show>
			</header>
			<Show when={p.p.login}>
				<Part title={p.p.ready ? 'Accounts' : 'Sign in'} aside={<Show when={step() !== 'busy'}><button type="button" class="button" classList={{ primary: !p.p.ready }} onClick={signIn}>{p.p.ready ? 'Add account' : 'Sign in or add a key'}</button></Show>}>
					<Show when={!p.p.ready && !step()}><p class="pv-hint">omp asks for what this provider needs: a sign-in in your browser, or a key. Keys go straight to omp and are never shown again.</p></Show>
					<div aria-live="polite">
						<Show when={step() === 'busy'}>
							<div class="pv-sign">
								<Show when={v()?.asks.length} fallback={<p><Logo id={id} size={28} on />{v()?.activity || (url() ? 'Waiting for you to finish in the browser…' : 'Getting ready…')}</p>}><Asks v={v()!} /></Show>
								<Show when={!v()?.asks.length}><div class="row-buttons"><Show when={url()}><button type="button" class="button" onClick={() => act(ask('browse', { url: url() }))}>Open the page again</button></Show><button type="button" class="button" onClick={() => act(stop())}>Cancel</button></div></Show>
							</div>
						</Show>
						<Show when={step() === 'done'}><p class="pv-good"><Icon name="check" size={16} />Signed in. {p.p.models.length ? `${p.p.models.length} models are ready.` : ''}</p></Show>
						<Show when={wrong()}><p class="pv-bad"><Icon name="circle-alert" size={16} />{wrong()}</p></Show>
					</div>
					<Show when={p.p.ready}><ul class="pv-list">
						<For each={accounts()} fallback={<li class="pv-none">{accounts.loading ? 'Reading your accounts…' : 'Set up outside omp, for example by an environment variable.'}</li>}>{a => (
							<li><span class="pv-acc"><Icon name={a.type === 'oauth' ? 'user-round' : 'key-round'} size={17} /><span><b><Long text={a.label} /></b><small>{a.detail}</small></span></span><button type="button" class="button small danger" onClick={() => act(signOut(a))}>{a.connection?.disconnectLabel ?? 'Sign out'}</button></li>
						)}</For>
					</ul></Show>
				</Part>
			</Show>
			<Show when={p.reports.length}><Part title="Limits"><For each={p.reports}>{r => <Limits report={r} />}</For></Part></Show>
			<Show when={p.p.models.length}>
				<Part title={`Models`} aside={<Show when={p.p.models.length > 8}><label class="sx-search"><Icon name="search" size={15} /><input type="search" placeholder={`Search ${p.p.models.length} models`} aria-label="Search models" value={q()} onInput={e => setQ(e.currentTarget.value)} /></label></Show>}>
					<ul class="pv-models">
						<For each={shown()}>{m => (
							<li>
								<span><b><Long text={m.name} /></b><small>{[m.contextWindow && `${compact(m.contextWindow).replace('.0', '')} tokens`, cost({ price: m.cost }), m.thinking?.length ? `thinks up to ${(LEVELS[m.thinking.at(-1)!] ?? '').toLowerCase()}` : '', m.input?.includes('image') && 'sees images'].filter(Boolean).join(', ')}</small></span>
								<Menu class="sx-drop" label={`Use ${m.name} for`} choices={() => ROLES.filter(r => r[0]).map(([role, name]) => ({ label: name, checked: roleOf(m).includes(name), run: () => act(saveSetting('modelRoles', { ...val('modelRoles'), [role]: m.selector })) }))}><span>{roleOf(m).join(', ') || 'Use for…'}</span><Icon name="chevron-down" size={14} /></Menu>
							</li>
						)}</For>
					</ul>
				</Part>
			</Show>
			<Show when={p.p.ready}>
				<Part title="How omp uses it">
					<div class="sx-rows">
						<div class="sx-row"><div class="sx-line"><span class="sx-name"><b>Try it first</b><small>When several providers have the same model.</small></span><Switch label="Try it first" on={first()} onChange={v => act(saveSetting('modelProviderOrder', [...(v ? [id] : []), ...without(id, 'modelProviderOrder')]))} /></div></div>
						<div class="sx-row"><div class="sx-line"><span class="sx-name"><b>Requests at once</b><small>Fewer keeps you under a strict limit.</small></span><Menu class="sx-drop" label="Requests at once" choices={() => [0, 1, 2, 4, 8, 16, 32].map(n => ({ label: n ? String(n) : 'No limit', checked: atOnce() === n, run: () => act(saveSetting('providers.maxInFlightRequests', Object.fromEntries(Object.entries({ ...val('providers.maxInFlightRequests'), [id]: n }).filter(x => x[1])))) }))}><span>{atOnce() || 'No limit'}</span><Icon name="chevron-down" size={14} /></Menu></div></div>
						<For each={special()}>{e => <Row e={e} />}</For>
					</div>
				</Part>
			</Show>
			<Show when={p.own}><div class="row-buttons"><button type="button" class="button danger" onClick={() => act(ask('service-remove', { name: id }).then(() => Promise.all([p.reown(), p.after()])).then(() => setPlace('providers')))}>Remove this server</button></div></Show>
		</div>
	)
}

function OwnServer(p: { onAdd: (id: string) => Promise<unknown> }) {
	const [open, setOpen] = createSignal(false)
	const [kind, setKind] = createSignal('openai')
	const [busy, setBusy] = createSignal(false)
	const send = async (e: SubmitEvent) => {
		e.preventDefault()
		const f = Object.fromEntries(new FormData(e.currentTarget as HTMLFormElement)) as Record<string, string>
		const id = f.name.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')
		if (!URL.canParse(f.url.trim())) return toast('Enter the whole address, such as http://192.168.1.20:8000/v1')
		setBusy(true)
		await act(ask('service-add', { name: id, entry: entryFor(kind(), f.url.trim(), f.key.trim(), f.models.split(',').map(x => x.trim()).filter(Boolean)) }).then(async () => {
			await p.onAdd(id)
			const n = (models() ?? []).filter(m => m.provider === id).length
			toast(n ? `Added, with ${n} model${n > 1 ? 's' : ''}` : 'Added, but it gave no models yet. Is it running?', n ? 'info' : 'warning')
		}))
		setBusy(false)
	}
	return (
		<Show when={open()} fallback={<p class="pv-hint">omp finds Ollama, LM Studio and llama.cpp on this computer by itself. Anything else, such as a server in your network or a company gateway: <button type="button" class="link" onClick={() => setOpen(true)}>add its address</button></p>}>
			<form class="pv-form" onSubmit={send}>
				<Choice class="wraps" label="Kind of server" value={kind()} options={KINDS} onChange={setKind} />
				<label>Name<input name="name" type="text" required autofocus placeholder="home-server" autocomplete="off" spellcheck={false} /></label>
				<label>Address<input name="url" type="url" required placeholder="http://192.168.1.20:8000/v1" autocomplete="off" spellcheck={false} /></label>
				<label>Key<input name="key" type="password" placeholder="Leave empty if it needs none" autocomplete="off" /><small>Saved as plain text in omp’s models.yml. The name of an environment variable works too.</small></label>
				<label>Models<input name="models" type="text" placeholder="Leave empty to ask the server" autocomplete="off" spellcheck={false} /><small>Names with commas between them.</small></label>
				<div class="row-buttons"><button class="button primary" disabled={busy()}>{busy() ? 'Looking for models…' : 'Add server'}</button><button type="button" class="button" onClick={() => setOpen(false)}>Cancel</button></div>
			</form>
		</Show>
	)
}
