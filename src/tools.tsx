// One card per tool call: a summary line that is enough on its own, and a body for when it is not.
import { createEffect, createMemo, createSignal, For, Match, Show, Switch, type JSX } from 'solid-js'
import { plain, toBlocks, type Block, type ToolRun } from './convo'
import { highlight, languageOf, Markdown } from './Markdown'
import { Island } from './line'
import { animate } from './motion'
import { copying, offer } from './Names'
import { setPanel } from './panel'
import { Dots, Work } from './parts'
import { prefs } from './prefs'
import { printed, Readout, ShellCard } from './shell'
import { saveImage } from './save'
import { act, ask, toast } from './store'
import { duration, Icon, Long, strip } from './ui'
import { wake } from './world'

type Call = Extract<Block, { t: 'tool' }>

const NAME: Record<string, string> = {
	read: 'Read', edit: 'Edited', ast_edit: 'Edited', write: 'Wrote', grep: 'Searched', ast_grep: 'Searched code', glob: 'Looked for', bash: 'Ran', find: 'Searched code', eval: 'Ran code', task: 'Agents', todo: 'Todos',
	wait: 'Waited', web_search: 'Searched the web', ask: 'Asked you', lsp: 'Language server', debug: 'Debugged', advise: 'Advised', github: 'GitHub', goal: 'Goal',
	vibe_spawn: 'Sent out', vibe_send: 'Told', vibe_wait: 'Waited for', vibe_kill: 'Let go of', vibe_list: 'Looked at the workers',
}
/** The same while it is still going on. */
const NOW: Record<string, string> = {
	read: 'Reading', edit: 'Editing', ast_edit: 'Editing', write: 'Writing', grep: 'Searching', ast_grep: 'Searching code', glob: 'Looking for', bash: 'Running', find: 'Searching code', eval: 'Running code',
	wait: 'Waiting', web_search: 'Searching the web', ask: 'Asking you', debug: 'Debugging', advise: 'Advising', vibe_spawn: 'Sending out', vibe_send: 'Telling', vibe_wait: 'Waiting for', vibe_kill: 'Letting go of', vibe_list: 'Looking at the workers',
}
export const title = (n: string, live: boolean) => {
	if (live && NOW[n]) return NOW[n]
	if (NAME[n]) return NAME[n]
	const s = n.replace(/^mcp__/, '').replace(/__?/g, ' ')
	return s ? s[0].toUpperCase() + s.slice(1) : 'Tool'
}

