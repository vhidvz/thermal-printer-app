// No-hardware proof of the two transports that talk back: a fake ESC/POS printer answers `DLE EOT`
// (paper out) and captures the raster, over a network socket and over a PTY as a serial printer.
// The console's status, check and print paths are exercised on each.
//
//   node scripts/simulate.mjs
//
// Linux/macOS run both; Windows runs the network half (a PTY needs a POSIX host).
import { spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const repo = process.cwd()
const printd = join(repo, 'src-tauri', 'target', 'debug', process.platform === 'win32' ? 'printd.exe' : 'printd')
const png =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+ip1sAAAAASUVORK5CYII='

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const freePort = () =>
  new Promise((resolve) => {
    import('node:net').then(({ createServer }) => {
      const server = createServer()
      server.listen(0, '127.0.0.1', () => {
        const { port } = server.address()
        server.close(() => resolve(port))
      })
    })
  })

async function waitUp(base) {
  for (let i = 0; i < 60; i += 1) {
    try {
      if ((await fetch(`${base}/api/v1/health`)).ok) return true
    } catch { /* not yet */ }
    await sleep(100)
  }
  return false
}

async function withPrintd(settings, run) {
  const dir = mkdtempSync(join(tmpdir(), 'tp-sim-'))
  const path = join(dir, 'settings.json')
  writeFileSync(path, JSON.stringify(settings))
  const api = spawn(printd, ['--settings', path], { stdio: ['ignore', 'ignore', 'pipe'] })
  let stderr = ''
  api.stderr.on('data', (chunk) => (stderr += chunk.toString()))
  const base = `http://127.0.0.1:${settings.port}`
  try {
    if (!(await waitUp(base))) throw new Error(`printd did not start\n${stderr}`)
    // The connection check is console-only: it takes the token printd wrote beside its settings.
    const token = readFileSync(join(dir, 'console.token'), 'utf8').trim()
    await run(base, { 'x-console-token': token })
  } finally {
    api.kill()
  }
}

async function checkStatusAndPrint(base, expected, receipt) {
  const status = await (await fetch(`${base}/api/v1/printers/status`)).json()
  const state = status.printers[0]?.status
  if (state !== expected) throw new Error(`status: expected ${expected}, got ${state}`)
  const printed = await (
    await fetch(`${base}/api/v1/print`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ image: png, job_id: `sim-${expected}` }),
    })
  ).json()
  if (printed.state !== 'SENT') throw new Error(`print: expected SENT, got ${printed.state}`)
  await sleep(250)
  if (statSync(receipt).size < 20) throw new Error('the fake printer captured no raster')
}

async function network() {
  const printerPort = await freePort()
  const apiPort = await freePort()
  const dir = mkdtempSync(join(tmpdir(), 'tp-net-'))
  const receipt = join(dir, 'receipt.bin')
  const fake = spawn(
    'node',
    [join(repo, 'scripts/fake-printer.mjs'), '--port', String(printerPort), '--cause', '0x08', '--out', receipt],
    { stdio: ['ignore', 'ignore', 'ignore'] },
  )
  await sleep(200)
  try {
    await withPrintd(
      {
        schema_version: 1,
        port: apiPort,
        allowed_origins: [],
        printers: [
          {
            id: 'net',
            label: 'Simulator',
            kind: 'network',
            name: `127.0.0.1:${printerPort}`,
            width_dots: 384,
          },
        ],
        default_printer: 'net',
        language: 'en',
      },
      async (base, asConsole) => {
        const check = await (
          await fetch(`${base}/api/v1/printers/test`, {
            method: 'POST',
            headers: { 'content-type': 'application/json', ...asConsole },
            body: JSON.stringify({ printer: 'net' }),
          })
        ).json()
        if (!check.reachable || check.status !== 'paper-out') {
          throw new Error(`check: ${JSON.stringify(check)}`)
        }
        await checkStatusAndPrint(base, 'paper-out', receipt)
      },
    )
  } finally {
    fake.kill()
  }
  console.log('ok network — DLE EOT paper-out, check, and raster captured')
}

async function serial() {
  if (process.platform === 'win32') {
    console.log('skip serial — a PTY needs a POSIX host')
    return
  }
  const dir = mkdtempSync(join(tmpdir(), 'tp-serial-'))
  const receipt = join(dir, 'receipt.bin')
  const fake = spawn('python3', ['-u', join(repo, 'scripts/pty-printer.py'), receipt, '0x08'], {
    stdio: ['ignore', 'pipe', 'ignore'],
  })
  const device = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('the PTY helper did not answer')), 5000)
    fake.stdout.on('data', (chunk) => {
      const match = chunk.toString().match(/DEVICE=(\S+)/)
      if (match) {
        clearTimeout(timer)
        resolve(match[1])
      }
    })
  })
  const apiPort = await freePort()
  try {
    await withPrintd(
      {
        schema_version: 1,
        port: apiPort,
        allowed_origins: [],
        printers: [
          {
            id: 'serial',
            label: 'PTY',
            kind: 'serial',
            name: device,
            width_dots: 384,
            baud: 9600,
            flow: 'xon-xoff',
          },
        ],
        default_printer: 'serial',
        language: 'en',
      },
      async (base) => checkStatusAndPrint(base, 'paper-out', receipt),
    )
  } finally {
    fake.kill()
  }
  console.log('ok serial — DLE EOT paper-out and raster over a PTY')
}

await network()
await serial()
console.log('SIMULATION OK — no hardware needed')
