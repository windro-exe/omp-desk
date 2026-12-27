// Updates of the phone app. The app around this page fetches and checks them; here they are asked for and told about.
import { createSignal } from 'solid-js'
import { setOverlay, setPlace } from './panel'
import { state, toast } from './store'

export type News = { v: string; shell: number; date: string; notes: string[]; files: Record<string, [number, string]> }
type Told = { version: string; built: string; shell: number; step: 'idle' | 'check' | 'get' | 'ready' | 'failed'; done: number; total: number; error: string; bad: string; news: News | null }

/** Only the Android app serves its page from here. */
export const isApp = location.origin === 'http://localhost'
export const [told, setTold] = createSignal<Told>()
export const newer = (a: string, b: string) => {
	const [x, y] = [a, b].map(v => v.split('.').map(Number))
	const i = x.findIndex((n, i) => n !== y[i])
	return i >= 0 && x[i] > y[i]
}
export const offered = () => (t => !!t?.news && newer(t.news.v, t.version))(told())
/** The app itself has to be installed anew; Android asks for that. */
export const whole = () => offered() && told()!.news!.shell > told()!.shell
export const looked = () => +(localStorage.getItem('omp.looked') ?? 0)
export const updateSays = () => (offered() ? `${told()!.news!.v} is here` : `Version ${told()?.version ?? ''}`)

const app = async (what: string) => {
	const t = (await (await fetch(`/.app/${what}`, { headers: { 'X-Omp': '1' } })).json()) as Told
	return setTold(t), t
}
/** Asks for some work and follows it to its end. */
async function run(what: 'check' | 'get' | 'app') {
	let t = await app(what)
	while (t.step === 'check' || t.step === 'get') {
		await new Promise(ok => setTimeout(ok, 200))
		t = await app('state')
	}
	if (what === 'check' && t.step !== 'failed') localStorage.setItem('omp.looked', `${Date.now()}`)
	return t
}
export const look = () => run('check')
export async function take() {
	if (whole()) return void (await run('app'))
	if ((await run('get')).step !== 'ready') return
	await app('use')
	location.reload()
}

/** Says that this version stands, and looks for the next one now and then. */
export async function watchUpdates() {
	if (!isApp) return
	const t = await app('fine')
	const was = localStorage.getItem('omp.version')
	localStorage.setItem('omp.version', t.version)
	if (was && was !== t.version) toast(newer(t.version, was) ? `Updated to ${t.version}` : `${was} did not start. This is ${t.version} again.`, 'info')
	let said = ''
	const tell = async () => {
		await look()
		const v = offered() ? told()!.news!.v : ''
		// The page that connects has a button of its own for it.
		if (v && v !== said && state.link !== 'unpaired') toast(`omp desk ${said = v} is here. Tap to see what is new.`, 'info', { run: () => (setPlace('updates'), setOverlay('settings')) })
	}
	// GitHub cannot call the phone, so it is asked often until there is something new; a look must not come in the way of a press on Update.
	const due = () => !document.hidden && Date.now() - looked() > (offered() ? 6 * 3600e3 : 290e3) && tell()
	// The page forgets the news as it starts, so it looks once in any case.
	setTimeout(tell, 3000)
	document.addEventListener('visibilitychange', due)
	setInterval(due, 60e3)
}
