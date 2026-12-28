import assert from 'node:assert/strict'
import { test } from 'node:test'
import { answer, lineOf, looksAt, opens, ruleOf, fits, read, versions, VIEWS } from '../src/views.ts'
import cases from './views.json' with { type: 'json' }

// The PC app reads the same file and must find the same.
for (const c of cases as any[]) test(`reads ${c.name}`, () => assert.deepEqual(read(VIEWS[c.view].parts[c.part ?? 0], c.text), c.want))

test('a form becomes one line', () => {
	const [mcp, ssh] = [VIEWS.mcp.forms![0], VIEWS.ssh.forms![0]]
	assert.equal(lineOf(mcp, { name: 'my docs', at: 'https://a.b/mcp' }), '/mcp add my-docs --scope user --url https://a.b/mcp')
	assert.equal(lineOf(mcp, { name: 'x', at: 'npx -y srv', scope: 'project' }), '/mcp add x --scope project -- npx -y srv')
	assert.equal(lineOf(mcp, { name: 'x' }), '')
	assert.equal(lineOf(ssh, { name: 'b', host: 'h', key: 'C:\\my keys\\id' }), '/ssh add b --host h --key "C:\\my keys\\id" --scope user')
})
test('an answer comes without the list after it', () => assert.equal(answer(VIEWS.dirs, 'Added C:\\x.\nWorkspace directories:\n  C:\\a (working directory)\n  C:\\x'), 'Added C:\\x.'))
test('what has no use in a row is not offered', () => assert.deepEqual(VIEWS.mcp.parts[0].acts!.filter(a => fits(a, { on: 'disabled', kind: 'http' })).map(a => a.label), ['Remove']))
test('only a line that looks opens a view', () => {
	for (const [l, n] of [['/mcp', 'mcp'], ['/mcp list', 'mcp'], ['/usage', 'usage'], ['/session info ', 'session']]) assert.equal(looksAt(l), n, l)
	for (const l of ['/mcp add x', '/mcp test x', '/session delete', '/usage reset', '/plan on', '/nope', 'mcp', '/constructor', '/tools\nx']) assert.equal(looksAt(l), undefined, l)
})
test('a complaint goes to where its rule is written', () => {
	assert.deepEqual(opens('/omfg'), { name: 'omfg', text: undefined })
	assert.deepEqual(opens('/omfg stop saying\nsorry '), { name: 'omfg', text: 'stop saying\nsorry' })
	for (const l of ['/omfg stop', '/omfgs x', 'omfg x']) assert.equal(opens(l), undefined, l)
	assert.deepEqual(ruleOf('---\nname: no-any\ndescription: "Never use \\"any\\""\ncondition: [": any", "\\\\bas any"]\nscope: "tool:edit(*.ts)"\n---\n\nUse `unknown`.'),
		{ name: 'no-any', about: 'Never use "any"', rows: [['Pattern', [': any', '\\bas any']], ['Watches', ['tool:edit(*.ts)']]], body: 'Use `unknown`.' })
	assert.equal(ruleOf('{ "name": "no-a'), undefined)
})
test('a changelog falls into versions', () => assert.deepEqual(versions('## [1.2] - 2026\n\n### Added\n- a\n\n## [1.1]'), [{ name: '1.2 - 2026', text: '### Added\n- a' }, { name: '1.1', text: '' }]))
