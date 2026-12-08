// The Linux AppImage is repacked after tauri-action uploaded it (libwayland removed), so its updater
// signature changed. This rewrites latest.json with the uploaded .sig files and refuses to leave a
// platform without one.
//
//   node scripts/refresh-latest.mjs <dir with latest.json and *.sig>
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const ELF_APPIMAGE = /(amd64|x86_64).*\.AppImage\.sig$/i
const ARM_APPIMAGE = /(arm64|aarch64).*\.AppImage\.sig$/i
const WINDOWS = /\.(exe|msi)\.sig$/i

/** Map each platform key to the signature file that belongs to it. */
export function refresh(dir) {
  const manifest = join(dir, 'latest.json')
  const json = JSON.parse(readFileSync(manifest, 'utf8'))
  const sigs = readdirSync(dir).filter((file) => file.endsWith('.sig'))
  const pick = (pattern) => {
    const found = sigs.find((file) => pattern.test(file))
    return found ? readFileSync(join(dir, found), 'utf8').trim() : null
  }
  const wanted = {
    'linux-x86_64': pick(ELF_APPIMAGE),
    'linux-aarch64': pick(ARM_APPIMAGE),
    'windows-x86_64': pick(WINDOWS),
  }
  const missing = Object.entries(wanted).filter(([, signature]) => !signature).map(([key]) => key)
  if (missing.length) throw new Error(`no signature for: ${missing.join(', ')}`)
  for (const [key, signature] of Object.entries(wanted)) {
    if (!json.platforms?.[key]?.url) throw new Error(`latest.json has no url for ${key}`)
    json.platforms[key].signature = signature
  }
  writeFileSync(manifest, JSON.stringify(json, null, 2) + '\n')
  return Object.keys(wanted)
}

function main() {
  const dir = resolve(process.argv[2] ?? 'assets')
  console.log(`refresh-latest: ${refresh(dir).join(', ')} signed from ${basename(dir)}`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    main()
  } catch (e) {
    console.error(`refresh-latest: ${e.message}`)
    process.exitCode = 1
  }
}
