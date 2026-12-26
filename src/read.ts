// What a shell command and its output say, without knowing the program.
export type Step = { text: string; join: '' | '|' | '&&' | '||' | ';' }
/** A command line cut where the shell cuts it. Quotes, brackets and here-documents hold; a loop or a condition stays whole. */
export function steps(line: string): Step[] {
	const whole = line.trim()
	if (/(^|[\n;&|]\s*)(for|while|until|if|case|function|select)\s/.test(whole)) return whole ? [{ text: whole, join: '' }] : []
	const out: Step[] = [{ text: '', join: '' }]
	let quote = ''
	let deep = 0
	let ends: string[] = []
	for (let i = 0; i < whole.length; i++) {
		let c = whole[i]
		if (c === '\\' && quote !== "'") c += whole[++i] ?? ''
		else if (quote) quote = c === quote ? '' : quote
		else if (c === '"' || c === "'" || c === '`') quote = c
		else if (c === '(' || c === '{') deep++
		else if (c === ')' || c === '}') deep = Math.max(0, deep - 1)
		else if (c === '#' && /(^|\s)$/.test(whole.slice(0, i))) { while (i + 1 < whole.length && whole[i + 1] !== '\n') i++; continue }
		else if (c === '<' && whole[i - 1] !== '<') { const m = /^<<-?\s*(["']?)([\w.-]+)\1/.exec(whole.slice(i)); if (m) { ends.push(m[2]); c = m[0]; i += c.length - 1 } }
		else if (c === '\n' && ends.length) {
			// The text of a here-document runs to the line that names its end.
			let to = i
			for (const end of ends) { let at; do { at = to + 1; to = whole.indexOf('\n', at); if (to < 0) to = whole.length } while (to < whole.length && whole.slice(at, to).trim() !== end) }
			ends = []
			out[out.length - 1].text += whole.slice(i, to)
			i = to - 1
			continue
		} else if (!deep) {
			const two = whole.slice(i, i + 2)
			const join = two === '&&' || two === '||' ? two : c === '\n' ? ';' : c === '|' || c === ';' ? c : ''
			if (join) { out.push({ text: '', join: join as Step['join'] }); i += join.length - 1; continue }
		}
		out[out.length - 1].text += c
	}
	return out.map(s => ({ ...s, text: s.text.trim() })).filter(s => s.text).map((s, i) => (i ? s : { ...s, join: '' }))
}

const MISSING = /command not found|is not recognized as/i
const BAD = /command not found|is not recognized|no such file|permission denied|^\s*(error|fatal|panic|traceback)\b|\berror(\[\w+\])?:|^\s*(✖|✗|×|not ok)\s|AssertionError|\bfailed\b/i
const PASS = /^\s*(✔|✓|√|ok)\s+/
const FAIL = /^\s*(✖|✗|×|not ok)\s+/
const FACT = /^\s*(\S.{1,50}?):\s{2,}(\S.*)$/

export type Part =
	| { t: 'text'; lines: string[] }
	| { t: 'bad'; text: string; times: number }
	| { t: 'facts'; list: [string, string][] }
	| { t: 'table'; head: string[]; rows: string[][] }
	| { t: 'checks'; list: { name: string; ok: boolean }[] }
	| { t: 'sizes'; list: { name: string; size: string; bytes: number }[] }

const UNIT: Record<string, number> = { b: 1, k: 1e3, m: 1e6, g: 1e9, t: 1e12 }
/** `15,571 MB` as a number to compare with others. */
export function bytes(text: string) {
	const m = /^([\d.,]+)\s?([kmgt]?)i?b?$/i.exec(text.trim())
	return m && /[a-z]/i.test(text) ? +m[1].replace(/,/g, '') * UNIT[m[2].toLowerCase() || 'b'] : NaN
}
const SIZE = /^\s*(\S*[a-z]\S*)\s+([\d.,]+\s?[kmgt]?i?b)\b/i

/** Columns are where every line of the block is blank. */
function table(lines: string[]) {
	const wide = Math.max(...lines.map(l => l.length))
	const cuts: [number, number][] = []
	let from = -1
	for (let x = 0; x <= wide; x++) {
		const ink = x < wide && lines.some(l => (l[x] ?? ' ') !== ' ')
		if (ink && from < 0) from = x
		if (!ink && from >= 0) (cuts.push([from, x]), (from = -1))
	}
	let rows = lines.map(l => cuts.map(([a, b]) => l.slice(a, b).trim()))
	// A heading of two words is no second column.
	for (let k = cuts.length - 1; k > 0; k--) if (rows.slice(1).every(r => !r[k])) rows = rows.map((r, i) => r.flatMap((c, j) => (j === k ? [] : j === k - 1 && !i ? [`${c} ${r[k]}`] : [c])))
	rows = rows.filter(r => !r.every(c => /^[-=]+$/.test(c)))
	if (rows.length < 2 || rows[0].length < 3 || !rows.every(r => r.every(Boolean))) return
	// Headings are words above a column of numbers; without one it is only text that lines up.
	const head = rows[0].every(c => !/^[\d.,]+/.test(c)) && rows[0].some((_, i) => rows.slice(1).every(r => /\d/.test(r[i])) && !/\d/.test(rows[0][i]))
	return head ? { head: rows[0], rows: rows.slice(1) } : undefined
}

/** `failed`: only then is a line that speaks of an error taken for one; a search may well print such lines. */
export function read(text: string, failed = false): Part[] {
	const lines = text.replace(/\s+$/, '').split('\n')
	// shortcut: very long output is only text; read its end alone if that is ever missed.
	if (lines.length > 3000) return [{ t: 'text', lines }]
	const bad = (l: string) => MISSING.test(l) || (failed && BAD.test(l) && !/\b0 (failed|errors?)\b/i.test(l))
	const out: Part[] = []
	for (let i = 0; i < lines.length; ) {
		const run = (is: (l: string) => boolean) => { let j = i; while (j < lines.length && is(lines[j])) j++; return j }
		let j = run(l => PASS.test(l) || FAIL.test(l))
		if (j - i >= 2) { out.push({ t: 'checks', list: lines.slice(i, j).map(x => ({ ok: PASS.test(x), name: x.replace(PASS, '').replace(FAIL, '') })) }); i = j; continue }
		j = run(l => SIZE.test(l))
		if (j - i >= 3) { out.push({ t: 'sizes', list: lines.slice(i, j).map(l => { const [, name, size] = SIZE.exec(l)!; return { name, size, bytes: bytes(size) } }) }); i = j; continue }
		j = run(l => FACT.test(l))
		if (j - i >= 2) { out.push({ t: 'facts', list: lines.slice(i, j).map(l => FACT.exec(l)!.slice(1) as [string, string]) }); i = j; continue }
		if (bad(lines[i])) { j = run(l => l === lines[i]); out.push({ t: 'bad', text: lines[i].replace(FAIL, '').trim(), times: j - i }); i = j; continue }
		j = Math.max(i + 1, run(l => !!l.trim() && !bad(l) && !FACT.test(l)))
		const words = (l: string[]) => {
			const last = out.at(-1)
			if (last?.t === 'text') last.lines.push(...l)
			else if (l.some(x => x.trim())) out.push({ t: 'text', lines: l })
		}
		// A line or two may stand above the headings.
		let k = i
		let found: ReturnType<typeof table>
		while (k < i + 3 && j - k >= 3 && !(found = table(lines.slice(k, j)))) k++
		if (found) { if (k > i) words(lines.slice(i, k)); out.push({ t: 'table', ...found }); i = j; continue }
		// What the start of the block is not, its later lines may still be.
		let end = i + 1
		while (end < j && !PASS.test(lines[end]) && !FAIL.test(lines[end]) && !SIZE.test(lines[end])) end++
		words(lines.slice(i, end))
		i = end
	}
	return out
}
