import DOMPurify from 'dompurify'
import hljs from 'highlight.js/lib/common'
import { marked, type Token } from 'marked'
import { createMemo, Index } from 'solid-js'
import { nested } from './convo'
import { command, spotIn, webIn } from './spot'
import { act, ask, isDesktop } from './store'
import { copyText } from './ui'

const escape = (s: string) => s.replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!)
export function highlight(code: string, lang?: string) {
	// Highlighting very long text blocks the screen for longer than colour is worth.
	if (code.length > 40_000) return escape(code)
	return lang && hljs.getLanguage(lang) ? hljs.highlight(code, { language: lang, ignoreIllegals: true }).value : escape(code)
}
const byExtension: Record<string, string> = { ts: 'typescript', tsx: 'typescript', js: 'javascript', jsx: 'javascript', mjs: 'javascript', py: 'python', rs: 'rust', md: 'markdown', yml: 'yaml', sh: 'bash', ps1: 'bash', html: 'xml', svg: 'xml', cs: 'csharp', h: 'cpp', toml: 'ini', rb: 'ruby', kt: 'kotlin' }
export const languageOf = (path = '') => {
	const ext = path.split(/[?#:]/)[0].split('.').pop()!.toLowerCase()
	return byExtension[ext] ?? ext
}

marked.use({
	gfm: true,
	walkTokens: t => {
		if (t.type === 'link') for (const c of t.tokens ?? []) if (c.type === 'codespan') Object.assign(c, { linked: true })
	},
	renderer: {
		code({ text, lang }) {
			const name = lang?.split(/\s/)[0] ?? ''
			// More than one line is for you to go through: a terminal would run them all at once.
			const runs = isDesktop && /^(ba|z|fi)?sh$|^(shell|console|terminal|cmd|bat|powershell|pwsh|ps1?)$/i.test(name) && command(text)
			return `<figure class="code"><figcaption><span>${escape(name || 'text')}</span>${runs ? '<button type="button" data-run>Run in terminal</button>' : ''}<button type="button" data-copy>Copy</button></figcaption><pre><code>${highlight(text, name)}</code></pre></figure>`
		},
		// Reachable from the keyboard when it names something.
		codespan(t) {
			const { text } = t, web = 'linked' in t ? undefined : webIn(text)
			if (web) return `<a href="${escape(web)}"><code>${escape(text)}</code></a>`
			const spot = spotIn(text)
			return `<code${spot && (spot.kind !== 'path' || /[\\/]|\.\w{1,5}$/.test(spot.name)) ? ' tabindex="0"' : ''}>${escape(text)}</code>`
		},
		// A cell that is nothing but a result gets its tick from the style sheet, so copied text stays as it was.
		tablecell({ text, tokens, header, align }) {
			const said = text.replace(/[*_\ufe0f]/g, '').trim(), sign = /^[✓✔✅✗✘❌]$/u.test(said)
			const good = /^(pass(ed)?|[✓✔✅])$/iu.test(said) ? true : /^(fail(ed)?|[✗✘❌])$/iu.test(said) ? false : undefined
			const cls = header || good === undefined ? '' : ` class="${good ? 'good' : 'bad'}${sign ? ' sign' : ''}"`
			const tag = header ? 'th' : 'td'
			return `<${tag}${cls}${align ? ` align="${align}"` : ''}>${sign && cls ? `<span>${said}</span>` : this.parser.parseInline(tokens)}</${tag}>\n`
		},
		// Replies are untrusted text: raw HTML is shown, not run.
		html: ({ text }) => escape(text),
		// Loading a remote image would let injected text send data out through its address.
		image: ({ href, text }) => `<a href="${escape(href)}">${escape(text || href)}</a>`,
	},
})

const render = (raw: string) => DOMPurify.sanitize(marked.parse(raw, { async: false }), { ADD_ATTR: ['data-copy', 'data-run'], FORBID_TAGS: ['style', 'form'] })

export async function followLink(e: MouseEvent) {
	const el = e.target as HTMLElement
	const button = el.closest<HTMLElement>('[data-copy]')
	if (button) {
		await copyText(button.closest('figure')!.querySelector('code')!.textContent!)
		button.textContent = 'Copied'
		setTimeout(() => (button.textContent = 'Copy'), 1200)
		return
	}
	const a = el.closest('a')
	if (!a) return
	e.preventDefault()
	const url = a.getAttribute('href') ?? ''
	if (!/^https?:/.test(url)) return
	isDesktop ? act(ask('browse', { url })) : window.open(url, '_blank', 'noopener')
}

/** Whether the last paragraph asks you something. */
export function asks(text: string) {
	const last = marked.lexer(text).findLast((t: Token) => t.type !== 'space')
	return last?.type === 'paragraph' && /\?[*_\s]*$/.test(last.raw)
}

/** Splits into top-level blocks so a streaming reply only redraws the block being written. */
export function Markdown(p: { text: string; class?: string }) {
	const blocks = createMemo(() => marked.lexer(nested(p.text)).filter((t: Token) => t.type !== 'space').map((t: Token) => t.raw))
	return (
		<div class={`md ${p.class ?? ''}`} onClick={followLink}>
			<Index each={blocks()}>{raw => <div class="md-block" innerHTML={render(raw())} />}</Index>
		</div>
	)
}
