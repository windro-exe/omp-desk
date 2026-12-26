// What a category does, in a small piece of a real chat that follows your settings.
import { createEffect, createMemo, For, on, Show, type JSX } from 'solid-js'
import { shortcutText } from '../keys'
import { place } from '../panel'
import { Island, Mark } from '../line'
import { Magic } from '../parts'
import { prefs } from '../prefs'
import { theme } from '../theme'
import { Logo, Wires } from '../dots'
import { Icon, Long } from '../ui'
import { state } from '../store'
import { chosen, entry, list, models, options, SEGMENTS, val } from './catalogue'
import { hot } from './rows'

const yes = (id: string) => val(id) === true || val(id) === 'on'
const effort = () => (val('defaultThinkingLevel') === 'auto' ? 0.65 : (options('defaultThinkingLevel').findIndex(o => o[0] === val('defaultThinkingLevel')) - 1) / 6)
const Patch = () => (
	<svg class="patch" viewBox="0 0 160 30" aria-hidden="true">
		<For each={Array.from({ length: 104 }, (_, i) => [i % 26, Math.floor(i / 26)])}>{([x, y]) => <circle cx={3 + x * 6} cy={6 + y * 6} style={{ r: `${Math.max(0.5, Math.min(2.6, 0.5 + 2.6 * (effort() * 1.2 - x / 26) * 1.7 + (((x * 7 + y * 13) % 5) - 2) * 0.12))}px`, 'transition-delay': `${x * 9}ms` }} />}</For>
	</svg>
)
const Gate = (p: { for: string; what: string; code: string; waits: boolean; note?: string }) => (
	<li data-for={p.for} classList={{ waits: p.waits }}><i /><span>{p.what} <code><Long text={p.code} /></code></span><b>{p.note ?? (p.waits ? 'Waits for you' : 'Goes ahead')}</b></li>
)
const Pop = (p: { for: string; on: boolean; title: string; text: string }) => (
	<div class="pop" data-for={p.for} classList={{ off: !p.on }}><Mark size={20} mood="idle" /><span><b>{p.title}</b><small>{p.on ? p.text : 'Stays quiet'}</small></span></div>
)
const Mine = (p: { children: JSX.Element }) => <div class="mine">{p.children}</div>
const reads = () => /cached/.test(val('tools.approvalMode'))
const mode = () => val('tools.approvalMode')
const CREW = ['Parser', 'Tests', 'Docs', 'Types', 'Server', 'Client', 'Search', 'Styles']

const KEYBOARD = ['Esc 1 2 3 4 5 6 7 8 9 0 - =', 'Tab Q W E R T Y U I O P [ ]', 'A S D F G H J K L ; Enter', 'Shift Z X C V B N M , . /', 'Ctrl Alt Space Left Up Down Right'].map(r => r.split(' '))
const SIGNS: Record<string, string> = { Left: '←', Up: '↑', Down: '↓', Right: '→' }
const Step = (p: { for: string; on: boolean; children: JSX.Element }) => <li data-for={p.for} classList={{ off: !p.on }}><i /><span>{p.children}</span></li>
const raw = (v: unknown) => (v === undefined || v === null ? '' : typeof v === 'object' ? JSON.stringify(v) : String(v))

