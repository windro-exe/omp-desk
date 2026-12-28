import assert from 'node:assert/strict'
import test from 'node:test'
import { createStore } from 'solid-js/store'
import { applyFrame, asPrinted, cutOff, fromEntries, stillLive, type Convo } from '../src/convo.ts'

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
