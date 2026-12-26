// omp's `ask` tool: one HTML form written by the model, or a deck of yes/no cards.
import DOMPurify from 'dompurify'
import { createSignal, For, onMount, Show } from 'solid-js'
import { answer, ask, state, type View } from './store'
import { Icon, typing } from './ui'

/** The form comes from a model, so nothing in it may run, load or restyle anything. */
const clean = (html: string) =>
	DOMPurify.sanitize(html, { FORBID_TAGS: ['style', 'script', 'iframe', 'object', 'embed', 'link', 'button', 'audio', 'video'], FORBID_ATTR: ['style', 'action', 'formaction', 'target', 'srcset', 'background', 'autofocus'] })

/** Fills a container; project pictures are read through the host and web ones stay links. */
function fill(el: HTMLElement, html: string, cwd: string) {
	const doc = new DOMParser().parseFromString(clean(html), 'text/html')
	for (const img of doc.querySelectorAll('img')) {
		const src = img.getAttribute('src') ?? ''
		if (src.startsWith('data:image/')) continue
		img.removeAttribute('src')
		if (/^https?:/.test(src)) {
			img.replaceWith(Object.assign(doc.createElement('a'), { href: src, textContent: img.alt || src }))
			continue
		}
		// Merely looking at \\server\share signs this computer in to that server.
		if (/^\s*[\\/]{2}/.test(src)) {
			img.replaceWith(img.alt)
			continue
		}
		const path = /^([a-z]:|[\\/])/i.test(src) ? src : `${cwd}${state.sep}${src}`
		img.dataset.path = path
	}
	el.replaceChildren(...doc.body.childNodes)
	for (const img of el.querySelectorAll<HTMLImageElement>('img[data-path]')) {
		const type = img.dataset.path!.split('.').pop()!.toLowerCase()
		ask('file', { path: img.dataset.path }).then(f => f.base64 && (img.src = `data:image/${type === 'jpg' ? 'jpeg' : type};base64,${f.base64}`), () => img.replaceWith(img.alt))
	}
}

/** Radio and checkbox groups get the free-text answer omp promises the model. */
function addOther(form: HTMLElement) {
	const groups = Map.groupBy(form.querySelectorAll<HTMLInputElement>('input:is([type=radio], [type=checkbox])'), i => i.name)
	for (const [name, all] of groups) {
		if (!name || all.length < 2) continue
		const label = document.createElement('label')
		label.className = 'other'
		const mark = Object.assign(document.createElement('input'), { type: all[0].type, name, value: '' })
		mark.dataset.other = ''
		const text = Object.assign(document.createElement('input'), { type: 'text', placeholder: 'Something else…', ariaLabel: 'Something else' })
		text.oninput = () => (mark.checked = !!text.value.trim() || mark.checked)
		mark.onchange = () => mark.checked && text.focus()
		label.append(mark, text)
		const last = all.at(-1)!
		;(last.closest('label') ?? last).after(label)
	}
}

export function readForm(form: HTMLElement) {
	const data: Record<string, string | number | string[]> = {}
	const controls = [...form.querySelectorAll<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>('input, select, textarea')]
	const value = (i: HTMLInputElement) => ('other' in i.dataset ? (i.nextElementSibling as HTMLInputElement).value.trim() : i.value)
	for (const [name, all] of Map.groupBy(controls.filter(c => c.name && !c.disabled), c => c.name)) {
		const first = all[0]
		if (first instanceof HTMLSelectElement) {
			const picked = [...first.selectedOptions].map(o => o.value)
			if (first.multiple) data[name] = picked
			else if (picked.length) data[name] = picked[0]
		} else if (first.type === 'checkbox' || first.type === 'radio') {
			const picked = (all as HTMLInputElement[]).filter(i => i.checked).map(value).filter(Boolean)
			if (first.type === 'checkbox' && all.length > 1) data[name] = picked
			else if (picked.length) data[name] = picked[0]
		} else data[name] = /^(number|range)$/.test(first.type) && first.value.trim() ? Number(first.value) : first.value
	}
	return data
}

