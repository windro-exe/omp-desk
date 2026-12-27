import sans from '@fontsource-variable/instrument-sans/files/instrument-sans-latin-wght-normal.woff2?url'
import mono from '@fontsource-variable/jetbrains-mono/files/jetbrains-mono-latin-wght-normal.woff2?url'
import { render } from 'solid-js/web'
import { App } from './App'
import { installEases } from './motion'
import { setPanel } from './panel'
import { ask, connect, wide } from './store'
import './style.css'

for (const [name, url] of [['Instrument Sans Variable', sans], ['JetBrains Mono Variable', mono]]) {
	const face = new FontFace(name, `url(${url})`, { weight: '100 900', display: 'swap' })
	document.fonts.add(face)
	face.load().catch(() => {}) // the system font takes over
}
installEases()
// Arrow keys walk through a set of options; choosing stays a deliberate press, since some are answers to omp.
addEventListener('keydown', e => {
	const at = (e.target as Element).closest?.<HTMLElement>('[role=radio]')
	const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
	if (!at || !step || e.defaultPrevented) return
	const all = [...at.closest('[role=radiogroup]')!.querySelectorAll<HTMLElement>('[role=radio]')]
	e.preventDefault()
	all[(all.indexOf(at) + step + all.length) % all.length].focus()
})
if (!wide()) setPanel('')
connect()
// Into the log on the computer: the kind of error and its place, without the words the page was working on.
const trouble = (what: string, at = '') => void ask('trouble', { text: `${what.replace(/"[^]*"/, '…')}${at && ` at ${at}`}` }).catch(() => {})
addEventListener('error', e => e.filename && trouble(e.message, `${e.filename.split('/').pop()}:${e.lineno}:${e.colno}`))
addEventListener('unhandledrejection', e => e.reason instanceof Error && trouble(e.reason.message, /[\w.-]+:\d+:\d+/.exec(e.reason.stack ?? '')?.[0]))
render(() => <App />, document.getElementById('root')!)
