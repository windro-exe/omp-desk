// On a phone, a pull to the right in a conversation or on the start screen brings the session list along with the finger; a pull to the left takes it away.
import { onCleanup, onMount } from 'solid-js'
import { lands } from './Margin'
import { animate } from './motion'
import { margin, setSheet, sheet } from './panel'
import { wide } from './store'

/** What scrolls sideways or is dragged by itself keeps its own swipe. */
export function sideways(el: Element | null, end: Element) {
	for (; el && el !== end; el = el.parentElement) if (el.matches('[role=slider], textarea, input') || (el.scrollWidth > el.clientWidth + 1 && /auto|scroll/.test(getComputedStyle(el).overflowX))) return true
	return false
}

export function sheetPull() {
	let from: { x: number; y: number; id: number; on: boolean; k: number; t: number; was: number } | undefined
	let k = 0
	let speed = 0
	const parts = () => [document.querySelector<HTMLElement>('.sheet'), document.querySelector<HTMLElement>('body > .scrim, #root > .scrim')] as const
	const draw = () => {
		const [el, dark] = parts()
		el?.getAnimations().forEach(a => a.cancel())
		if (el) el.style.transform = `translateX(${(k - 1) * 100}%)`
		if (dark) Object.assign(dark.style, { animation: 'none', opacity: `${k}` })
	}
	const down = (e: PointerEvent) => {
		const el = e.target as Element
		if (wide() || !e.isPrimary || e.pointerType === 'mouse' || document.querySelector('dialog[open]')) return
		const field = el.closest(sheet() ? '.sheet, .scrim' : '.chats, .home')
		if (!field || margin() || sideways(el, field)) return
		k = +sheet()
		from = { x: e.clientX, y: e.clientY, id: e.pointerId, on: false, k, t: e.timeStamp, was: k }
	}
	const move = (e: PointerEvent) => {
		if (from?.id !== e.pointerId) return
		const [dx, dy] = [e.clientX - from.x, e.clientY - from.y]
		if (!from.on) {
			if (Math.max(Math.abs(dx), Math.abs(dy)) < 10) return
			if (Math.abs(dy) > Math.abs(dx) || dx > 0 === !!from.k || getSelection()?.type === 'Range' || document.querySelector('.menu')) return void (from = undefined)
			Object.assign(from, { on: true, x: from.x + Math.sign(dx) * 10 })
			setSheet(true)
		}
		k = Math.max(0, Math.min(1, from.k + (e.clientX - from.x) / (parts()[0]?.offsetWidth || 330)))
		const dt = (e.timeStamp - from.t) / 1000
		if (dt > 0.012) ((speed = (k - from.was) / dt), Object.assign(from, { t: e.timeStamp, was: k }))
		draw()
	}
	const up = (e: PointerEvent) => {
		if (from?.id !== e.pointerId) return
		const f = from
		from = undefined
		if (!f.on) return
		if (e.timeStamp - f.t > 90) speed = 0
		const open = e.type === 'pointerup' ? lands(k, speed) : f.k === 1
		const [el, dark] = parts()
		if (!el) return
		const at = (k: number) => ({ transform: `translateX(${(k - 1) * 100}%)` })
		if (dark) (animate(dark, [{ opacity: k }, { opacity: +open }], 320, 'firm'), (dark.style.opacity = `${+open}`))
		const a = animate(el, [at(k), at(+open)], 320, 'firm')
		el.style.transform = open ? '' : at(0).transform
		// It is out of sight already, so its own way out is skipped.
		if (!open) a.onfinish = () => (setSheet(false), el.getAnimations().forEach(a => a.finish()))
	}
	onMount(() => {
		const all = { pointerdown: down, pointermove: move, pointerup: up, pointercancel: up } as Record<string, (e: PointerEvent) => void>
		for (const t in all) document.addEventListener(t, all[t] as EventListener)
		onCleanup(() => { for (const t in all) document.removeEventListener(t, all[t] as EventListener) })
	})
}
