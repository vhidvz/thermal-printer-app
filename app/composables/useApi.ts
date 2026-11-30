// The console talks to the same local API a web page does. Inside the app the address comes from
// the Rust side (`api_base`); in a plain browser during development, from `?api=` or the default port.

export type TransportKind = 'windows-spooler' | 'cups-raw' | 'device' | 'network' | 'sandbox'
export type Mode = 'text' | 'photo'
export type Cut = 'partial' | 'full' | 'none'

export interface PrinterTarget {
  kind: TransportKind
  name: string
  width_dots: number
}

export interface PrinterInfo {
  kind: TransportKind
  name: string
  is_default: boolean
}

/** A printer under the name a print may ask for (`a-z`, `0-9`, `-`). */
export interface NamedPrinter extends PrinterTarget {
  id: string
  label: string
}

export interface Settings {
  port: number
  allowed_origins: string[]
  printers: NamedPrinter[]
  default_printer: string | null
  mode: Mode
  threshold: number
  cut: Cut
  feed_lines: number
  autostart: boolean
  language: 'fa' | 'en'
}

export interface Health {
  ok: boolean
  version: string
  /** The default printer's connection. */
  printer: PrinterTarget | null
  printers: NamedPrinter[]
  default_printer: string | null
  ready: boolean
  problem: string | null
}

export type JobState = 'SPOOLED' | 'SENT' | 'SANDBOXED' | 'FAILED'

export interface JobRecord {
  id: string
  job_id: string | null
  state: JobState
  error: string | null
  printer: string
  kind: TransportKind
  at: string
  rows: number
  bytes: number
  sandbox_path: string | null
}

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string | undefined,
    message: string,
    public record?: JobRecord,
  ) {
    super(message)
  }
}

let base: Promise<string> | undefined

async function resolveBase(): Promise<string> {
  const fromQuery = new URLSearchParams(window.location.search).get('api')
  if (fromQuery) return fromQuery
  if ('__TAURI_INTERNALS__' in window) {
    const { invoke } = await import('@tauri-apps/api/core')
    return invoke<string>('api_base')
  }
  return 'http://127.0.0.1:14380'
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  base ??= resolveBase()
  const res = await fetch(`${await base}${path}`, {
    ...init,
    headers: { 'content-type': 'application/json', ...(init?.headers ?? {}) },
  })
  const body = await res.json().catch(() => undefined)
  if (!res.ok) {
    throw new ApiError(res.status, body?.code, body?.error ?? body?.error_message ?? res.statusText, body?.state ? body : undefined)
  }
  return body as T
}

export function useApi() {
  return {
    health: () => request<Health>('/api/v1/health'),
    printers: () => request<{ printers: PrinterInfo[] }>('/api/v1/printers').then((r) => r.printers),
    jobs: (limit = 50) => request<{ jobs: JobRecord[] }>(`/api/v1/jobs?limit=${limit}`).then((r) => r.jobs),
    settings: () => request<Settings>('/api/v1/settings'),
    saveSettings: (s: Settings) => request<Settings>('/api/v1/settings', { method: 'PUT', body: JSON.stringify(s) }),
    testPage: (printer?: string) =>
      request<JobRecord>('/api/v1/test', { method: 'POST', body: JSON.stringify(printer ? { printer } : {}) }),
    print: (image: string, extra: Record<string, unknown> = {}) =>
      request<JobRecord>('/api/v1/print', { method: 'POST', body: JSON.stringify({ image, ...extra }) }),
    base: async () => (base ??= resolveBase()),
  }
}
