import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, writeFileSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { conflictingLibraries, entryProblem, isElf } from './check-appimage.mjs'
import { dropCorruptTools, patchGtkPlugin, WAYLAND_MARKER } from './prepare-appimage-plugin.mjs'
import { build, refresh } from './refresh-latest.mjs'

const ELF = Buffer.concat([Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1]), Buffer.alloc(57)])
const HOOK = '#! /usr/bin/env bash\nexec "$(dirname "$0")"/AppRun.wrapped "$@"\n'
const HTML = '<?xml version="1.0"?><html><title>618 jwt:expired</title></html>'

function scratch(t, files = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'tp-appimage-'))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  for (const [name, body] of Object.entries(files)) writeFileSync(join(dir, name), body)
  return dir
}

test('an ELF entry passes and a text entry does not', () => {
  assert.equal(isElf(ELF), true)
  assert.equal(isElf(Buffer.from('#!/bin/sh\n')), false)
})

test('the program behind the AppRun hook is what must be an ELF', (t) => {
  assert.equal(entryProblem(scratch(t, { AppRun: HOOK, 'AppRun.wrapped': ELF })), null)
  assert.match(entryProblem(scratch(t, { AppRun: HOOK, 'AppRun.wrapped': HTML })) ?? '', /AppRun\.wrapped/)
  assert.match(entryProblem(scratch(t, { AppRun: HTML })) ?? '', /^AppRun/)
  assert.match(entryProblem(scratch(t)) ?? '', /no AppRun/)
})

test('a bundled libwayland is a conflict anywhere under usr/lib', () => {
  assert.deepEqual(
    conflictingLibraries([
      'usr/lib/libwayland-client.so.0',
      'usr/lib/x86_64-linux-gnu/libwayland-egl.so.1',
      'usr/lib/libgtk-3.so.0',
    ]),
    ['usr/lib/libwayland-client.so.0', 'usr/lib/x86_64-linux-gnu/libwayland-egl.so.1'],
  )
})

test('the plugin drops libwayland at its end and patching twice is stable', () => {
  const plugin = '#! /usr/bin/env bash\nset -e\necho deploy\n'
  const once = patchGtkPlugin(plugin, { pixbufMissing: false })
  assert.ok(once.includes(WAYLAND_MARKER))
  assert.match(once, /rm -f[^\n]*libwayland-/)
  assert.equal(patchGtkPlugin(once, { pixbufMissing: false }), once)
})

test('a cached linuxdeploy tool that is not ELF is removed so a retry downloads it', (t) => {
  const cache = scratch(t, {
    'linuxdeploy-x86_64.AppImage': HTML,
    'linuxdeploy-plugin-appimage.AppImage': ELF,
  })
  assert.deepEqual(dropCorruptTools({ cache, arch: 'x86_64' }), ['linuxdeploy-x86_64.AppImage'])
  assert.deepEqual(readdirSync(cache), ['linuxdeploy-plugin-appimage.AppImage'])
})

test('latest.json is built from the uploaded signatures with release URLs', (t) => {
  const dir = scratch(t, {
    'Thermal Printer_1.0.0_amd64.AppImage.sig': 'sig-x64',
    'Thermal Printer_1.0.0_arm64.AppImage.sig': 'sig-arm',
    'Thermal Printer_1.0.0_x64-setup.exe.sig': 'sig-win',
  })
  const manifest = build(dir, {
    repo: 'vhidvz/thermal-printer-app',
    tag: 'v1.0.0',
    version: '1.0.0',
    notes: 'notes',
  })
  assert.deepEqual(Object.keys(manifest.platforms), ['linux-x86_64', 'linux-aarch64', 'windows-x86_64'])
  assert.equal(manifest.platforms['linux-x86_64'].signature, 'sig-x64')
  assert.equal(
    manifest.platforms['linux-x86_64'].url,
    'https://github.com/vhidvz/thermal-printer-app/releases/download/v1.0.0/Thermal%20Printer_1.0.0_amd64.AppImage',
  )
})

test('a release without an arm64 signature still builds a manifest', (t) => {
  // 1.0.3 dropped the arm build; the manifest must not wait for a signature that is never uploaded.
  const dir = scratch(t, {
    'Thermal.Printer_1.0.3_amd64.AppImage.sig': 'sig-x64',
    'Thermal.Printer_1.0.3_x64-setup.exe.sig': 'sig-win',
  })
  const manifest = build(dir, {
    repo: 'vhidvz/thermal-printer-app',
    tag: 'v1.0.3',
    version: '1.0.3',
    notes: 'notes',
  })
  assert.deepEqual(Object.keys(manifest.platforms), ['linux-x86_64', 'windows-x86_64'])
})

test('refresh writes the manifest and a platform with no signature is refused', (t) => {
  const complete = scratch(t, {
    'app_amd64.AppImage.sig': 'a',
    'app_arm64.AppImage.sig': 'b',
    'app_x64-setup.exe.sig': 'c',
  })
  assert.deepEqual(refresh(complete, { repo: 'o/r', tag: 'v1', version: '1' }), [
    'linux-x86_64',
    'linux-aarch64',
    'windows-x86_64',
  ])
  assert.ok(readFileSync(join(complete, 'latest.json'), 'utf8').includes('"linux-aarch64"'))

  const partial = scratch(t, { 'app_amd64.AppImage.sig': 'a' })
  assert.throws(() => refresh(partial, { repo: 'o/r', tag: 'v1', version: '1' }), /no signature for/)
})
