// Regenerates src/themes.json and src/settings-meta.json from an oh-my-pi checkout.
// usage: node scripts/generate.mjs <path-to-oh-my-pi>
import fs from 'node:fs'
import path from 'node:path'

const root = process.argv[2]
if (!root) throw new Error('pass the oh-my-pi checkout path')
const src = path.join(root, 'packages/coding-agent/src')

const data = path.join(root, 'packages/tui/src/theme/data')
const read = f => JSON.parse(fs.readFileSync(path.join(data, f), 'utf8'))
const themes = [...Object.values(read('defaults.json')), read('dark.json'), read('light.json')].map(
	({ name, vars, colors, terminal }) => ({ name, vars, colors, terminal }),
)
fs.writeFileSync('src/themes.json', JSON.stringify(themes))

// Each `register({...})` literal is evaluated with unknown identifiers resolving to undefined.
const unknown = new Proxy({}, { has: (_, k) => typeof k === 'string' && !(k in globalThis), get: () => undefined })
const literal = (text, start) => {
	let depth = 0
	for (let i = start; i < text.length; i++) {
		const c = text[i]
		if (c === '"' || c === "'" || c === '`') {
			for (i++; text[i] !== c; i++) if (text[i] === '\\') i++
		} else if (c === '/' && text[i + 1] === '/') i = text.indexOf('\n', i)
		else if (c === '/' && text[i + 1] === '*') i = text.indexOf('*/', i) + 1
		else if (c === '{') depth++
		else if (c === '}' && --depth === 0) return text.slice(start, i + 1)
	}
}
// Newer settings and choices were read from a running omp; a checkout without them must not lose them.
const before = JSON.parse(fs.readFileSync('src/settings-meta.json', 'utf8'))
const meta = { ...before }
let skipped = 0
for (const file of fs.readdirSync(src, { recursive: true }).filter(f => /settings\.ts$/.test(f))) {
	const text = fs.readFileSync(path.join(src, file), 'utf8')
	for (const m of text.matchAll(/\bregister(?:<[^(]*>)?\(\s*\{/g)) {
		const body = literal(text, m.index + m[0].length - 1)
		let def
		try {
			def = new Function('u', `with(u){return (${body.replace(/\bas const\b|\bas [A-Z][\w.<>[\]| ]*|\bsatisfies [\w.<>[\]| ]+/g, '')})}`)(unknown)
		} catch {
			// Definitions with typed callbacks: the plain fields are all the UI needs.
			const id = body.match(/\bid:\s*"([^"]+)"/)?.[1]
			const pick = k => body.match(new RegExp(`\\b${k}:\\s*"((?:[^"\\\\]|\\\\.)*)"`))?.[1]
			const values = body.match(/\bvalues:\s*(\[[^\]]*\])/)?.[1]
			skipped++
			if (!id) continue
			def = { id, ui: pick('tab') && { tab: pick('tab'), group: pick('group'), label: pick('label') } }
			try { def.values = values && new Function(`return ${values}`)() } catch {}
		}
		if (!def.id) continue
		const ui = def.ui ?? {}
		const options = Array.isArray(ui.options) ? ui.options.filter(o => o?.value !== undefined).map(o => [o.value, o.label ?? o.value, o.description]) : def.values?.map?.(v => [v, v])
		meta[def.id] = { tab: ui.tab, group: ui.group, label: ui.label, options: options ?? before[def.id]?.options, secret: def.credential || ui.secret || undefined }
	}
}
fs.writeFileSync('src/settings-meta.json', JSON.stringify(meta))
console.log(`${themes.length} themes, ${Object.keys(meta).length} settings (${skipped} read by pattern)`)
