import { createMemo, createResource, createSignal, For, lazy, Match, onCleanup, onMount, Show, Switch as Pick } from 'solid-js'
import { Compact, Modes, Palette } from './Commands'
import { Island, Lettering } from './line'
import { dialog, doomed, earlier, looking, losing, page, question, setDoomed, setEarlier, setLooking, setLosing, setOverlay } from './panel'
import { setCwd } from './setup'
import { Choice, Pi } from './parts'
import { act, addressOf, ask, copyPath, ensure, family, forget, here, hostName, hosts, isDesktop, isHidden, join, leave, nameOf, newSession, openTabs, pairingIn, parsePairing, recentFolders, rpc, setView, short, state, toast, view, reaches, type Session } from './store'
import { open } from './Sidebar'
import { startAgain } from './keys'
import { GREY } from './theme'
import { ago, Dialog, duration, Icon, IconButton, Picker, rank, Switch } from './ui'
import { offered, take, told } from './update'
import { lookUp, spent } from './usage'

const close = () => setOverlay('')
const Head = (p: { title: string; text?: string }) => (
	<header>
		<h2>{p.title}</h2>
		<Show when={p.text}>
			<p>{p.text}</p>
		</Show>
		<IconButton icon="x" label="Close" onClick={close} />
	</header>
)

const Sessions = () => (
	<Picker
		label="Switch session"
		placeholder="Search sessions by name, first message or folder"
		items={q => rank(state.sessions.filter(s => !isHidden(s)), q, s => `${s.title ?? ''} ${s.first} ${nameOf(s.cwd)}`).slice(0, 200)}
		onClose={close}
		onPick={(s: Session) => (close(), open(s))}
		row={s => (
			<>
				<b class="grow">{s.title || s.first || 'Untitled'}</b>
				<small>{nameOf(s.cwd)}</small>
				<time>{ago(s.modified)}</time>
			</>
		)}
	/>
)

const daylight = matchMedia('(prefers-color-scheme: light)')
/** The theme omp itself would use here. */
export const ompTheme = () => state.settings?.[daylight.matches ? 'theme.light' : 'theme.dark']?.value ?? localStorage.getItem('omp.theme') ?? GREY

function Folder() {
	const recent = createMemo(() => recentFolders().slice(0, 8))
	const [path, setPath] = createSignal(view()?.cwd ?? recent()[0] ?? state.home)
	const [list] = createResource(path, p => ask('ls', { path: p }).catch(e => ({ error: e.message, entries: [] })))
	// On the start screen it only names the project; the session begins with the first message.
	const start = (cwd: string) => (close(), view() || page() ? act(newSession(cwd)) : setCwd(cwd))
	const [naming, setNaming] = createSignal(false)
	const make = (e: SubmitEvent) => {
		e.preventDefault()
		const name = new FormData(e.currentTarget as HTMLFormElement).get('name')
		act(ask<string>('new-folder', { path: list.latest?.path ?? path(), name }).then(p => (setNaming(false), setPath(p))))
	}
	/** In the folder that is listed, which is not yet the one asked for while that loads. */
	const join = (name: string) => { const dir = list.latest?.path ?? path(); return dir ? `${dir.replace(/[\\/]$/, '')}${state.sep}${name}` : name }
	return (
		<Dialog label="New session" onClose={close} class="folder">
			<Head title="New session" text="Pick the folder omp should work in." />
			<div class="folder-panes">
				<section>
					<h3>Recent</h3>
					<ul class="tree-list">
						<For each={recent()} fallback={<li class="empty">Folders you use appear here.</li>}>
							{cwd => (
								<li>
									<button type="button" title={cwd} onClick={() => start(cwd)}>
										<Icon name="folder" size={15} />
										<span class="stack">
											<b>{nameOf(cwd)}</b>
											<small>{short(cwd)}</small>
										</span>
									</button>
								</li>
							)}
						</For>
					</ul>
				</section>
				<section>
					<h3>Browse</h3>
					<form class="path-row" onSubmit={e => (e.preventDefault(), setPath(new FormData(e.currentTarget).get('path') as string))}>
						<IconButton icon="arrow-up" size={14} label="Up one folder" onClick={() => setPath(list.latest?.parent ?? '')} />
						<input type="text" name="path" aria-label="Folder path" value={path()} placeholder="Computer" spellcheck={false} />
						<IconButton icon="folder-plus" size={16} label="New folder here" active={naming()} disabled={!path() || !!list.latest?.error} onClick={() => setNaming(!naming())} />
					</form>
					<Show when={naming()}>
						<form class="new-folder" onSubmit={make} onKeyDown={e => e.key === 'Escape' && (e.preventDefault(), e.stopPropagation(), setNaming(false))}>
							<input ref={el => queueMicrotask(() => el.focus())} type="text" name="name" required aria-label="Name of the new folder" placeholder="Name of the new folder" autocomplete="off" spellcheck={false} />
							<button class="button">Create</button>
						</form>
					</Show>
					<ul class="tree-list scroll">
						<For each={list.latest?.entries.filter((e: any) => e.dir)} fallback={<li class="empty">{list.latest?.error ?? (list.loading ? 'Loading…' : 'No folders inside.')}</li>}>
							{(e: any) => (
								<li>
									<button type="button" onClick={() => setPath(join(e.name))}>
										<Icon name="folder" size={15} />
										<span class="file-path">{e.name}</span>
										<Icon name="chevron-right" size={13} />
									</button>
								</li>
							)}
						</For>
					</ul>
				</section>
			</div>
			<footer class="dialog-foot">
				<code>{short(path()) || 'Computer'}</code>
				<button type="button" class="button primary" disabled={!path() || !!list.latest?.error} onClick={() => start(path())}>Start here</button>
			</footer>
		</Dialog>
	)
}

