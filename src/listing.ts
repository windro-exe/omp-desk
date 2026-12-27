/** What a new line at `at` puts in when it follows a numbered one: the next number, or the end of the list after an empty one. */
export function nextNumber(text: string, at: number): { from: number; put: string } | undefined {
	const from = text.lastIndexOf('\n', at - 1) + 1
	const m = /^(\s*)(\d{1,6})([.)]) +(.*)$/.exec(text.slice(from, at))
	if (!m) return
	return m[4].trim() ? { from: at, put: `\n${m[1]}${+m[2] + 1}${m[3]} ` } : { from, put: '' }
}

/** For a message box: goes on with a numbered list at every new line, in a way that undo takes back. */
export function numbering(e: InputEvent & { currentTarget: HTMLTextAreaElement }) {
	const area = e.currentTarget
	const next = e.inputType === 'insertLineBreak' && area.selectionStart === area.selectionEnd && nextNumber(area.value, area.selectionStart)
	if (!next) return
	e.preventDefault()
	area.setSelectionRange(next.from, area.selectionStart)
	document.execCommand(next.put ? 'insertText' : 'delete', false, next.put)
}