/** Arguments still streaming in are broken JSON; pull out the field worth showing. */
const partial = (raw: string, key: string) => {
	const m = raw.match(new RegExp(`"${key}"\\s*:\\s*"((?:[^"\\\\]|\\\\.)*)`))
	return m?.[1].replace(/\\n/g, '\n').replace(/\\t/g, '\t').replace(/\\(["\\/])/g, '$1')
}

export function summary(c: Call): string {
	const field = (k: string) => (typeof c.args[k] === 'string' ? c.args[k] : partial(c.raw ?? '', k)) as string | undefined
	switch (c.name) {
		case 'bash':
			return field('command') ?? ''
		case 'edit':
			return field('input')?.match(/^\[?([^\]#\n]+)/)?.[1] ?? field('path') ?? ''
		case 'grep':
			return [field('pattern'), field('path')].filter(Boolean).join('  in  ')
		case 'glob':
			return field('pattern') ?? field('path') ?? ''
		case 'eval':
			return field('title') ?? field('language') ?? ''
		case 'task':
			return field('description') ?? (Array.isArray(c.args.tasks) ? c.args.tasks.map((t: any) => t.name ?? t.description ?? t.task?.split('\n')[0]).join(', ') : (field('agent') ?? ''))
		case 'vibe_spawn':
			return field('name') ?? 'a worker'
		case 'vibe_send':
		case 'vibe_kill':
			return field('session') ?? ''
		case 'vibe_wait':
			return c.args.sessions?.join(', ') || 'the workers'
		case 'ask':
			return (field('html') ?? '').replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim()
		case 'todo':
			return [field('op'), field('task')].filter(Boolean).join(' ')
		default:
			return field('path') ?? field('query') ?? field('url') ?? field('note') ?? field('question') ?? field('i') ?? ''
	}
}

const count = (n: number | undefined, one: string, many = `${one}s`) => (n === undefined ? '' : `${n} ${n === 1 ? one : many}`)
function badge(c: Call, d: any): JSX.Element {
	if (!d) return null
	switch (c.name) {
		case 'grep':
			return count(d.matchCount, 'match', 'matches')
		case 'glob':
			return count(d.fileCount, 'file')
		case 'read':
			return count(d.totalLines, 'line')
		case 'edit':
		case 'ast_edit': {
			const lines = diffs(d).flatMap(x => x.diff.split('\n'))
			return (
				<>
					<span class="added">+{lines.filter(l => l[0] === '+').length}</span> <span class="removed">−{lines.filter(l => l[0] === '-').length}</span>
				</>
			)
		}
		case 'web_search':
			return count(d.response?.sources?.length, 'source')
	}
}
const diffs = (d: any): { path?: string; diff: string }[] => (d?.perFileResults ?? [d]).filter((x: any) => x?.diff)

/** Long output folds to its first lines, or its last for a shell, where the end matters. */
export function Output(p: { text: string; lang?: string; tail?: boolean; lines?: number; class?: string }) {
	const [all, setAll] = createSignal(false)
	const lines = createMemo(() => strip(p.text).replace(/\s+$/, '').split('\n'))
	const max = () => p.lines ?? 14
	const shown = () => (all() || lines().length <= max() + 2 ? lines() : p.tail ? lines().slice(-max()) : lines().slice(0, max()))
	return (
		<Show when={p.text.trim()}>
			<div class={`output ${p.class ?? ''}`}>
				<pre innerHTML={highlight(shown().join('\n'), p.lang)} />
				<Show when={shown().length < lines().length || (all() && lines().length > max() + 2)}>
					<button type="button" class="more" onClick={() => setAll(!all())}>
						{all() ? 'Show less' : `Show all ${lines().length} lines`}
					</button>
				</Show>
			</div>
		</Show>
	)
}

/** `User answers:\n{…}` as name and value pairs; undefined for anything else. */
function answers(text: string) {
	try {
		const all = Object.entries(JSON.parse(text.slice(text.indexOf('{'))))
		return all.map(([k, v]): [string, string] => [k, v === true ? 'Yes' : v === false ? 'No' : (Array.isArray(v) ? v.join(', ') : String(v)) || 'None'])
	} catch {}
}

/** omp's `±line|text` diffs and Git's unified ones. */
export function Diff(p: { text: string; path?: string }) {
	const [all, setAll] = createSignal(false)
	const rows = createMemo(() => {
		let [a, b] = [0, 0]
		return p.text.replace(/\n$/, '').split('\n').flatMap(l => {
			const own = l.match(/^([ +-])\s*(\d+)\|(.*)$/)
			if (own) return [{ sign: own[1], n: own[2], text: own[3] }]
			const hunk = l.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)/)
			if (hunk) {
				;[a, b] = [+hunk[1], +hunk[2]]
				return [{ sign: '@', n: '', text: l.replace(/^@@.*?@@/, '').trim() }]
			}
			if (/^(diff |index |--- |\+\+\+ |new file|deleted file|similarity|rename |old mode|new mode|\\ No)/.test(l)) return []
			if (l[0] === '+') return [{ sign: '+', n: b ? `${b++}` : '', text: l.slice(1) }]
			if (l[0] === '-') return [{ sign: '-', n: a ? `${a++}` : '', text: l.slice(1) }]
			a++
			return [{ sign: ' ', n: b ? `${b++}` : '', text: l.replace(/^ /, '') }]
		})
	})
	const lang = () => languageOf(p.path)
	const shown = () => (all() ? rows() : rows().slice(0, 400))
	return (
		<div class="diff" role="table" aria-label={`Changes${p.path ? ` to ${p.path}` : ''}`}>
			<For each={shown()}>
				{r => (
					<div role="row" class={r.sign === '+' ? 'add' : r.sign === '-' ? 'del' : r.sign === '@' ? 'hunk' : ''}>
						<span role="cell" class="n">{r.n}</span>
						<span role="cell" class="s">{r.sign === '@' ? '⋯' : r.sign}</span>
						<code role="cell" innerHTML={highlight(r.text, lang()) || ' '} />
					</div>
				)}
			</For>
			<Show when={shown().length < rows().length}>
				<button type="button" class="more" onClick={() => setAll(true)}>Show all {rows().length} lines</button>
			</Show>
		</div>
	)
}

export const Todos = (p: { phases: any[] }) => (
	<div class="todos">
		<For each={p.phases}>
			{phase => (
				<section>
					<Show when={p.phases.length > 1 || !/^(todos?|tasks?|default)$/i.test(phase.name)}>
						<h4>{phase.name}</h4>
					</Show>
					<ul>
						<For each={phase.tasks}>
							{(t: any) => (
								<li class={t.status}>
									<i aria-hidden="true">
										<Show when={t.status === 'completed'}>
											<Icon name="check" size={11} />
										</Show>
									</i>
									<span>{t.content}</span>
								</li>
							)}
						</For>
					</ul>
				</section>
			)}
		</For>
	</div>
)

export const RUNNING = /^(pending|running|started)$/
/** One row to each agent. Its dots count the steps it has taken; omp does not say how many are left. */
export function Crew(p: { list: any[]; onOpen?: (id: string) => void }) {
	return (
		<ul class="crew">
			<For each={p.list}>
				{a => {
					const g = () => a.progress ?? {}
					const live = () => RUNNING.test(a.status)
					return (
						<li classList={{ done: !live() }}>
							<button type="button" onClick={() => (p.onOpen ? p.onOpen(a.id) : setPanel('agents'))}>
								<Island seed={a.id} size={24} mood={live() ? 'busy' : /fail|abort/.test(a.status) ? 'failed' : 'done'} />
								<b>{a.description || a.id}</b>
								<small>{live() ? g().currentToolIntent || g().lastIntent || g().currentTool || 'Starting' : a.status === 'completed' ? 'Finished' : a.status}</small>
								<Dots at={live() ? Math.min(g().toolCount ?? 0, 12) / 12 : 1} good={a.status === 'completed'} />
							</button>
						</li>
					)
				}}
			</For>
		</ul>
	)
}

function Body(p: { call: Call; run?: ToolRun; agents?: any[] }) {
	const d = () => p.run?.result?.details
	const text = () => plain(p.run?.result?.content)
	const images = () => toBlocks(p.run?.result?.content).filter(b => b.t === 'image')
	const code = () => (typeof p.call.args.code === 'string' ? p.call.args.code : (partial(p.call.raw ?? '', 'code') ?? ''))
	const content = () => (typeof p.call.args.content === 'string' ? p.call.args.content : (partial(p.call.raw ?? '', 'content') ?? ''))
	const failed = () => p.run?.state === 'error'
	const args = () => Object.entries(p.call.args).filter(([k]) => k !== 'i')
	return (
		<>
			<Switch
				fallback={
					<>
						<Show when={args().length && !NAME[p.call.name]}>
							<dl class="args">
								<For each={args()}>
									{([k, v]) => (
										<>
											<dt>{k}</dt>
											<dd>{typeof v === 'string' ? v : JSON.stringify(v)}</dd>
										</>
									)}
								</For>
							</dl>
						</Show>
						<Output text={text()} lang={p.call.name === 'read' ? languageOf(p.call.args.path) : undefined} />
					</>
				}
			>
				<Match when={missed(p.call.name, p.run)}>
					{/* What it tried, then omp's words. Whole and wrapped: both can be long. */}
					<p class="tool-what">{summary(p.call)}</p>
					<div class="output"><pre class="plain">{strip(text()).trimEnd()}</pre></div>
				</Match>
				<Match when={failed()}>
					<Output text={text()} class="failed" />
				</Match>
				<Match when={diffs(d()).length}>
					<For each={diffs(d())}>
						{f => (
							<>
								<Show when={d().perFileResults?.length > 1}>
									<p class="file-name" data-name={f.path}><Long text={f.path} /></p>
								</Show>
								<Diff text={f.diff} path={f.path ?? summary(p.call)} />
							</>
						)}
					</For>
				</Match>
				<Match when={p.call.name === 'write' && content()}>
					<Output text={content()} lang={languageOf(summary(p.call))} tail={!!p.call.raw} />
				</Match>
				<Match when={p.call.name === 'todo' && d()?.phases}>
					<Todos phases={d().phases} />
				</Match>
				<Match when={p.call.name === 'eval'}>
					<Output text={code()} lang={p.call.args.language === 'py' ? 'python' : 'javascript'} class="input" />
					<Output text={text()} tail />
				</Match>
				<Match when={p.call.name === 'web_search' && d()?.response?.sources?.length}>
					<Markdown text={d().response.sources.map((s: any) => `- [${(s.title ?? s.url).replace(/[[\]]/g, '')}](${s.url})`).join('\n')} />
				</Match>
				<Match when={p.call.name === 'task'}>
					<Show when={p.agents?.length} fallback={<Output text={text()} />}><Crew list={p.agents!} /></Show>
				</Match>
				<Match when={p.call.name === 'ask' && answers(text())}>
					{list => (
						<dl class="answers">
							<For each={list()}>{([name, value]) => <><dt>{name.replace(/[_-]+/g, ' ')}</dt><dd>{value}</dd></>}</For>
						</dl>
					)}
				</Match>
				<Match when={/^vibe_(spawn|send)$/.test(p.call.name)}>
					<Markdown text={String(p.call.args.prompt ?? p.call.args.message ?? '')} />
				</Match>
				<Match when={p.call.name === 'advise'}>
					<Markdown text={p.call.args.note ?? ''} />
				</Match>
			</Switch>
			<For each={images()}>{b => <Picture data={(b as any).data} mime={(b as any).mime} />}</For>
		</>
	)
}

/** The clipboard of a browser takes no other kind than PNG. */
async function copyImage(src: string) {
	const img = Object.assign(new Image(), { src })
	await img.decode()
	const c = Object.assign(document.createElement('canvas'), { width: img.naturalWidth, height: img.naturalHeight })
	c.getContext('2d')!.drawImage(img, 0, 0)
	const png = await new Promise<Blob>((yes, no) => c.toBlob(b => (b ? yes(b) : no(new Error('This image could not be read')))))
	if (!navigator.clipboard?.write) throw new Error('Images cannot be copied here. Save it instead.')
	await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })])
}

