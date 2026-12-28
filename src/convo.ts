// Turns omp's saved entries and live frames into the list of items the transcript draws.
import { produce } from 'solid-js/store'

export type Block =
	| { t: 'text'; text: string }
	| { t: 'thinking'; text: string }
	| { t: 'image'; data: string; mime: string }
	| { t: 'tool'; id: string; name: string; args: any; raw?: string }

export type Report = { who: string; ok: boolean; text: string; note: string; cut: boolean }
export type Item =
	| { k: 'user'; key: string; blocks: Block[]; at: number; entry?: string }
	| { k: 'assistant'; key: string; blocks: Block[]; at: number; entry?: string; live?: boolean; model?: string; provider?: string; usage?: any; error?: string; ms?: number }
	| { k: 'note'; key: string; level: 'info' | 'warning' | 'error' | 'quiet'; text: string; title?: string; entry?: string }
	| { k: 'fold'; key: string; title: string; text: string; entry?: string }
	| { k: 'reports'; key: string; list: Report[]; entry?: string }
	| { k: 'advice'; key: string; notes: { note: string; severity?: string; advisor?: string }[]; entry?: string }
	| { k: 'shell'; key: string; command: string; output: string; code?: number; entry?: string }

export type ToolRun = { state: 'waiting' | 'running' | 'done' | 'error'; intent?: string; result?: any; started?: number; ended?: number }

export type Convo = { items: Item[]; tools: Record<string, ToolRun> }
type Set = (...path: any[]) => void

const mimeOf = (b: any) => b.mimeType ?? b.mime_type ?? 'image/png'

export function toBlocks(content: any): Block[] {
	if (typeof content === 'string') return content ? [{ t: 'text', text: content }] : []
	return (content ?? []).flatMap((b: any): Block[] => {
		if (b.type === 'text') return b.text ? [{ t: 'text', text: b.text }] : []
		if (b.type === 'thinking') return [{ t: 'thinking', text: b.thinking ?? '' }]
		if (b.type === 'image') return [{ t: 'image', data: b.data, mime: mimeOf(b) }]
		if (b.type === 'toolCall') return [{ t: 'tool', id: b.id, name: b.name, args: b.arguments ?? {} }]
		return []
	})
}

export const plain = (content: any) => toBlocks(content).map(b => (b.t === 'text' ? b.text : '')).filter(Boolean).join('\n')

const keyOf = (m: any, fallback: string) => (m.timestamp ? `${m.role}:${m.timestamp}` : fallback)

function assistant(m: any, key: string, entry?: string): Item {
	return {
		k: 'assistant', key, entry, blocks: toBlocks(m.content), at: m.timestamp, model: m.model, provider: m.provider, usage: m.usage, ms: m.duration,
		error: m.stopReason === 'error' ? (m.errorMessage ?? 'The request failed') : m.stopReason === 'aborted' ? (m.errorMessage?.startsWith('Previous OMP process exited') ? 'omp was closed here' : 'Stopped') : undefined,
	}
}

/** One transcript message as an item, or a tool result to file under its call. */
function message(m: any, fallback: string, tools: Convo['tools'], entry?: string): Item | undefined {
	const key = keyOf(m, fallback)
	switch (m.role) {
		case 'user':
			return { k: 'user', key, entry, blocks: toBlocks(m.content), at: m.timestamp }
		case 'assistant':
			return assistant(m, key, entry)
		case 'toolResult':
			tools[m.toolCallId] = { ...tools[m.toolCallId], state: m.isError ? 'error' : 'done', result: { content: m.content, details: m.details } }
			return
		case 'bashExecution':
		case 'pythonExecution':
			return { k: 'shell', key, command: m.command ?? m.code ?? '', output: m.output ?? '', code: m.exitCode }
		case 'compactionSummary':
		case 'branchSummary':
			return { k: 'fold', key, entry, title: m.role === 'compactionSummary' ? 'Context compacted' : 'Branch summary', text: m.summary ?? '' }
		case 'custom':
		case 'hookMessage':
			if (m.display === false) return
			if (m.customType === 'advisor' && m.details?.notes?.length) return { k: 'advice', key, entry, notes: m.details.notes }
			if (m.customType === 'async-result') {
				// What a worker brings back in vibe mode; the rest of the message is for omp.
				const list = [...plain(m.content).matchAll(/<vibe-turn session="([^"]+)"([^>]*)>([\s\S]*?)<\/vibe-turn>/g)].map(([, who, more, body]) => report(who, more, body))
				if (list.length) return { k: 'reports', key, entry, list }
			}
			return { k: 'fold', key, entry, title: label(m.customType ?? 'Message'), text: plain(m.content) }
	}
}

