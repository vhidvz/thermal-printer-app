import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { checkDir } from './check-appimage.mjs'

function appdir({ appRun = true, elf = true, wayland = false } = {}) {
  const root = mkdtempSync(join(tmpdir(), 'thermal-appimage-'))
  mkdirSync(join(root, 'usr/lib'), { recursive: true })
  if (appRun) {
    writeFileSync(join(root, 'AppRun'), elf ? Buffer.from([0x7f, 0x45, 0x4c, 0x46, 0, 0, 0, 0]) : Buffer.from('#!/bin/sh\n'), {
      mode: 0o755,
    })
  }
  if (wayland) writeFileSync(join(root, 'usr/lib/libwayland-client.so.0'), 'x')
  return root
}

test('a good AppDir passes', () => {
  assert.deepEqual(checkDir(appdir()), [])
})

test('a missing AppRun is named', () => {
  assert.match(checkDir(appdir({ appRun: false })).join('\n'), /AppRun is missing/)
})

test('an AppRun that is a script is refused', () => {
  assert.match(checkDir(appdir({ elf: false })).join('\n'), /not an ELF/)
})

test('a bundled libwayland is refused', () => {
  assert.match(checkDir(appdir({ wayland: true })).join('\n'), /libwayland/)
})
