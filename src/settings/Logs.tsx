// What happened on the computer, newest first, and a report to hand on.
import { createResource, For, Show } from 'solid-js'
import { clock } from '../Beside'
import { act, ask, toast } from '../store'
import { copyText } from '../ui'

type Log = { about: string; path: string; lines: [at: string, level: string, text: string][] }

export function Logs() {
	const [log, { refetch }] = createResource(() => ask<Log>('log'))
	const copy = () => act(copyText(`${log()!.about}\n\n${log()!.lines.map(l => l.join(' ')).join('\n')}\n`).then(() => toast('Copied. Look through it before you post it anywhere.', 'info')))
	return (
		<Show when={!log.error} fallback={<p class="empty">{log.error.message}</p>}>
			<Show when={log.latest} fallback={<p class="empty">Reading the log…</p>}>{l => (
				<div class="logs">
					<code>{l().about}</code>
					<div><button type="button" class="button primary" onClick={copy}>Copy report</button><button type="button" class="button" disabled={log.loading} onClick={() => refetch()}>Look again</button></div>
					<small>It names folders, versions and errors. Your messages, the contents of files, and keys are never in it.</small>
					<ol><For each={l().lines.toReversed()} fallback={<li>Nothing written down yet.</li>}>{([at, level, text]) => <li data-level={level}><time>{clock(Date.parse(at))}</time><span>{text}</span></li>}</For></ol>
				</div>
			)}</Show>
		</Show>
	)
}