function report(who: string, more: string, body: string): Report {
	const [, how = '', said = body] = /<response([^>]*)>([\s\S]*)<\/response>/.exec(body) ?? []
	const error = /<error>([\s\S]*)<\/error>/.exec(body)?.[1]
	const steps = +(/tool-calls="(\d+)"/.exec(body)?.[1] ?? 0)
	const note = [/duration="([^"]+)"/.exec(more)?.[1], steps && `${steps} step${steps > 1 ? 's' : ''}`].filter(Boolean).join(', ')
	const text = said.trim()
	return { who, ok: /status="completed"/.test(more), note, cut: /truncated="true"/.test(how), text: error ? [text === '(no output)' ? '' : text, error.trim()].filter(Boolean).join('\n\n') : text }
}

const FENCE = /^ {0,3}(`{3,})([^`]*)$/
/** A block of code that holds other blocks ends at the first inner end by the rules, and all after it turns inside out. A longer fence keeps it whole. */
export function nested(text: string) {
	const lines = text.split('\n')
	const marks = lines.flatMap((l, at) => { const m = FENCE.exec(l); return m ? [{ at, long: m[1].length, lang: m[2].trim() }] : [] })
	let open = 0
	for (const m of marks) if (!open) open = m.long
	else if (!m.lang && m.long >= open) open = 0
	// By the rules it all closes, so nothing is wrong.
	if (!open) return text
	for (let i = 0; i < marks.length; i++) {
		const holds = marks[i].long === 3 && /^(|te?xt|md|markdown)$/i.test(marks[i].lang)
		let [deep, end] = [1, i]
		while (holds && deep && ++end < marks.length) deep += marks[end].lang ? 1 : -1
		if (holds && !deep && end > i + 1) {
			for (const m of [marks[i], marks[end]]) lines[m.at] = lines[m.at].replace(/`+/, '`'.repeat(Math.max(...marks.slice(i, end).map(x => x.long)) + 1))
			i = end
		} else {
			const from = i
			while (++i < marks.length && (marks[i].lang || marks[i].long < marks[from].long));
		}
	}
	return lines.join('\n')
}
/** The start of a long report, up to a paragraph and never into a block of code. */
export function brief(text: string) {
	const whole = nested(text)
	if (whole.length <= 900) return whole
	let [out, fence] = ['', 0]
	for (const part of whole.split(/(?<=\n)\n+/)) {
		if (!fence && out.length > 200 && out.length + part.length > 700) break
		out += (out && '\n') + part
		for (const l of part.split('\n')) {
			const m = FENCE.exec(l)
			if (m) fence = !fence ? m[1].length : !m[2].trim() && m[1].length >= fence ? 0 : fence
		}
	}
	// A heading with nothing under it says nothing.
	return out.trim().replace(/\n\n(#{1,6} .*|\*\*.*\*\*)$/, '')
}

const label = (type: string) => {
	const s = type.replace(/[:_-]+/g, ' ')
	return s[0].toUpperCase() + s.slice(1)
}

export function fromEntries(entries: any[]): Convo {
	const tools: Convo['tools'] = {}
	const items: Item[] = []
	for (const e of entries) {
		let item: Item | undefined
		if (e.type === 'message') item = message(e.message, e.id, tools, e.id)
		else if (e.type === 'custom_message') item = message({ ...e, role: 'custom', timestamp: undefined }, e.id, tools, e.id)
		else if (e.type === 'compaction') item = { k: 'fold', key: e.id, entry: e.id, title: 'Context compacted', text: e.summary ?? '' }
		else if (e.type === 'branch_summary') item = { k: 'fold', key: e.id, entry: e.id, title: 'Branch summary', text: e.summary ?? '' }
		else if (e.type === 'reset_boundary') item = { k: 'note', key: e.id, entry: e.id, level: 'quiet', text: 'Context cleared' }
		else if (e.type === 'model_change' && items.length) item = { k: 'note', key: e.id, entry: e.id, level: 'quiet', text: `Model: ${e.model}` }
		if (item) items.push(item)
	}
	return { items, tools }
}

let notes = 0
export const note = (set: Set, level: 'info' | 'warning' | 'error' | 'quiet', text: string, title?: string) =>
	set('items', (list: Item[]) => [...list, { k: 'note', key: `n${++notes}`, level, text, title }])

/** What a command prints is mostly plain text: its lines, indents and backslashes stay. Some print Markdown. */
export const asPrinted = (text: string) => (/^(#{1,6} |```|[*-] )/m.test(text) ? text : text.replace(/\\/g, '\\\\').replace(/^ +/gm, s => '\u00a0'.repeat(s.length)).replace(/\n/g, '  \n'))

/** Applies one live frame. Frames that do not touch the transcript are ignored. */
export function applyFrame(set: Set, f: any) {
	switch (f.type) {
		case 'message_start':
		case 'message_end': {
			const m = f.message
			const live = f.type === 'message_start' && m.role === 'assistant'
			set(
				produce((s: Convo) => {
					const item = message(m, f.messageId, s.tools)
					if (!item) return
					// The live message is known by messageId until its final form arrives.
					let at = s.items.findLastIndex(i => i.key === f.messageId || i.key === item.key)
					if (at >= 0 && f.type === 'message_start') return
					if (live) Object.assign(item, { key: f.messageId, live })
					if (at < 0) return void s.items.push(item)
					// The same object goes on, so its row stays on the page with what you opened in it.
					delete (s.items[at] as any).live
					Object.assign(s.items[at], item, { entry: (s.items[at] as any).entry ?? (item as any).entry })
				}),
			)
			return
		}
		case 'message_update':
			return set(produce((s: Convo) => update(s, f.messageId, f.assistantMessageEvent)))
		case 'tool_execution_start':
			return set('tools', f.toolCallId, (t?: ToolRun) => ({ ...t, state: 'running', intent: f.intent ?? t?.intent, started: Date.now() }))
		case 'tool_execution_update':
			return set('tools', f.toolCallId, (t?: ToolRun) => ({ ...t, state: t?.ended ? t.state : 'running', result: f.partialResult ?? t?.result })) // background work reports on after its call ended
		case 'tool_execution_end':
			return set('tools', f.toolCallId, (t?: ToolRun) => ({ ...t, state: f.isError ? 'error' : 'done', result: f.result ?? t?.result, ended: Date.now() }))
		case 'command_output':
			return note(set, 'info', asPrinted(f.text))
		case 'notice':
			return note(set, f.level, f.message, f.source)
		case 'auto_retry_start':
			return note(set, 'warning', f.errorMessage, `Retry ${f.attempt} of ${f.maxAttempts} in ${Math.round(f.delayMs / 1000)}s`)
		case 'auto_retry_end':
			if (!f.success) note(set, 'error', f.finalError ?? 'Every retry failed', 'Gave up')
			return
		case 'retry_fallback_applied':
			return note(set, 'warning', `${f.from} → ${f.to}`, 'Switched to a fallback model')
		case 'ttsr_triggered':
			return note(set, 'quiet', `Rule applied: ${f.rules.map((r: any) => r.name).join(', ')}`)
		case 'manual_compaction_end':
		case 'auto_compaction_end':
			if (f.errorMessage) note(set, f.skipped ? 'info' : 'error', f.errorMessage, 'Compaction')
			else if (f.result) set('items', (l: Item[]) => [...l, { k: 'fold', key: `c${++notes}`, title: 'Context compacted', text: f.result.summary ?? '' }])
			return
		case 'extension_error':
			return note(set, 'error', f.error, f.extensionPath)
		case 'irc_message':
			return set(produce((s: Convo) => void s.items.push(message({ ...f.message, role: 'custom' }, `i${++notes}`, s.tools)!)))
		case 'agent_end':
			return set('items', (i: Item) => i.k === 'assistant' && i.live, 'live', false)
	}
}

/** omp is gone: nothing here thinks or runs any more, though no word of an end came. */
export const cutOff = (set: Set) => set(produce((s: Convo) => {
	for (const i of s.items) if (i.k === 'assistant') i.live = false
	for (const [id, t] of Object.entries(s.tools)) if (/^(running|waiting)$/.test(t.state)) delete s.tools[id]
}))
/** What is under way and not saved. Its end may have come while the line was down. */
export const stillLive = (items: Item[], saved: Item[]) => items.filter(i => i.k === 'assistant' && i.live && !saved.some(s => s.k === 'assistant' && s.at === i.at))

function update(s: Convo, id: string, e: any) {
	let item = s.items.findLast(i => i.key === id)
	if (!item) {
		// Joined mid-message: start from what is still to come; the final message fills the rest in.
		s.items.push({ k: 'assistant', key: id, blocks: [], at: Date.now(), live: true })
		item = s.items.at(-1)!
	}
	if (item.k !== 'assistant') return
	const at = e.contentIndex
	const fill = (b: Block) => {
		while (item.blocks.length < at) item.blocks.push({ t: 'text', text: '' })
		item.blocks[at] = b
	}
	const append = (t: 'text' | 'thinking') => {
		const b = item.blocks[at]
		if (b?.t === t) b.text += e.delta
		else fill({ t, text: e.delta })
	}
	switch (e.type) {
		case 'start':
			if (e.message) item.blocks = toBlocks(e.message.content)
			return
		case 'text_start':
			return fill({ t: 'text', text: '' })
		case 'thinking_start':
			return fill({ t: 'thinking', text: '' })
		case 'toolcall_start':
			return fill({ t: 'tool', id: e.block?.id ?? `${id}:${at}`, name: e.block?.name ?? '', args: {}, raw: '' })
		case 'text_delta':
			return append('text')
		case 'thinking_delta':
			return append('thinking')
		case 'toolcall_delta': {
			const b = item.blocks[at]
			if (b?.t === 'tool') b.raw = (b.raw ?? '') + e.delta
			return
		}
		case 'text_end':
			return fill({ t: 'text', text: e.content })
		case 'thinking_end':
			return fill({ t: 'thinking', text: e.content })
		case 'toolcall_end':
			return fill({ t: 'tool', id: e.toolCall.id, name: e.toolCall.name, args: e.toolCall.arguments ?? {} })
		case 'image_end':
			return fill({ t: 'image', data: e.content.data, mime: mimeOf(e.content) })
	}
}