export function Picture(p: { data: string; mime: string }) {
	const [src, setSrc] = createSignal(p.data?.startsWith('blob:') ? '' : `data:${p.mime};base64,${p.data}`)
	const [zoom, setZoom] = createSignal(false)
	if (!src() && p.data) ask('blob', { ref: p.data }).then(d => setSrc(`data:${p.mime};base64,${d}`), () => {})
	return (
		<Show when={src()} fallback={<p class="empty">Image not available</p>}>
			<button type="button" class="picture" classList={{ zoom: zoom() }} aria-label={zoom() ? 'Shrink image' : 'Enlarge image'} ref={el => offer(el, () => [
				{ label: 'Copy image', icon: 'copy', run: () => act(copyImage(src()).then(() => toast('Copied', 'info'))) },
				{ label: 'Save image', icon: 'download', run: () => act(saveImage(src())) },
			])} onClick={() => setZoom(!zoom())}>
				<img src={src()} alt="Attached" loading="lazy" />
			</button>
		</Show>
	)
}

/** What stands where a failed todo update is named. */
export const UNCHANGED = 'list not changed'
/** A todo call that did not go through: the model's slip, mostly put right by its next call, so it is told quietly. */
export const missed = (name: string, run?: ToolRun) => name === 'todo' && run?.state === 'error'

