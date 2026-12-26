// On the phone: whether the app tells about sessions while it is closed.
import { Show } from 'solid-js'
import { here } from '../store'
import { Switch } from '../ui'
import { watcher, watching } from '../watch'

export function Watch() {
	return (
		<Show when={watcher}>
			<h3>On this phone</h3>
			<div class="sx-rows">
				<div class="sx-row"><div class="sx-line">
					<span class="sx-name"><b>Notify while the app is closed</b><small>{here()?.me ? 'omp stays connected to your computer and shows a small “Connected” entry. It keeps quiet while you use omp on the computer.' : 'Update omp desk on your computer first.'}</small></span>
					<div class="sx-control"><Switch label="Notify while the app is closed" on={watching().on} onChange={on => here()?.me && watcher!.turn(on)} /></div>
				</div></div>
				<Show when={watching().on && !watching().awake}>
					<div class="sx-row"><div class="sx-line">
						<span class="sx-name"><b>Keep the connection while the phone sleeps</b><small>Without this, Android holds messages back until you pick the phone up.</small></span>
						<div class="sx-control"><button type="button" class="button small" onClick={() => watcher!.awake()}>Allow</button></div>
					</div></div>
				</Show>
			</div>
			<h3>What to tell</h3>
		</Show>
	)
}
