import { test } from 'node:test'
import assert from 'node:assert/strict'
import { noticeLines, type MigrationNote } from './migration.ts'

const base: MigrationNote = { from: 1, to: 2, path: '/cfg/settings.json', backup: null, repair: null }

test('an update from 1.0 says each printer now has its own print settings', () => {
  const lines = noticeLines(base)
  assert.equal(lines.length, 1)
  assert.match(lines[0]!, /Each printer now has its own print settings/)
})

test('a 0.1 file gets the same line', () => {
  assert.match(noticeLines({ ...base, from: 0 }).join(' '), /Each printer now has its own print settings/)
})

const restored = (printers: string[], shared: string[] = [], kept_as: string | null = null) =>
  ({ kind: 'restored', printers, shared, kept_as }) as const

test('restored printers are named', () => {
  const lines = noticeLines({ ...base, from: 2, repair: restored(['counter', 'kitchen']) })
  assert.equal(lines.length, 1, 'no schema line for a 2 → 2 repair')
  assert.match(lines[0]!, /counter, kitchen/)
  assert.match(lines[0]!, /brought back/)
})

test('a restore that found nothing to bring back and kept nothing says nothing about it', () => {
  assert.deepEqual(noticeLines({ ...base, from: 2, repair: restored([]) }), [])
})

test('printers left on the shared settings and the kept copy are named', () => {
  const kept = '/cfg/printer-profiles.unmatched-20261216T013200Z.json'
  const lines = noticeLines({ ...base, from: 2, repair: restored(['counter'], ['bar'], kept) })
  assert.equal(lines.length, 3, lines.join('\n'))
  assert.match(lines[1]!, /bar/)
  assert.match(lines[1]!, /shared/)
  assert.ok(lines[2]!.includes(kept), lines[2])
})

test('a 1.0 file repaired from the sidecar does not also say every printer starts on the old shared settings', () => {
  const lines = noticeLines({ ...base, from: 1, repair: restored(['counter']) })
  assert.equal(lines.length, 1, lines.join('\n'))
  assert.match(lines[0]!, /brought back/)
})

test('superseded settings name the printers and the kept file', () => {
  const kept = '/cfg/printer-profiles.superseded-20261216T013200Z.json'
  const line = noticeLines({ ...base, from: 2, repair: { kind: 'superseded', printers: ['counter'], kept_as: kept } })[0]!
  assert.match(line, /counter/)
  assert.ok(line.includes(kept), line)
})

test('a missing sidecar tells the technician to check each printer', () => {
  const line = noticeLines({ ...base, from: 2, repair: { kind: 'no_sidecar', printers: ['counter'] } })[0]!
  assert.match(line, /counter/)
  assert.match(line, /check/i)
})
