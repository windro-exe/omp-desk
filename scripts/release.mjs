// npm run release -- <Android SDK> <folder> [--publish]: packs what the apps and the server update from into release/, signed with
// android/omp-desk.jks. The folder holds the programs as `gh run download` fetches them. What is new stands in CHANGES.md.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')
const read = f => readFileSync(join(root, f), 'utf8')
const run = (cmd, args, more) => execFileSync(cmd, args, { cwd: root, stdio: 'inherit', ...more })
const [sdk, built, publish] = process.argv.slice(2)

const v = JSON.parse(read('package.json')).version
const others = [JSON.parse(read('src-tauri/tauri.conf.json')).version, ...['native', 'server'].map(f => read(`${f}/Cargo.toml`).match(/^version = "(.+)"/m)[1])]
if (others.some(o => o !== v)) throw new Error(`Not one version: ${[v, ...others]}`)
const [, date, body] = read('CHANGES.md').match(new RegExp(`^## ${v.replaceAll('.', '\\.')} \\((.+)\\)\\n+([\\s\\S]*?)(?=\\n## |$(?![\\s\\S]))`, 'm')) ?? []
if (!body) throw new Error(`CHANGES.md says nothing about ${v}`)
const notes = body.split('\n').filter(l => l.startsWith('- ')).map(l => l.slice(2))
const shell = +read('android/src/sh/omp/desk/Update.java').match(/SHELL = (\d+)/)[1]

const exe = join(built, 'windows/omp-desk-native.exe')
const servers = ['omp-desk-server-linux-x64', 'omp-desk-server-linux-arm64']
const says = execFileSync(exe, ['--version'], { encoding: 'utf8' }).trim()
if (says !== v) throw new Error(`The PC app was built as ${says}`)

const out = join(root, 'release')
rmSync(out, { recursive: true, force: true })
mkdirSync(out)
run('node', ['node_modules/vite/bin/vite.js', 'build'])
run('node', ['android/build.mjs', sdk])
copyFileSync(join(root, 'omp-desk.apk'), join(out, 'omp-desk.apk'))
copyFileSync(exe, join(out, 'omp-desk.exe'))
for (const s of servers) copyFileSync(join(built, s, s), join(out, s))
run('jar', ['cfM', join(out, 'web.zip'), '-C', 'dist', '.'])

const files = Object.fromEntries(['web.zip', 'omp-desk.exe', 'omp-desk.apk', ...servers].map(f => [f, [statSync(join(out, f)).size, createHash('sha256').update(readFileSync(join(out, f))).digest('hex')]]))
// `Update.java` reads this without a JSON reader: `v` and `shell` come first.
const signed = JSON.stringify({ v, shell, date, notes, files })
const text = join(out, 'signed.txt')
writeFileSync(text, signed)
const sig = execFileSync('java', ['android/Sign.java', 'android/omp-desk.jks', text], { cwd: root, encoding: 'utf8' })
rmSync(text)
writeFileSync(join(out, 'update.json'), JSON.stringify({ signed, sig }))
writeFileSync(join(out, 'notes.md'), `${body.trim()}\n`)
console.log(v, files)
if (publish === '--publish') run('gh', ['release', 'create', `v${v}`, '--title', `omp desk ${v}`, '--notes-file', join(out, 'notes.md'), ...['update.json', ...Object.keys(files)].map(f => join(out, f))])
