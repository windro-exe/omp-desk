// The texts and tables of the settings, taken from the web app as they are.
import { readFileSync, writeFileSync } from 'node:fs'
const src = readFileSync('src/settings/catalogue.tsx', 'utf8'), models = readFileSync('src/Models.tsx', 'utf8'), keys = readFileSync('src/keys.ts', 'utf8')
const cut = (s, from, end) => { const i = s.indexOf(from); if (i < 0) throw from; const j = s.indexOf(end, i); return s.slice(i + from.length, j + end.trimEnd().length).trim() }
const ev = (t, more = '') => (0, eval)(`(()=>{const LEVELS={off:'Off',auto:'Auto',minimal:'Minimal',low:'Low',medium:'Medium',high:'High',xhigh:'Extra high',max:'Max',persistent:'Persistent'};const Opt=0;${more};return (${t.replace(/\(n\): Opt/g, 'n')})})()`)
const actions = [...keys.matchAll(/\{ id: '([^']+)', label: (?:'([^']+)'|"([^"]+)"), icon: '([^']+)'(?:, key: '([^']+)')?/g)].map(m => ({ id: m[1], label: m[2] ?? m[3], icon: m[4], key: m[5] ?? '' }))
const shelves = cut(src, 'export const SHELVES: [string, Cat[]][] =', '\n]\n').replace(/now: .*?, common:/g, 'common:')
const out = {
	shelves: ev(shelves, `const ACTIONS=${JSON.stringify(actions)}`),
	tab: ev(cut(src, 'const TAB: Record<string, string> =', '}\n')), group: ev(cut(src, 'const GROUP: Record<string, string> =', '}\n')), prefix: ev(cut(src, 'const PREFIX: Record<string, string> =', '\n}\n')),
	say: ev(cut(src, 'const SAY: Record<string, [string, string]> =', '\n}\n')), own: ev(cut(src, 'const OWN: Record<string, Opt[]> =', '\n}\n').replaceAll('(n): Opt', 'n').replaceAll('(n) =>', 'n =>')),
	roles: ev(cut(models, 'export const ROLES: [string, string][] =', "']]\n")), roleSay: ev(cut(src, 'const ROLE_SAY: Record<string, [string, string]> =', '\n}\n')),
	also: ev(cut(src, 'const ALSO: Record<string, string> =', '}\n')), actions, places: ev(cut(keys, 'export const PLACES =', ']\n')), app: ev(cut(keys, 'export const OF_APP =', ']\n')),
	meta: JSON.parse(readFileSync('src/settings-meta.json', 'utf8')),
}
writeFileSync('native/assets/settings.json', JSON.stringify(out))
console.log(out.shelves.flatMap(s => s[1]).map(c => `${c.id}:${c.common.length}`).join(' '), actions.length, Object.keys(out.own), JSON.stringify(out.own['task.maxConcurrency']), Object.keys(out.say).length)
