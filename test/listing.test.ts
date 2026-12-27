import assert from 'node:assert/strict'
import { test } from 'node:test'
import { nextNumber } from '../src/listing.ts'

test('a new line goes on with the numbers', () => {
	const line = (text: string, at = text.length) => {
		const n = nextNumber(text, at)
		return n && text.slice(0, n.from) + n.put + text.slice(at)
	}
	assert.equal(line('1. one'), '1. one\n2. ')
	assert.equal(line('do:\n  9) nine'), 'do:\n  9) nine\n  10) ')
	assert.equal(line('1. one two', 6), '1. one\n2.  two')
	assert.equal(line('1. one\n2. '), '1. one\n')
	for (const t of ['one', '1.5 litres', '1.', '']) assert.equal(line(t), undefined)
})
