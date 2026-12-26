// npm run apk -- <folder with build-tools and platform>: packs dist/ and one Activity into omp-desk.apk.
import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const sdk = resolve(process.argv[2] ?? process.env.ANDROID_HOME ?? '')
const find = name => {
	const at = readdirSync(sdk, { recursive: true }).map(String).filter(f => f.split(/[\\/]/).at(-1) === name).sort().at(-1)
	if (!at) throw new Error(`${name} is not in ${sdk}`)
	return join(sdk, at)
}
const win = process.platform === 'win32' ? '.exe' : ''
const [aapt, align, jar, d8, signer] = [`aapt2${win}`, `zipalign${win}`, 'android.jar', 'd8.jar', 'apksigner.jar'].map(find)
const here = import.meta.dirname
const root = join(here, '..')
const conf = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8'))
const code = conf.version.split('.').reduce((n, x) => n * 1000 + +x, 0)
const out = mkdtempSync(join(tmpdir(), 'apk-'))
const run = (cmd, ...args) => execFileSync(cmd, args, { stdio: 'inherit', cwd: out })
const files = (dir, end) => readdirSync(dir, { recursive: true }).map(f => join(dir, String(f))).filter(f => f.endsWith(end))

cpSync(join(here, 'res'), join(out, 'res'), { recursive: true })
cpSync(join(root, 'src-tauri/icons/android'), join(out, 'res'), { recursive: true })
// The computer sends the same rules with the page when a browser asks for it.
const csp = conf.app.security.csp
const rules = (typeof csp === 'string' ? csp : Object.entries(csp).map(([k, v]) => `${k} ${[v].flat().join(' ')}`).join('; ')).replaceAll('&', '&amp;').replaceAll("'", "\\'")
writeFileSync(join(out, 'res/values/csp.xml'), `<resources><string name="csp">${rules}</string></resources>`)
mkdirSync(join(out, 'classes'))
run(aapt, 'compile', '--dir', 'res', '-o', 'res.zip')
run(aapt, 'link', '-o', 'app.apk', '-I', jar, '--manifest', join(here, 'AndroidManifest.xml'), '--java', 'gen', '--version-name', conf.version, '--version-code', String(code), 'res.zip')
run('javac', '-nowarn', '-source', '11', '-target', '11', '-classpath', jar, '-d', 'classes', ...files(join(here, 'src'), '.java'), ...files(join(out, 'gen'), '.java'))
run('java', '-cp', d8, 'com.android.tools.r8.D8', '--release', '--min-api', '26', '--lib', jar, '--output', '.', ...files(join(out, 'classes'), '.class'))
cpSync(join(root, 'dist'), join(out, 'assets'), { recursive: true })
// Not with aapt2: on Windows it writes folders inside assets/ with a backslash, and the phone does not find them.
run('jar', 'uf', 'app.apk', 'classes.dex', 'assets')
run(align, '-f', '4', 'app.apk', 'aligned.apk')
// Whoever has this file can sign updates of the app; without it a new version cannot be installed over the old one.
const key = join(here, 'omp-desk.jks')
if (!existsSync(key)) run('keytool', '-genkeypair', '-keystore', key, '-storepass', 'android', '-alias', 'omp', '-keyalg', 'RSA', '-keysize', '3072', '-validity', '10000', '-dname', 'CN=omp desk')
run('java', '-jar', signer, 'sign', '--ks', key, '--ks-pass', 'pass:android', '--out', join(root, 'omp-desk.apk'), 'aligned.apk')
rmSync(out, { recursive: true })
