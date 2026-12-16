// The console's fallback API address must name the port the core listens on by default, or a
// console opened in a plain browser talks to nothing.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8')
const port = Number(read('src-tauri/src/settings.rs').match(/pub const DEFAULT_PORT: u16 = (\d+);/)[1])

test('the default port is 4381, unassigned by IANA', () => {
  assert.equal(port, 4381)
})

test('every console fallback names the default port', () => {
  for (const file of ['app/composables/useApi.ts', 'app/composables/useShell.ts']) {
    assert.match(read(file), new RegExp(`'http://127\\.0\\.0\\.1:${port}'`), file)
  }
  assert.match(read('app/pages/settings.vue'), new RegExp(`const port = ref\\(${port}\\)`))
  for (const file of ['app/composables/useApi.ts', 'app/composables/useShell.ts', 'app/pages/settings.vue']) {
    assert.doesNotMatch(read(file), /14380/, `${file} still names the old port`)
  }
})
