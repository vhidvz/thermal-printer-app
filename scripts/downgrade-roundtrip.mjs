// Release gate: 1.1 → 1.0.3 → 1.1 on one settings folder loses no print settings.
//
//   node scripts/downgrade-roundtrip.mjs --old <printd built from v1.0.3> --new <printd of this build>
//
// Four scenarios, each on a fresh folder:
//   restore    — 1.0.3 saves without touching print settings; 1.1 gets every printer's own back.
//   supersede  — 1.0.3 changes the shared threshold to 90; 1.1 prints every printer at 90 and keeps
//                the earlier per-printer settings in printer-profiles.superseded-*.json.
//   rename     — 1.0.3 renames printer b to kitchen; 1.1 gives kitchen b's settings (same connection).
//   reuse      — 1.0.3 points id b at another device; 1.1 leaves it on the shared settings and keeps
//                b's earlier settings in printer-profiles.unmatched-*.json.
// Exits 1 naming the field that differs. No hardware: both printers are sandbox folders.
import { spawn } from 'node:child_process'
import { createServer } from 'node:net'
import { existsSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const args = process.argv.slice(2)
const flag = (name) => {
  const i = args.indexOf(name)
  return i >= 0 ? args[i + 1] : undefined
}
const oldPrintd = flag('--old')
const newPrintd = flag('--new')
if (!oldPrintd || !newPrintd) {
  console.error('usage: node scripts/downgrade-roundtrip.mjs --old <printd 1.0.3> --new <printd 1.1>')
  process.exit(2)
}
for (const exe of [oldPrintd, newPrintd]) {
  if (!existsSync(exe)) {
    console.error(`roundtrip: ${exe} does not exist`)
    process.exit(2)
  }
}

function fail(message) {
  console.error(`roundtrip: ${message}`)
  process.exit(1)
}

function expect(what, actual, expected) {
  const a = JSON.stringify(actual)
  const e = JSON.stringify(expected)
  if (a !== e) fail(`${what}: expected ${e}, got ${a}`)
}

function freePort() {
  return new Promise((resolve, reject) => {
    const server = createServer()
    server.on('error', reject)
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address()
      server.close(() => resolve(port))
    })
  })
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

/** Runs one printd on `dir` for the length of `work`, then stops it and waits for it to exit. */
async function withPrintd(exe, dir, port, work) {
  const child = spawn(exe, ['--settings', join(dir, 'settings.json')], { stdio: ['ignore', 'ignore', 'pipe'] })
  let stderr = ''
  child.stderr.on('data', (chunk) => {
    stderr += chunk.toString()
  })
  const exited = new Promise((resolve) => child.once('exit', resolve))
  const base = `http://127.0.0.1:${port}`
  // A console-only route needs the per-launch token once the core has one (1.1, phase 2); 1.0.3 has none.
  const headers = () => {
    const tokenFile = join(dir, 'console.token')
    const token = existsSync(tokenFile) ? readFileSync(tokenFile, 'utf8').trim() : null
    return token ? { 'x-console-token': token } : {}
  }
  const api = async (method, path, body) => {
    const response = await fetch(`${base}${path}`, {
      method,
      headers: { ...headers(), ...(body ? { 'content-type': 'application/json' } : {}) },
      body: body ? JSON.stringify(body) : undefined,
    })
    const text = await response.text()
    if (!response.ok) fail(`${exe} ${method} ${path} answered ${response.status}: ${text}`)
    return text ? JSON.parse(text) : null
  }
  try {
    let health
    for (let i = 0; i < 100 && !health; i += 1) {
      try {
        const response = await fetch(`${base}/api/v1/health`)
        if (response.ok) health = await response.json()
      } catch {
        // not listening yet
      }
      if (!health) await sleep(100)
    }
    if (!health) fail(`${exe} never answered on ${base}\n${stderr}`)
    return await work(api, health)
  } finally {
    child.kill()
    await exited
  }
}

/** What the settings screen sends back, from what it read. */
function inputOf(view) {
  return {
    port: view.port,
    allowed_origins: view.allowed_origins,
    printers: view.printers,
    default_printer: view.default_printer,
    mode: view.mode,
    threshold: view.threshold,
    cut: view.cut,
    feed_lines: view.feed_lines,
    autostart: view.autostart,
    language: view.language,
    appearance: view.appearance,
    update_auto: view.update.auto,
  }
}

const thresholds = (view) => Object.fromEntries(view.printers.map((p) => [p.id, p.print?.threshold ?? null]))

