// Files of the computer, saved on this device: into Downloads by the phone app, as a normal download in a browser.
import { createSignal } from 'solid-js'
import { ask, nameOf, toast } from './store'
import { isApp } from './update'

/** What the phone app does for this page. An answer that starts with "!" says what went wrong. */
type Shelf = { open(name: string): string; write(of: number, piece: string): string; close(of: number, whole: boolean): string; show(of: number): string }
type Part = { base64: string; size: number; at: number }

const told = (s: string) => {
	if (s.startsWith('!')) throw new Error(s.slice(1))
	return s
}
const megabytes = (n: number) => (n / 1e6).toFixed(n < 1e7 ? 1 : 0)

/** A picture of the conversation, given as a data address. */
export async function saveImage(src: string) {
	const [, kind, data] = /^data:image\/([a-z]+)[^,]*,(.+)$/s.exec(src) ?? []
	if (!data) throw new Error('This image could not be read')
	const name = `omp image ${new Date().toLocaleString('sv').replace(/:/g, '.')}.${kind}`
	const shelf = (globalThis as { ompShelf?: Shelf }).ompShelf
	if (!shelf) return Object.assign(document.createElement('a'), { href: src, download: name }).click()
	const of = +told(shelf.open(name))
	let whole = false
	try {
		// Whole groups of four letters: each piece is read by itself.
		for (let i = 0; i < data.length; i += 400_000) told(shelf.write(of, data.slice(i, i + 400_000)))
		whole = true
	} finally {
		const end = shelf.close(of, whole)
		if (whole) told(end)
	}
	toast(`${name} is in Downloads. Tap to open it.`, 'info', { run: () => told(shelf.show(of)) })
}

export async function download(path: string) {
	const name = nameOf(path)
	const shelf = (globalThis as { ompShelf?: Shelf }).ompShelf
	if (isApp && !shelf) throw new Error('For this the phone app has to be installed anew once: Settings, Updates.')
	const [done, setDone] = createSignal(0)
	let part = await ask<Part>('part', { path, from: 0 })
	const { size, at } = part
	let stopped = false
	const away = size > 1e6 && toast(() => `${name}: ${megabytes(done())} of ${megabytes(size)} MB. Tap to stop.`, 'info', { stays: true, run: () => (stopped = true) })
	const pieces: Uint8Array<ArrayBuffer>[] = []
	const of = shelf ? +told(shelf.open(name)) : 0
	try {
		for (;;) {
			if (shelf) told(shelf.write(of, part.base64))
			else pieces.push(Uint8Array.from(atob(part.base64), c => c.charCodeAt(0)))
			setDone(n => n + (part.base64.length / 4) * 3 - (part.base64.match(/=+$/)?.[0].length ?? 0))
			if (done() >= size || stopped) break
			part = await ask<Part>('part', { path, from: done() })
			if (part.size !== size || part.at !== at || !part.base64) throw new Error(`${name} changed on the computer while it came. Try again.`)
		}
		if (shelf) told(shelf.close(of, !stopped))
	} catch (e) {
		shelf?.close(of, false)
		throw e
	} finally {
		if (away) away()
	}
	if (stopped) return
	if (shelf) return void toast(`${name} is in Downloads. Tap to open it.`, 'info', { run: () => told(shelf.show(of)) })
	const a = Object.assign(document.createElement('a'), { href: URL.createObjectURL(new Blob(pieces)), download: name })
	a.click()
	setTimeout(() => URL.revokeObjectURL(a.href), 60_000)
}
