// The settings: categories, the settings of one, and a live sample beside them that shows what each one does.
import { Lettering } from './line'
import { createEffect, createSignal, For, Match, on, onCleanup, Show, Switch } from 'solid-js'
import { place, setPlace } from './panel'
import { CATS, shelves, type Cat } from './settings/catalogue'
import { Instructions } from './settings/Instructions'
import { Logs } from './settings/Logs'
import { Providers } from './settings/Providers'
import { Updates } from './Updates'
import { Watch } from './settings/Watch'
import { DotIcon } from './dots'
import { MineButton, onlyMine, query, Results, Rows, Search, setOnlyMine, setQuery } from './settings/rows'
import { About, Sample } from './settings/sample'
import { state, wide } from './store'
import { Icon } from './ui'

export function Settings() {
	const [page, setPage] = createSignal<HTMLElement>()
	const at = () => place().split('/')[0] || (wide() ? 'general' : '')
	const inside = () => place().includes('/')
	const cat = () => CATS.find(c => c.id === at())
	const busy = () => !!query() || onlyMine()
	const go = (id: string) => (setPlace(id), setQuery(''), setOnlyMine(false))
	createEffect(on(place, () => page()?.scrollTo(0, 0)))
	onCleanup(() => (setQuery(''), setOnlyMine(false)))
	const Nav = () => (
		<nav aria-label="Categories">
			<For each={shelves}>{([name, list]) => <section><h2>{name}</h2><For each={list}>{c => (
				<button type="button" aria-current={!busy() && at() === c.id ? 'page' : undefined} onClick={() => go(c.id)}><Icon name={c.icon} size={17} /><span>{c.name}<Show when={!wide()}><small>{(state.settings || c.id === 'updates' ? c.now?.() : '') || c.text}</small></Show></span><Show when={!wide()}><Icon name="chevron-right" size={15} /></Show></button>
			)}</For></section>}</For>
		</nav>
	)
	const Body = (p: { c: Cat }) => (
		<div class="sx-body">
			<header>
				<Show when={!wide() || inside()}><button type="button" class="sx-back" onClick={() => go(inside() ? at() : '')}><Icon name="chevron-right" size={18} />{inside() ? p.c.name : 'Settings'}</button></Show>
				<Show when={!inside() && p.c.id !== 'updates'}><div class="sx-title"><DotIcon name={p.c.icon} size={60} /><div><h1>{p.c.name}</h1><p>{p.c.text}</p></div></div></Show>
			</header>
			<div class="sx-main"><Show when={p.c.id === 'alerts' && !inside()}><Watch /></Show><Switch fallback={<Rows c={p.c} />}><Match when={p.c.id === 'providers'}><Providers /></Match><Match when={p.c.id === 'updates'}><Updates /></Match><Match when={p.c.id === 'instructions'}><Instructions /></Match><Match when={p.c.id === 'logs'}><Logs /></Match></Switch></div>
			<Show when={!['updates', 'instructions', 'logs'].includes(p.c.id)}><aside classList={{ inside: inside() }}><Sample id={p.c.id} /><Show when={wide()}><About /></Show></aside></Show>
		</div>
	)
	return (
		<section ref={setPage} class="page sx" aria-label="Settings">
			<div class="sx-frame">
				<Show when={wide() || !cat()}><div class="sx-nav"><Show when={!wide()}><Lettering as="h1" text="settings" size={36} draw /></Show><Search /><MineButton /><Show when={wide() || !busy()}><Nav /></Show></div></Show>
				<Show when={state.settings || (['updates', 'logs'].includes(at()) && !busy())} fallback={<p class="empty">Reading omp's settings…</p>}>
					<Show when={busy()} fallback={<Show when={cat()} keyed>{c => <Body c={c} />}</Show>}>
						<div class="sx-body"><header><Show when={wide()}><h1>{onlyMine() ? 'Changed by you' : 'Search'}</h1></Show></header><div class="sx-main"><Results /></div><Show when={wide()}><aside><About /></aside></Show></div>
					</Show>
				</Show>
			</div>
		</section>
	)
}
