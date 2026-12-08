import { test } from 'node:test'
import assert from 'node:assert/strict'
import { mkdtempSync, writeFileSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { conflictingLibraries, entryProblem, isElf } from './check-appimage.mjs'
import { dropCorruptTools, patchGtkPlugin, WAYLAND_MARKER } from './prepare-appimage-plugin.mjs'
import { refresh } from './refresh-latest.mjs'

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

test('latest.json takes the signature of each uploaded asset', (t) => {
  const dir = scratch(t, {
    'latest.json': JSON.stringify({
      version: '1.0.0',
      platforms: {
        'linux-x86_64': { url: 'x64' },
        'linux-aarch64': { url: 'arm' },
        'windows-x86_64': { url: 'win' },
      },
    }),
    'Thermal Printer_1.0.0_amd64.AppImage.sig': 'sig-x64',
    'Thermal Printer_1.0.0_arm64.AppImage.sig': 'sig-arm',
    'Thermal Printer_1.0.0_x64-setup.exe.sig': 'sig-win',
  })
  assert.deepEqual(refresh(dir), ['linux-x86_64', 'linux-aarch64', 'windows-x86_64'])
  const json = JSON.parse(readFileSync(join(dir, 'latest.json'), 'utf8'))
  assert.equal(json.platforms['linux-x86_64'].signature, 'sig-x64')
  assert.equal(json.platforms['linux-aarch64'].signature, 'sig-arm')
  assert.equal(json.platforms['windows-x86_64'].signature, 'sig-win')
})

test('a platform with no signature is refused', (t) => {
  const dir = scratch(t, {
    'latest.json': JSON.stringify({ platforms: { 'linux-x86_64': { url: 'x' }, 'linux-aarch64': { url: 'y' }, 'windows-x86_64': { url: 'z' } } }),
    'Thermal Printer_1.0.0_amd64.AppImage.sig': 'x',
  })
  assert.throws(() => refresh(dir), /no signature for/)
})
