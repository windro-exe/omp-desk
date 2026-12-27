import { createEffect, createMemo, createResource, createSignal, For, Index, Match, on, onCleanup, Show, Switch } from 'solid-js'
import { fromEntries, type Convo } from './convo'
import { Island, Lettering } from './line'
import { highlight, languageOf, Markdown } from './Markdown'
import { strip as unmarked } from './marks'
import { added, AddedPanel } from './addons'
import { agent, askText, panel, panels, see, seen, setAgent, setOverlay, setPanel, type Panel } from './panel'
import { Choice } from './parts'
import { plain, refer, reveal, within } from './Names'
import { download } from './save'
import { act, ask, command, ensure, isDesktop, nameOf, prompt, refreshGit, reload, rpc, setEditorText, short, state, tabOf, tierOf, toast, type View } from './store'
import { Diff, Picture, RUNNING, Todos, ToolCard } from './tools'
import { ago, compact, Copy, duration, Icon, IconButton, Long, Menu, money, rank } from './ui'

const Empty = (p: { icon: string; title: string; text: string; action?: [string, () => void] }) => (
	<div class="nothing">
		<Icon name={p.icon} size={22} />
		<b>{p.title}</b>
		<p>{p.text}</p>
		<Show when={p.action}>
			<button type="button" class="button" onClick={p.action![1]}>{p.action![0]}</button>
		</Show>
	</div>
)

function TodoPanel(p: { v: View }) {
	const all = () => p.v.todos.flatMap(x => x.tasks)
	const done = () => all().filter(t => t.status === 'completed').length
	return (
		<Show when={all().length} fallback={<Empty icon="list-todo" title="No todos" text="omp lists its steps here when a task has several." />}>
			<div class="progress">
				<progress max={all().length} value={done()} aria-label="Todos finished" />
				<span>{done()} of {all().length}</span>
			</div>
			<Todos phases={p.v.todos} />
		</Show>
	)
}

function Agents(p: { v: View }) {
	const [open, setOpen] = [agent, setAgent]
	const list = createMemo(() => Object.values(p.v.agents).sort((a, b) => a.index - b.index))
	return (
		<Show when={!open() || !p.v.agents[open()]} fallback={<AgentView v={p.v} a={p.v.agents[open()]} onBack={() => setOpen('')} />}>
			<Show when={list().length} fallback={<Empty icon="bot" title="No subagents" text="When omp splits work between agents, each one shows its progress here." />}>
				<ul class="agents">
					<For each={list()}>
						{a => {
							const g = () => a.progress ?? {}
							const live = () => RUNNING.test(a.status)
							return (
								<li>
									<button type="button" onClick={() => setOpen(a.id)}>
										<header>
											<Island seed={a.id} size={24} mood={live() ? 'busy' : /fail|abort/.test(a.status) ? 'failed' : 'done'} />
											<b>{tierOf(a) ? a.id : a.description || a.id}</b>
											<small>{live() ? 'working' : a.status}</small>
										</header>
										<Show when={live() && (g().currentToolIntent || g().lastIntent || g().currentTool)}>
											<p>{g().currentToolIntent || g().lastIntent || g().currentTool}</p>
										</Show>
										<footer>
											{a.agent} · {g().toolCount ?? 0} tools · {compact(g().tokens)} tokens
											<Show when={g().cost}> · {money(g().cost)}</Show>
											<Show when={g().durationMs}> · {duration(g().durationMs)}</Show>
										</footer>
									</button>
								</li>
							)
						}}
					</For>
				</ul>
			</Show>
		</Show>
	)
}