function Providers() {
	// omp signs in from inside a session, so the home screen opens one.
	if (!view()) newSession(state.sessions[0]?.cwd ?? state.home)
	const v = view()!
	const [q, setQ] = createSignal('')
	const [data, { refetch }] = createResource(async () => {
		await ensure(v.id)
		return (await rpc(v.id, 'get_login_providers')).providers as any[]
	})
	const [busy, setBusy] = createSignal('')
	const [accounts, setAccounts] = createSignal<{ provider: any; list: any[] }>()
	const signIn = async (x: any) => {
		setBusy(x.id)
		// Links and codes arrive as questions in the session, so that has to be visible.
		close()
		await act(rpc(v.id, 'login', { providerId: x.id }).then(() => toast(`Signed in to ${x.name}`, 'info')))
		setView(v.id, 'asks', (l: any[]) => l.filter(a => a.method !== 'open_url'))
	}
	const manage = async (x: any) => setAccounts({ provider: x, list: (await rpc(v.id, 'get_logout_accounts', { providerId: x.id })).accounts })
	const signOut = async (a: any) => {
		const r = await rpc(v.id, 'logout', { providerId: a.provider, credentialId: a.credentialId })
		toast(r.remainingSource ? `Signed out. Still signed in through ${r.remainingSource}.` : 'Signed out', 'info')
		setAccounts()
		refetch()
	}
	const rows = createMemo(() => (data.error ? [] : rank([...(data() ?? [])].sort((a, b) => +b.authenticated - +a.authenticated), q(), x => `${x.name} ${x.id}`)))
	return (
		<Dialog label="Providers" onClose={close} class="providers">
			<Head title="Providers" text="Sign in to the services omp gets its models from." />
				<Show
					when={!accounts()}
					fallback={
						<section class="accounts">
							<button type="button" class="link" onClick={() => setAccounts()}>All providers</button>
							<h3>{accounts()!.provider.name}</h3>
							<ul class="mode-list">
								<For each={accounts()!.list} fallback={<li class="empty">This provider is set up outside omp, for example by an environment variable.</li>}>
									{a => (
										<li class="mode-row">
											<Icon name={a.type === 'oauth' ? 'user-round' : 'key-round'} />
											<div>
												<b>{a.label}</b>
												<p>{a.detail}</p>
											</div>
											<button type="button" class="button small danger" onClick={() => act(signOut(a))}>{a.connection?.disconnectLabel ?? 'Sign out'}</button>
										</li>
									)}
								</For>
							</ul>
						</section>
					}
				>
					<label class="find">
						<Icon name="search" size={14} />
						<input type="search" autofocus placeholder="Search providers" aria-label="Search providers" value={q()} onInput={e => setQ(e.currentTarget.value)} />
					</label>
					<ul class="provider-list">
						<For each={rows()} fallback={<li class="empty">{data.loading ? 'Loading providers…' : (data.error?.message ?? 'No provider matches.')}</li>}>
							{x => (
								<li classList={{ on: x.authenticated }}>
									<i class="dot" classList={{ live: x.authenticated }} />
									<b>{x.name}</b>
									<Show when={x.authenticated}>
										<button type="button" class="button small" onClick={() => act(manage(x))}>Accounts</button>
									</Show>
									<button type="button" class="button small" disabled={!x.available || !!busy()} onClick={() => signIn(x)}>{x.authenticated ? 'Add account' : 'Sign in'}</button>
								</li>
							)}
						</For>
					</ul>
				</Show>
		</Dialog>
	)
}

