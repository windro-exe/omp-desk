import assert from 'node:assert/strict'
import { test } from 'node:test'
import { mark, marks, settle, shift, strip } from '../src/marks.ts'

test('pictures keep to their marks', () => {
	assert.deepEqual(settle(`hi ${mark(2)} and [Image #1], ${mark(2)} not [Image #9]`, ['a', 'b', 'c']), ['hi [Image #1] and [Image #2], [Image #1] not [Image #9]', ['c', 'a']])
	assert.equal(strip('é [Image #1] or [Image #2] [Image #x]', 1), 'é [Image #1] or [Image #x]')
	assert.equal(shift('[Image #1][Image #2]', 2), mark(2) + mark(3))
	assert.deepEqual(marks('[Image #0] [Image #] a[Image #2]'), [{ from: 22, to: 32, n: 1 }])
})
