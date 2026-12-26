// One setting on one line, and the search.
import { createMemo, createSignal, For, Show } from 'solid-js'
import { Icon, IconButton, Long } from '../ui'
import { brief, CATS, common, find, mine, options, rest, val, type Cat, type Entry } from './catalogue'

/** The setting you point at: the sample shows what it touches. */
export const [hot, setHot] = createSignal('')

export function Row(p: { e: Entry; where?: boolean }) {
	const hint = () => !brief(p.e.id) && options(p.e.id).find(o => o[0] === val(p.e.id))?.[2]?.replaceAll('`', '')
	return (
		<div class="sx-row" data-id={p.e.id} title={/^(app|key)\./.test(p.e.id) ? undefined : p.e.id} onPointerEnter={() => setHot(p.e.id)} onPointerLeave={() => setHot('')} onFocusIn={() => setHot(p.e.id)} onFocusOut={() => setHot('')}>
			<div class="sx-line">
				<span class="sx-name">
					<b>{p.e.name.replace(/\S+$/, '')}<span class="keep">{p.e.name.match(/\S+$/)?.[0]}<Show when={p.e.mine()}><IconButton icon="undo-2" size={13} label={`Undo your change to ${p.e.name}`} class="sx-undo" onClick={() => p.e.reset()} /></Show></span></b>
					<Show when={p.where} fallback={<small><Long text={hint() || p.e.text} /></small>}><small>{CATS.find(c => c.id === p.e.cat)?.name}<Long text={p.e.text && `. ${p.e.text}`} /></small></Show>
				</span>
				<div class="sx-control">{p.e.view()}</div>
			</div>
			{p.e.below?.()}
		</div>
	)
}
/** The ones most people want lie open; the rest waits under its own name. */
export function Rows(p: { c: Cat; title?: string }) {
	return (
		<>
			<Show when={p.title}><h3>{p.title}</h3></Show>
			<div class="sx-rows"><For each={common(p.c)}>{e => <Row e={e} />}</For></div>
			<Show when={rest(p.c).length}>
				<div class="sx-more">
					<Show when={common(p.c).length}><h3>More</h3></Show>
					<For each={rest(p.c)}>{([name, list]) => <Group name={name} list={list} />}</For>
				</div>
			</Show>
		</>
	)
}
function Group(p: { name: string; list: Entry[] }) {
	const [open, setOpen] = createSignal(false)
	return (
		<section classList={{ open: open() }}>
			<button type="button" aria-expanded={open()} onClick={() => setOpen(!open())}><b>{p.name}</b><small>{p.list.length}</small><Icon name="chevron-down" size={15} /></button>
			<Show when={open()}><div class="sx-rows"><For each={p.list}>{e => <Row e={e} />}</For></div></Show>
		</section>
	)
}

export const [query, setQuery] = createSignal('')
/** Search and “changed by you”: the two ways past the categories. */
export const [onlyMine, setOnlyMine] = createSignal(false)
export const Search = () => (
	<label class="sx-search"><Icon name="search" size={16} /><input type="search" placeholder="Search settings" aria-label="Search settings" value={query()} onInput={e => (setQuery(e.currentTarget.value), setOnlyMine(false))} onKeyDown={e => e.key === 'Escape' && query() && (e.stopPropagation(), e.preventDefault(), setQuery(''))} /><Show when={query()}><IconButton icon="x" size={14} label="Clear search" onClick={() => setQuery('')} /></Show></label>
)
export const MineButton = () => (
	<button type="button" class="sx-mine" aria-pressed={onlyMine()} onClick={() => (setQuery(''), setOnlyMine(!onlyMine()))}><i />Changed by you<small>{mine().length}</small></button>
)
export function Results() {
	// The list stays as it was when you opened it, so a row does not vanish while you undo it.
	const kept = createMemo(() => (onlyMine() ? mine() : []), undefined, { equals: (a, b) => a.length > 0 && b.length > 0 })
	const list = createMemo(() => (onlyMine() ? kept() : find(query())))
	return (
		<div class="sx-results">
			<p>{onlyMine() ? (list().length ? 'Everything here differs from how omp came. Undo puts one back.' : 'You have not changed anything yet.') : list().length ? `${list().length} found` : `Nothing matches “${query()}”.`}</p>
			<div class="sx-rows"><For each={list().slice(0, 40)}>{e => <Row e={e} where />}</For></div>
		</div>
	)
}
