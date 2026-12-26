// The Android app's own copy of the seal (Wire.java) against the one the page uses.
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { test } from 'node:test'
import nacl from 'tweetnacl'

test('the phone seals as the page does', { skip: spawnSync('javac', ['-version']).status !== 0 && 'no Java here' }, () => {
	const out = mkdtempSync(join(tmpdir(), 'wire-'))
	const b64 = b => Buffer.from(b).toString('base64')
	try {
		writeFileSync(join(out, 'Try.java'), `package sh.omp.desk; import java.util.Base64;
			class Try { static byte[] b(String s) { return Base64.getDecoder().decode(s); }
			public static void main(String[] a) { for (int i = 0; i < a.length; i += 3) {
				byte[] made = Wire.seal(b(a[i]), b(a[i + 1]), b(a[i + 2])); byte[] back = Wire.open(made, b(a[i + 1]), b(a[i + 2]));
				String all = Base64.getEncoder().encodeToString(made); made[made.length - 1] ^= 1;
				System.out.println(all + " " + java.util.Arrays.equals(back, b(a[i])) + " " + (Wire.open(made, b(a[i + 1]), b(a[i + 2])) == null)); } } }`)
		execFileSync('javac', ['-d', out, 'android/src/sh/omp/desk/Wire.java', join(out, 'Try.java')])
		const sizes = [0, 1, 15, 16, 17, 31, 32, 33, 63, 64, 65, 500, 1000, ...Array(20).fill(77)]
		const cases = sizes.map(n => [n, 24, 32].map(k => nacl.randomBytes(k)))
		const said = execFileSync('java', ['-cp', out, 'sh.omp.desk.Try', ...cases.flat().map(b64)], { encoding: 'utf8' }).trim().split(/\r?\n/)
		cases.forEach((c, i) => assert.equal(said[i], `${b64(nacl.secretbox(...c))} true true`))
	} finally {
		rmSync(out, { recursive: true, force: true })
	}
})