function AgentView(p: { v: View; a: any; onBack: () => void }) {
	const [log, setLog] = createSignal<Convo>({ items: [], tools: {} })
	const [text, setText] = createSignal('')
	let entries: any[] = []
	let from = 0
	let stopped = false
	const poll = async () => {
		if (stopped) return
		const r = await rpc(p.v.id, 'get_subagent_messages', { subagentId: p.a.id, fromByte: from }).catch(() => undefined)
		if (r) {
			if (r.reset) entries = []
			from = r.nextByte
			if (r.entries.length || r.reset) {
				entries.push(...r.entries)
				setLog(fromEntries(entries))
			}
		}
		if (!stopped && RUNNING.test(p.a.status)) setTimeout(poll, 1200)
	}
	poll()
	onCleanup(() => (stopped = true))
	const send = (e: Event) => {
		e.preventDefault()
		const message = text().trim()
		if (message) act(rpc(p.v.id, 'steer_subagent', { subagentId: p.a.id, message }).then(() => (setText(''), toast('Sent to the agent', 'info'))))
	}
	return (
		<div class="agent-view">
			<header>
				<IconButton icon="undo-2" label="All agents" onClick={p.onBack} />
				<b>{tierOf(p.a) ? p.a.id : p.a.description || p.a.id}</b>
				<Show when={RUNNING.test(p.a.status)}>
					<button type="button" class="button small danger" onClick={() => act(rpc(p.v.id, 'cancel_subagent', { subagentId: p.a.id }))}>Stop</button>
				</Show>
			</header>
			<div class="agent-log">
				<Show when={p.a.task || p.a.assignment}>
					<details class="fold">
						<summary>
							<Icon name="chevron-right" size={13} />
							Assignment
						</summary>
						<Markdown text={p.a.assignment ?? p.a.task} />
					</details>
				</Show>
				<For each={log().items}>
					{item => (
						<Show when={item.k === 'assistant' && item}>
							{a => (
								<For each={(a() as any).blocks}>
									{(b: any) => (
										<Switch>
											<Match when={b.t === 'text'}>
												<Markdown text={b.text} />
											</Match>
											<Match when={b.t === 'tool'}>
												<ToolCard call={b} run={log().tools[b.id]} live={RUNNING.test(p.a.status)} />
											</Match>
										</Switch>
									)}
								</For>
							)}
						</Show>
					)}
				</For>
			</div>
			<Show when={RUNNING.test(p.a.status)}>
				<form class="mini-composer" onSubmit={send}>
					<input type="text" aria-label="Message this agent" placeholder="Steer this agent…" value={text()} onInput={e => setText(e.currentTarget.value)} />
					<button class="send" aria-label="Send" disabled={!text().trim()}>
						<Icon name="arrow-up" />
					</button>
				</form>
			</Show>
		</div>
	)
}

