import assert from 'node:assert/strict'
import { test } from 'node:test'
import { press, vim } from '../src/vim.ts'

const run = (keys: string, text: string, at = 0, v = vim(true)) => {
	for (const k of keys) {
		const r = v.on ? press(v, k, text, at)! : { text: text.slice(0, at) + k + text.slice(at), at: at + 1 }
		;({ text, at } = r)
	}
	return `${text.slice(0, at)}|${text.slice(at)}`
}
test('motions', () => {
	assert.equal(run('w', 'fix the test'), 'fix |the test')
	assert.equal(run('2w', 'fix the test'), 'fix the |test')
	assert.equal(run('e', 'fix the'), 'fi|x the')
	assert.equal(run('b', 'fix the', 7), 'fix |the')
	assert.equal(run('j', 'abc\nde', 2), 'abc\nde|')
	assert.equal(run('k', 'ab\ncdef', 7), 'ab|\ncdef')
	assert.equal(run('gg', 'ab\ncd', 4), '|ab\ncd')
	assert.equal(run('G', 'ab\ncd'), 'ab\n|cd')
})
test('operators', () => {
	assert.equal(run('dw', 'fix the test'), '|the test')
	assert.equal(run('cwmend', 'fix the'), 'mend| the')
	assert.equal(run('de', 'fix the'), '| the')
	assert.equal(run('d2w', 'a b c'), '|c')
	assert.equal(run('dd', 'a\nb\nc', 2), 'a\n|c')
	assert.equal(run('dd', 'a\nb', 2), '|a')
	assert.equal(run('2dd', 'a\nb\nc'), '|c')
	assert.equal(run('D', 'fix the', 3), 'fix|')
	assert.equal(run('ccnew', 'a\nold', 2), 'a\nnew|')
})
test('put, undo, insert', () => {
	assert.equal(run('yyp', 'a\nb'), 'a\n|a\nb')
	assert.equal(run('yyp', 'a\nb', 2), 'a\nb\n|b')
	assert.equal(run('ddu', 'a\nb'), '|a\nb')
	assert.equal(run('ohi', 'a\nb'), 'a\nhi|\nb')
	assert.equal(run('Ohi', 'a\nb', 2), 'a\nhi|\nb')
	assert.equal(run('Ahi', 'a\nb'), 'ahi|\nb')
	assert.equal(run('rz', 'abc', 1), 'a|zc')
	assert.equal(run('xp', 'ab'), 'b|a')
})
test('keys Vim does not use are left to the box', () => {
	assert.equal(press(vim(true), 'Enter', 'a', 0), undefined)
	assert.equal(run('q', 'a'), '|a')
})