function Deck(p: { v: View; ask: any; deck: Element; intro: string }) {
	const cards = [...p.deck.querySelectorAll('card')].map(c => ({ name: c.getAttribute('name') ?? '', html: c.innerHTML }))
	const [yes, no] = [p.deck.getAttribute('yes') || 'Yes', p.deck.getAttribute('no') || 'No']
	const [verdicts, setVerdicts] = createSignal<(boolean | undefined)[]>([])
	const [drag, setDrag] = createSignal(0)
	let from: number | undefined
	const at = () => verdicts().length
	const give = (v?: boolean) => {
		setDrag(0)
		const all = [...verdicts(), v]
		if (all.length < cards.length) return setVerdicts(all)
		answer(p.v.id, p.ask, { data: Object.fromEntries(cards.map((c, i) => [c.name, all[i]]).filter(([, x]) => x !== undefined)) })
	}
	const keys = (e: KeyboardEvent) => {
		if (e.key === 'ArrowRight') give(true)
		else if (e.key === 'ArrowLeft') give(false)
		else if (e.key === 'ArrowDown') give()
		else if (e.key === 'ArrowUp' && at()) setVerdicts(verdicts().slice(0, -1))
		else return
		e.preventDefault()
	}
	let root!: HTMLDivElement
	onMount(() => !typing() && root.focus({ preventScroll: true }))
	return (
		<div ref={root} class="deck" tabindex="-1" onKeyDown={keys}>
			<div ref={el => fill(el, p.intro, p.v.cwd)} />
			<Show when={cards[at()]} keyed>
				{card => (
					<div
						class="card"
						style={{ transform: `translateX(${drag()}px) rotate(${drag() / 40}deg)` }}
						data-verdict={Math.abs(drag()) > 70 ? (drag() > 0 ? 'yes' : 'no') : undefined}
						onPointerDown={e => ((from = e.clientX), e.currentTarget.setPointerCapture(e.pointerId))}
						onPointerMove={e => from !== undefined && setDrag(e.clientX - from)}
						onPointerUp={() => ((from = undefined), Math.abs(drag()) > 70 ? give(drag() > 0) : setDrag(0))}
						onPointerCancel={() => ((from = undefined), setDrag(0))}
						ref={el => fill(el, card.html, p.v.cwd)}
					/>
				)}
			</Show>
			<div class="deck-actions">
				<button type="button" class="option" onClick={() => give(false)}>{no}</button>
				<button type="button" class="link" onClick={() => give()}>Skip</button>
				<Show when={at()}>
					<button type="button" class="link" onClick={() => setVerdicts(verdicts().slice(0, -1))}>Undo</button>
				</Show>
				<button type="button" class="option primary" onClick={() => give(true)}>{yes}</button>
			</div>
			<div class="pips" aria-label={`Card ${at() + 1} of ${cards.length}`}>
				<For each={cards}>{(_, i) => <i classList={{ done: i() < at(), now: i() === at() }} />}</For>
			</div>
		</div>
	)
}

export function HtmlForm(p: { v: View; ask: any }) {
	// Cards are not real HTML elements, so they are taken out before cleaning would drop them.
	const raw = new DOMParser().parseFromString(p.ask.html, 'text/html')
	const deck = raw.querySelector('booldeck')
	deck?.remove()
	const inner = (raw.querySelector('form') ?? raw.body).innerHTML
	let host!: HTMLDivElement
	onMount(() => {
		if (!host) return
		fill(host, inner, p.v.cwd)
		addOther(host)
		if (!typing()) host.querySelector<HTMLElement>('input:checked, input:not([type=hidden]), select, textarea')?.focus({ preventScroll: true })
	})
	return (
		<Show when={!deck} fallback={<Deck v={p.v} ask={p.ask} deck={deck!} intro={inner} />}>
			<form class="html-form" noValidate onSubmit={e => (e.preventDefault(), answer(p.v.id, p.ask, { data: readForm(host) }))}>
				<h3>
					<Icon name="message-circle-question-mark" />
					omp has a question
				</h3>
				<div ref={host} />
				<div class="options inline">
					<button class="option primary">Send answer</button>
				</div>
			</form>
		</Show>
	)
}
