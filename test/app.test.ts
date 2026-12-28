// Drives the real store and forms through a stand-in host: the same handshake, sealing and frames.
import assert from 'node:assert/strict'
import { after, before, test } from 'node:test'
import nacl from 'tweetnacl'
import { createServer, type ViteDevServer } from 'vite'

const wait = (ms = 30) => new Promise(r => setTimeout(r, ms))
const b64 = (b: Uint8Array) => Buffer.from(b).toString('base64')
const key = new Uint8Array(32).fill(7)
const nonce = (direction: number, n: number) => {
	const b = new Uint8Array(24)
	b[0] = direction
	new DataView(b.buffer).setBigUint64(16, BigInt(n))
	return b
}

/** What omp was sent, and the state the host would report. */
const sent: any[] = []
const omp = { streaming: false, tabs: [{ id: 't1', cwd: '/p', path: '/p/s.jsonl', ready: true, busy: false, title: null, asks: [] as any[], chrome: [] }] }
let host: Socket
class Socket {
	static OPEN = 1
	readyState = 1
	onopen?: () => void
	onmessage?: (e: { data: any }) => void
	onclose?: () => void
	#key?: Uint8Array
	#in = 0
	#out = 0
	constructor() {
		host = this
		setTimeout(() => this.onopen?.())
	}
	push(v: unknown) {
		this.onmessage?.({ data: nacl.secretbox(new TextEncoder().encode(JSON.stringify(v)), nonce(1, this.#out++), this.#key!) })
	}
	send(data: any) {
		if (!this.#key) {
			const ours = new Uint8Array(16)
			this.#key = nacl.hash(new Uint8Array([...key, ...Buffer.from(data, 'base64'), ...ours])).slice(0, 32)
			return this.onmessage?.({ data: b64(ours) })
		}
		const req = JSON.parse(new TextDecoder().decode(nacl.secretbox.open(data, nonce(2, this.#in++), this.#key)!))
		const replies: Record<string, unknown> = { hello: { tabs: omp.tabs, home: '/', sep: '/', omp: 'omp', themes: [] }, sessions: [], settings: {}, read: { entries: [], leaf: null, more: false } }
		setTimeout(() => this.push({ re: req.id, data: replies[req.op] ?? null }))
		if (req.op !== 'send') return
		sent.push(req.frame)
		const data2 = { get_state: { isStreaming: omp.streaming, queuedMessages: { steering: [], followUp: [] } }, get_available_commands: { commands: [] }, get_subagents: { subagents: [] }, get_btw_history: { records: [] } }[req.frame.type as string] ?? {}
		// A prompt is left hanging, as omp does until the run is over.
		if (req.frame.type !== 'prompt') setTimeout(() => this.push({ ev: 'frame', tab: 't1', frame: { type: 'response', id: `9:${req.frame.id}`, success: true, data: data2 } }))
	}
	close() {
		this.readyState = 3
		this.onclose?.()
	}
}

let vite: ViteDevServer
let store: any
let form: any
let prefs: any
class Select {}
before(async () => {
	const node = () => ({ firstChild: null, content: {}, addEventListener() {}, setAttribute() {}, removeEventListener() {} })
	const stub = {
		window: globalThis, WebSocket: Socket, location: { protocol: 'http:', reload() {} }, HTMLSelectElement: Select, addEventListener() {}, removeEventListener() {}, requestAnimationFrame: (f: () => void) => setTimeout(f),
		localStorage: { getItem: () => null, setItem() {}, removeItem() {} },
		matchMedia: () => ({ matches: true, addEventListener() {} }),
		document: { ...node(), hidden: false, createElement: node, documentElement: node() },
	}
	for (const [k, value] of Object.entries(stub)) Object.defineProperty(globalThis, k, { value, configurable: true, writable: true })
	vite = await createServer({ logLevel: 'error', appType: 'custom', server: { middlewareMode: true, hmr: false, ws: false }, optimizeDeps: { noDiscovery: true }, ssr: { noExternal: ['solid-js'], resolve: { conditions: ['browser'] } } })
	store = await vite.ssrLoadModule('/src/store.ts')
	form = await vite.ssrLoadModule('/src/Form.tsx')
	prefs = await vite.ssrLoadModule('/src/prefs.ts')
	store.connect({ url: 'ws://host/ws', key: b64(key) })
	await wait(100)
	await store.openSession({ cwd: '/p', tab: 't1', path: '/p/s.jsonl' })
})
after(() => (store.leave(), vite.close()))

test('a link to open survives the host listing its own questions', () => {
	host.push({ ev: 'frame', tab: 't1', frame: { type: 'extension_ui_request', id: 'u', method: 'open_url', url: 'https://x.example' } })
	const asks = [{ type: 'extension_ui_request', id: 'q', method: 'input', title: 'Paste the code' }]
	host.push({ ev: 'tabs', tabs: [{ ...omp.tabs[0], asks }] })
	assert.deepEqual(store.view().asks.map((a: any) => a.id), ['u', 'q'])
	store.setView(store.view().id, 'asks', [])
})

test('a message still unanswered when the connection drops does not stay pending', async () => {
	store.prompt(store.view().id, 'hello', []).catch(() => {})
	await wait()
	assert.deepEqual([...store.view().sending], ['hello'])
	host.close()
	await wait(700)
	assert.equal(store.state.link, 'open')
	assert.deepEqual([...store.view().sending], [])
})

test('a second message sent before the first is under way joins its run', async () => {
	sent.length = 0
	store.prompt(store.view().id, 'one', []).catch(() => {})
	store.prompt(store.view().id, 'two', []).catch(() => {})
	await wait()
	assert.deepEqual(sent.filter(f => f.type === 'prompt').map(f => [f.message, f.streamingBehavior]), [['one', undefined], ['two', 'steer']])
})

test('a title loses the icon only a patched terminal font can draw, and nothing else', () => {
	const icon = String.fromCodePoint(0xf03d8)
	assert.deepEqual([`${icon} Plan the map`, '\uf303 Arch', '🎨 Ünïcode 日本', icon].map(store.readable), ['Plan the map', 'Arch', '🎨 Ünïcode 日本', ''])
})

test('resetting preferences restores shortcuts changed on the first run', () => {
	prefs.setPref('keys', { new: 'Ctrl+J' })
	prefs.resetPrefs()
	assert.deepEqual({ ...prefs.prefs.keys }, {})
})

test('attachments reach omp as it reads them', async () => {
	const { asLink, asText } = await vite.ssrLoadModule('/src/Attach.tsx')
	assert.equal(asText({ kind: 'file', value: 'docs/my notes.md' }), '@"docs/my notes.md"')
	assert.equal(asText({ kind: 'folder', value: 'src' }), '@src')
	assert.equal(asLink(' github.com/a/b/pull/7 '), 'https://github.com/a/b/pull/7')
	assert.equal(asLink('http://localhost:3000/x'), 'http://localhost:3000/x')
	for (const no of ['', 'hello', 'see example.com please', 'https://']) assert.equal(asLink(no), undefined)
})

test('a form answer keeps lists, numbers, free text and leaves out what was not picked', () => {
	const input = (o: object) => ({ type: 'text', value: '', dataset: {}, disabled: false, checked: false, ...o })
	const other = input({ name: 'tags', type: 'checkbox', checked: true, dataset: { other: '' }, nextElementSibling: { value: ' mine ' } })
	const controls = [
		input({ name: 'days', type: 'number', value: '30' }), input({ name: 'empty', type: 'number' }), input({ name: 'off', disabled: true, value: 'x' }),
		input({ name: 'tags', type: 'checkbox', value: 'a', checked: true }), input({ name: 'tags', type: 'checkbox', value: 'b' }), other,
		input({ name: 'store', type: 'radio', value: 'sqlite' }), input({ name: 'store', type: 'radio', value: 'redis' }),
		Object.assign(new Select(), input({ name: 'many', multiple: true, selectedOptions: [{ value: 'x' }, { value: 'y' }] })),
	]
	assert.deepEqual(form.readForm({ querySelectorAll: () => controls }), { days: 30, empty: '', tags: ['a', 'mine'], many: ['x', 'y'] })
})

test('switching one plugin feature keeps the others, defaults included', async () => {
	const { installedPlugins, featureArgs } = await vite.ssrLoadModule('/src/Plugins.tsx')
	const parts = { skills: [], commands: [], agents: [], servers: [] }
	const manifest = { features: { lint: { default: true }, banner: {} } }
	const [kit, notes] = installedPlugins({
		npm: [{ name: 'kit', version: '1', enabled: true, enabledFeatures: null, path: '', manifest, parts }],
		marketplace: [{ id: 'notes@shop', scope: 'user', entries: [{ version: '2', installPath: '', enabled: false }], parts }],
		sources: [{ name: 'shop', plugins: [{ name: 'notes', description: 'Keeps notes' }] }],
	})
	assert.deepEqual(featureArgs(kit, 'banner', true), ['features', 'kit', '--set', 'lint,banner'])
	assert.deepEqual(featureArgs(kit, 'lint', false), ['features', 'kit', '--disable', 'lint,banner'])
	assert.deepEqual([notes.from, notes.on, notes.text], ['shop', false, 'Keeps notes'])
})

test('plugins add to the app only what is complete, on, and a slash command', async () => {
	const { addedBy, blocksOf } = await vite.ssrLoadModule('/src/addons.tsx')
	const desk = {
		switches: [{ name: 'Timer', on: '/log on', off: '/log off', status: 'log' }, { name: 'Half', on: '/log on' }],
		buttons: [{ name: 'Log', run: '/log', icon: 'no-such-icon' }, { name: 'Shell', run: '!rm -rf .' }, { name: 'Two', run: '/a\n/b' }, null],
		panels: [{ name: 'Time', widget: 'log' }],
	}
	const plugin = (enabled: boolean) => ({ name: 'x', enabled, manifest: {}, parts: { desk } })
	const got = addedBy({ npm: [plugin(true)], marketplace: [], desk: { buttons: 'nonsense' } })
	assert.deepEqual([got.switches.length, got.buttons.map((b: any) => [b.name, b.icon]), got.panels[0].id], [1, [['Log', 'puzzle']], 'add:x/Time'])
	assert.equal(addedBy({ npm: [plugin(false)], marketplace: [] }).buttons.length, 0, 'switched off')
	assert.deepEqual(blocksOf(['a', 'b', '{"bar":7}', '{broken', '{"button":"rm"}']), [{ text: 'a\nb' }, { bar: 1, label: '', note: '700%' }, { text: '{broken\n{"button":"rm"}' }])
})

const limit = (label: string, used: number, scope = {}, hours = 5) => ({ label, scope, amount: { usedFraction: used }, window: { durationMs: hours * 36e5 } })
test('the bar shows the limits that count for the model in use', async () => {
	const { planFor, span, spent } = await vite.ssrLoadModule('/src/usage.ts')
	const labels = (...a: any[]) => planFor(...a)?.limits.map((l: any) => l.label)
	const one = { provider: 'a', limits: [limit('five', 0.3), limit('week', 0.6, {}, 168), limit('big', 0.9, { modelId: 'big-1' }), limit('extra', 1, { tier: 'pro' })] }
	assert.deepEqual(labels([one], 'a', 'small-1'), ['five', 'week'], 'another model’s limit and a tier’s stay out')
	assert.deepEqual(labels([one], 'a', 'Big-1'), ['big'], 'a limit of its own comes first')
	assert.equal(planFor([one], 'b', 'x'), undefined)
	assert.equal(planFor([one], undefined, undefined), undefined)
	assert.equal(planFor([{ provider: 'a', limits: [{ label: 'odd', amount: {} }] }], 'a'), undefined, 'numbers missing')
	assert.deepEqual(labels([{ provider: 'a', limits: [limit('full', 1)] }, { provider: 'a', limits: [limit('free', 0.1)] }], 'a'), ['free'], 'the account with room')
	assert.equal(spent({ amount: { used: 1, limit: 4 } }), 0.25)
	assert.equal(span(one.limits[1]), '7d')
})

test('a pairing link keeps its road: sealed page, sealed socket', () => {
	const key = 'A'.repeat(43)
	assert.deepEqual(store.parsePairing(`https://desk.example.com/#k=${key}`), { url: 'wss://desk.example.com/ws', key })
	assert.deepEqual(store.parsePairing(` http://192.168.1.4:4816/#k=${key} `), { url: 'ws://192.168.1.4:4816/ws', key })
	assert.equal(store.parsePairing('https://example.com/menu'), undefined)
	assert.equal(store.parsePairing('not a link'), undefined)
	const link = `https://desk.example.com/#k=${key}`
	for (const pasted of [link, `here: ${link} ok`, `\`${link}\``, link.replace('/#', '/\n#'), link.replace('#', '%23').replace('=', '%3D')]) assert.deepEqual(store.pairingIn(pasted), { url: 'wss://desk.example.com/ws', key }, pasted)
	for (const other of ['https://desk.example.com', link.slice(0, -1), link + 'A', 'not a link']) assert.equal(store.pairingIn(other), undefined, other)
})

test('history keeps your line straight, however often you went back', async () => {
	const { historyRows } = await vite.ssrLoadModule('/src/Drawer.tsx')
	const list: any[] = [{ id: 'u0', parent: null, who: 'user', text: '0' }]
	for (let i = 1; i <= 40; i++) list.push({ id: `x${i}`, parent: `u${i - 1}`, who: 'user', text: 'left' }, { id: `u${i}`, parent: `u${i - 1}`, who: 'user', text: `${i}` })
	const rows = historyRows(list, 'u40', false)
	assert.equal(rows.length, 81)
	assert.ok(rows.every((r: any) => r.depth === (r.on ? 0 : 1)))
	assert.deepEqual(rows.slice(0, 4).map((r: any) => r.n.id), ['u0', 'x1', 'u1', 'x2'], 'what you left comes before the line goes on')
	assert.equal(historyRows(list, 'x1', false).find((r: any) => r.n.id === 'x1').depth, 0, 'standing on an older branch')
})

test('a phone keeps each computer once, under its latest address', () => {
	const [a, b] = [{ url: 'ws://192.168.1.4:4816/ws', key: 'a', name: 'Desk' }, { url: 'wss://b.example/ws', key: 'b' }]
	const both = [a, b].reduce(store.withHost, [])
	assert.deepEqual(both, [a, b])
	assert.deepEqual(store.withHost(both, { url: 'wss://new.example/ws', key: 'a' }), [{ ...a, url: 'wss://new.example/ws' }, b], 'another road, same computer')
	assert.deepEqual(store.withHost(both, { url: a.url, key: 'c' }), [b, { url: a.url, key: 'c' }], 'paired again')
	assert.equal(store.hostName(b), 'b.example')
})

test('a model for a job leaves the session on its own model', async () => {
	const { giveRole } = await vite.ssrLoadModule('/src/Models.tsx')
	const at = sent.length
	const done = giveRole(store.state.current, 'advisor', { provider: 'a', id: 'sonnet', name: 'Sonnet' })
	await wait(100)
	const frames = sent.slice(at)
	assert.ok(frames.some(f => f.type === 'prompt' && f.message === '/desk-role advisor a/sonnet'))
	assert.ok(!frames.some(f => f.type === 'set_model'))
	host.push({ ev: 'frame', tab: 't1', frame: { type: 'response', id: `9:${frames.find(f => f.type === 'prompt').id}`, success: true, data: {} } })
	await done
})

test('text is read for the files, addresses and commands it names', async () => {
	const { command, pathIn, spotAt, spotIn, webIn } = await vite.ssrLoadModule('/src/spot.ts') as typeof import('../src/spot')
	assert.deepEqual(pathIn('src/app.ts:42:7'), { kind: 'path', name: 'src/app.ts', line: 42 })
	assert.deepEqual(pathIn('C:\\a b\\x.ts(12,5)'), { kind: 'path', name: 'C:\\a b\\x.ts', line: 12 })
	assert.deepEqual(pathIn('src/app.ts#L9-L12'), { kind: 'path', name: 'src/app.ts', line: 9 })
	assert.deepEqual(pathIn('C:\\work'), { kind: 'path', name: 'C:\\work' })
	for (const none of ['..', '42', 'a\nb', 'https://example.com/a.ts', 'Array<string>']) assert.equal(pathIn(none), undefined, none)
	assert.deepEqual(spotIn('python hello_world.py'), { kind: 'command', command: 'python hello_world.py' })
	assert.deepEqual(spotIn('localhost:3000'), { kind: 'site', url: 'http://localhost:3000' })
	assert.deepEqual(['example.com', 'docs.example.dev/a?b=1', 'http://example.org:81/x'].map(webIn), ['https://example.com', 'https://docs.example.dev/a?b=1', 'http://example.org:81/x'])
	for (const none of ['main.rs', 'src/app.ts', 'com.example.app', 'console.info', 'localhost:3000', 'http://localhost:3000', 'me@example.com', 'example.com and more', 'javascript:x.com']) assert.equal(webIn(none), undefined, none)
	assert.equal(command('npm test\nrm -rf x'), undefined)
	assert.equal(command('npm test \u202e gnp'), undefined)
	const at = (line: string, on: string) => spotAt(line, line.indexOf(on) + 1)?.spot
	assert.deepEqual(at('  File "C:\\my app\\app.py", line 12, in <module>', 'app.py'), { kind: 'path', name: 'C:\\my app\\app.py', line: 12 })
	assert.deepEqual(at('src/a.ts:3:1 - error TS2304: no name', 'a.ts'), { kind: 'path', name: 'src/a.ts', line: 3 })
	assert.deepEqual(at('  Local:   http://localhost:5173/', 'local'), { kind: 'site', url: 'http://localhost:5173/' })
	assert.equal(at('just some words', 'some'), undefined)
	assert.deepEqual(at("ENOENT, open '/home/a b/x.json'", 'x.json'), { kind: 'path', name: '/home/a b/x.json' })
})

test('a command is cut where the shell cuts it, and nowhere else', async () => {
	const { steps } = await vite.ssrLoadModule('/src/read.ts') as typeof import('../src/read')
	const cut = (line: string) => steps(line).map(s => s.join + s.text)
	assert.deepEqual(cut(`cd a && grep "x|y; z" b.txt | head -3; echo done`), ['cd a', '&&grep "x|y; z" b.txt', '|head -3', ';echo done'])
	assert.deepEqual(cut("python - <<'E'\nimport a; b | c\nE\nnpm test"), ["python - <<'E'\nimport a; b | c\nE", ';npm test'])
	assert.deepEqual(cut('x=$(ls | wc -l); echo $x # a; b'), ['x=$(ls | wc -l)', ';echo $x'])
	assert.deepEqual(cut('for f in *; do echo $f; done'), ['for f in *; do echo $f; done'])
	assert.deepEqual(cut('a \\\n  b\n\nc'), ['a \\\n  b', ';c'])
	assert.deepEqual(cut('cat <<E'), ['cat <<E'], 'a text whose end is still to come')
	assert.deepEqual(cut(''), [])
})

test('what a command printed is read only where its shape is certain', async () => {
	const { read } = await vite.ssrLoadModule('/src/read.ts') as typeof import('../src/read')
	const kinds = (text: string, failed = false) => read(text, failed).map(x => x.t)
	const df = 'Filesystem  Size  Used Avail Use% Mounted on\nC:\\         954G  609G  346G  64% /c\nS:\\         256M   35M  221M  14% /s'
	assert.deepEqual(read(df), [{ t: 'table', head: ['Filesystem', 'Size', 'Used', 'Avail', 'Use%', 'Mounted on'], rows: [['C:\\', '954G', '609G', '346G', '64%', '/c'], ['S:\\', '256M', '35M', '221M', '14%', '/s']] }])
	assert.deepEqual(kinds('Name   Id  CPU\n----   --  ---\nnode   12  3.5\nedge   7   1.0'), ['table'])
	assert.deepEqual(kinds('total 8\n-rw-r--r-- 1 me me  12 Dec 26 a.txt\n-rw-r--r-- 1 me me 120 Dec 26 b.txt\n-rw-r--r-- 1 me me   3 Dec 26 c.txt'), ['text'])
	assert.deepEqual(kinds('✔ a one (1ms)\n✖ a two (2ms)'), ['checks'])
	assert.deepEqual(kinds('dist/a.js  12.00 kB\ndist/b.js  3 kB\ndist/c.js  1.5 MB'), ['sizes'])
	const found = 'src/a.ts: error: no name'
	assert.deepEqual([kinds(found), kinds(found, true)], [['text'], ['bad']], 'a search may print such a line')
	assert.deepEqual(kinds('0 failed, 3 ok', true), ['text'])
	assert.deepEqual(kinds('sh: wmic: command not found\nfine'), ['bad', 'text'])
	assert.deepEqual(read(''), [])
	const long = Array.from({ length: 2900 }, (_, i) => `line ${i} of a long build`).join('\n')
	const began = performance.now()
	assert.equal((read(long)[0] as any).lines.length, 2900)
	assert.ok(performance.now() - began < 400)
})

test('steps gather over messages, up to what is said', async () => {
	const { runFrom } = await vite.ssrLoadModule('/src/sides.tsx') as typeof import('../src/sides')
	const tool = (id: string, name = 'read') => ({ t: 'tool', id, name, args: {} })
	const text = { t: 'text', text: 'hi' }
	const says = (key: string, ...blocks: any[]) => ({ k: 'assistant', key, at: 1, blocks })
	const items: any[] = [says('a', text, tool('1'), tool('2')), says('b', { t: 'thinking', text: 'hm' }, tool('3')), says('c', tool('4'), text, tool('5')), says('d', tool('6', 'task'))]
	const run = (i: number, b: number) => runFrom(items, i, b)?.map(s => s.key)
	assert.deepEqual(run(0, 1), ['1', '2', '1:0', '3', '4'])
	for (const [i, b] of [[0, 0], [0, 2], [1, 0], [2, 0], [3, 0]]) assert.equal(run(i, b), undefined)
	assert.deepEqual(run(2, 2), ['5'])
	assert.equal(runFrom([says('e', { t: 'text', text: '' })] as any, 0, 0), undefined)
	// A thought without words shows only while it lasts.
	const mute = says('m', { t: 'thinking', text: '' })
	assert.equal(runFrom([mute] as any, 0, 0), undefined)
	assert.equal(runFrom([{ ...mute, live: true }] as any, 0, 0)?.length, 1)
	assert.deepEqual(runFrom([says('n', { t: 'thinking', text: '' }, { t: 'tool', id: '9', name: 'read', args: {} })] as any, 0, 0)?.map(s => s.key), ['9'])
	const { onTheWay, partsOf, more } = await vite.ssrLoadModule('/src/sides.tsx') as typeof import('../src/sides')
	assert.deepEqual([onTheWay(items, 0, 0), onTheWay([items[0], says('z', text)], 1, 0)], [true, false])
	const call = (name: string, on: string, failed = false) => ({ name, on, failed })
	const parts = partsOf([call('read', 'a'), call('bash', 't', true), call('read', 'b'), call('bash', 't'), call('bash', 't')])
	assert.deepEqual(parts.map(p => [p.name, more(p), p.failed]), [['read', 'and 1 more', false], ['bash', '', true], ['bash', '2 times', false]])
	assert.equal(more(parts[0], 2), 'and 3 more')
	// A todo update that missed is named only while no later one has put the list right.
	const names = (...on: string[]) => partsOf(on.map(o => call('todo', o))).map(p => p.on.join(', '))
	assert.deepEqual(names('init', 'list not changed', 'done a'), ['init, done a'])
	assert.deepEqual(names('init', 'list not changed'), ['init', 'list not changed'])
})

test('the margin lands where it is let go or flicked to, and notes in a row stand together', async () => {
	const { lands } = await vite.ssrLoadModule('/src/Margin.tsx')
	assert.deepEqual([lands(0.6, 0), lands(0.4, 0), lands(0.1, 0.5), lands(0.9, -0.5)], [true, false, true, false])
	const { notesAt } = await vite.ssrLoadModule('/src/sides.tsx')
	const items = [{ k: 'user' }, { k: 'advice', notes: ['a'] }, { k: 'advice', notes: ['b', 'c'] }, { k: 'text' }]
	assert.deepEqual([0, 1, 2, 3].map(i => notesAt(items, i).length), [0, 3, 0, 0])
})
