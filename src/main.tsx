import sans from '@fontsource-variable/instrument-sans/files/instrument-sans-latin-wght-normal.woff2?url'
import mono from '@fontsource-variable/jetbrains-mono/files/jetbrains-mono-latin-wght-normal.woff2?url'
import { render } from 'solid-js/web'
import { App } from './App'
import { installEases } from './motion'
import { setPanel } from './panel'
import { connect, wide } from './store'
import './style.css'

for (const [name, url] of [['Instrument Sans Variable', sans], ['JetBrains Mono Variable', mono]]) {
	const face = new FontFace(name, `url(${url})`, { weight: '100 900', display: 'swap' })
	document.fonts.add(face)
	face.load().catch(() => {}) // the system font takes over
}
installEases()
// An edge that dissolves into halftone dots, for masks: see `.melt` in style.css.
const melt = Array.from({ length: 30 }, (_, i) => `<circle cx="${i * 6 + 3}" cy="3" r="${(4.3 * (1 - i / 30) ** 0.8).toFixed(2)}"/>`).join('')
document.documentElement.style.setProperty('--dots', `url('data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="180" height="6">${melt}</svg>`)}')`)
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
render(() => <App />, document.getElementById('root')!)
