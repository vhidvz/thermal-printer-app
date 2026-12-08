// An AppImage's extracted AppDir must carry a real AppRun and must not bundle libwayland: a newer
// host Mesa refuses to load its EGL against a bundled one and the window stays blank.
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { basename, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

export function checkDir(dir) {
  const problems = []
  const appRun = join(dir, 'AppRun')
  try {
    const stat = statSync(appRun)
    if (!stat.isFile()) {
      problems.push('AppRun is not a file')
    } else if (process.platform !== 'win32' && (stat.mode & 0o111) === 0) {
      problems.push('AppRun is not executable')
    } else {
      const head = readFileSync(appRun).subarray(0, 4)
      if (!head.equals(Buffer.from([0x7f, 0x45, 0x4c, 0x46]))) {
        problems.push('AppRun is not an ELF program')
      }
    }
  } catch {
    problems.push('AppRun is missing')
  }

  for (const file of walk(dir)) {
    if (basename(file).startsWith('libwayland')) {
      problems.push(`a bundled libwayland: ${file}`)
    }
  }
  return problems
}

function* walk(dir) {
  let entries
  try {
    entries = readdirSync(dir, { withFileTypes: true })
  } catch {
    return
  }
  for (const entry of entries) {
    const path = join(dir, entry.name)
    if (entry.isDirectory()) yield* walk(path)
    else yield path
  }
}

function main() {
  const dir = process.argv[2] ?? 'squashfs-root'
  const problems = checkDir(dir)
  if (problems.length) {
    console.error(problems.join('\n'))
    process.exit(1)
  }
  console.log(`ok ${dir}`)
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main()
}