function Changes(p: { v: View }) {
	const [open, setOpen] = createSignal<string[]>([])
	createEffect(on(() => p.v.id, () => void refreshGit(p.v.id)))
	let list!: HTMLUListElement
	createEffect(on(seen, s => {
		const at = s ? files().findIndex(f => plain(s.path).endsWith(`/${f.path}`)) : undefined
		if (at === undefined) return
		see()
		if (at < 0) return
		setOpen(o => [...new Set([...o, files()[at].path])])
		requestAnimationFrame(() => list?.children[at]?.scrollIntoView({ block: 'start' }))
	}))
	const stat = createMemo(() => new Map(p.v.git?.stat.split('\n').filter(Boolean).map(l => {
		const [a, d, f] = l.split('\t')
		return [f, [a, d]] as const
	})))
	const files = createMemo(() => (p.v.git?.status ?? '').split('\n').filter(Boolean).map(l => {
		const path = l.slice(3).split(' -> ').pop()!.replace(/^"|"$/g, '')
		return { code: l.slice(0, 2), path, staged: /[^ ?]/.test(l[0]), kind: l.startsWith('??') || l[0] === 'A' ? 'new' : /D/.test(l.slice(0, 2)) ? 'deleted' : /R/.test(l.slice(0, 2)) ? 'renamed' : 'changed' }
	}))
	const [message, setMessage] = createSignal('')
	const [doing, setDoing] = createSignal('')
	const staged = () => files().filter(f => f.staged).length
	/** One Git step at a time; the list is read anew after each. */
	const git = async (name: string, f: () => Promise<unknown>) => {
		if (doing()) return
		setDoing(name)
		await act(f())
		await refreshGit(p.v.id)
		setDoing('')
	}
	const stage = (on: boolean, list: string[]) => ask('stage', { cwd: p.v.cwd, on, files: list })
	/** With nothing picked, a commit is about everything. */
	const all = async () => void (staged() || (await stage(true, files().map(f => f.path))))
	/** The session's own model steps in when omp knows no small one for this. */
	const write = async () => {
		await Promise.all([all(), ensure(p.v.id)])
		const m = p.v.st.model
		setMessage(await ask('commit-message', { cwd: p.v.cwd, model: m && `${m.provider}/${m.id}` }))
	}
	const toggle = (f: string) => setOpen(o => (o.includes(f) ? o.filter(x => x !== f) : [...o, f]))
	return (
		<Show when={p.v.git} fallback={<Empty icon="git-branch" title="Not a Git repository" text={`${short(p.v.cwd)} has no Git history to compare against.`} />}>
			<div class="panel-bar">
				<span>
					<Icon name="git-branch" size={13} /> {p.v.git!.branch || 'detached'}
				</span>
				<span>{files().length} {files().length === 1 ? 'file' : 'files'}</span>
				<IconButton icon="rotate-ccw" size={13} label="Refresh" onClick={() => refreshGit(p.v.id)} />
			</div>
			<Show when={files().length} fallback={<Empty icon="check" title="No changes" text="Everything matches the last commit." />}>
				<ul ref={list} class="changes">
					<For each={files()}>
						{f => (
							<li>
								<input type="checkbox" aria-label={`Commit ${f.path}`} checked={f.staged} disabled={!!doing()} onChange={e => git('stage', () => stage(e.currentTarget.checked, [f.path]))} />
								<button type="button" data-name={f.path} aria-expanded={open().includes(f.path)} onClick={() => toggle(f.path)}>
									<Icon name="chevron-right" size={12} />
									<span class={`kind ${f.kind}`} title={f.kind}>{f.kind[0].toUpperCase()}</span>
									<span class="file-path">
										<b>{nameOf(f.path)}</b> <small>{f.path.split('/').slice(0, -1).join('/')}</small>
									</span>
									<Show when={stat().get(f.path)}>
										{s => (
											<span class="badge">
												<span class="added">+{s()[0]}</span> <span class="removed">−{s()[1]}</span>
											</span>
										)}
									</Show>
								</button>
								<Show when={open().includes(f.path)}>
									<FileDiff v={p.v} file={f.path} untracked={f.code === '??'} />
								</Show>
							</li>
						)}
					</For>
				</ul>
				<form class="commit" onSubmit={e => (e.preventDefault(), git('commit', () => all().then(() => ask('commit', { cwd: p.v.cwd, message: message() })).then(() => (setMessage(''), toast('Committed', 'info')))))}>
					<textarea rows="3" aria-label="Commit message" placeholder="What changed, and why" value={message()} onInput={e => setMessage(e.currentTarget.value)} />
					<button class="button primary" disabled={!message().trim() || !!doing()}>{doing() === 'commit' ? 'Committing…' : staged() ? `Commit ${staged()} of ${files().length}` : 'Commit all'}</button>
					<button type="button" class="button" disabled={!!doing()} onClick={() => git('message', write)}>{doing() === 'message' ? 'Reading the changes…' : 'Let omp write it'}</button>
				</form>
				<div class="panel-foot">
					<button type="button" class="button" onClick={() => act(prompt(p.v.id, 'Review the uncommitted changes in this repository for bugs. Do not edit anything.', []))}>Ask for a review</button>
				</div>
			</Show>
		</Show>
	)
}
function FileDiff(p: { v: View; file: string; untracked: boolean }) {
	const [diff] = createResource(() => p.v.git, () => ask<string>('diff', { cwd: p.v.cwd, file: p.file, untracked: p.untracked }).catch(e => e.message))
	return (
		<Show when={diff.latest !== undefined}>
			<Diff text={diff.latest!} path={p.file} />
		</Show>
	)
}

