// Pins what keeps the app's own commands out of reach of a web page (DESIGN-1.1 §10.9): the window
// loads only the bundled console, no capability grants a remote URL or another window, and every
// command the app registers is declared in the build's app manifest and granted to `main` alone.
// With an app manifest Tauri refuses any command a window is not granted, so a command missing from
// either list fails in the app at run time; this test fails it here instead.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'

const tauri = new URL('../src-tauri/', import.meta.url)
const read = (path) => readFileSync(new URL(path, tauri), 'utf8')

/** The commands `generate_handler!` registers, by their bare names. */
function registered() {
  const list = read('src/lib.rs').match(/invoke_handler\(tauri::generate_handler!\[([\s\S]*?)\]/)
  assert.ok(list, 'lib.rs registers no commands')
  return list[1]
    .split(',')
    .map((entry) => entry.trim())
    .filter(Boolean)
    .map((path) => path.split('::').pop())
}

/** The commands build.rs declares in the app manifest. */
function declared() {
  const list = read('build.rs').match(/\.commands\(&\[([\s\S]*?)\]\)/)
  assert.ok(list, 'build.rs declares no app manifest commands')
  return [...list[1].matchAll(/"([a-z0-9_]+)"/g)].map((m) => m[1])
}

function capabilities() {
  return readdirSync(new URL('capabilities/', tauri))
    .filter((name) => name.endsWith('.json'))
    .map((name) => ({ name, body: JSON.parse(read(`capabilities/${name}`)) }))
}

const granted = () =>
  capabilities().flatMap(({ body }) =>
    body.permissions.map((permission) => (typeof permission === 'string' ? permission : permission.identifier)),
  )

test('every capability is the main window’s and grants no remote URL', () => {
  const all = capabilities()
  assert.ok(all.length > 0)
  for (const { name, body } of all) {
    assert.deepEqual(body.windows, ['main'], name)
    assert.equal(body.webviews, undefined, name)
    assert.equal(body.remote, undefined, `${name} grants a remote URL`)
  }
})

test('the window loads only the bundled console', () => {
  const config = JSON.parse(read('tauri.conf.json'))
  const dist = config.build.frontendDist
  assert.equal(typeof dist, 'string')
  assert.ok(!dist.includes('://'), `frontendDist is a URL: ${dist}`)
  assert.deepEqual(
    config.app.windows.map((window) => window.label),
    ['main'],
  )
  for (const window of config.app.windows) assert.equal(window.url, undefined, 'a window loads its own URL')
})

test('every registered command is declared in the app manifest, and nothing else is', () => {
  assert.deepEqual([...declared()].sort(), [...registered()].sort())
})

test('the main window is granted every app command', () => {
  const permissions = new Set(granted())
  for (const command of registered()) {
    const permission = `allow-${command.replaceAll('_', '-')}`
    assert.ok(permissions.has(permission), `${command} is not granted (${permission})`)
  }
})

test('no capability grants an app command the app does not register', () => {
  const known = new Set(registered().map((command) => `allow-${command.replaceAll('_', '-')}`))
  for (const permission of granted()) {
    // Plugin permissions are namespaced (`core:default`, `updater:default`); the app's are not.
    if (permission.includes(':')) continue
    assert.ok(known.has(permission), `${permission} grants no registered command`)
  }
})
