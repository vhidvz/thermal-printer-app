// One version, three manifests and the changelog: the release's single source of truth.
import { readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export const PACKAGE = 'package.json'
export const CARGO = join('src-tauri', 'Cargo.toml')
export const TAURI = join('src-tauri', 'tauri.conf.json')
export const CHANGELOG = 'CHANGELOG.md'

function read(root, file) {
  return readFileSync(join(root, file), 'utf8')
}

export function packageVersion(root) {
  return JSON.parse(read(root, PACKAGE)).version
}

export function cargoVersion(root) {
  const text = read(root, CARGO)
  const match = text.match(/^version\s*=\s*"([^"]+)"/m)
  if (!match) throw new Error('src-tauri/Cargo.toml has no package version')
  return match[1]
}

export function tauriVersion(root) {
  return JSON.parse(read(root, TAURI)).version
}

export function changelogVersion(root) {
  const text = read(root, CHANGELOG)
  const match = text.match(/^## \[(\d+\.\d+\.\d+)\]/m)
  if (!match) throw new Error('CHANGELOG.md has no released version')
  return match[1]
}

/** Every manifest and the changelog agree; a problem names both sides. */
export function check(root) {
  const versions = {
    package: packageVersion(root),
    cargo: cargoVersion(root),
    tauri: tauriVersion(root),
    changelog: changelogVersion(root),
  }
  const problems = []
  const expected = versions.package
  for (const [name, version] of Object.entries(versions)) {
    if (version !== expected) {
      problems.push(`${name} says ${version}, package.json says ${expected}`)
    }
  }
  return { version: expected, versions, problems }
}

export function checkTag(root, tag) {
  const expected = `v${packageVersion(root)}`
  return tag === expected
    ? { ok: true, detail: tag }
    : { ok: false, detail: `the tag is ${tag}, the manifests say ${expected}` }
}

/** The changelog section for a version, without its heading and link block. */
export function notes(root, version) {
  const lines = read(root, CHANGELOG).split('\n')
  const start = lines.findIndex((line) => line.startsWith(`## [${version}]`))
  if (start < 0) throw new Error(`CHANGELOG.md has no section for ${version}`)
  const body = []
  for (const line of lines.slice(start + 1)) {
    if (line.startsWith('## ')) break
    body.push(line)
  }
  return body.join('\n').trim()
}

function main(argv) {
  const root = process.cwd()
  const [command, argument] = argv
  if (command === '--check') {
    const result = check(root)
    if (result.problems.length) {
      console.error(result.problems.join('\n'))
      process.exit(1)
    }
    console.log(`ok ${result.version}`)
  } else if (command === '--check-tag') {
    const result = checkTag(root, argument)
    if (!result.ok) {
      console.error(result.detail)
      process.exit(1)
    }
    console.log(`ok ${result.detail}`)
  } else if (command === '--notes') {
    console.log(notes(root, argument))
  } else {
    console.error('usage: release.mjs --check | --check-tag <tag> | --notes <version>')
    process.exit(2)
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main(process.argv.slice(2))
}
