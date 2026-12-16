// The headless bridge, end to end: settings on disk, print to the sandbox, jobs, diagnostics, clear,
// and Landau's exact calls. No hardware and no browser; it proves the API contract the console and
// Landau are built on. Console-only routes take the token printd writes to console.token.
import { spawn } from 'node:child_process'
import { createServer } from 'node:net'
import { mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { crc32, deflateSync } from 'node:zlib'

const args = process.argv.slice(2)
const flag = (name) => {
  const i = args.indexOf(name)
  return i >= 0 ? args[i + 1] : undefined
}

const exe = process.platform === 'win32' ? '.exe' : ''
const printd = flag('--printd') ?? join('src-tauri', 'target', 'debug', `printd${exe}`)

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

function fail(message) {
  console.error(`smoke: ${message}`)
  process.exit(1)
}

let passed = 0
function ok(message) {
  passed += 1
  console.log(`ok ${message}`)
}

/** A black PNG `width` dots wide and 8 tall, as a counter renders a receipt. */
function blackPng(width) {
  const chunk = (type, data) => {
    const body = Buffer.concat([Buffer.from(type, 'latin1'), data])
    const length = Buffer.alloc(4)
    length.writeUInt32BE(data.length)
    const crc = Buffer.alloc(4)
    crc.writeUInt32BE(crc32(body))
    return Buffer.concat([length, body, crc])
  }
  const header = Buffer.alloc(13)
  header.writeUInt32BE(width, 0)
  header.writeUInt32BE(8, 4)
  header.writeUInt8(8, 8) // bit depth
  header.writeUInt8(0, 9) // greyscale
  const rows = Buffer.concat(Array.from({ length: 8 }, () => Buffer.alloc(width + 1)))
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(rows)),
    chunk('IEND', Buffer.alloc(0)),
  ]).toString('base64')
}

const LANDAU = 'https://landau.ir'

const port = await freePort()
const dir = mkdtempSync(join(tmpdir(), 'thermal-smoke-'))
const sandbox = join(dir, 'sandbox')
const settings = {
  schema_version: 1,
  port,
  allowed_origins: [LANDAU],
  printers: [
    {
      id: 'counter',
      label: 'Smoke',
      kind: 'sandbox',
      name: sandbox,
      width_dots: 384,
      baud: null,
      flow: 'xon-xoff',
    },
  ],
  default_printer: 'counter',
  mode: 'text',
  threshold: 160,
  cut: 'partial',
  feed_lines: 4,
  autostart: false,
  language: 'en',
}
writeFileSync(join(dir, 'settings.json'), JSON.stringify(settings, null, 2))

const child = spawn(printd, ['--settings', join(dir, 'settings.json')], {
  stdio: ['ignore', 'ignore', 'pipe'],
})
let stderr = ''
child.stderr.on('data', (chunk) => {
  stderr += chunk.toString()
})

const base = `http://127.0.0.1:${port}`
const stop = () => {
  if (!child.killed) child.kill()
}
process.on('exit', stop)
process.on('SIGINT', () => {
  stop()
  process.exit(130)
})

