/** What the version notice says after the core migrated or repaired the settings. Pure; no Nuxt state. */

export type Repair =
  | { kind: 'restored'; printers: string[]; shared?: string[]; kept_as?: string | null }
  | { kind: 'superseded'; printers: string[]; kept_as: string }
  | { kind: 'no_sidecar'; printers: string[] }

export interface MigrationNote {
  from: number
  to: number
  path: string
  backup: string | null
  repair?: Repair | null
}

const list = (printers: string[]) => printers.join(', ')

export function noticeLines(note: MigrationNote): string[] {
  const lines: string[] = []
  const repair = note.repair
  // A repair from the sidecar says itself what each printer prints with; the schema line would contradict it.
  const repairedFromSidecar = repair?.kind === 'restored' || repair?.kind === 'superseded'
  if (note.from < 2 && note.to >= 2 && !repairedFromSidecar) {
    lines.push('Each printer now has its own print settings; each starts with the ones all printers used before.')
  }
  if (repair?.kind === 'restored') {
    if (repair.printers.length > 0) {
      lines.push(
        `An older version of this app saved these settings. The print settings of ${list(repair.printers)} were brought back.`,
      )
    }
    if (repair.shared?.length) {
      lines.push(
        `${list(repair.shared)} had no earlier settings for the same connection, so they print with the shared ones. ` +
          `Check their print settings.`,
      )
    }
    if (repair.kept_as) {
      lines.push(
        `Earlier print settings that match no printer now (renamed, removed or replaced in the older version) are kept in ${repair.kept_as}.`,
      )
    }
  } else if (repair?.kind === 'superseded') {
    lines.push(
      `An older version of this app changed the print settings, so ${list(repair.printers)} now print with those. ` +
        `The earlier settings of each printer are kept in ${repair.kept_as}.`,
    )
  } else if (repair?.kind === 'no_sidecar') {
    lines.push(
      `An older version of this app saved these settings and the separate print settings of each printer were not found, ` +
        `so ${list(repair.printers)} print with the shared ones. Check each printer's print settings.`,
    )
  }
  return lines
}
