// The phone app's updater is plain Java, so it is tested here on the computer.
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'

test('takes only good updates and goes back from a bad one', { skip: spawnSync('javac', ['--release', '17', '-version']).status !== 0 && 'needs a JDK of 17 or later' }, () => {
	const out = mkdtempSync(join(tmpdir(), 'java-'))
	try {
		execFileSync('javac', ['-encoding', 'UTF-8', '-d', out, 'android/src/sh/omp/desk/Update.java', 'test/android/UpdateTest.java'])
		execFileSync('java', ['-Dfile.encoding=UTF-8', '-cp', out, 'sh.omp.desk.UpdateTest'])
	} finally {
		rmSync(out, { recursive: true })
	}
})