async function scenario(name, changeUnderOld) {
  const dir = mkdtempSync(join(tmpdir(), `thermal-roundtrip-${name}-`))
  const port = await freePort()
  writeFileSync(join(dir, 'settings.json'), JSON.stringify({ schema_version: 2, port, autostart: false }, null, 2))
  const printer = (id) => ({
    id,
    label: id,
    kind: 'sandbox',
    name: join(dir, `sandbox-${id}`),
    width_dots: 384,
    baud: null,
    flow: 'xon-xoff',
  })

  // 1.1 configures two printers with different print settings.
  await withPrintd(newPrintd, dir, port, async (api) => {
    const view = await api('GET', '/api/v1/settings')
    const shared = { mode: 'text', cut: 'partial', feed_lines: 4 }
    const input = {
      ...inputOf(view),
      printers: [
        { ...printer('a'), print: { ...shared, threshold: 120 } },
        { ...printer('b'), print: { ...shared, threshold: 200 } },
      ],
      default_printer: 'a',
    }
    const saved = await api('PUT', '/api/v1/settings', input)
    expect(`${name}: 1.1 saved`, thresholds(saved), { a: 120, b: 200 })
  })
  expect(`${name}: the sidecar exists`, existsSync(join(dir, 'printer-profiles.json')), true)

  // 1.0.3 prints, then saves its own view of the settings.
  await withPrintd(oldPrintd, dir, port, async (api, health) => {
    expect(`${name}: 1.0.3 health.ready`, health.ready, true)
    const png =
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII='
    const job = await api('POST', '/api/v1/print', { image: png })
    expect(`${name}: 1.0.3 print state`, job.state, 'SANDBOXED')
    const view = await api('GET', '/api/v1/settings')
    await api('PUT', '/api/v1/settings', changeUnderOld(inputOf(view)))
  })
  const written = JSON.parse(readFileSync(join(dir, 'settings.json'), 'utf8'))
  if (written.printers.some((p) => 'print' in p)) {
    fail(`${name}: --old kept per-printer print settings in settings.json — is it the 1.0.3 printd?`)
  }

  // 1.1 again.
  return withPrintd(newPrintd, dir, port, async (api) => ({
    dir,
    view: await api('GET', '/api/v1/settings'),
  }))
}

const restored = await scenario('restore', (input) => input)
expect('restore: per-printer thresholds', thresholds(restored.view), { a: 120, b: 200 })
console.log('ok restore — 1.0.3 saved, 1.1 brought back a 120 and b 200')

const superseded = await scenario('supersede', (input) => ({ ...input, threshold: 90 }))
expect('supersede: per-printer thresholds', thresholds(superseded.view), { a: 90, b: 90 })
const kept = readdirSync(superseded.dir).filter((name) => name.startsWith('printer-profiles.superseded-'))
expect('supersede: superseded copies', kept.length, 1)
const earlier = JSON.parse(readFileSync(join(superseded.dir, kept[0]), 'utf8'))
expect(
  'supersede: the kept copy',
  { a: earlier.profiles.a.print.threshold, b: earlier.profiles.b.print.threshold },
  { a: 120, b: 200 },
)
console.log(`ok supersede — 1.0.3 set 90, 1.1 printed both at 90 and kept ${kept[0]}`)

const renamed = await scenario('rename', (input) => ({
  ...input,
  printers: input.printers.map((p) => (p.id === 'b' ? { ...p, id: 'kitchen' } : p)),
}))
expect('rename: per-printer thresholds', thresholds(renamed.view), { a: 120, kitchen: 200 })
console.log('ok rename — 1.0.3 renamed b to kitchen, 1.1 gave kitchen 200 by its connection')

const reused = await scenario('reuse', (input) => ({
  ...input,
  printers: input.printers.map((p) => (p.id === 'b' ? { ...p, name: `${p.name}-another-device` } : p)),
}))
expect('reuse: per-printer thresholds', thresholds(reused.view), { a: 120, b: 120 })
const unmatched = readdirSync(reused.dir).filter((name) => name.startsWith('printer-profiles.unmatched-'))
expect('reuse: unmatched copies', unmatched.length, 1)
const aside = JSON.parse(readFileSync(join(reused.dir, unmatched[0]), 'utf8'))
expect('reuse: the kept copy', aside.profiles.b.print.threshold, 200)
console.log(`ok reuse — b on another device took the shared 120; b's 200 kept in ${unmatched[0]}`)
