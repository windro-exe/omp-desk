// Finds what a piece of text names: a file or folder, an address on this computer, or a command.
export type Spot = { kind: 'path'; name: string; line?: number } | { kind: 'site'; url: string } | { kind: 'command'; command: string }

const SITE = /(?:https?:\/\/(?:localhost|127\.0\.0\.1|0\.0\.0\.0)(?::\d{2,5})?|\b(?:localhost|127\.0\.0\.1|0\.0\.0\.0):\d{2,5})(?:\/[^\s"'`<>)\]]*)?/i
const PROGRAM = /^(?:python3?|py|pip3?|uvx?|pytest|node|npm|npx|pnpm|yarn|bunx?|deno|tsx?|cargo|rustup|go|dotnet|java|mvn|gradle|git|gh|docker|kubectl|make|cmake|ruby|php|composer|omp|winget|scoop|choco|wsl|curl|\.{1,2}[\\/]\S+)\s+\S/
// Python's own way of naming a line, a name in quotes, a plain name. The last may carry a line number.
const NAMES = [/File "([^"\n]+)", line (\d+)/g, /["'`]([^"'`\n]*[\\/.][^"'`\n]*)["'`]/g, /(?:[A-Za-z]:(?=[\\/])|~(?=[\\/]))?[^\s"'`<>|*?()[\]{},;:=]+(?::\d+(?::\d+|-\d+)?|\(\d+(?:,\s*\d+)?\))?/g]

/** A name and, after a colon, in brackets or as GitHub writes it, a line. */
export function pathIn(text: string): Spot | undefined {
	const m = text.trim().match(/^["']?(.+?)["']?(?::(\d+)(?::\d+|-\d+)?|\((\d+)(?:,\s*\d+)?\)|#L(\d+)(?:-L?\d+)?)?[:.,]?$/)
	if (!m || m[1].length > 400 || /[\n<>|*?]|^\.+$|^\d+$|^\w[\w+.-]+:\/\/(?<!^file:\/\/)/.test(m[1])) return
	const line = +(m[2] ?? m[3] ?? m[4] ?? 0)
	return { kind: 'path', name: m[1], ...(line && { line }) }
}

/** What cannot be seen in it could do something else than it seems to. */
export const command = (text: string) => {
	const t = text.trim().replace(/^[$>] /, '')
	return t && !/[\p{Cc}\p{Cf}\u2028\u2029]/u.test(t) ? t : undefined
}

const site = (text: string): Spot => ({ kind: 'site', url: (/^http/i.test(text) ? text : `http://${text}`).replace('0.0.0.0', 'localhost').replace(/[.,;:]+$/, '') })

const WEB = /^(?:https?:\/\/[^\s"'`<>]+|(?:[a-z0-9-]+\.)+(?:com|org|net|io|dev|ai|app|co|gg|xyz|tech|edu|gov)(?::\d{2,5})?(?:[\/?#][^\s"'`<>]*)?)$/
/** The address of a website that was written as code. A bare one only with an ending that files and code seldom have; `com.example.app` is a program. */
export function webIn(text: string): string | undefined {
	const t = text.trim()
	if (!WEB.test(t) || /^(?:com|org|net|io|dev)\./.test(t) || t.match(SITE)?.[0] === t) return
	return t.startsWith('http') ? t : `https://${t}`
}

/** A whole piece of code in a sentence. */
export function spotIn(text: string): Spot | undefined {
	const t = text.trim()
	if (t.match(SITE)?.[0] === t) return site(t)
	const run = PROGRAM.test(t) && command(t)
	return run ? { kind: 'command', command: run } : pathIn(t)
}

/** The name under one place in a line of output, and where it stands. */
export function spotAt(line: string, at: number): { from: number; to: number; spot: Spot } | undefined {
	const s = line.match(SITE)
	if (s && s.index! <= at && at <= s.index! + s[0].length) return { from: s.index!, to: s.index! + s[0].length, spot: site(s[0]) }
	for (const [i, names] of NAMES.entries())
		for (const m of line.matchAll(names)) {
			if (m.index > at || at > m.index + m[0].length) continue
			const spot = i ? pathIn(m[1] ?? m[0]) : ({ kind: 'path', name: m[1], line: +m[2] } as const)
			// A bare word is a name only when it looks like a file.
			if (spot && (i < 2 || /[\\/.]/.test(m[0]))) return { from: m.index, to: m.index + m[0].length, spot }
		}
}
