import assert from 'node:assert/strict'
import test from 'node:test'
import { createStore } from 'solid-js/store'
import { applyFrame, asPrinted, brief, cutOff, fromEntries, nested, stillLive, type Convo } from '../src/convo.ts'

const start = () => createStore<Convo>({ items: [], tools: {} })
const stream = (set: any, event: object) =>
	applyFrame(set, { type: 'message_update', messageId: 'm1', message: { role: 'assistant' }, assistantMessageEvent: event })

test('streams a reply and settles on the final message', () => {
	const [s, set] = start()
	applyFrame(set, { type: 'message_start', messageId: 'm1', message: { role: 'assistant', content: [], timestamp: 5 } })
	stream(set, { type: 'text_start', contentIndex: 0 })
	stream(set, { type: 'text_delta', contentIndex: 0, delta: 'Hel' })
	stream(set, { type: 'text_delta', contentIndex: 0, delta: 'lo' })
	assert.deepEqual(s.items[0].k === 'assistant' && s.items[0].blocks, [{ t: 'text', text: 'Hello' }])
	stream(set, { type: 'toolcall_start', contentIndex: 1, block: { id: 'c1', name: 'bash' } })
	stream(set, { type: 'toolcall_delta', contentIndex: 1, delta: '{"command":"l' })
	const content = [{ type: 'text', text: 'Hello!' }, { type: 'toolCall', id: 'c1', name: 'bash', arguments: { command: 'ls' } }]
	applyFrame(set, { type: 'message_end', messageId: 'm1', message: { role: 'assistant', content, timestamp: 5, stopReason: 'toolUse' } })
	assert.equal(s.items.length, 1)
	assert.equal(s.items[0].key, 'assistant:5')
	assert.deepEqual((s.items[0] as any).blocks[1], { t: 'tool', id: 'c1', name: 'bash', args: { command: 'ls' } })
	assert.ok(!(s.items[0] as any).live)
})

test('a client that joins mid-message still ends with the whole message', () => {
	const [s, set] = start()
	stream(set, { type: 'text_delta', contentIndex: 1, delta: 'tail' })
	assert.equal((s.items[0] as any).blocks[1].text, 'tail')
	applyFrame(set, { type: 'message_end', messageId: 'm1', message: { role: 'assistant', content: [{ type: 'text', text: 'all' }], timestamp: 9 } })
	assert.deepEqual((s.items[0] as any).blocks, [{ t: 'text', text: 'all' }])
})

test('a frame repeated after loading the file does not duplicate', () => {
	const saved = fromEntries([{ type: 'message', id: 'e1', parentId: null, message: { role: 'user', content: 'hi', timestamp: 3 } }])
	const [s, set] = createStore<Convo>(saved)
	const m = { role: 'user', content: 'hi', timestamp: 3 }
	applyFrame(set, { type: 'message_start', messageId: 'x', message: m })
	applyFrame(set, { type: 'message_end', messageId: 'x', message: m })
	assert.equal(s.items.length, 1)
	assert.equal((s.items[0] as any).entry, 'e1')
})

test('tool runs move from running to done and keep their intent', () => {
	const [s, set] = start()
	applyFrame(set, { type: 'tool_execution_start', toolCallId: 'c', toolName: 'bash', intent: 'List files' })
	applyFrame(set, { type: 'tool_execution_update', toolCallId: 'c', partialResult: { content: [] } })
	assert.equal(s.tools.c.state, 'running')
	applyFrame(set, { type: 'tool_execution_end', toolCallId: 'c', isError: true, result: { content: [] } })
	assert.deepEqual([s.tools.c.state, s.tools.c.intent], ['error', 'List files'])
	applyFrame(set, { type: 'tool_execution_update', toolCallId: 'c', partialResult: { content: [] } })
	assert.equal(s.tools.c.state, 'error', 'late progress of background work does not restart it')
})

test('a report is read without what is only for omp, also a shortened or failed one', () => {
	const of = (more: string, body: string) => (fromEntries([{ type: 'custom_message', id: '1', customType: 'async-result', content: `<vibe-turn session="a" ${more}><activity tool-calls="17" requests="2">\n- read(x)\n</activity>\n${body}\n</vibe-turn>` }]).items[0] as any).list[0]
	assert.deepEqual(of('status="completed" duration="2m10s"', '<response truncated="true" full-output="agent://a">\nDone.\n</response>'), { who: 'a', ok: true, text: 'Done.', note: '2m10s, 17 steps', cut: true })
	assert.deepEqual(of('status="failed"', '<response>\n(no output)\n</response>\n<error>Refused</error>'), { who: 'a', ok: false, text: 'Refused', note: '17 steps', cut: false })
})
test('a block of code that holds others stays one, and only then', () => {
	assert.equal(nested('a\n```\nx\n```diff\n+ y\n```\nz\n```\nb'), 'a\n````\nx\n```diff\n+ y\n```\nz\n````\nb')
	for (const t of ['```js\na\n```\n\n```\nb\n```', '```\nstill being written', '```sh\na\n```js\nb']) assert.equal(nested(t), t)
})
test('a long report shows its start, never half a block of code', () => {
	assert.equal(brief('short'), 'short')
	assert.equal(brief(`${'a'.repeat(300)}\n\n**Next**\n\n${'b'.repeat(700)}`), 'a'.repeat(300))
	const code = '```\n' + 'x\n\n'.repeat(300) + '```'
	assert.equal(brief(`Look:\n\n${code}\n\n${'end '.repeat(50)}`), `Look:\n\n${code}`)
	assert.equal(brief(`${'a'.repeat(300)}\n\n${'b'.repeat(500)}\n\nc`+'d'.repeat(200)), 'a'.repeat(300))
})
test('plain command output keeps its lines and backslashes, Markdown stays as it is', () => {
	assert.equal(asPrinted('a | C:\\u\\.local\n  b'), 'a | C:\\\\u\\\\.local  \n\u00a0\u00a0b')
	assert.equal(asPrinted('## New\n\n- one\\two'), '## New\n\n- one\\two')
})

test('hidden custom messages stay hidden', () => {
	const c = fromEntries([{ type: 'custom_message', id: 'a', customType: 'x', content: 'secret', display: false }])
	assert.equal(c.items.length, 0)
})

test('a thought ends with omp, and is not there twice after the line was down', () => {
	const [s, set] = start()
	applyFrame(set, { type: 'message_start', messageId: 'm1', message: { role: 'assistant', content: [], timestamp: 5 } })
	stream(set, { type: 'thinking_delta', contentIndex: 0, delta: 'hm' })
	applyFrame(set, { type: 'tool_execution_start', toolCallId: 't' })
	const saved = (timestamp: number) => fromEntries([{ type: 'message', id: 'e', message: { role: 'assistant', content: 'Done', timestamp } }] as any).items
	assert.deepEqual([stillLive(s.items, saved(5)).length, stillLive(s.items, saved(6)).length], [0, 1])
	cutOff(set)
	assert.ok(!(s.items[0] as any).live && !s.tools.t)
})