try {
  let health
  for (let i = 0; i < 60; i += 1) {
    try {
      const response = await fetch(`${base}/api/v1/health`)
      if (response.ok) {
        health = await response.json()
        break
      }
    } catch {
      // not listening yet
    }
    await sleep(100)
  }
  if (!health) fail(`the API never answered on ${base}\n${stderr}`)
  if (!health.version) fail('health carries no version')
  ok(`health — ${health.version}, ${health.printers.length} printer(s)`)

  // 1x1 black PNG; the raster path centres it on the configured width.
  const png =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII='
  const printed = await fetch(`${base}/api/v1/print`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ image: png, job_id: 'smoke-1' }),
  })
  if (!printed.ok) fail(`print answered ${printed.status}: ${await printed.text()}`)
  const job = await printed.json()
  if (job.state !== 'SANDBOXED') fail(`expected SANDBOXED, got ${job.state}`)
  if (!job.sandbox_path) fail('the sandbox job names no file')
  ok(`print — ${job.state}, ${job.bytes} bytes`)

  const jobs = await (await fetch(`${base}/api/v1/jobs?limit=5`)).json()
  if (jobs.jobs.length !== 1) fail(`expected one job, got ${jobs.jobs.length}`)
  if (jobs.jobs[0].job_id !== 'smoke-1') fail('the job id was not recorded')
  ok('jobs — the print is in the history')

  const unauthorised = await fetch(`${base}/api/v1/diagnostics`)
  if (unauthorised.status !== 403) fail(`diagnostics without the token answered ${unauthorised.status}`)
  ok('console token — diagnostics without it answers 403')

  const token = readFileSync(join(dir, 'console.token'), 'utf8').trim()
  const asConsole = { 'x-console-token': token }
  const diagnostics = await fetch(`${base}/api/v1/diagnostics`, { headers: asConsole })
  if (!diagnostics.ok) fail(`diagnostics answered ${diagnostics.status}`)
  const bundle = await diagnostics.json()
  if (!bundle.version) fail('the diagnostics bundle carries no version')
  if (JSON.stringify(bundle).includes('"hash"')) fail('the diagnostics bundle carries a hash')
  ok('diagnostics — hash-free bundle')

  const cleared = await fetch(`${base}/api/v1/jobs`, { method: 'DELETE', headers: asConsole })
  if (cleared.status !== 204) fail(`clear answered ${cleared.status}`)
  const after = await (await fetch(`${base}/api/v1/jobs`)).json()
  if (after.jobs.length !== 0) fail('the history was not cleared')
  ok('clear — history empty')

  if (readdirSync(sandbox).length === 0) fail('nothing reached the sandbox folder')
  ok('sandbox — bytes landed on disk')

  // Landau's counter, call for call (lnd-frontend usePrinterBridge): health from its origin, then a
  // receipt drawn at 576 dots with a job id, then the same receipt again. This printer is 58 mm.
  const fromLandau = { origin: LANDAU }
  const landauHealth = await (await fetch(`${base}/api/v1/health`, { headers: fromLandau })).json()
  if (landauHealth.ready !== true) fail('health from Landau is not ready')
  if (typeof landauHealth.default_printer !== 'string') fail('health names no default printer')
  if (landauHealth.printer?.width_dots !== 384) fail(`width_dots ${landauHealth.printer?.width_dots}`)
  ok('landau health — ready, default printer, width_dots')

  const receipt = JSON.stringify({
    image: `data:image/png;base64,${blackPng(576)}`,
    width_dots: 576,
    copies: 1,
    job_id: 'S1-80',
  })
  const landauPrint = () =>
    fetch(`${base}/api/v1/print`, {
      method: 'POST',
      headers: { ...fromLandau, 'content-type': 'application/json' },
      body: receipt,
    })
  const first = await landauPrint()
  if (first.status !== 200) fail(`Landau's print answered ${first.status}: ${await first.text()}`)
  const firstJob = await first.json()
  if (Number.isNaN(Date.parse(firstJob.at)) || typeof firstJob.printer !== 'string') {
    fail(`Landau's print lacks at or printer: ${JSON.stringify(firstJob)}`)
  }
  if (firstJob.replayed !== false) fail(`a first print answered replayed ${firstJob.replayed}`)
  if (!firstJob.width_warning?.includes('scaled to fit')) {
    fail(`576 dots on a 384-dot printer was not capped: ${firstJob.width_warning}`)
  }
  ok('landau print — at, printer, replayed false, 576 scaled to 384')

  const again = await (await landauPrint()).json()
  if (again.replayed !== true || again.at !== firstJob.at || again.id !== firstJob.id) {
    fail(`the repeat was not answered as a replay: ${JSON.stringify(again)}`)
  }
  ok('landau repeat — replayed true, the first print\'s at')

  const elsewhere = await fetch(`${base}/api/v1/health`, {
    headers: { origin: 'https://elsewhere.example' },
  })
  const refusal = await elsewhere.json()
  if (elsewhere.status !== 403 || refusal.code !== 'ORIGIN_NOT_ALLOWED') {
    fail(`a site not on the list got ${elsewhere.status} ${refusal.code}`)
  }
  ok('unlisted origin — 403 ORIGIN_NOT_ALLOWED')

  console.log(`smoke: all ${passed} checks passed`)
} catch (error) {
  fail(error instanceof Error ? error.message : String(error))
} finally {
  stop()
}
