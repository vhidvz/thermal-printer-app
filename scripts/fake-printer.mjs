// A fake ESC/POS printer for tests without hardware: answers DLE EOT with a chosen state and keeps
// whatever raster bytes a client sends. Network (`--port 9100`) or a serial/PTY device (`--device`).
//
//   node scripts/fake-printer.mjs --port 19100 --cause 0x08 --out /tmp/receipt.bin
//   node scripts/fake-printer.mjs --device /dev/pts/7 --cause 0x00
import { createServer } from 'node:net'
import { appendFileSync, closeSync, openSync, readSync, writeFileSync, writeSync } from 'node:fs'

const args = process.argv.slice(2)
const flag = (name, fallback) => {
  const i = args.indexOf(name)
  return i >= 0 ? args[i + 1] : fallback
}
const port = Number(flag('--port', '9100'))
const device = flag('--device')
const out = flag('--out', 'receipt.bin')
const cause = Number(flag('--cause', '0x00'))
const sensor = Number(flag('--sensor', '0x00'))

const DLE = 0x10
const EOT = 0x04
let received = 0

/** A status query starts a fresh connection: its first three bytes are DLE EOT n. */
function isQuery(buffer) {
  return buffer.length >= 3 && buffer[0] === DLE && buffer[1] === EOT
}

if (device) {
  const fd = openSync(device, 'r+')
  const buffer = Buffer.alloc(4096)
  console.log(`fake printer on ${device}`)
  const pump = () => {
    let read = 0
    try {
      read = readSync(fd, buffer, 0, buffer.length, null)
    } catch {
      read = 0
    }
    if (read > 0) {
      const chunk = buffer.subarray(0, read)
      if (isQuery(chunk)) {
        writeSync(fd, Buffer.from([chunk[2] === 4 ? sensor : cause]))
      } else {
        received += read
        appendFileSync(out, chunk)
      }
    }
    setTimeout(pump, 5)
  }
  pump()
  process.on('SIGTERM', () => {
    closeSync(fd)
    console.log(`received ${received} bytes`)
    process.exit(0)
  })
} else {
  createServer((socket) => {
    let bytes = Buffer.alloc(0)
    socket.on('data', (chunk) => {
      bytes = Buffer.concat([bytes, chunk])
      if (isQuery(bytes) && bytes.length === 3) {
        socket.write(Buffer.from([bytes[2] === 4 ? sensor : cause]))
        bytes = Buffer.alloc(0)
        return
      }
      received += chunk.length
    })
    socket.on('end', () => {
      if (bytes.length) writeFileSync(out, bytes)
    })
  }).listen(port, '127.0.0.1', () => {
    console.log(`fake printer listening on 127.0.0.1:${port}`)
  })
  process.on('SIGTERM', () => {
    console.log(`received ${received} bytes`)
    process.exit(0)
  })
}
