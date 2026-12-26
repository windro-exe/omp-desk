// Vim keys for the message box: the motions, operators and inserts people reach for in a few lines of text.
// shortcut: no visual mode, registers, marks, search or dot-repeat, add them if someone edits long texts here.
export type Vim = { on: boolean; wait: string; kept: string; past: { text: string; at: number }[] }
export const vim = (on: boolean): Vim => ({ on, wait: '', kept: '', past: [] })

type Edit = { text: string; at: number }
const lineStart = (t: string, i: number) => t.lastIndexOf('\n', i - 1) + 1
const lineEnd = (t: string, i: number) => (t.indexOf('\n', i) + 1 || t.length + 1) - 1
const kind = (c = ' ') => (/\s/.test(c) ? 0 : /[\p{L}\p{N}_]/u.test(c) ? 1 : 2)

/** Where a motion goes, or nothing when the key is none. */
function motion(k: string, t: string, i: number): number | undefined {
	const [start, end] = [lineStart(t, i), lineEnd(t, i)]
	switch (k) {
		case 'h': case 'ArrowLeft': case 'Backspace': return Math.max(start, i - 1)
		case 'l': case 'ArrowRight': case ' ': return Math.min(end, i + 1)
		case '0': case 'Home': return start
		case '^': return start + t.slice(start, end).search(/\S|$/)
		case '$': case 'End': return end
		case 'j': case 'ArrowDown': return end === t.length ? i : Math.min(end + 1 + i - start, lineEnd(t, end + 1))
		case 'k': case 'ArrowUp': return start === 0 ? i : Math.min(lineStart(t, start - 1) + i - start, start - 1)
		case 'gg': return 0
		case 'G': return lineStart(t, t.length)
		case 'w': {
			let n = i
			if (kind(t[n])) for (const was = kind(t[n]); n < t.length && kind(t[n]) === was; ) n++
			while (n < t.length && !kind(t[n])) n++
			return n
		}
		case 'e': {
			let n = i + 1
			while (n < t.length && !kind(t[n])) n++
			while (n + 1 < t.length && kind(t[n + 1]) === kind(t[n])) n++
			return Math.min(n, t.length)
		}
		case 'b': {
			let n = i
			while (n > 0 && !kind(t[n - 1])) n--
			for (const was = kind(t[n - 1]); n > 0 && kind(t[n - 1]) === was; ) n--
			return n
		}
	}
}

/** One key in normal mode. Nothing comes back when Vim has no use for it, and the box may take it. */
export function press(v: Vim, key: string, text: string, at: number): Edit | undefined {
	if (key.length > 1 && !/^(Arrow|Home|End|Backspace)/.test(key)) return
	const [, count, op, more, rest] = /^([1-9]\d*)?([dcy])?([1-9]\d*)?(.*)$/.exec(v.wait + key)!
	const times = Number(count ?? 1) * Number(more ?? 1)
	const wait = () => ((v.wait += key), { text, at })
	if (!rest || rest === 'g' || (rest === 'r' && !op)) return wait()
	v.wait = ''
	const save = () => void (v.past = [...v.past.slice(-99), { text, at }])
	const go = (from: number, k: string) => {
		let to: number | undefined = from
		for (let n = 0; n < times && to !== undefined; n++) to = motion(k, text, to)
		return to
	}
	/** Takes a piece out, keeps it for `p`, and starts typing after a change. */
	const cut = (from: number, to: number, how = op) => {
		v.kept = text.slice(from, to)
		if (how === 'y') return { text, at: from }
		save()
		if (how === 'c') v.on = false
		return { text: text.slice(0, from) + text.slice(to), at: from }
	}
	const type = (where: number, add = '') => (add && save(), (v.on = false), { text: text.slice(0, where) + add + text.slice(where), at: where + add.length })
	const [start, end] = [lineStart(text, at), lineEnd(text, at)]
	if (op) {
		if (rest === op) {
			let last = end
			for (let n = 1; n < times && last < text.length; n++) last = lineEnd(text, last + 1)
			if (op === 'c') return cut(start, last)
			// The last line goes with the break before it, so no empty line is left.
			const r = cut(last === text.length && op === 'd' ? Math.max(0, start - 1) : start, Math.min(text.length, last + 1))
			v.kept = text.slice(start, last) + '\n'
			return op === 'y' ? { text, at } : { ...r, at: lineStart(r.text, Math.min(r.at, r.text.length)) }
		}
		const to = go(at, op === 'c' && rest === 'w' && kind(text[at]) ? 'e' : rest)
		if (to === undefined) return { text, at }
		const past = rest === 'e' || (op === 'c' && rest === 'w' && kind(text[at])) ? 1 : 0
		return cut(Math.min(at, to), Math.min(text.length, Math.max(at, to) + past))
	}
	const to = go(at, rest)
	if (to !== undefined) return { text, at: to }
	switch (rest) {
		case 'i': return type(at)
		case 'a': return type(Math.min(end, at + 1))
		case 'I': return type(motion('^', text, at)!)
		case 'A': return type(end)
		case 'o': return type(end, '\n')
		case 'O': return { ...type(start, '\n'), at: start }
		case 'x': return cut(at, Math.min(end, at + times), 'd')
		case 'X': return cut(Math.max(start, at - times), at, 'd')
		case 's': return cut(at, Math.min(end, at + times), 'c')
		case 'D': return cut(at, end, 'd')
		case 'C': return cut(at, end, 'c')
		case 'S': return cut(start, end, 'c')
		case 'p': case 'P': {
			save()
			const whole = v.kept.endsWith('\n')
			const where = whole ? (rest === 'P' ? start : end + 1) : rest === 'P' ? at : Math.min(end, at + 1)
			// After a last line without a break, the break goes in front.
			const add = whole && where > text.length ? '\n' + v.kept.slice(0, -1) : v.kept
			const into = Math.min(where, text.length)
			return { text: text.slice(0, into) + add + text.slice(into), at: whole ? where : into + Math.max(0, add.length - 1) }
		}
		case 'u': return v.past.pop() ?? { text, at }
	}
	if (rest[0] === 'r' && at < end) return (save(), { text: text.slice(0, at) + rest[1] + text.slice(at + 1), at })
	return { text, at }
}
