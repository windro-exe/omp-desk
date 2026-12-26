// The Android app's own connection, which tells about sessions while this page is away (Watch.java).
import { createSignal } from 'solid-js'

type Bridge = { state(): string; to(json: string): void; turn(on: boolean): void; awake(): void; shows(tab: string): void; opens(): string }
/** Missing in a browser, and in an app older than this page. */
export const watcher = (globalThis as { ompWatch?: Bridge }).ompWatch

const read = (): { on: boolean; awake: boolean } => (watcher ? JSON.parse(watcher.state()) : { on: false, awake: false })
export const [watching, setWatching] = createSignal(read())
const heard = new Set<() => void>()
/** Runs whenever the app has news: a pressed notification, an answer of Android, or that it is in front again. */
export const onWatch = (f: () => void) => void heard.add(f)
globalThis.addEventListener?.('omp-watch', () => (setWatching(read()), heard.forEach(f => f())))
