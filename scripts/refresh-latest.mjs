// tauri-action writes latest.json per matrix job, so the last job's file carries one platform. This
// rebuilds the whole manifest from the signatures actually uploaded: each `<asset>.sig` names its
// asset, whose release URL and platform key follow from the name.
//
//   node scripts/refresh-latest.mjs <dir> --repo owner/repo --tag v1.0.0 [--version 1.0.0]
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { notes as changelogNotes } from './release.mjs'

const LINUX_X64 = /(amd64|x86_64).*\.AppImage$/i
const LINUX_ARM = /(arm64|aarch64).*\.AppImage$/i
const WINDOWS = /\.(exe|msi)$/i

/** Build the manifest from the signatures in `dir`; throws when a platform is missing. */
export function build(dir, { repo, tag, version, notes }) {
  if (!repo || !tag) throw new Error('--repo and --tag are required')
  const assets = readdirSync(dir)
    .filter((file) => file.endsWith('.sig'))
    .map((file) => file.slice(0, -'.sig'.length))
  const platforms = {}
  for (const asset of assets) {
    const key = LINUX_X64.test(asset)
      ? 'linux-x86_64'
      : LINUX_ARM.test(asset)
        ? 'linux-aarch64'
        : WINDOWS.test(asset)
          ? 'windows-x86_64'
          : null
    if (!key) continue
    platforms[key] = {
      signature: readFileSync(join(dir, `${asset}.sig`), 'utf8').trim(),
      url: `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(asset)}`,
    }
  }
  // The platforms a release must carry; an arm64 asset is still keyed if one is ever uploaded,
  // but it stopped being required when the arm build was dropped (docs/DESIGN.md §8).
  const required = ['linux-x86_64', 'windows-x86_64']
  const missing = required.filter((key) => !platforms[key])
  if (missing.length) throw new Error(`no signature for: ${missing.join(', ')}`)
  return { version, notes, pub_date: new Date().toISOString(), platforms }
}

export function refresh(dir, options) {
  const manifest = build(dir, options)
  writeFileSync(join(dir, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n')
  return Object.keys(manifest.platforms)
}

function main(argv) {
  const dir = resolve(argv[0] ?? 'assets')
  const option = (name, fallback) => {
    const i = argv.indexOf(name)
    return i >= 0 ? argv[i + 1] : fallback
  }
  const version = option('--version') ?? JSON.parse(readFileSync('package.json', 'utf8')).version
  let notes = null
  try {
    notes = changelogNotes(process.cwd(), version)
  } catch {
    notes = null
  }
  const keys = refresh(dir, {
    repo: option('--repo') ?? process.env.GITHUB_REPOSITORY,
    tag: option('--tag') ?? process.env.GITHUB_REF_NAME,
    version,
    notes,
  })
  console.log(`refresh-latest: ${keys.join(', ')} in ${dir}`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  try {
    main(process.argv.slice(2))
  } catch (e) {
    console.error(`refresh-latest: ${e.message}`)
    process.exitCode = 1
  }
}
