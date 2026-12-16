// The console talks to the same local API a web page does. Inside the app the address comes from
// the Rust side (`api_base`); in a plain browser during development, from `?api=` or the default.
// Console-only operations are commands inside the app; in a plain browser they are HTTP routes that
// need the console token (`?token=`, the contents of console.token beside settings.json).
import { consoleToken } from '~/utils/consoleToken'

export type TransportKind = 'windows-spooler' | 'cups-raw' | 'device' | 'serial' | 'network' | 'sandbox'
export type Mode = 'text' | 'photo'
export type Cut = 'partial' | 'full' | 'none'
export type Flow = 'none' | 'xon-xoff' | 'rts-cts'
export type PrinterStatus = 'ready' | 'paper-out' | 'cover-open' | 'offline' | 'unknown'
export type JobState = 'IN_FLIGHT' | 'SPOOLED' | 'SENT' | 'SANDBOXED' | 'FAILED'
export type JobSource = 'print' | 'test' | 'tray'

export interface PrinterTarget {
  kind: TransportKind
  name: string
  width_dots: number
  baud?: number | null
  flow?: Flow
}

export interface PrinterInfo {
  kind: TransportKind
  name: string
  is_default: boolean
}

/** A printer under the name a print may ask for. */
export interface NamedPrinter extends PrinterTarget {
  id: string
  label: string
}

export interface HealthPrinter extends PrinterTarget {
  id: string
  label: string
  status: PrinterStatus
  status_at: string | null
  status_stale: boolean
}

export interface Health {
  ok: boolean
  version: string
  printer: PrinterTarget | null
  printers: HealthPrinter[]
  default_printer: string | null
  ready: boolean
  problem: string | null
  uptime_secs: number
}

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
  source: JobSource
  origin: string | null
  width_warning: string | null
}

export interface PrinterState {
  id: string
  status: PrinterStatus
  at: string | null
  stale: boolean
  detail: string | null
}

export interface CheckResult {
  reachable: boolean
  status: PrinterStatus
  detail: string | null
}

export interface SettingsView {
  schema_version: number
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
  appearance: { reduced_effects: 'auto' | 'on' | 'off' }
  auth: { password_set: boolean; idle_minutes: number }
  update: { auto: boolean; channel: string; last_checked: string | null; dismissed_version: string | null }
  install: { menu_entry: boolean }
}

export interface SettingsInput {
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
  appearance: { reduced_effects: 'auto' | 'on' | 'off' }
  update_auto: boolean
}

export interface AuthStatus {
  password_set: boolean
  unlocked: boolean
  idle_minutes: number
}

export interface MenuInstall {
  menu_entry: boolean
  image_path: string | null
  desktop_file: string | null
}

export interface UpdateInfo {
  version: string
  current: string
  notes: string | null
  date: string | null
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

export function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke: call } = await import('@tauri-apps/api/core')
  return call<T>(command, args)
}

let base: Promise<string> | undefined

/** After a port change the cached address is stale; the next call resolves it again. */
export function resetApiBase() {
  base = undefined
}

async function resolveBase(): Promise<string> {
  const fromQuery = new URLSearchParams(window.location.search).get('api')
  if (fromQuery) return fromQuery
  if (inTauri()) return invoke<string>('api_base')
  return 'http://127.0.0.1:14380'
}

const TOKEN_KEY = 'thermal-printer.console-token'

/** The `x-console-token` header for a console-only route, when this tab has a token. */
function consoleHeaders(): Record<string, string> {
  const token = consoleToken(window.location.search, window.sessionStorage.getItem(TOKEN_KEY))
  if (!token) return {}
  window.sessionStorage.setItem(TOKEN_KEY, token)
  return { 'x-console-token': token }
}

async function request<T>(path: string, init?: RequestInit, consoleOnly = false): Promise<T> {
  base ??= resolveBase()
  const res = await fetch(`${await base}${path}`, {
    ...init,
    headers: {
      'content-type': 'application/json',
      ...(consoleOnly ? consoleHeaders() : {}),
      ...(init?.headers ?? {}),
    },
  })
  const body = await res.json().catch(() => undefined)
  if (!res.ok) {
    throw new ApiError(
      res.status,
      body?.code,
      body?.error ?? body?.error_message ?? res.statusText,
      body?.state ? body : undefined,
    )
  }
  return body as T
}

export function useApi() {
  return {
    health: () => request<Health>('/api/v1/health'),
    printers: () => request<{ printers: PrinterInfo[] }>('/api/v1/printers').then((r) => r.printers),
    printerStatus: () =>
      request<{ printers: PrinterState[] }>('/api/v1/printers/status').then((r) => r.printers),
    checkPrinter: (body: { printer?: string; kind?: TransportKind; name?: string }) =>
      inTauri()
        ? invoke<CheckResult>('printer_check', {
            req: body.printer
              ? { printer: body.printer }
              : { target: { kind: body.kind, name: body.name, width_dots: 576, baud: null, flow: 'xon-xoff' } },
          })
        : request<CheckResult>(
            '/api/v1/printers/test',
            { method: 'POST', body: JSON.stringify(body) },
            true,
          ),
    testPage: (printer?: string) =>
      request<JobRecord>('/api/v1/test', {
        method: 'POST',
        body: JSON.stringify(printer ? { printer } : {}),
      }),
    print: (image: string, extra: Record<string, unknown> = {}) =>
      request<JobRecord>('/api/v1/print', { method: 'POST', body: JSON.stringify({ image, ...extra }) }),
    jobs: (limit = 50) => request<{ jobs: JobRecord[] }>(`/api/v1/jobs?limit=${limit}`).then((r) => r.jobs),
    clearJobs: () =>
      inTauri() ? invoke<void>('jobs_clear') : request<void>('/api/v1/jobs', { method: 'DELETE' }, true),
    diagnostics: () => request<Record<string, unknown>>('/api/v1/diagnostics', undefined, true),
    settings: () => request<SettingsView>('/api/v1/settings', undefined, true),
    saveSettings: (settings: SettingsInput) =>
      request<SettingsView>(
        '/api/v1/settings',
        { method: 'PUT', body: JSON.stringify(settings) },
        true,
      ),
    base: async () => (base ??= resolveBase()),
  }
}
