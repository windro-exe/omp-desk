// The map's land: what is made again after a change must be the same as making all of it.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { survey, type Peak } from '../src/atlas.ts'

test('land made again around a change equals land made from the start', t => {
	const now = Date.now()
	t.mock.timers.enable({ apis: ['Date'], now }) // how fresh a session is shapes the land, so a slow run would change it
	const peaks = () => Array.from({ length: 24 }, (_, i): Peak => ({ id: `s${i}`, project: `p${i % 4}`, topic: i % 3 ? '' : 'FIX', size: (i % 5) / 5, title: 't', at: now - i * 864e5, mood: 'idle', does: '', go() {} }))
	const [a, b] = [peaks(), peaks()]
	const [land, fresh] = [survey(a, false), survey(b, false)]
	land.bake()
	for (const l of [a, b]) Object.assign(l[3], { mood: 'busy' }) && Object.assign(l[9], { mood: 'ask' })
	land.bake()
	fresh.bake()
	const same = (a: Float32Array, b: Float32Array) => assert.ok(a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) < 1e-4))
	same(land.relief, fresh.relief)
	// What the background worker sends over is the same land.
	const sent = survey(b, false, structuredClone(fresh.made()))
	assert.deepEqual(sent.places.map(p => [p.x, p.y]), fresh.places.map(p => [p.x, p.y]))
	assert.deepEqual(sent.bounds, fresh.bounds)
	b[3].mood = 'idle'
	for (const l of [sent, fresh]) l.bake()
	same(sent.relief, fresh.relief)
})
