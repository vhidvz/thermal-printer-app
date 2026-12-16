// The console token a browser-hosted console sends on console-only routes (DESIGN-1.1 §10.9). The
// app's own window never needs it: there those operations are commands. During development the
// console in a plain browser is opened with `?token=<contents of console.token>`; the tab keeps it,
// so moving between pages, which drops the query, keeps working.

/** `?token=` in `search` when present, else the token the tab `kept`; an empty one is none. */
export function consoleToken(search: string, kept: string | null): string | null {
  const fromAddress = new URLSearchParams(search).get('token')?.trim()
  if (fromAddress) return fromAddress
  const fromTab = kept?.trim()
  return fromTab ? fromTab : null
}
