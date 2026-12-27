// The text of a message holds omp's own mark for each of its pictures: `[Image #1]`.

const MARK = /\[Image[ \u00a0]#([1-9]\d*)\]/g
/** In a box the space does not break, so a mark stays in one line. */
export const mark = (n: number) => `[Image\u00a0#${n + 1}]`
/** Where the marks are, and which picture each stands for, counted from 0. */
export const marks = (text: string) => [...text.matchAll(MARK)].map(m => ({ from: m.index, to: m.index + m[0].length, n: +m[1] - 1 }))
/** Without the marks that no picture belongs to, when there are `n` of them. */
export const strip = (text: string, n = 0) => text.replace(/\[Image[ \u00a0]#([1-9]\d*)\]( ?)/g, (all, i) => (i <= n ? all : ''))
/** The same text when `by` pictures stand before its own. */
export const shift = (text: string, by: number) => text.replace(MARK, (_, i) => mark(+i - 1 + by))
/** What is sent: the pictures that are still in the text, numbered as they come. */
export function settle<T>(text: string, all: T[]): [string, T[]] {
	const kept: number[] = []
	const said = text.replace(MARK, (was, i) => {
		if (i > all.length) return was
		if (!kept.includes(i - 1)) kept.push(i - 1)
		return `[Image #${kept.indexOf(i - 1) + 1}]`
	})
	return [said, kept.map(i => all[i])]
}