const SAMPLES: Record<string, () => JSX.Element> = {
	keys: () => {
		const id = createMemo<string>(was => (hot().startsWith('key.') ? hot().slice(4) : was), 'palette')
		const down = () => shortcutText(id()).toLowerCase().split(/[ +]/)
		return (
			<>
				<div class="board" aria-hidden="true"><For each={KEYBOARD}>{row => <div><For each={row}>{k => <kbd classList={{ down: down().includes(k.toLowerCase()) || down().includes(SIGNS[k]), wide: k.length > 1 && !SIGNS[k], space: k === 'Space' }}>{SIGNS[k] ?? k}</kbd>}</For></div>}</For></div>
				<p class="press"><b>{entry(`key.${id()}`)?.name}</b><small>{shortcutText(id()) || 'No shortcut yet'}</small></p>
			</>
		)
	},
	providers: () => {
		const one = () => place().split('/')[1]
		const names = () => (one() ? [one()] : [...new Set((models() ?? []).map(m => m.provider))].filter(n => !list('disabledProviders').includes(n)))
		return (
			<>
				<div class="hub"><Mark size={44} mood="idle" /><Show when={names().length}><Wires to={Math.min(names().length, 4)} /></Show><ul style={{ '--n': Math.min(names().length, 4) || 1 }}><For each={names().slice(0, 4)} fallback={<li><small>No provider yet</small></li>}>{n => <li><Logo id={n} size={40} /><small><Long text={n} /></small></li>}</For></ul><Show when={names().length > 4}><small>and {names().length - 4} more</small></Show></div>
				<ul class="gates">
					<li data-for="app.usage"><i /><span>Usage bar</span><Show when={prefs.usage !== 'off'} fallback={<b>Off</b>}><i class="gauge"><i style={{ width: '61%' }} /></i><b>61%</b></Show></li>
					<li data-for="usage.refreshInterval"><i /><span>Limits looked up</span><b>{val('usage.refreshInterval') === 'off' ? 'Never' : `Every ${chosen('usage.refreshInterval')}`}</b></li>
					<li data-for="providers.cacheRetention"><i /><span>Chat kept ready</span><b>{chosen('providers.cacheRetention')}</b></li>
					<li data-for="providers.webKeyless" classList={{ waits: !yes('providers.webKeyless') }}><i /><span>Web search without a key</span><b>{yes('providers.webKeyless') ? 'Allowed' : 'Off'}</b></li>
				</ul>
			</>
		)
	},
	system: () => (
		<ol class="line-up">
			<Step for="" on>omp starts</Step>
			<Step for="startup.checkUpdate update.channel" on={yes('startup.checkUpdate')}>{yes('startup.checkUpdate') ? `Looks for a new version${val('update.channel') === 'canary' ? ', early ones too' : ''}` : 'Does not look for updates'}</Step>
			<Step for="update.auto" on={yes('update.auto')}>{yes('update.auto') ? 'Installs it in the background' : 'Leaves installing to you'}</Step>
			<Step for="autoResume" on={yes('autoResume')}>{yes('autoResume') ? 'Opens your last session' : 'Opens an empty session'}</Step>
			<Step for="git.enabled" on={yes('git.enabled')}>{yes('git.enabled') ? 'Shows the branch you are on' : 'Shows nothing from git'}</Step>
			<Step for="power.sleepPrevention" on={val('power.sleepPrevention') !== 'off'}>{val('power.sleepPrevention') === 'off' ? 'Your computer may fall asleep' : 'Keeps your computer awake while it works'}</Step>
		</ol>
	),
	advanced: () => {
		const id = createMemo<string>(was => (state.settings?.[hot()] ? hot() : was), 'tools.approvalMode')
		return (
			<div class="term file"><small>config.yml</small><pre><span class="k">{id()}</span>: <span class="n">{state.settings?.[id()]?.redacted ? 'saved, not shown' : raw(val(id())).slice(0, 160) || 'not set'}</span></pre></div>
		)
	},
	general: () => (
		<>
			<Mine>Make the retries back off</Mine>
			<div data-for="defaultThinkingLevel"><Patch /><small>{chosen('defaultThinkingLevel')} thinking</small></div>
			<ul class="gates"><Gate for="tools.approvalMode" what="Change" code="retry.ts" waits={!['write', 'yolo'].includes(mode())} /><Gate for="tools.approvalMode" what="Run" code="npm test" waits={mode() !== 'yolo'} /></ul>
			<p data-for="app.theme app.size">Done. Retries now wait longer each time.</p>
			<Pop for="completion.notify" on={yes('completion.notify')} title="omp is done" text="Make the retries back off" />
		</>
	),
	appearance: () => (
		<>
			<Mine>How does the cart work out its total?</Mine>
			<p data-for="app.theme app.size app.sans app.density">It adds up the lines, then takes off the discount. The tax comes last, so a discount lowers it too.</p>
			<pre data-for="app.mono app.size"><span class="k">const</span> total = lines.<span class="f">reduce</span>(sum, <span class="n">0</span>)</pre>
			<p class="ends" data-for="app.accent"><span class="go">Allow</span><span class="link">cart/total.ts</span><Island seed="cart" size={34} mood="busy" /></p>
		</>
	),
	chat: () => (
		<>
			<Mine>Make the retries back off</Mine>
			<div data-for="app.thinking"><Show when={prefs.thinking !== 'closed'} fallback={<small>Thought for 6 seconds</small>}><p class="thinks">A fixed wait will not help: every client comes back at the same moment.</p></Show></div>
			<div data-for="app.tools" class="steps">
				<p><Icon name="file-search" size={14} />Read <code>retry.ts</code></p><Show when={prefs.tools === 'open'}><pre>1  export async function retry(…)</pre></Show>
				<p><Icon name="file-pen" size={14} />Changed <code>retry.ts</code></p><Show when={prefs.tools !== 'closed'}><pre><del>- wait(1000)</del>{'\n'}<ins>+ wait(500 * 2 ** n)</ins></pre></Show>
			</div>
			<div class="box">
				<p data-for="app.predict">Now add a<Show when={prefs.predict}><i> test for it</i> <kbd>Tab</kbd></Show></p>
				<div><span data-for="app.segments"><For each={prefs.segments}>{s => <small>{({ model: 'Opus 5.6', thinking: 'High', path: 'storefront', git: 'main', context: 'Context 41%', cost: '$0.42', speed: '86 t/s' } as any)[s] ?? SEGMENTS.find(x => x[0] === s)?.[1]}</small>}</For></span><kbd data-for="app.enter">{prefs.enterSends ? 'Enter' : 'Ctrl Enter'}</kbd></div>
			</div>
		</>
	),
	model: () => (
		<>
			<Mine>Why do two orders get the same number?</Mine>
			<div data-for="defaultThinkingLevel"><Patch /><small>{chosen('defaultThinkingLevel')} thinking</small></div>
			<p data-for="personality">{({ friendly: 'Good catch! Both requests read the counter before either one writes it.', pragmatic: 'Race: both requests read the counter before either writes.', none: 'Both requests read the counter before either one writes it.' } as any)[val('personality')] ?? 'Both requests read the counter before either one writes it. A transaction fixes it.'}</p>
			<Show when={yes('advisor.enabled')}><p class="aside" data-for="advisor.enabled"><b>Advisor</b> The import job uses the same counter.</p></Show>
			<small data-for="retry.maxRetries retry.modelFallback retry.waitForUsageReset">If a request fails: {chosen('retry.maxRetries') === 'Once' ? 'one more try' : `${val('retry.maxRetries')} more tries`}{yes('retry.modelFallback') ? ', then a backup model' : ', then it stops'}</small>
		</>
	),
	permissions: () => (
		<>
			<ul class="gates">
				<Gate for="tools.approvalMode" what="Read" code="src/retry.ts" waits={reads()} />
				<Gate for="tools.approvalMode" what="Change" code="src/retry.ts" waits={!['write', 'yolo'].includes(mode())} />
				<Gate for="tools.approvalMode" what="Run" code="npm test" waits={mode() !== 'yolo'} />
				<Gate for="bash.gitGuard" what="Run" code="git reset --hard" waits={mode() !== 'yolo' || yes('bash.gitGuard')} note={yes('bash.gitGuard') ? 'Refused' : undefined} />
				<Show when={val('tools.restrictedFolders')?.length}><Gate for="tools.restrictedFolders" what="Open" code={val('tools.restrictedFolders')[0]} waits /></Show>
			</ul>
			<p data-for="secrets.enabled">The model sees <code>API_KEY={val('secrets.enabled') === 'off' ? 'k3-81f…' : <i class="covered" aria-label="hidden" />}</code></p>
		</>
	),
	alerts: () => (
		<>
			<Pop for="completion.notify" on={yes('completion.notify')} title="omp is done" text="Make the retries back off" />
			<Pop for="ask.notify" on={yes('ask.notify')} title="omp has a question" text="Which database should the test use?" />
			<Pop for="pty.notify" on={yes('pty.notify')} title="A command needs you" text="npm login asks for a name" />
			<Pop for="error.notify" on={yes('error.notify')} title="omp stopped" text="The provider did not answer" />
		</>
	),
	input: () => (
		<>
			<div data-for="magicKeywords.enabled"><Mine><Magic text="ultrathink why the cart total is off by a cent" /></Mine></div>
			<small data-for="magicKeywords.enabled">{yes('magicKeywords.enabled') ? 'omp thinks as hard as it can on this one' : 'Just a word like any other'}</small>
			<p class="steps"><Icon name="square-terminal" size={14} />Running <code>npm test</code></p>
			<div data-for="interruptMode steeringMode"><Mine>Skip the slow tests</Mine></div>
			<small data-for="interruptMode">{val('interruptMode') === 'wait' ? 'Read when the tests are finished' : 'Read right away, the tests stop'}</small>
		</>
	),
	tools: () => (
		<ul class="gates">
			<For each={[['web_search.enabled', 'Search the web', 'globe'], ['browser.enabled', val('browser.headless') ? 'Use a hidden browser' : 'Use a browser you can watch', 'monitor'], ['computer.enabled', 'Use your screen and mouse', 'cpu'], ['generate_image.enabled', 'Make an image', 'image'], ['skills.enabled', 'Use your skills', 'sparkles'], ['mcp.enableProjectConfig', 'Use this project’s tool servers', 'plug']]}>{([id, name, icon]) => (
				<li data-for={id === 'browser.enabled' ? 'browser.enabled browser.headless' : id} class="tool-line" classList={{ off: !yes(id) }}><Icon name={icon} size={16} /><span>{name}</span><b>{yes(id) ? 'Can' : 'Cannot'}</b></li>
			)}</For>
		</ul>
	),
	files: () => (
		<>
			<p class="steps"><Icon name="file-pen" size={14} />Changed <code>src/retry.ts</code></p>
			<pre data-for="lsp.formatOnWrite edit.mode"><del>- wait(1000)</del>{'\n'}<ins>{yes('lsp.formatOnWrite') ? '+ const cap = Math.min(30_000, 500 * 2 ** n)\n+ wait(cap * Math.random())' : '+ const cap=Math.min(30000,500*2**n)\n+ wait( cap*Math.random() )'}</ins></pre>
			<small class="fine" data-for="lsp.diagnosticsOnWrite" classList={{ off: !yes('lsp.diagnosticsOnWrite') }}><Icon name={yes('lsp.diagnosticsOnWrite') ? 'check' : 'minus'} size={14} />{yes('lsp.diagnosticsOnWrite') ? 'Checked, no errors' : 'Not checked for errors'}</small>
			<ul class="gates"><Gate for="edit.blockAutoGenerated" what="Change" code="api.generated.ts" waits={yes('edit.blockAutoGenerated')} note={yes('edit.blockAutoGenerated') ? 'Left alone' : 'Goes ahead'} /></ul>
		</>
	),
	shell: () => (
		<ul class="gates">
			<Gate for="bash.enabled" what="Shell" code="npm test" waits={!yes('bash.enabled')} note={yes('bash.enabled') ? 'Can' : 'Cannot'} />
			<Gate for="bash.gitGuard" what="Shell" code="git reset --hard" waits={yes('bash.gitGuard') || !yes('bash.enabled')} note={yes('bash.gitGuard') ? 'Refused' : yes('bash.enabled') ? 'Can' : 'Cannot'} />
			<Gate for="eval.py" what="Python" code="sum(prices)" waits={!yes('eval.py')} note={yes('eval.py') ? 'Can' : 'Cannot'} />
			<Gate for="eval.js" what="JavaScript" code="Date.now()" waits={!yes('eval.js')} note={yes('eval.js') ? 'Can' : 'Cannot'} />
			<li data-for="shellMinimizer.enabled" class="output"><pre>{yes('shellMinimizer.enabled') ? '1 failed, 142 passed\n  cart › adds tax' : 'PASS test/a.test.ts\nPASS test/b.test.ts\nPASS test/c.test.ts\nFAIL test/cart.test.ts\nPASS test/d.test.ts …'}</pre></li>
		</ul>
	),
	agents: () => {
		const n = () => val('task.maxConcurrency') as number
		const shown = () => (val('task.maxRecursionDepth') === 0 ? 0 : n() === 0 ? 8 : Math.min(n(), 8))
		return (
			<>
				<Mine>Update every package to the new API</Mine>
				<Show when={shown()} fallback={<p data-for="task.maxRecursionDepth">omp does all of it alone.</p>}>
					<ul class="crew-row" data-for="task.maxConcurrency"><For each={CREW.slice(0, shown())}>{(name, i) => <li style={{ '--i': i() }}><Island seed={name} size={38} mood="busy" /><small>{name}</small></li>}</For></ul>
					<small data-for="task.maxConcurrency task.maxRecursionDepth">{n() === 0 ? 'and as many more as it likes' : n() > 8 ? `and up to ${n() - 8} more` : `${n()} at a time`}{val('task.maxRecursionDepth') !== 1 ? '. Each may start its own.' : ''}</small>
				</Show>
			</>
		)
	},
	context: () => {
		const at = () => (val('compaction.thresholdPercent') > 0 ? val('compaction.thresholdPercent') : 92)
		const cut = () => yes('compaction.enabled')
		return (
			<>
				<div class="fill" data-for="compaction.enabled compaction.thresholdPercent" classList={{ manual: !cut() }}><For each={Array.from({ length: 80 })}>{(_, i) => <i classList={{ over: cut() && (i() / 80) * 100 >= at(), old: cut() && i() < 44 }} />}</For></div>
				<p data-for="compaction.enabled compaction.thresholdPercent">{cut() ? (val('compaction.thresholdPercent') > 0 ? `At ${at()}% full, the older part becomes a summary.` : 'Close to full, the older part becomes a summary.') : 'It fills up until you shorten it yourself.'}</p>
				<Show when={cut()}><small data-for="compaction.idleEnabled">{yes('compaction.idleEnabled') ? 'It also does this while you take a break.' : 'It does this while you work.'}</small></Show>
			</>
		)
	},
	memory: () => (
		<>
			<small>Today</small><Mine>Prices are always in cents, never floats</Mine>
			<small>Tomorrow, in a new session</small>
			<p data-for="memory.backend">{val('memory.backend') === 'off' ? 'It does not know that any more.' : 'I kept the new price in cents, as you prefer.'}</p>
			<Show when={yes('autolearn.enabled')}><small data-for="autolearn.enabled">It also wrote itself a skill: money in cents.</small></Show>
		</>
	),
	terminal: () => {
		const look = () => theme(val('theme.dark'))
		return (
			<div class="term" data-for="theme.dark statusLine.preset tui.vimMode" style={{ background: look().bg, color: look().fg, '--t': look().tokens.accent }}>
				<p><b>π</b> Make the retries back off</p><p>Retries now wait longer each time.</p>
				<p class="bar"><span>Opus 5.6</span><Show when={val('statusLine.preset') !== 'minimal'}><span>main</span><span>41%</span></Show><Show when={yes('tui.vimMode')}><span>NORMAL</span></Show></p>
			</div>
		)
	},
}
/** The setting you point at, in full. The last one stays, so there is time to read it. */
export function About() {
	const e = createMemo<ReturnType<typeof entry>>(was => entry(hot()) ?? was)
	const omp = () => state.settings?.[e()!.id]
	return (
		<div class="sx-about">
			<Show when={e()} fallback={<p>Point at a setting to read what it does.</p>}>
				<h3>{e()!.name}</h3>
				<Show when={!options(e()!.id).some(o => o[2])}><p><Long text={(omp()?.description ?? '').replaceAll('`', '') || e()!.text || 'omp has no description for this one.'} /></p></Show>
				<Show when={options(e()!.id).some(o => o[2])}><dl><For each={options(e()!.id).filter(o => o[2])}>{o => <div classList={{ on: o[0] === val(e()!.id) }}><dt>{o[1]}</dt><dd><Long text={o[2]!} /></dd></div>}</For></dl></Show>
				<Show when={omp()}><code><Long text={e()!.id} /></code></Show>
			</Show>
		</div>
	)
}
export function Sample(p: { id: string }) {
	let el!: HTMLDivElement
	createEffect(on(() => [hot(), p.id], () => {
		const parts = [...el.querySelectorAll<HTMLElement>('[data-for]')]
		const mine = parts.filter(x => hot() && x.dataset.for!.split(' ').includes(hot()))
		el.classList.toggle('pointing', !!mine.length)
		for (const x of parts) x.classList.toggle('hot', mine.includes(x))
	}))
	return <div ref={el} class="sx-sample" role="img" aria-label="A sample that follows your settings"><h3>Live sample</h3><Show when={p.id} keyed>{id => <div class="sx-scene">{SAMPLES[id]?.()}</div>}</Show></div>
}