/** Brings a line of a file into view and marks it. */
function showLine(pre: HTMLElement, n: number) {
	const walk = document.createTreeWalker(pre, NodeFilter.SHOW_TEXT)
	const range = document.createRange()
	let [line, inside] = [1, false]
	for (let t = walk.nextNode() as Text | null; t; t = walk.nextNode() as Text | null)
		for (let i = 0; ; i++) {
			if (line === n && !inside) (range.setStart(t, i), (inside = true))
			i = t.data.indexOf('\n', i)
			if (inside) range.setEnd(t, i < 0 ? t.length : i)
			if (i < 0) break
			if (line++ === n) {
				CSS.highlights?.set('line', new Highlight(range))
				const box = pre.closest('.bench-body')!
				return box.scrollBy({ top: range.getBoundingClientRect().top - box.getBoundingClientRect().top - box.clientHeight / 3 })
			}
		}
}

function Files(p: { v: View }) {
	const [root, setRoot] = createSignal(p.v.cwd)
	const [dir, setDir] = createSignal(p.v.cwd)
	/** Plans and notes omp keeps for this session alone; it calls them `local://`. */
	const [kept] = createResource(() => p.v.path && [`${p.v.path.replace(/\.jsonl$/, '')}${state.sep}local`, p.v.st?.isStreaming] as const, ([path]) => ask('ls', { path }).then(l => (l.entries.length ? path : undefined), () => undefined))
	const stand = (path: string) => (setRoot(path), setDir(path))
	const [file, setFile] = createSignal('')
	const [q, setQ] = createSignal('')
	const [listing] = createResource(dir, path => ask('ls', { path }).catch(e => (toast(e.message), undefined)))
	const [all] = createResource(() => (q() ? p.v.cwd : undefined), cwd => ask<string[]>('files', { cwd }))
	const [body] = createResource(() => file() || undefined, path => ask('file', { path }).catch(e => ({ error: e.message })))
	const join = (a: string, b: string) => `${a.replace(/[\\/]$/, '')}${state.sep}${b}`
	const inside = () => dir().length > root().length
	const [line, setLine] = createSignal(0)
	let source: HTMLPreElement | undefined
	createEffect(on(seen, s => {
		if (!s) return
		see()
		setLine(s.line ?? 0)
		if (!s.dir) return setFile(s.path)
		setFile('')
		setQ('')
		within(p.v.cwd, s.path) ? (setRoot(p.v.cwd), setDir(s.path)) : stand(s.path)
	}))
	createEffect(() => {
		if (body.loading || !body()?.text || !line()) return CSS.highlights?.delete('line')
		const n = line()
		requestAnimationFrame(() => source?.isConnected && showLine(source, n))
	})
	onCleanup(() => CSS.highlights?.delete('line'))
	const image = () => /\.(png|jpe?g|gif|webp|bmp|ico)$/i.exec(file())?.[1].toLowerCase()
	const mentionFile = (path: string) => {
		const own = kept.latest && within(kept.latest, path)
		own ? setEditorText({ view: p.v.id, join: 'after', text: `local://${own}` }) : refer(p.v, path)
	}
	return (
		<Show
			when={!file()}
			fallback={
				<div class="file-view">
					<header>
						<IconButton icon="undo-2" label="Back to files" onClick={() => (setLine(0), setFile(''))} />
						<b title={file()}>{nameOf(file())}</b>
						<IconButton icon="at-sign" size={14} label="Mention in message" onClick={() => mentionFile(file())} />
						<Show when={isDesktop} fallback={<IconButton icon="download" size={14} label="Download" onClick={() => act(download(file()))} />}>
							<IconButton icon="folder-open" size={14} label={`Open in ${state.explorer}`} onClick={() => reveal(file())} />
						</Show>
						<Copy text={() => body()?.text ?? ''} label="Copy contents" />
					</header>
					<Show when={body()} keyed>
						{b => (
							<Switch fallback={<p class="empty">This is a binary file.</p>}>
								<Match when={b.error}>
									<p class="empty">{b.error}</p>
								</Match>
								<Match when={b.base64 && image()}>
									<Picture data={b.base64} mime={`image/${image() === 'jpg' ? 'jpeg' : image()}`} />
								</Match>
								<Match when={b.text !== undefined && /\.mdx?$/i.test(file())}>
									<div class="padded">
										<Markdown text={b.text} />
									</div>
								</Match>
								<Match when={b.text !== undefined}>
									<pre ref={source} class="source" innerHTML={highlight(b.text, languageOf(file()))} />
								</Match>
							</Switch>
						)}
					</Show>
				</div>
			}
		>
			<label class="find">
				<Icon name="search" size={14} />
				<input type="search" placeholder="Find a file" aria-label="Find a file" value={q()} onInput={e => setQ(e.currentTarget.value)} />
			</label>
			<Show
				when={!q()}
				fallback={
					<ul class="tree-list">
						<For each={rank(all() ?? [], q(), f => f).slice(0, 100)}>
							{f => (
								<li>
									<button type="button" data-name={join(p.v.cwd, f)} onClick={() => setFile(join(p.v.cwd, f.replace(/\//g, state.sep)))}>
										<Icon name="file" size={14} />
										<span class="file-path">
											<b>{nameOf(f)}</b> <small>{f}</small>
										</span>
									</button>
								</li>
							)}
						</For>
					</ul>
				}
			>
				<Show when={kept.latest}>
					{path => <Choice label="Whose files" value={root() === p.v.cwd ? 'project' : 'kept'} options={[['project', 'Project'], ['kept', 'Kept by omp']]} onChange={w => stand(w === 'project' ? p.v.cwd : path())} />}
				</Show>
				<div class="crumbs">
					<Show when={inside()}>
						<IconButton icon="undo-2" size={13} label="Up one folder" onClick={() => setDir(listing.latest?.parent ?? root())} />
					</Show>
					<span title={dir()}>{(root() === kept.latest ? 'For this session' : nameOf(root())) + dir().slice(root().length).replace(/\\/g, '/')}</span>
				</div>
				<ul class="tree-list">
					<For each={listing.latest?.entries}>
						{(e: any) => (
							<li>
								<button type="button" data-name={join(dir(), e.name)} onClick={() => (e.dir ? setDir : setFile)(join(dir(), e.name))}>
									<Icon name={e.dir ? 'folder' : 'file'} size={14} />
									<span class="file-path">{e.name}</span>
								</button>
							</li>
						)}
					</For>
				</ul>
			</Show>
		</Show>
	)
}

type Entry = { id: string; parent: string | null; who: string; text: string; label?: string }
type Node = Entry & { children: Node[] }
/** The line you are on (else the newest) stays straight; what you left sits one step in, before the line goes on. */
export function historyRows(list: Entry[], leaf: string | undefined, all: boolean) {
	const out: { n: Node; depth: number; on: boolean }[] = []
	const nodes = new Map<string, Node>(list.map(e => [e.id, { ...e, children: [] }]))
	const roots: Node[] = []
	for (const n of nodes.values()) (nodes.get(n.parent ?? '')?.children ?? roots).push(n)
	const path = new Set<string>()
	for (let id = leaf; id && !path.has(id); id = nodes.get(id)?.parent ?? undefined) path.add(id)
	const stack: { n: Node; depth: number }[] = []
	const push = (forks: Node[], depth: number) => {
		const main = forks.find(c => path.has(c.id)) ?? forks.at(-1)
		if (main) stack.push({ n: main, depth })
		for (const c of forks.reverse()) if (c !== main) stack.push({ n: c, depth: depth + 1 })
	}
	push(roots, 0)
	while (stack.length) {
		const { n, depth } = stack.pop()!
		if (n.label || n.who === 'user' || (all && n.who === 'assistant' && n.text)) out.push({ n, depth, on: path.has(n.id) })
		// Labels and titles hang off the conversation without branching it.
		push(n.children.filter(c => !/^(label|title_change|custom)$/.test(c.who) || c.children.length), depth)
	}
	return out
}
function Tree(p: { v: View }) {
	const [data, { refetch }] = createResource(
		() => (p.v.path ? `${p.v.path}:${p.v.items.length}` : undefined),
		async () => {
			const list = await ask<Entry[]>('outline', { path: p.v.path })
			const last = list.at(-1)?.id
			// omp may stand on another branch than the newest entry in the file.
			const leaf = p.v.tab && last ? ((await rpc(p.v.id, 'get_entries', { since: last }).catch(() => undefined))?.leafId ?? last) : last
			return { list, leaf }
		},
	)
	const [all, setAll] = createSignal(false)
	const rows = createMemo(() => (data.error || !data.latest ? [] : historyRows(data.latest.list, data.latest.leaf, all())))
	const jump = async (entryId: string, summarize: boolean) => {
		const r = await command(p.v.id, 'navigate_tree', { entryId, summarize })
		if (r.cancelled) return
		await reload(p.v.id)
		if (r.editorText) setEditorText({ view: p.v.id, text: unmarked(r.editorText) })
		refetch()
	}
	const relabel = async (n: Node) => {
		const label = await askText('Label this point', n.label ?? '')
		if (label !== null) act(command(p.v.id, 'set_label', { entryId: n.id, label: label.trim() || undefined }).then(refetch))
	}
	return (
		<Show when={rows().length} fallback={<Empty icon="list-tree" title="No history yet" text="Every prompt appears here. Go back to one to try another way; nothing is lost." />}>
			<div class="panel-bar">
				<span>{rows().filter(r => r.n.who === 'user').length} {rows().filter(r => r.n.who === 'user').length === 1 ? 'prompt' : 'prompts'}</span>
				<button type="button" class="link" aria-pressed={all()} onClick={() => setAll(!all())}>{all() ? 'Prompts only' : 'Show replies'}</button>
			</div>
			<ol class="history">
				<For each={rows()}>
					{r => (
						<li classList={{ on: r.on, leaf: r.n.id === data.latest?.leaf, reply: r.n.who !== 'user' }} style={{ '--depth': r.depth }}>
							<span class="history-text" title={r.n.text}>
								<Show when={r.n.label}>
									<em>{r.n.label}</em>
								</Show>
								{r.n.text || 'Image'}
							</span>
							<Menu
								label="History actions"
								class="icon-button"
								choices={() => [
									{ label: 'Go back to here', icon: 'undo-2', run: () => act(jump(r.n.id, false)) },
									{ label: 'Go back, summarise what I leave', icon: 'archive', run: () => act(jump(r.n.id, true)) },
									{ label: 'Fork the session here', icon: 'git-fork', run: () => act(command(p.v.id, 'fork', { entryId: r.n.id }).then(() => reload(p.v.id))) },
									{ label: r.n.label ? 'Change label' : 'Add label', icon: 'tag', run: () => relabel(r.n) },
								]}
							>
								<Icon name="ellipsis" size={14} />
							</Menu>
						</li>
					)}
				</For>
			</ol>
		</Show>
	)
}

function Aside(p: { v: View }) {
	const [text, setText] = createSignal('')
	const [follow, setFollow] = createSignal('')
	const send = (e: Event) => {
		e.preventDefault()
		const question = text().trim()
		if (!question) return
		setText('')
		act(ensure(p.v.id).then(() => rpc(p.v.id, 'btw', { question, recordId: follow() || undefined })).then(r => setFollow(r.record.id)))
	}
	return (
		<div class="aside">
			<div class="aside-log">
				<Show when={p.v.btw.length} fallback={<Empty icon="message-circle-question-mark" title="Ask on the side" text="Questions here see the conversation but never enter it, so the main run is not disturbed." />}>
					<For each={p.v.btw}>
						{(r: any) => (
							<section classList={{ picked: follow() === r.id }}>
								<Index each={[r, ...(r.followUps ?? [])]}>
									{turn => (
										<>
											<h4>{turn().question}</h4>
											<Markdown text={turn().answer ?? ''} />
										</>
									)}
								</Index>
								<Show when={r.error}>
									<p class="note error">{r.error}</p>
								</Show>
								<footer class="actions">
									<Copy text={() => r.answer} />
									<button type="button" class="link" onClick={() => setFollow(follow() === r.id ? '' : r.id)}>{follow() === r.id ? 'Following up' : 'Follow up'}</button>
									<small>{ago(r.createdAt)}</small>
								</footer>
							</section>
						)}
					</For>
				</Show>
			</div>
			<form class="mini-composer" onSubmit={send}>
				<input type="text" aria-label="Side question" placeholder={follow() ? 'Follow up…' : 'Ask without interrupting…'} value={text()} onInput={e => setText(e.currentTarget.value)} />
				<button class="send" aria-label="Ask" disabled={!text().trim()}>
					<Icon name="arrow-up" />
				</button>
			</form>
		</div>
	)
}

function Info(p: { v: View }) {
	const st = () => p.v.st
	const s = () => p.v.stats
	const [goal, setGoal] = createSignal('')
	const op = (o: string, more = {}) => act(command(p.v.id, 'goal', { op: o, ...more }))
	const cached = () => (s()?.tokens.input + s()?.tokens.cacheRead ? (s().tokens.cacheRead / (s().tokens.input + s().tokens.cacheRead + s().tokens.cacheWrite)) * 100 : 0)
	return (
		<div class="session-info">
			<Show when={p.v.tab} fallback={<Empty icon="gauge" title="omp is not running here" text="You are reading the saved file. Typing a message starts omp." action={['Start omp', () => act(ensure(p.v.id))]} />}>
				<Show when={st().contextUsage}>
					{c => (
						<section>
							<h3>Context</h3>
							<div class="gauge" classList={{ high: c().percent > 80 }}>
								<i style={{ width: `${Math.min(c().percent, 100)}%` }} />
							</div>
							<p class="pair">
								<b>{compact(c().tokens)}</b> of {compact(c().contextWindow)} tokens <span>{Math.round(c().percent)}%</span>
							</p>
							<div class="row-buttons">
								<button type="button" class="button small" onClick={() => setOverlay('compact')}>Compact…</button>
								<button type="button" class="button small" onClick={() => act(command(p.v.id, 'clear_context').then(() => reload(p.v.id)))}>Clear</button>
							</div>
						</section>
					)}
				</Show>
				<Show when={s()?.tokens}>
					<section>
						<h3>Usage</h3>
						<dl class="stats">
							<dt>Cost</dt>
							<dd>{money(s().cost)}</dd>
							<dt>Input</dt>
							<dd>{compact(s().tokens.input)}</dd>
							<dt>Output</dt>
							<dd>{compact(s().tokens.output)}</dd>
							<dt>Read from cache</dt>
							<dd>{compact(s().tokens.cacheRead)} <small>{Math.round(cached())}%</small></dd>
							<dt>Messages</dt>
							<dd>{s().totalMessages}</dd>
							<dt>Tool calls</dt>
							<dd>{s().toolCalls}</dd>
						</dl>
					</section>
				</Show>
				<section>
					<h3>Goal</h3>
					<Show
						when={st().goal?.goal}
						fallback={
							<form class="mini-composer" onSubmit={e => (e.preventDefault(), goal().trim() && op('create', { objective: goal().trim() }), setGoal(''))}>
								<input type="text" aria-label="Goal" placeholder="Keep working until…" value={goal()} onInput={e => setGoal(e.currentTarget.value)} />
								<button class="send" aria-label="Set goal" disabled={!goal().trim()}>
									<Icon name="target" />
								</button>
							</form>
						}
					>
						{g => (
							<>
								<p>{g().objective}</p>
								<p class="pair">
									<b>{g().status}</b> {compact(g().tokensUsed)} tokens · {duration(g().timeUsedSeconds * 1000)}
								</p>
								<div class="row-buttons">
									<button type="button" class="button small" onClick={() => op(g().status === 'paused' ? 'resume' : 'pause')}>{g().status === 'paused' ? 'Resume' : 'Pause'}</button>
									<button type="button" class="button small danger" onClick={() => op('drop')}>Drop</button>
								</div>
							</>
						)}
					</Show>
				</section>
			</Show>
			<section>
				<h3>Session</h3>
				<dl class="stats">
					<dt>Folder</dt>
					<dd class="wrap"><Long text={short(p.v.cwd)} /></dd>
					<Show when={p.v.path}>
						<dt>File</dt>
						<dd class="wrap"><Long text={nameOf(p.v.path!)} /></dd>
					</Show>
					<dt>State</dt>
					<dd>{tabOf(p.v)?.busy ? 'Working' : p.v.tab ? 'Ready' : 'Saved'}</dd>
				</dl>
				<div class="row-buttons">
					<button type="button" class="button small" onClick={() => act(command(p.v.id, 'export_html').then(r => (toast(`Exported to ${r.path}`, 'info'), isDesktop ? reveal(r.path) : download(r.path))))}>Export HTML</button>
					<button type="button" class="button small" onClick={() => act(command(p.v.id, 'handoff', {}).then(() => reload(p.v.id)))}>Hand off to a new session</button>
				</div>
			</section>
		</div>
	)
}

export function Drawer(p: { v: View }) {
	/** A plugin's panel goes when the plugin does. */
	const active = () => (panels().some(x => x.id === panel()) ? panel() : 'info') as Panel
	const badge = (id: Panel) => {
		if (id === 'agents') return Object.values(p.v.agents).filter(a => RUNNING.test(a.status)).length
		if (id === 'changes') return p.v.git?.status.split('\n').filter(Boolean).length
		if (id === 'todos') return p.v.todos.flatMap(x => x.tasks).filter(t => t.status === 'pending' || t.status === 'in_progress').length
	}
	return (
		<aside class="bench" data-view={p.v.id} aria-label={panels().find(x => x.id === active())?.label}>
			<header data-tauri-drag-region>
				<Show when={active()} keyed>{id => <Lettering as="h2" text={panels().find(x => x.id === id)!.label.toLowerCase()} size={28} draw />}</Show>
				<span class="spacer" data-tauri-drag-region />
				<IconButton icon="x" label="Close panel" onClick={() => setPanel('')} />
			</header>
			<div class="bench-tabs" role="tablist">
				<For each={panels()}>
					{x => (
						<button type="button" role="tab" class="icon-button" classList={{ active: active() === x.id }} aria-selected={active() === x.id} aria-label={x.label} data-tip={x.label} data-side="down" onClick={() => setPanel(x.id)}>
							<Icon name={x.icon} />
							<Show when={badge(x.id)}><sup>{badge(x.id)}</sup></Show>
						</button>
					)}
				</For>
			</div>
			<div class="bench-body" role="tabpanel">
				<Show when={p.v.id} keyed>
					<Switch>
						<Match when={active() === 'todos'}><TodoPanel v={p.v} /></Match>
						<Match when={active() === 'agents'}><Agents v={p.v} /></Match>
						<Match when={active() === 'changes'}><Changes v={p.v} /></Match>
						<Match when={active() === 'files'}><Files v={p.v} /></Match>
						<Match when={active() === 'tree'}><Tree v={p.v} /></Match>
						<Match when={active() === 'aside'}><Aside v={p.v} /></Match>
						<Match when={active() === 'info'}><Info v={p.v} /></Match>
						<Match keyed when={added().panels.find(x => x.id === active())}>{x => <AddedPanel v={p.v} of={x} />}</Match>
					</Switch>
				</Show>
			</div>
		</aside>
	)
}
