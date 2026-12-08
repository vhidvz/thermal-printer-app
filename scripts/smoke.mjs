// The headless bridge, end to end: settings on disk, print to the sandbox, jobs, diagnostics, clear.
// No hardware and no browser; it proves the API contract the console is built on.
import { spawn } from 'node:child_process'
import { createServer } from 'node:net'
import { mkdtempSync, readdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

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

const port = await freePort()
const dir = mkdtempSync(join(tmpdir(), 'thermal-smoke-'))
const sandbox = join(dir, 'sandbox')
const settings = {
  schema_version: 1,
  port,
  allowed_origins: [],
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
  console.log(`ok health — ${health.version}, ${health.printers.length} printer(s)`)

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
  console.log(`ok print — ${job.state}, ${job.bytes} bytes`)

  const jobs = await (await fetch(`${base}/api/v1/jobs?limit=5`)).json()
  if (jobs.jobs.length !== 1) fail(`expected one job, got ${jobs.jobs.length}`)
  if (jobs.jobs[0].job_id !== 'smoke-1') fail('the job id was not recorded')
  console.log('ok jobs — the print is in the history')

  const diagnostics = await fetch(`${base}/api/v1/diagnostics`)
  if (!diagnostics.ok) fail(`diagnostics answered ${diagnostics.status}`)
  const bundle = await diagnostics.json()
  if (!bundle.version) fail('the diagnostics bundle carries no version')
  if (JSON.stringify(bundle).includes('"hash"')) fail('the diagnostics bundle carries a hash')
  console.log('ok diagnostics — hash-free bundle')

  const cleared = await fetch(`${base}/api/v1/jobs`, { method: 'DELETE' })
  if (cleared.status !== 204) fail(`clear answered ${cleared.status}`)
  const after = await (await fetch(`${base}/api/v1/jobs`)).json()
  if (after.jobs.length !== 0) fail('the history was not cleared')
  console.log('ok clear — history empty')

  if (readdirSync(sandbox).length === 0) fail('nothing reached the sandbox folder')
  console.log('ok sandbox — bytes landed on disk')
} catch (error) {
  fail(error instanceof Error ? error.message : String(error))
} finally {
  stop()
}
