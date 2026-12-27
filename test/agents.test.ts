import assert from 'node:assert/strict'
import { test } from 'node:test'
import { denied, put } from '../src-tauri/src/agents.ts'

test('a forbidden command is found in every part of a line', () => {
	for (const c of ['git push', 'cd a && git push -f', 'echo $(git push)', 'echo `git  push`', 'ls\ngit push', '(git push)']) assert.equal(denied(c, ['git push*']), 'git push*', c)
	for (const c of ['git pull', 'echo git push']) assert.equal(denied(c, ['git push*']), undefined, c)
})
test('an agent takes the place of the role and keeps the rest', () => {
	const agent = { name: 'a', description: '', deny: [], text: 'You plan.' }
	const { text, found } = put('You are omp.\n\n# Tool Inventory\nread', agent)
	assert.ok(found && text.startsWith('You plan.') && !text.includes('You are omp.') && text.endsWith('# Tool Inventory\nread'))
	assert.equal(put('Something else', agent).found, false)
})
