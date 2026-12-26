// What your plans have left, as omp reports it.
import { createEffect, createSignal, onCleanup } from 'solid-js'
import { ask, state } from './store'

export const spent = (l: any): number => l.amount?.usedFraction ?? l.amount?.used / l.amount?.limit
const DAY = 864e5
/** `5h`, `7d`: what fits beside a bar. */
export const span = (l: any): string => {
	const ms = l.window?.durationMs
	return ms ? (ms < DAY ? `${Math.round(ms / 36e5)}h` : `${Math.round(ms / DAY)}d`) : (l.scope?.windowId ?? l.label)
}
/**
 * The limits that count for this model: its own ones before the shared ones, as omp's status line picks them.
 * shortcut: omp does not say which of several accounts it is using, so this takes the one with the most room, until its state names the account.
 */
export function planFor(reports: any[], provider?: string, model?: string): { report: any; limits: any[] } | undefined {
	const plans = reports.filter(r => r.provider === provider).map(report => {
		const all = report.limits.filter((l: any) => Number.isFinite(spent(l)))
		const mine = all.filter((l: any) => l.scope?.modelId && l.scope.modelId.toLowerCase() === model?.toLowerCase())
		const shared = all.filter((l: any) => !l.scope?.modelId)
		const plain = shared.filter((l: any) => !l.scope?.tier)
		return { report, limits: mine.length ? mine : plain.length ? plain : shared }
	}).filter(p => p.limits.length)
	const worst = (p: { limits: any[] }) => Math.max(...p.limits.map(spent))
	return plans.sort((a, b) => worst(a) - worst(b))[0]
}

export const [reports, setReports] = createSignal<any[]>([])
let last = 0
export const lookUp = async () => {
	last = Date.now()
	const all = await ask('usage')
	setReports(all.reports)
	return all
}
const every = () => ({ '30s': 3e4, '1m': 6e4, '5m': 3e5, off: 0 })[state.settings?.['usage.refreshInterval']?.value as string] ?? 3e5
export const polling = () => every() > 0
/** Looks the limits up as often as omp's own setting says, while a bar shows them and the window is in sight. */
export const keepUp = () => createEffect(() => {
	const ms = every()
	if (!ms || state.link !== 'open') return
	const look = () => document.hidden || Date.now() - last < ms || lookUp().catch(() => {}) // the bar keeps its last numbers
	look()
	const timer = setInterval(look, Math.min(ms, 3e4))
	onCleanup(() => clearInterval(timer))
})
