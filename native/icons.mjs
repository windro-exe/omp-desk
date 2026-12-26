// Writes the icons, the lettering and the grey theme of the web app into assets/, as data. Run `node native/icons.mjs` after changing one of them.
import fs from 'node:fs'
const root = new URL('..', import.meta.url)
const names = fs.readFileSync(new URL('src/ui.tsx', root), 'utf8').match(/icons\/\{([^}]+)\}\.svg/)[1].split(',')
const oval = (x, y, a, b = a) => `M${x - a} ${y}a${a} ${b} 0 1 0 ${2 * a} 0a${a} ${b} 0 1 0 ${-2 * a} 0`
const shapes = {
	path: a => a.d,
	circle: a => oval(+a.cx, +a.cy, +a.r),
	ellipse: a => oval(+a.cx, +a.cy, +a.rx, +a.ry),
	line: a => `M${a.x1} ${a.y1}L${a.x2} ${a.y2}`,
	polyline: a => 'M' + a.points.trim().split(/[\s,]+/).join(' '),
	polygon: a => 'M' + a.points.trim().split(/[\s,]+/).join(' ') + 'Z',
	rect: a => {
		const [x, y, w, h, r] = [a.x ?? 0, a.y ?? 0, a.width, a.height, a.rx ?? a.ry ?? 0].map(Number)
		const c = (dx, dy) => (r ? `a${r} ${r} 0 0 1 ${dx} ${dy}` : '')
		return `M${x + r} ${y}h${w - 2 * r}${c(r, r)}v${h - 2 * r}${c(-r, r)}h${2 * r - w}${c(-r, -r)}v${2 * r - h}${c(r, -r)}z`
	},
}
const out = {}
for (const n of names) {
	const svg = fs.readFileSync(new URL(`node_modules/lucide-static/icons/${n}.svg`, root), 'utf8').replace(/^[\s\S]*?<svg[^>]*>/, '')
	out[n] = [...svg.matchAll(/<(\w+)\s([^>]*?)\/?>/g)].map(([, tag, rest]) => {
		if (!shapes[tag]) throw new Error(`${n}: <${tag}>`)
		return shapes[tag](Object.fromEntries([...rest.matchAll(/([\w-]+)="([^"]*)"/g)].map(m => [m[1], m[2]])))
	})
}
fs.writeFileSync(new URL('native/assets/icons.json', root), JSON.stringify(out))
console.log(names.length, 'icons')
// omp's own lettering: for each sign its width and its strokes.
const g = fs.readFileSync(new URL('src/line.tsx', root), 'utf8').match(/const BOWL[\s\S]*?\n(?:export )?const G[^=]*= (\{[\s\S]*?\n\})/)
const letters = new Function(g[0].replace(/(export )?const G[^=]*=/, 'const G =') + '\nreturn G')()
fs.writeFileSync(new URL('native/assets/letters.json', root), JSON.stringify(letters))
console.log(Object.keys(letters).length, 'letters')
// The app's own grey, as a theme file.
const own = fs.readFileSync(new URL('src/theme.ts', root), 'utf8').match(/const own: Theme = (\{[\s\S]*?\n\})/)[1]
fs.writeFileSync(new URL('native/assets/grey.json', root), JSON.stringify(new Function('GREY', 'return ' + own)('grey')))