const QUIET = /^(vibe_wait|vibe_kill|vibe_list|read|grep|glob|find|ast_grep|lsp|wait|web_search)$/
/** Whether a tool works on one file, so its line can be taken for a path. */
export const onFile = (name: string) => /^(read|write|edit|ast_edit)$/.test(name)

/** `within` a line of steps it is shut until you ask for it, unless it failed. */
/** What a line of steps says a call was about. */
export function short(c: Call) {
	const on = summary(c).split('\n')[0].split('  in  ')[0].trim()
	return onFile(c.name) ? on.split(/[\\/]/).filter(Boolean).at(-1) ?? on : on
}

/** `only`: all that an opened line of steps holds. The line is its head, so what that says is not said again. */
export function ToolCard(p: { within?: boolean; only?: boolean; call: Call; run?: ToolRun; live: boolean; agents?: Record<string, any> }) {
	// A call with no result is still going only if omp is; otherwise it was cut off.
	const state = () => p.run?.state ?? (p.live ? 'waiting' : 'stopped')
	const going = () => state() === 'running' || state() === 'waiting'
	const slip = () => missed(p.call.name, p.run)
	const failed = () => !slip() && (state() === 'error' || !!p.run?.result?.details?.exitCode)
	const agents = createMemo(() => (p.call.name === 'task' ? Object.values(p.agents ?? {}).filter(a => a.parentToolCallId === p.call.id).sort((a, b) => a.index - b.index) : []))
	/** omp keeps no record of agents from an earlier run, only the text it told itself. */
	const raw = () => p.call.name === 'task' && !agents().length && !going()
	const initial = () => prefs.tools === 'open' || (prefs.tools === 'preview' && !p.within && !QUIET.test(p.call.name) && !raw())
	const [touched, setTouched] = createSignal<boolean>()
	// It stays open when more steps join it.
	createEffect(() => p.only && setTouched(true))
	const open = () => p.only || (touched() ?? (initial() || failed()))
	const ms = () => p.run?.result?.details?.wallTimeMs ?? (p.run?.ended && p.run.started ? p.run.ended - p.run.started : 0)
	const enter = (el: Element) => p.live && queueMicrotask(() => el.isConnected && animate(el, [{ opacity: 0, transform: 'translateY(14px)' }, { opacity: 1, transform: 'none' }], 480))
	const toggle = () => (setTouched(!open()), wake(700))
	const out = () => strip(plain(p.run?.result?.content)).trim()
	const what = () => (slip() ? UNCHANGED : p.run?.result?.details?.spawned?.id ?? summary(p.call).split('\n')[0])
	return (
		<Show when={p.call.name !== 'bash' || p.within} fallback={
			<ShellCard ref={enter} command={summary(p.call)} text={plain(p.run?.result?.content)} state={p.run?.result?.details?.async?.jobId ? 'behind' : state()} code={p.run?.result?.details?.exitCode} ms={ms()} open={open()} onOpen={toggle} />
		}>
		<section class={['tool', state(), failed() && 'failed', open() && 'open', going() && 'live'].filter(Boolean).join(' ')} ref={el => (enter(el), offer(el, () => [!!out() && copying('Copy output', out()), !p.only && { label: open() ? 'Hide details' : 'Show details', icon: open() ? 'chevron-up' : 'chevron-down', run: toggle }]))}>
			<Show when={!p.only} fallback={<Show when={p.call.name !== 'bash' && !slip() && what() !== short(p.call)}><p class="tool-what">{what()}</p></Show>}>
			<button type="button" class="tool-head" aria-expanded={open()} onClick={toggle}>
				<Work name={p.call.name} live={going()} failed={failed()} />
				<b>{title(p.call.name, going())}</b>
				<span class="what" classList={{ words: slip() }} title={summary(p.call)} data-name={onFile(p.call.name) ? summary(p.call) : undefined}>{what()}</span>
				<span class="badge">
					{badge(p.call, p.run?.result?.details)}
					<Show when={p.call.name === 'bash' && p.run?.result?.details?.exitCode}>{n => <span class="removed">exit {n()}</span>}</Show>
					<Show when={ms() > 1000}> {duration(ms())}</Show>
					<Show when={state() === 'stopped'}>stopped</Show>
				</span>
				<Icon name="chevron-down" size={13} class="turn" />
			</button>
			</Show>
			<Show when={open()}>
				<div class="tool-body">
					<Show when={p.call.name === 'bash'} fallback={<Body call={p.call} run={p.run} agents={agents()} />}>
						{/* The row has room for one line of it. */}
						<Show when={summary(p.call).length > 40 || summary(p.call).includes('\n')}><Output text={summary(p.call)} lang="bash" /></Show>
						<div class="sh"><Readout text={printed(plain(p.run?.result?.content))} going={going()} failed={failed()} lost={[]} /></div>
					</Show>
				</div>
			</Show>
		</section>
		</Show>
	)
}