/** How much of each limit on one account is used. */
export function Limits(p: { report: any }) {
	const left = (at: number) => duration(Math.max(at - Date.now(), 0)).replace(/ \d+s$/, '')
	const until = (at?: number) => {
		if (!at) return ''
		const h = (at - Date.now()) / 3.6e6
		return `resets in ${h > 48 ? `${Math.round(h / 24)} days` : h > 1 ? `${Math.round(h)}h` : left(at)}`
	}
	return (
		<For each={p.report.limits}>
			{(l: any) => {
				const used = () => Math.round(spent(l) * 100) || 0
				return (
					<div class="limit">
						<p class="pair">
							<b>{l.label}</b>
							<span>{used()}% used</span>
						</p>
						<div class="gauge" classList={{ high: used() > 80 }}>
							<i style={{ width: `${Math.min(used(), 100)}%` }} />
						</div>
						<small>{until(l.window?.resetsAt)}</small>
					</div>
				)
			}}
		</For>
	)
}

function Usage() {
	const [data, { refetch }] = createResource(lookUp)
	return (
		<Dialog label="Usage limits" onClose={close} class="usage">
			<Head title="Usage limits" text="How much of each signed-in plan is used." />
			<Show when={!data.loading} fallback={<p class="empty">Asking your providers…</p>}>
				<Show when={!data.error} fallback={<p class="empty">{data.error?.message}</p>}>
					<For each={data()?.reports} fallback={<p class="empty">None of your providers report limits.</p>}>
						{(r: any) => (
							<section>
								<h3>
									{r.provider} <Show when={r.metadata?.planType}><span class="tag">{r.metadata.planType}</span></Show>
									<small>{r.metadata?.email}</small>
								</h3>
								<Limits report={r} />
							</section>
						)}
					</For>
				</Show>
			</Show>
			<footer class="dialog-foot">
				<span class="spacer" />
				<button type="button" class="button" disabled={data.loading} onClick={() => refetch()}>Refresh</button>
			</footer>
		</Dialog>
	)
}

