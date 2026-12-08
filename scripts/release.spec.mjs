import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { check, checkTag, notes } from './release.mjs'

function project({ version = '1.0.0', cargo = version, tauri = version, changelog = version } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'thermal-release-'))
  mkdirSync(join(root, 'src-tauri'))
  writeFileSync(join(root, 'package.json'), JSON.stringify({ version }, null, 2))
  writeFileSync(join(root, 'src-tauri/Cargo.toml'), `[package]\nname = "x"\nversion = "${cargo}"\n`)
  writeFileSync(join(root, 'src-tauri/tauri.conf.json'), JSON.stringify({ version: tauri }, null, 2))
  writeFileSync(
    join(root, 'CHANGELOG.md'),
    `# Changelog\n\n## [${changelog}] - 2026-12-08\n\n### Added\n\n- Something. @vhidvz\n\n## [0.1.0] - 2026-12-01\n\n- Old. @vhidvz\n`,
  )
  return root
}

test('the manifests and the changelog agree', () => {
  const result = check(project())
  assert.deepEqual(result.problems, [])
  assert.equal(result.version, '1.0.0')
})

test('a manifest that disagrees is named with both sides', () => {
  const result = check(project({ cargo: '0.9.0' }))
  assert.equal(result.problems.length, 1)
  assert.match(result.problems[0], /cargo says 0\.9\.0/)
})

test('a tag must match the manifests', () => {
  assert.equal(checkTag(project(), 'v1.0.0').ok, true)
  assert.equal(checkTag(project(), 'v1.0.1').ok, false)
})

test('the notes are that version’s section only', () => {
  const text = notes(project(), '1.0.0')
  assert.match(text, /Something/)
  assert.doesNotMatch(text, /Old\./)
})