function Phone() {
	const [info, { mutate }] = createResource(() => ask('remote'))
	const timer = setInterval(() => info()?.on && ask('remote').then(mutate, () => {}), 3000)
	onCleanup(() => clearInterval(timer))
	const [at, setAt] = createSignal(0)
	const link = () => info()?.links[at()] ?? info()?.links[0]
	const [found, setFound] = createSignal<'yes' | 'no' | 'looking'>()
	const look = async () => {
		setFound('looking')
		const to = info()?.links.find((l: any) => l.name === 'Your address')
		setFound(to && ((await reaches(to.url)) ? 'yes' : 'no'))
	}
	const save = (e: SubmitEvent) => {
		e.preventDefault()
		const address = new FormData(e.currentTarget as HTMLFormElement).get('address')
		act(ask('remote', { address }).then(r => (mutate(r), setAt(0), look())))
	}
	return (
		<Dialog label="Phone" onClose={close} class="phone">
			<Head title="Phone" text="The same app on your phone, connected to this computer." />
			<Show when={info()} fallback={<p class="empty">Checking…</p>}>
				<div class="setting">
					<span>
						Allow phone access
						<small>Off means nothing listens on your network.</small>
					</span>
					<Switch label="Allow phone access" on={info().on} onChange={on => act(ask('remote', { on }).then(mutate))} />
				</div>
				<Show when={info().on}>
					<section class="phones" aria-live="polite">
						<h3>Connected now</h3>
						<For each={info().phones.filter((p: any) => p.on)} fallback={<small>No phone. One shows up here while it has omp open.</small>}>
							{(p: any) => <div><Icon name="smartphone" /><span>{p.name}<small>{p.app ? 'omp app' : 'Browser'}, since {new Date(p.since).toLocaleTimeString([], { timeStyle: 'short' })}</small></span></div>}
						</For>
					</section>
					<form class="address" onSubmit={save}>
						<label for="address">Your own address <small>To connect from anywhere, through a Cloudflare tunnel or any other.</small></label>
						<div><input id="address" name="address" type="text" inputmode="url" autocomplete="off" spellcheck={false} placeholder="https://name.trycloudflare.com" value={info().address ?? ''} /><button class="button">Save</button></div>
						<Show when={info().address} fallback={<small>No tunnel yet? Run this in a terminal and paste the address it prints: <button type="button" class="link" onClick={() => copyPath(`cloudflared tunnel --url http://localhost:${info().port}`)}><code>cloudflared tunnel --url http://localhost:{info().port}</code></button></small>}>
							<small role="status">{{ yes: 'It works: this address reaches your computer.', no: `Nothing answers there. Is the tunnel running, and does it lead to localhost:${info().port}?`, looking: 'Trying it…' }[found()!]} <Show when={found() !== 'looking'}><button type="button" class="link" onClick={look}>{found() ? 'Try again' : 'Test it'}</button></Show></small>
						</Show>
					</form>
				</Show>
				<Show when={link()}>
					{l => (
						<>
							<Show when={info().links.length > 1}><Choice label="Network" value={at()} options={info().links.map((x: any, i: number) => [i, x.name])} onChange={setAt} /></Show>
							<svg class="qr" viewBox={`-3 -3 ${l().size + 6} ${l().size + 6}`} role="img" aria-label="Pairing code">
								<rect x="-3" y="-3" width="100%" height="100%" fill="#fff" />
								<path d={l().qr} fill="#000" />
							</svg>
							<p class="center">Scan it in the omp app. Your phone's own camera opens it in the browser instead.</p>
							<div class="row-buttons center">
								<button type="button" class="button small" onClick={() => copyPath(l().url)}>Copy link</button>
								<button type="button" class="button small danger" onClick={() => act(ask('unpair').then(r => (mutate(r), toast('Every paired phone was disconnected. The old code no longer works.', 'info'))))}>Unpair all</button>
							</div>
							<p class="hint">
								Anyone with this code can run commands on this computer. Messages are always sealed. {l().url.startsWith('https:') ? 'In a browser the page comes through your tunnel, so use one you trust; the app brings its own.' : 'In a browser the page itself is not, so open it only on a network you trust.'}
							</p>
						</>
					)}
				</Show>
			</Show>
		</Dialog>
	)
}

function Question() {
	const q = question()!
	let input!: HTMLTextAreaElement
	onMount(() => input.select())
	return (
		<Dialog label={q.title} onClose={() => q.done(null)} class="question">
			<form onSubmit={e => (e.preventDefault(), q.done(input.value))}>
				<h2>{q.title}</h2>
				{/* All of a long line shows: nothing of what you agree to is out of sight. */}
				<textarea ref={input} autofocus rows="1" classList={{ mono: q.verb === 'Run' }} aria-label={q.title} value={q.value} onKeyDown={e => e.key === 'Enter' && !e.isComposing && (e.preventDefault(), input.form!.requestSubmit())} />
				<footer>
					<button type="button" class="button" onClick={() => q.done(null)}>Cancel</button>
					<button class="button primary">{q.verb}</button>
				</footer>
			</form>
		</Dialog>
	)
}

/** What you left behind by going back in a conversation. Each opens as it was. */
const Earlier = (p: { s: Session }) => (
	<Dialog label="Earlier versions" onClose={() => setEarlier()} class="question earlier">
		<h2>Earlier versions</h2>
		<p>Each is this conversation as it was before you went back in it.</p>
		<ul>
			<For each={p.s.versions}>{v => <li><button type="button" class="option" onClick={() => (setEarlier(), open({ path: v.path, cwd: p.s.cwd }))}><span>{v.said || 'Without a message'}</span><time>{ago(v.last)}</time></button></li>}</For>
		</ul>
	</Dialog>
)

function Delete() {
	const s = doomed()!
	const all = family(s.path)
	const busy = () => openTabs().some(t => t.path && all.includes(t.path) && t.busy)
	const no = () => setDoomed()
	const yes = () => (no(), act(ask('delete', { path: s.path, all: true }).then(() => toast('In the Recycle Bin', 'info'))))
	return (
		<Dialog label="Delete this session?" onClose={no} class="question">
			<h2>Delete this session?</h2>
			<p class="doomed">{s.name}</p>
			<p>{busy() ? 'omp is still working in it and will be stopped. ' : ''}{all.length > 1 ? `All ${all.length} versions of it go` : 'It goes'} to the Recycle Bin{isDesktop ? '' : ' on your computer'}. Your project’s files stay as they are.</p>
			<footer>
				<button type="button" class="button" autofocus onClick={no}>Keep it</button>
				<button type="button" class="button primary danger" onClick={yes}>{all.length > 1 ? 'Delete all' : 'Delete'}</button>
			</footer>
		</Dialog>
	)
}

const Reload = () => (
	<Dialog label="Reload the app?" onClose={() => setLosing('')} class="question">
		<h2>Reload the app?</h2>
		<p>{losing()}</p>
		<footer>
			<button type="button" class="button" autofocus onClick={() => setLosing('')}>Not now</button>
			<button type="button" class="button primary" onClick={() => (setLosing(''), startAgain())}>Reload</button>
		</footer>
	</Dialog>
)

export function Overlays() {
	return (
		<>
			<Pick>
				<Match when={dialog() === 'palette'}><Palette /></Match>
				<Match when={dialog() === 'sessions'}><Sessions /></Match>
				<Match when={dialog() === 'folder'}><Folder /></Match>
				<Match when={dialog() === 'providers'}><Providers /></Match>
				<Match when={dialog() === 'usage'}><Usage /></Match>
				<Match when={dialog() === 'phone'}><Phone /></Match>
				<Match when={dialog() === 'hosts'}><Computers /></Match>
				<Match keyed when={dialog() === 'modes' && view()}>{v => <Modes v={v} />}</Match>
				<Match keyed when={dialog() === 'compact' && view()}>{v => <Compact v={v} />}</Match>
			</Pick>
			<Show when={question()} keyed>
				<Question />
			</Show>
			<Show when={doomed()} keyed><Delete /></Show>
			<Show when={losing()}><Reload /></Show>
			<Show when={looking()} keyed>{i => <Dialog label="Image" class="looking" onClose={() => setLooking()}><button type="button" aria-label="Close" onClick={() => setLooking()}><img src={`data:${i.mimeType};base64,${i.data}`} alt="" /></button></Dialog>}</Show>
			<Show when={earlier()} keyed>{s => <Earlier s={s} />}</Show>
		</>
	)
}

const Scan = lazy(() => import('./Scan'))

/** Scan a pairing code or paste its link. */
function Join() {
	const [text, setText] = createSignal('')
	const [scanning, setScanning] = createSignal(false)
	const [hint, setHint] = createSignal('')
	const take = (code: string) => {
		const to = parsePairing(code)
		if (!to) return setHint('That is another code. Use the one on the Phone screen of omp.'), false
		navigator.vibrate?.(30)
		join(to)
		return true
	}
	const go = (e: Event) => {
		e.preventDefault()
		const to = pairingIn(text())
		to ? join(to) : toast(/k(=|%3D)/i.test(text()) ? 'Part of the link is missing. Copy all of it, up to the last character.' : 'That is only an address. The whole link has /#k= and a long code after it. Press Copy link on the Phone screen of your computer.')
	}
	return (
		<div class="join">
			<Show when={scanning()}><Scan take={take} onClose={why => (setScanning(false), why && toast(why))} /></Show>
			{/* Browsers give no camera to a page that came without https. */}
			<Show when={navigator.mediaDevices}>
				<button type="button" class="button primary" onClick={() => (setHint('Point the camera at the code.'), setScanning(!scanning()))}><Icon name={scanning() ? 'x' : 'scan-qr-code'} />{scanning() ? 'Stop' : 'Scan the code'}</button>
				<Show when={scanning()}><p class="hint" role="status">{hint()}</p></Show>
			</Show>
			<form onSubmit={go}>
				<input type="url" aria-label="Pairing link" placeholder="https://… or http://192.168…" value={text()} onInput={e => setText(e.currentTarget.value)} autocomplete="off" />
				<button class="button" classList={{ primary: !navigator.mediaDevices }} disabled={!text().trim()}>Connect</button>
			</form>
		</div>
	)
}

const HOW: Record<string, string> = { open: 'Connected', connecting: 'Connecting…', lost: 'Not reachable, trying again', refused: 'No longer paired' }
/** The saved computers: press one to go there. */
function Hosts() {
	const [sure, setSure] = createSignal('')
	return (
		<ul class="hosts" aria-label="Your computers">
			<For each={hosts()}>
				{h => {
					const on = () => here()?.key === h.key
					return (
						<li classList={{ on: on() }}>
							<button type="button" class="host-open" aria-current={on() || undefined} onClick={() => (on() ? close() : join(h))}>
								<Island seed={hostName(h)} size={30} />
								<span><b>{hostName(h)}</b><small>{on() ? HOW[state.link] : h.name ? addressOf(h) : 'Saved'}</small></span>
							</button>
							<Show when={sure() === h.key} fallback={<IconButton icon="x" label={`Forget ${hostName(h)}`} onClick={() => setSure(h.key)} />}>
								<button type="button" class="button small danger" onClick={() => forget(h)}>Forget</button>
							</Show>
						</li>
					)
				}}
			</For>
		</ul>
	)
}
function Computers() {
	const [adding, setAdding] = createSignal(false)
	return (
		<Dialog label="Computers" onClose={close} class="computers">
			<Head title="Computers" text="Each keeps its own sessions. This phone shows one at a time." />
			<Hosts />
			<Show when={adding()} fallback={
				<div class="row-buttons">
					<button type="button" class="button primary" onClick={() => setAdding(true)}><Icon name="plus" />Add a computer</button>
					<button type="button" class="button" onClick={leave}>Disconnect</button>
				</div>
			}>
				<p class="hint">On the other computer, open omp desk, click the phone icon and scan the code there.</p>
				<Join />
			</Show>
		</Dialog>
	)
}

/** The phone's first screen. */
export function Pair() {
	return (
		<main class="pair-screen">
			<Pi />
			<Lettering as="h1" text="connect" size={40} draw />
			<Show when={hosts().length} fallback={
				<ol>
					<li>Open omp on your computer.</li>
					<li>Click the phone icon and turn on phone access.</li>
					<li>Scan the code there, or paste its link here.</li>
				</ol>
			}>
				<Hosts />
			</Show>
			<Join />
			<Show when={offered()}><button type="button" class="link" onClick={() => act(take())}>Update this app to {told()!.news!.v}</button></Show>
		</main>
	)
}
