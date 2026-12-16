# Thermal Printer 1.0 — design

Date: 2026-12-07
Scope: `experiments/thermal-printer-app` (Tauri 2 + Nuxt 4 + Rust), version 0.1.0 → 1.0.0
Status: approved 2026-12-07; implemented in 1.0.0. Kept as the record of the decisions.

**Post-1.0.0 follow-up (2026-12-08):** the console is English-only and LTR — the language toggle,
the Persian UI strings and the RTL shell are gone. Persian stays fully supported on the printed
path (the sample, the raster, `normalizeFa`). Settings are one column, and the Linux menu entry
carries `StartupWMClass=thermal-printer-app` so the desktop matches the window to its icon.

---

## 1. Intent

A shop's web page turns a receipt into a PNG and hands it to a small program on the counter; the
program prints it on whatever thermal printer the shop owns, on Windows or Linux, without a print
dialog and with Persian text exactly as the browser drew it. Version 1.0 is the first release that
is **complete and stable enough to leave on a counter**: it looks and behaves like the sibling
Ledger POS console, it tells the operator what is wrong and what to do, it can update itself, and it
covers the connections real shops use.

The user's brief (2026-12-07): the app must visually and structurally follow `payment-pos-app`'s
design language; 1.0 must include checking for and installing updates; the side features of
`payment-pos-app` that make it a finished product must not be forgotten; and the printer support
must be broadened across the printers and operating systems shops actually run. Windows and Linux
are required in 1.0; macOS is deferred. The rest of the brief was approved as proposed.

## 2. What exists today (evidence)

Read at `0.1.0` (`22f8354`):

- **Rust core, ~4.3k lines, good bones.** A local REST API on `127.0.0.1` with an origin guard, a
  JSON-only print route, a body limit, a per-connection print queue with fair turns, a 10-minute
  `job_id` idempotency window, honest job states (`SPOOLED` / `SENT` / `SANDBOXED` / `FAILED`),
  atomic settings writes, a settings migration from the single-printer 0.1 shape, a tray, single
  instance, autostart, and a headless `printd`.
- **Transports:** Windows spooler (RAW), CUPS raw, device file, network `host:port`, sandbox.
  Discovery: Windows installed printers, CUPS queues, `/dev/usb/lp*`.
- **Console, ~1k lines:** light "paper and graphite with one crimson" theme, one component
  (`JobBadge`), two composables, five pages (overview, printers, jobs, settings, guide), Persian
  first with English, Jalali dates.
- **No update mechanism at all**, no install integration, no app lock, no toasts, no diagnostics,
  no shared design system, no component structure, no weak-GPU mode, no release script or tests.
- **Gaps found while reading:** the idempotency window returns a *failed* record too, so a caller
  retrying a failed job with the same `job_id` is told it printed nothing; the job log is memory
  only and disappears on restart; `autostart` is applied only on first run; a printer's real state
  (paper out, cover open) is never read; serial printers — very common on counters — cannot be
  reached; a width mismatch silently scales, with no word to the operator.
- **Sibling product:** `payment-pos-app` 1.3.1 has the finished-product layer this app lacks —
  Ink & Brass design system, seven screens, eighteen components, update/boot screen, version and
  migration notices, AppImage self-install with rollback, password lock with idle auto-lock,
  admin elevation, getting-started checklist, toasts, `fx-lite`, diagnostics, release scripts with
  tests, AppImage verification.

## 3. Goals, non-goals, anti-goals

**Goals**

1. The console looks and is structured like Ledger POS: same tokens, type, motion, panels, page
   pattern, sidebar, toasts, empty/error states — mirrored correctly for RTL Persian.
2. Checking for updates and installing them in-app, signed, on both platforms; the operator is told
   before, during and after, including the cases where the package manager owns the file.
3. Windows x64, Linux x64 and Linux arm64 (Raspberry-Pi-class counters) install, run, print and
   update.
4. Printer coverage that matches real shops: installed spooler printers, CUPS queues, device files,
   serial (`COMx`, `/dev/ttyUSB*`, `/dev/ttyACM*`), network `host:port`, sandbox; plus discovery
   of the ones that can be discovered, and a readable state per printer.
5. Every failure path tells the person what happened and what to do next; nothing fails silently.
6. Existing 0.1 settings and clients keep working; the API stays backward compatible.

**Non-goals for 1.0**

- macOS build and Apple signing/notarization (deferred to 1.1; the CUPS transport already compiles).
- Direct USB via libusb / WinUSB. It requires replacing the vendor driver on Windows and is a
  support trap; the spooler is the supported path, and on Linux the printer is already a device file
  or a CUPS queue.
- A structured/text receipt API, native barcode/QR commands, or a template editor. 1.0 stays the
  raster bridge it is; the browser keeps drawing the receipt, which is what makes Persian reliable
  across vendors.
- Cloud relay, remote printing over the internet, multiple users or roles.
- A per-model ESC/POS capability profile database (`escpos-printer-db`); raster does not need it.
- Automatic network scanning (mDNS/SNMP). Network printers stay a validated manual entry.
- Admin elevation. Nothing in 1.0 needs privileges: install, menu entry, autostart and settings are
  all per-user, so Ledger's elevation layer has no counterpart here.

**Anti-goals** — this would be a failure even if it shipped: a second design language; an update
button that can leave a half-installed app with no way back; printing that hangs the UI; a settings
write that loses the shop's origins; a "paper out" that looks like success; a Persian receipt that
is shaped or ordered wrong.

## 4. Constraints

- Two independent git repos; no shared workspace or package between the two apps (each is its own
  repo, cloned as a submodule of the super-repo). Any shared code is a copy, not an import.
- Tauri updater is the supported update path and **requires a signing key**; the private key and
  password must be generated by the owner and stored as CI secrets. Until that exists, updates
  cannot be verified, so the release workflow must fail rather than publish an unsigned update.
- In-app install on Linux is AppImage-only. `.deb`/`.rpm` are owned by the package manager, and the
  updater must say so instead of pretending.
- No Apple developer account in 1.0 (hence macOS deferred). No Windows code-signing certificate:
  the installer will show SmartScreen's "unknown publisher" once; the Guide says so.
- The app must stay usable with no internet: printing is local, update checks degrade quietly.
- Persian is the first language and the layout is RTL; every screen must still be correct in English.

## 5. Approaches considered

**A. Port the design layer into this app, keep the Rust core, add modules (chosen).**
Copy the Ink & Brass tokens, utilities, layout, and the handful of components/composables the
console needs into `thermal-printer-app`, adapting them for RTL and for this domain; keep and extend
the existing Rust core. Cost: some duplicated UI code between two experiments. Buys: the app is
self-contained, the sibling can evolve without breaking it, and every screen can be shaped around
printers rather than payments.

**B. Extract one shared UI package used by both apps.** Rejected: there is no workspace between two
independent repos; a package means a third repo or submodule, a version-bump dance for both
products, and a change made for a printer can break a shipping payment app. The duplication is a
few hundred lines of CSS and a dozen small components — cheaper than the coupling.

**C. Restyle the current light theme to look "similar".** Rejected: the brief is explicit, and the
difference is structural (no sidebar pattern, no shared components, no page grammar), not a palette.

**D. Rewrite the app from scratch.** Rejected: the Rust core is the valuable, tested part — origin
guard, queue, idempotency, raster, transports. A rewrite would discard correctness to gain nothing.

**Update mechanism:** Tauri updater (A) over porting Ledger's self-replacing engine (B). Ledger's
engine exists because it must install and supervise a background *service* and stop it mid-sale;
this app has no service to supervise, and Tauri's updater is signed, cross-platform, and maintained.
Ledger's engine is read for its *lessons* (never leave a changed-but-unusable install; keep the
previous copy; tell the operator each step), which the design carries over.

**A newer download *is* the update.** An AppImage is a single file, so a person who downloaded a
release has already done the only expensive step; running it must make it the installed copy, or the
app asks for the same download twice. At start the running image is compared with the installed one —
by the version recorded beside it, and by the files' age for an install that predates the record —
and an older copy is replaced through a staging file, the previous image kept as `.previous` and the
launcher rewritten. A build older than the installed one is left alone — once the installed version is
recorded beside the copy, which every launch of the installed app does — so re-running last month's
file does not downgrade the app. A check that fails on a reset connection is retried a few times under
a bounded timeout: on a network that resets connections, one silent attempt per six hours is a way to
never hear about a release.

## 6. The design

### 6.1 Product shape

One window, one sidebar, six screens. Persian-first, RTL, English by toggle. Everything the app can
do is reachable from the sidebar; the tray carries the three things a counter needs without opening
the window (open, print test page, check for updates, quit). Guide is part of the product, not a
README.

```
┌───────────────┬──────────────────────────────────────────────────────────┐
│ brand         │  kicker · 01                                             │
│ داشبورد       │  Display title                                           │
│ چاپگرها       │  lede                                                    │
│ کارها         │  ┌──────────┐ ┌──────────┐ ┌──────────┐                  │
│ دسترسی سایتها │  │ API      │ │ default  │ │ version  │  status band     │
│ تنظیمات       │  └──────────┘ └──────────┘ └──────────┘                  │
│ راهنما        │  checklist · printers · recent jobs                      │
│ API Docs ↗    │                                                          │
│               │                                                          │
│ ● API serving │                                                          │
│ :4381         │                                                          │
│ v1.0.0        │                                                          │
│ [فارسی][EN]   │                                                          │
└───────────────┴──────────────────────────────────────────────────────────┘
   toasts bottom-left (RTL-aware) · dialogs centered · version notice above content
```

### 6.2 Visual system

Copied from Ledger POS, unchanged in spirit:

- **Tokens:** ink `950/900/850/800/700/600`, paper `#e9e4d8` + dim/mute, brass `300–600` as the
  single accent, ok/warn/danger/info signals, line/line-bright.
- **Type:** Fraunces Variable for display (SOFT/WONK), Space Grotesk Variable for UI, JetBrains Mono
  for addresses/JSON, Vazirmatn Variable as the Persian face for all three.
- **Surfaces:** `.glass` gradient panel with hairline border and layered shadow, `.glass-inset` for
  wells, `.hairline` dividers, brass glow on hover only.
- **Grammar:** `.kicker` (letterspaced small caps) + `.display` title + lede, `PageHeader`,
  `SectionHead`, `GlassCard`, `StatusPill`, `.dot` with pulse, `.data-label`, `.btn-primary` /
  `.btn-ghost` / `.btn-danger`, `.field`, `.code-block`, `details.disclosure`.
- **Motion:** page fade/rise, staggered `[data-reveal]` on mount, toast slide; all suppressed under
  `prefers-reduced-motion` and `fx-lite`.
- **`fx-lite`:** auto-detected (software GL, ARM/Pi, ≤4 cores) with a Settings override; solid panels,
  no blur/glow, spinners kept. This matters because 1.0 supports arm64 counters.
- **RTL rules:** logical properties only (`border-e`, `ms-*`, `text-start`); the sidebar sits on the
  right in Persian; directional icons (arrows, chevrons) flip with `dir`; addresses, ports, IDs and
  JSON are always `dir="ltr"`; digits and dates localized (Persian digits + Jalali in `fa`, Gregorian
  in `en`), storage always UTC.

### 6.3 Screens

| Screen | Purpose | Content |
| --- | --- | --- |
| **داشبورد** `/` | Is it working, and what next? | Page header; three status cards (API address + copy, default printer + live state, version/uptime/update); getting-started checklist that ticks itself (printer chosen, test page printed, first site allowed, first real print received); printers strip with per-printer test and Persian sample; last 8 jobs; update notice |
| **چاپگرها** `/printers` | Choose and verify the hardware | In-use printer cards (label, id, connection, width, default, live state, test, sample, edit, remove); "find printers" grouped by connection; manual add (kind, name/address/port+baud, width 58/80/custom); shared print defaults (mode, threshold, cut, feed) |
| **کارها** `/jobs` | What happened, exactly | Filter by state/printer/site, search by `job_id`, Jalali time, rows/bytes, expandable JSON record, sandbox preview path, clear history (console only) |
| **دسترسی سایتها** `/access` | Who may print | Allowed origins with add/remove and validation, why each refusal happens, copy-ready `fetch` and `curl` snippets, Chrome local-network note, link to Swagger |
| **تنظیمات** `/settings` | The machine and the app | Language, appearance/`fx-lite`, autostart (reflects the OS), port (applies at once, in place), update channel + check now + auto-check, install-to-menu (AppImage), password lock + idle minutes, diagnostics export, backup/restore/reset, about |
| **راهنما** `/guide` | Teach the shop | Install per system, connection table, paper widths, what each job state means, allowed sites and the Chrome prompt, two printers, updating, troubleshooting (paper out, offline, port busy, origin refused, antivirus), headless `printd`, full API reference with this machine's real address |

Every screen defines: loading skeleton, empty state with the next action, error state with the fix,
and a `role="status"`/`aria-live` line for anything that changes while the user watches.

### 6.4 Updates (mandatory in 1.0)

- **Engine:** `tauri-plugin-updater`, signed (minisign). Endpoint:
  `https://github.com/vhidvz/thermal-printer-app/releases/latest/download/latest.json`.
  `createUpdaterArtifacts: true`; `pubkey` in `tauri.conf.json`; private key + password in GitHub
  secrets. A release build without the key fails.
- **When:** once ~10 s after start, then every 6 h, plus "بررسی کن" in Settings; auto-check can be
  turned off. A dismissed version is not offered again until a newer one exists.
- **What the operator sees:** the version, release date, notes (from `latest.json`), size, and two
  buttons — *همین حالا بهروزرسانی کن* / *بعداً*. During install: a step list with progress and the
  current step in plain words. After: *برنامه دوباره باز میشود* (Windows: the app exits by itself and
  the installer finishes; Linux AppImage: replaced in place, then relaunch).
- **Failure:** the dialog stays open with the reason, *تلاش دوباره*, and *بارگیری دستی* (opens the
  release page). The running version keeps working; nothing half-installed is left behind by the
  updater, and the previous AppImage is copied to `<name>.previous.AppImage` before replacement so a
  bad start has a manual way back (Guide names the file).
- **Package-manager installs:** when `APPIMAGE` is absent (`.deb`/`.rpm`), the app shows "نسخهٔ X
  منتشر شده" with the release link and the exact `apt`/`rpm` command — it does not attempt an
  in-app install it cannot perform. On Windows the in-app path is the NSIS installer (per user, no
  elevation), `installMode: passive`.
- **No internet / private registry:** the check fails quietly with a timestamp and a retry; printing
  is never affected.
- **While printing:** update install waits for the queue to be idle (up to a few seconds, then the
  dialog says a job is in progress) so a receipt is never cut off by a restart.

### 6.5 Install and first run

- **Windows:** **NSIS only** in 1.0 (`.exe`), installed per user with no UAC prompt; menu entry,
  starts at login (default on), hides to tray. MSI is not built: two installer families would mean
  two install locations and an update that quietly adds a second copy. `targets` becomes
  `["nsis", "appimage", "deb", "rpm"]` and `updaterJsonPreferNsis` is set.
- **Linux:** AppImage is the recommended path; `.deb`/`.rpm` for managed machines. The AppImage runs
  from wherever it was downloaded and enables autostart at its own path. Settings offers **نصب در
  منوی برنامهها** (AppImage only): copies to `~/.local/bin/thermal-printer.AppImage`, writes the
  `.desktop` entry and icon under `~/.local/share`, re-points autostart at the installed file, and
  tells the operator to open it from the menu next time. Removing the menu entry is the same button
  in reverse and deletes exactly those files, never the settings.
- **Headless:** `printd --settings <path>` unchanged, documented for systemd user services.
- **First run:** the console opens (unless `--hidden`), the checklist is empty, the Guide is one
  click away, and the app says once — via the version notice — that it is now 1.0 and what moved.

### 6.6 App lock (optional)

Off by default. A password (≥6 characters, Argon2id hash in settings, never the plain password)
unlocks changing settings, install/remove, update install, reset and quit from the console. A lock
pin sits beside the brand (as in Ledger); idle auto-lock after a configurable 15 minutes default;
unlock dialog with the same visual. Printing and status stay available while locked — the counter
must not stop selling tickets because someone locked the console. Recovery is honest: the Guide
documents that removing the `auth` block from `settings.json` clears the lock, so this deters a
passer-by; it is not encryption.

### 6.7 Printers: connections, discovery, state

| Connection | Name to enter | Answer | New in 1.0 |
| --- | --- | --- | --- |
| Windows installed printer | its Windows name | `SPOOLED` | discovery already; add status "unknown" honestly |
| CUPS queue (Linux) | the queue name | `SPOOLED` | same |
| Device file | `/dev/usb/lp0` | `SENT` | discovery broadened (`/dev/usb/lp*`, `/dev/lp*`) |
| **Serial** | `COM3`, `/dev/ttyUSB0`, `/dev/ttyACM0` | `SENT` | **new transport** (`serialport` crate): 8N1, baud selectable (9600 default), flow `none`/`xon-xoff` (default)/`rts-cts`, DTR/RTS asserted |
| Network | `192.168.1.50:9100` | `SENT` | entry validated by a TCP connect before saving |
| Sandbox | a folder | `SANDBOXED` | unchanged |

- **State per printer:** ESC/POS `DLE EOT` (real-time status) over device, network and serial gives
  paper-out, cover-open, offline, drawer; spooler and CUPS report **unknown** rather than a guess.
  The **core** reads it, not the console: a 5-second cache serves reads, and a background poller
  refreshes the default printer every 30 s. A status query takes the printer's connection turn only
  if it is free (`try_lock`); if a print holds it, the cached value is returned marked stale. Status
  never queues ahead of a receipt and never interleaves bytes with a job.
- **Two lists, not one:** `GET /api/v1/printers` stays the OS-discovered list (no status — a
  discovered printer has no configured target); the configured printers and their state are
  `health.printers` and the new `GET /api/v1/printers/status`.
- **Connection test** that does not waste paper: `POST /api/v1/printers/test` takes either
  `{ "printer": "<configured id>" }` or `{ "kind": "...", "name": "..." }`, opens the transport, asks
  for status, and reports reachable / no answer / refused. Spooler and CUPS are tested by opening
  the queue. Console only.
- **Print width:** 58 mm (384), 80 mm (576), or a custom dot count. A wider image is scaled keeping
  aspect; a narrower one is centred; if the source is more than 10 % off the configured width the
  job record and the console say so, so a wrong setting is visible instead of silent.
- **Two printers** keep their own queues and print simultaneously; a shared connection keeps one
  turn (already true) — 1.0 keeps this and says it in the Guide.

### 6.8 The API in 1.0

Everything in 0.1 keeps working. Additions (all additive):

| Route | Change |
| --- | --- |
| `GET /api/v1/health` | adds `uptime_secs`, `package` (`appimage`/`linux-package`/`windows`/`dev`); its `printers[]` gain `status`, `status_at`, `status_stale` |
| `GET /api/v1/printers` | unchanged: the OS-discovered list, no status |
| `GET /api/v1/printers/status` | new, allowed origins: configured printers with `status` (`ready`/`paper-out`/`cover-open`/`offline`/`unknown`), `at`, `stale`, `detail` |
| `POST /api/v1/printers/test` | new, console-only: reachability without printing; accepts a configured id or a kind+name |
| `POST /api/v1/print` | unchanged shape; **fix:** a `job_id` whose earlier attempt *failed* prints on resend instead of returning the failed record; records gain `origin` and `width_warning` |
| `GET /api/v1/jobs` | records gain `origin`, `width_warning`; history survives restart |
| `GET /api/v1/diagnostics` | new, console-only: version, OS/arch/package, settings with the password hash removed, per-printer test result, log tail |
| `DELETE /api/v1/jobs` | new, console-only: clear history |

Idempotency stays 10 minutes and global across printers. Origin guard, host guard, JSON-only and the
5 MB body limit stay exactly as they are. `GET/PUT /api/v1/settings` keep their shape for the
browser dev server and `printd`; the password hash is never serialized, and once a password exists
the desktop no longer writes settings over HTTP, so `PUT` answers `423 LOCKED` there (§6.13).

### 6.9 State, logs, migration

- `settings.json` gains `schema_version: 1`, `auth { hash, idle_minutes }` (the hash is written but
  never serialized to an API response), `appearance { reduced_effects: "auto" | "on" | "off" }`,
  `update { auto: bool, channel: "stable", last_checked, dismissed_version }`,
  `install { menu_entry: bool }`, and per-printer `baud` and `flow` (`none`/`xon-xoff`/`rts-cts`)
  for serial. Written atomically (temp + rename), a `.bak` kept when the previous file parsed.
- `jobs.json` keeps the last 200 records (atomic), loaded at start; timestamps UTC. Each record
  carries `job_id`, state and origin, and on start the 10-minute idempotency index is rebuilt from
  it — a retry after an update relaunch finds the job instead of printing a second receipt. Only
  *successful* attempts are indexed, so a failed one can be retried with the same `job_id`.
- **Backup / restore / reset** are defined, because the printer and site lists are configuration a
  shop cannot retype: backup writes `thermal-printer-backup-<date>.json` with settings only (never
  the password hash); restore validates `schema_version`, shows what will change, and keeps `auth`
  and `install`, which belong to this machine; reset offers *print defaults only*
  (mode/threshold/cut/feed/port/appearance) and *all settings* (also printers and origins), names
  what will be kept and lost before confirming, and never clears the password as a side effect of a
  print-settings reset.
- `logs/app.log` via `tracing-appender`, daily, 7 kept, for diagnostics.
- **Migration 0.1 → 1.0:** `schema_version` absent means 0.1; the single `printer` becomes
  `printers[0]` with id `default` (the 0.1 code already does this), new fields take defaults, and the
  console shows a one-time notice: what changed and that settings were carried over. An unreadable
  file is preserved as `settings.json.broken-<timestamp>` and the console says where it is — never
  silently overwritten.

### 6.10 Failure paths

| Case | State after | What the person sees | What they can do |
| --- | --- | --- | --- |
| Printer offline / no paper | Job `FAILED`, nothing half-printed, queue moves on | State pill turns red; the job row says why; the printer card says "کاغذ تمام شده" | Fix the printer, resend; the same `job_id` works because failed attempts no longer block |
| Port already in use | API not bound; the console keeps working through the in-process path (§6.13) | Banner at the top of every screen with the port and the reason | Change the port in Settings; *apply now* rebinds without a restart |
| A site not on the list | Request refused before any handler | Console explains; the site's own error carries `ORIGIN_NOT_ALLOWED` | Add the origin on the access screen (unlock if locked) |
| Settings file corrupt | Old file kept as `.broken-…`, defaults in memory | Notice with the exact path | Restore from backup, or fix the file and restart |
| Update download fails | Installed version untouched | Reason, size attempted, retry, manual download | Retry now or later; nothing changed |
| Update installed but won't start | Previous AppImage kept; Windows can reinstall | Guide's recovery section names the previous file | Launch the previous copy / reinstall |
| App killed while printing | The job in progress is recorded `FAILED` on next start; the queue is clean | Job history shows the interrupted job | Resend with a new (or same) `job_id` |
| Power loss mid-write | Settings/jobs whole (atomic) | Nothing to notice | — |
| Two tabs / double tap | Second request answers the first record | Same job id, one receipt | — |
| Weak GPU / Pi | `fx-lite` applies automatically | No blur/glow; everything still readable | Override in Settings |

### 6.11 Security and privacy

Local-only bind, origin + host guards, JSON-only print route, console-only settings/diagnostics,
5 MB limit — all kept. New surfaces: the password lock protects *changes*, never printing; the
diagnostics export redacts the password hash; logs contain origins, ports and printer names, never
image data; the sandbox preview is the only place a receipt image is stored, and it is the caller's
explicit choice. Updates are signature-verified; a failed verification is refused with the reason.

### 6.12 Localization and Persian specifics

Persian-first, RTL, with English at parity for every string added in 1.0. Times: Jalali with Persian
digits in `fa`, Gregorian in `en`, `Asia/Tehran`, storage UTC. Arabic `ي`/`ك` in entered names and
origins are normalized for display and matching; origins are compared ASCII-case-insensitively with
a trailing slash ignored. Addresses, ports, printer IDs, JSON and `job_id` are `dir="ltr"`. No
Persian in code or Markdown.

### 6.13 The console's data path — and the settings screen when the API is down

The console is not only an API client. Settings, lock, diagnostics, install and update are
app-local, and they must keep working when the API is exactly what failed.

- **Through Tauri commands, in-process and always:** `console_settings_get`, `console_settings_put`,
  `auth_*`, `diagnostics_export`, `install_*`, `update_*`, `api_restart`. They use the same
  `SettingsStore` and lock as the API, and require an unlocked session when a password is set. This
  is also what makes the lock real: a UI-only lock is a suggestion.
- **Through HTTP, the product's own contract:** health, printers, printer status, test, print, jobs.
  If the API is down the console says so and points at the port setting; it does not pretend the
  printer state is known.
- **`api_restart`** changes the port in place: the old listener shuts down through a watch channel
  and a new one is bound, so *apply now* does not require quitting the app.
- **Browser dev server** (`pnpm dev`) has no Tauri commands; there `useApi` falls back to the HTTP
  settings routes, which is why they stay.

## 7. Testing and verification

- **Rust unit tests** (kept and extended): serial target parsing, baud and flow mapping, `DLE EOT`
  parsing per byte, printer status mapping, `job_id` retry-after-failure and rebuild-from-disk,
  jobs persistence round-trip and atomicity, settings migration 0 → 1, backup/restore/reset scope,
  update package detection, console settings command while the API is unbound, rebind on port
  change, origin/host guards unchanged, width-warning threshold.
- **Headless integration test** (`scripts/smoke.mjs`): start `printd` with a temp settings file and
  the sandbox transport, then health → add printer → print → jobs → diagnostics, asserting the
  contract. Runs on Linux and Windows in CI; no hardware needed.
- **Release scripts with tests**, ported and adapted from Ledger: `scripts/release.mjs`
  (`--check`, `--check-tag`, `--notes`) with `node --test`, plus the AppImage checks (no bundled
  `libwayland`, real `AppRun`) and a spec for them.
- **Frontend:** `pnpm generate` must pass; a `nuxt typecheck` step where practical; a manual
  verification checklist in the Guide's contributor section for the things no test can prove
  (a real printer, RTL layout in both languages, the update dialog).
- **Definition of done for 1.0:** all CI green on Linux x64, Linux arm64 and Windows; the smoke test
  green on all three; a signed draft release whose AppImage installs, prints a test page, updates to
  itself (version bump in a scratch repo is acceptable evidence), and rolls back to the kept copy.
  (arm64 dropped 2026-12-08 — *Release and distribution* below.)

## 8. Release and distribution

- Version `1.0.0` in `package.json`, `Cargo.toml`, `tauri.conf.json`; CHANGELOG entry with the
  `@vhidvz` signature; `latest.json` + `.sig` attached to a **draft** GitHub release; publish by
  hand after a look.
- CI matrix: `ubuntu-22.04`, `ubuntu-22.04-arm` (confirmed hosted runner; a real Pi still gets the
  manual check), `windows-latest`; `cargo test`, `clippy -D warnings`, `pnpm generate`, script tests,
  smoke test, AppImage checks.
- **2026-12-08: the arm64 target is dropped.** The `ubuntu-22.04-arm` runner's `ports.ubuntu.com`
  mirror serves a `jammy-updates` index whose `gst-plugins-base1.0` packages return 404, so the job
  cannot install its system libraries (twice in a row, exit 100). The owner ruled arm builds out
  rather than pin or patch the mirror. Releases carry x86_64 only and `latest.json` has no
  `linux-aarch64` entry; a real Pi is no longer a supported install.
- Required secrets: `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The owner
  generates them (`pnpm tauri signer generate`); the public key is committed in `tauri.conf.json`.
  Losing the private key means no further updates for installed copies — the Guide says so.
- Windows installer is unsigned in 1.0 (SmartScreen warning documented). macOS artifacts are not
  produced.

## 9. Migration and compatibility

0.1 settings load and become 1.0 settings with a notice; 0.1 clients (same routes, same payloads)
keep printing without change; the new fields are additive and optional. A 1.0 settings file opened
by 0.1 is not supported — the app refuses rather than guessing (documented). No database.

## 10. Risks and unknowns

- **ARM64 builds** run natively on `ubuntu-22.04-arm` (confirmed hosted); a Pi is still needed for
  the real-hardware check the smoke test cannot do.
- **Serial printers are only as good as their drivers**; Windows COM ports can disappear on sleep.
  The transport reports failures; the UI says to reconnect.
- **`DLE EOT` is optional in the standard**; some cheap printers never answer. The design reports
  "unknown" instead of inventing a state — acceptable, but the operator may see "unknown" often.
- **Update signing key ownership** is the one thing the builder cannot supply; it is a release
  prerequisite, not a code task.
- **Windows unsigned installer** warnings will cost some trust; documented in the Guide.
- **The two apps will drift** if one changes its design tokens. Accepted (approach A); the Guide's
  contributor note says the tokens are copied, not shared.

## 11. Left to the builder

Exact component decomposition and file layout; the wording of every Persian string (within the voice
above); the precise visual spacing; which icons; the internal shape of the update and status modules;
how the checklist detects "first real print" from job origins; test names. The builder may merge
screens only with a stated reason — the six-screen structure is the contract.

## 12. Calls I made as the builder (checks to make while reading)

1. Adopt Ledger's tokens wholesale rather than invent a printer-specific palette; brass replaces the
   current crimson, and crimson is not kept as a second accent.
2. Six screens, with **دسترسی سایتها** split out of Settings, because origins are the one thing a
   shop changes when a site moves and it deserves its own screen.
3. Tauri updater over Ledger's custom engine; the previous AppImage is kept, but there is no
   transactional boot screen, because there is no service to supervise.
4. Serial as the only new transport; USB-direct and Bluetooth-as-a-transport are deliberately out.
5. Optional password lock, printing always available while locked.
6. Self-install only as an explicit Settings action, AppImage only, no boot-mode machinery.
7. Job history persisted (200) and a `FAILED` attempt no longer blocks a retry with the same
   `job_id` — both are correctness fixes, not features.
8. `fx-lite` auto-detection is in 1.0 because arm64 counters are a supported target.
9. App-local state (settings, lock, diagnostics, install, update) goes through Tauri commands, and
   the print API through HTTP — so the settings screen survives the API being down, which is the
   one failure it exists to repair. A port change rebinds in place instead of demanding a restart.
10. Windows ships **NSIS only**; MSI would put a second copy on disk beside an NSIS update.
11. Printer status is read and cached by the core, under a try-lock on the printer's connection, and
    the discovered list stays separate from the configured list rather than carrying a state that
    does not apply to it.
12. The lock is enforced in the Rust commands, the hash is never serialized, and HTTP settings
    writes are refused once a password exists.
13. Serial printers get selectable flow control (XON/XOFF by default) and asserted DTR/RTS, because
    a raster receipt at 9600 baud can overflow a printer with no handshake.
14. The idempotency index is rebuilt from `jobs.json` on start, so an update relaunch cannot print a
    second receipt for a retried `job_id`.
15. Backup never contains the password hash; reset defaults to keeping printers and origins, and
    never clears the password as a side effect.

## 13. 1.1, phase 1: per-printer print settings, fixed ids, no loss on a downgrade

1.1 makes the console a setup tool for the technician. Its first landing changes only the core, and
the 1.0 console keeps working on it. This section records the decisions that stay true after the
working design is gone.

### 13.1 Print settings per printer (settings schema 2)

- Each printer carries `print: { mode, threshold, cut, feed_lines }`. A print takes each value from
  the request first, then from the printer, then from the global fields. The test page uses the
  printer's `cut` and `feed_lines`, so the technician sees the cut they set.
- **Migration 1 → 2** happens in memory when the file loads: every printer without `print` gets the
  global values, so nothing prints differently. Nothing is written until the first save.
- **`PUT /api/v1/settings` merges `print` by printer id.** A printer sent without `print` keeps its
  stored settings, so a client that does not know the field cannot wipe them. A printer it adds
  without `print` gets the shared values. No file this version writes holds a printer without
  `print`, because that would look like a file an older version saved.
- **Changing only the global fields still works the way it did in 1.0.** The 1.0 console sends each
  printer back as it read it, plus the edited global fields. Every printer whose settings still equal
  the old global values follows the change. A printer with settings of its own keeps them.
- "Reset print settings" resets every printer's print settings as well as the global fields.
- The test page uses each printer's `cut` and `feed_lines`. This applies both from the console and
  from the tray.

### 13.2 Printer ids never change

- An id is derived once, when a printer is added through the printer commands: the Latin letters
  and digits of the label, joined by `-`. A label with no Latin letter (Persian, or digits only) gets `printer-N`. A taken id gets `-2`,
  `-3` and so on, always within 32 characters. Existing ids are never rewritten.
- The console's printer commands (`printer_create`, `printer_update`, `printer_remove`,
  `printer_reinstate`) are Tauri commands, and they are refused while the console is locked.
  - A change carries no id; a body that names one is refused.
  - Removing a printer returns what Undo needs: the printer, its position, and whether it was the
    default.
  - Undo puts the printer back under the same id, unless another printer took that id in the
    meantime.
- One gap stays open until the new console replaces the 1.0 screens: `PUT /api/v1/settings` and
  `console_settings_put` still accept a changed id, because the 1.0 console edits ids there.
- Labels are stored with the Persian forms of yeh and kaf (ی, ک).
- The printer commands and the settings save go through one function. It takes the write lock, works
  on a copy, validates and saves, and only then makes the copy current. On any error, nothing changes
  in memory or on disk. Reset, restore, the password and the update check still write without
  holding that lock (as in 1.0), so in rare cases a change made at the same moment can be lost.

### 13.3 Going back to 1.0.3 loses nothing

- **The global fields always hold the default printer's settings** (the first printer's when no
  default is set). 1.0.3 knows only the global fields, so it prints that printer exactly as 1.1 did.
- **`printer-profiles.json`** sits beside `settings.json`. It holds `{ written_by, global, profiles }`,
  where each profile is `{ print, kind, name }`: a printer's settings and the connection they were
  set for. It is written before the settings on every save, both atomically, and put back as it was
  if the settings write then fails. 1.0.3 never reads or writes it.
- **The first save keeps the file it replaces**, once: a 1.0 file as `settings.json.1.0.bak`, a 0.1
  file as `settings.json.0.1.bak`. Neither copy is ever overwritten.
- **Upgrading again.** A printer without `print` means an older version saved the file. This applies
  to a version-2 file, and to a version-1 file that has a `printer-profiles.json` beside it.
  - If the file's global values still equal the sidecar's, each such printer gets its settings back
    from the sidecar (`restored`). That happens only for the printer they were set for: the same id
    on the same connection, or the same connection under a new id (the 1.0.3 console can rename an
    id). Two cases keep the shared values and are named in the notice: a printer whose id was reused
    for another device (1.0.3 hands out the lowest free `printer-N`), and a printer the sidecar does
    not know. An entry no printer took is copied to `printer-profiles.unmatched-<UTC stamp>.json`.
  - If they differ, print settings were changed under 1.0.3, and that newer change stands. The
    sidecar is copied to `printer-profiles.superseded-<UTC stamp>.json` (`superseded`).
  - If the sidecar is missing, the printers keep the global values (`no_sidecar`). An unreadable
    sidecar is copied to `printer-profiles.json.broken-<stamp>` and treated as missing.
  - The version notice names the printers concerned and where any earlier settings are kept.
- **No step deletes or overwrites a kept file.** A copy is made only if an identical one is not
  already kept, and a name already in use is never reused.
- **Gate:** `node scripts/downgrade-roundtrip.mjs --old <printd built from v1.0.3> --new <printd>`
  runs four cases on a fresh folder:
  - *restore*: 1.0.3 prints and saves, then 1.1 brings back each printer's settings.
  - *supersede*: 1.0.3 changes the shared threshold, then 1.1 prints every printer with it and keeps
    the earlier settings aside.
  - *rename*: 1.0.3 renames an id, and the printer gets its settings back by its connection.
  - *reuse*: 1.0.3 points an id at another device, which keeps the shared values while the earlier
    settings are kept aside.
  The gate exits 1 if `--old` writes per-printer settings.

## 14. 1.1, phase 2: the Landau contract, and console access the core enforces

The second landing is also core-only. Every route a web page uses keeps its 1.0.3 meaning; what
changes is who may reach the console's own operations.

### 14.1 What a print answers

- **Width cap.** `width_dots` in a print or test-page request must still be 8–2048 (refused with
  `BAD_REQUEST` otherwise, as in 1.0); within that, it can lower the printer's width, but never
  raise it. A wider request prints at the printer's width, scaled to fit, and the record's
  `width_warning` says `asked for 576 dots; this printer prints 384 — scaled to fit`. Before this, a
  576-dot raster went to a 384- or 512-dot head, and what printed was undefined. A narrower request
  behaves exactly as in 1.0.
- **`replayed`.** The print answer is the job record plus `replayed`. It is `true` when a repeated
  `job_id` is answered from the earlier print, whether that print had finished or was still printing,
  and `false` for a new print or a retry after a failure. The stored record and `GET /api/v1/jobs`
  are unchanged; the test page's answer is unchanged.
- **The Landau contract is a test.** `landau_contract` sends Landau's exact calls and checks their
  answers:
  - health from `https://landau.ir`: `ready`, `default_printer` and `printer.width_dots`;
  - a print with `image`, `width_dots`, `copies` and `job_id`, answering `at`, `printer` and
    `replayed`;
  - the same print again, answered from the first, with the same `at`;
  - 576 dots sent to a 512-dot printer, scaled to fit;
  - an origin not on the list, refused with `ORIGIN_NOT_ALLOWED`.

  `scripts/smoke.mjs` makes the same calls against a running `printd`. A change that breaks Landau
  fails the build.

### 14.2 Console-only routes need the console token

- An `Origin` header is something any local program can leave out or forge, so it is no longer the
  only gate. Each launch generates a console token: 32 bytes from the operating system, as 64 hex
  characters. It is held in memory and written to `console.token` beside `settings.json`, through a
  temporary file renamed into place and owner-only (0600) on Unix.
- The file is written only once the launch holds the API's port. A second launch on the same folder
  cannot bind, so it never replaces the token the running one answers to. That covers the app
  opened twice, which the single-instance plugin ends during start-up, and `printd` started beside
  the app. When the app quits, it removes the file only if the file still holds its own token. A
  file left by a crash holds a dead token, and the next launch that serves replaces it.
- Settings, diagnostics, clearing the history and the connection check accept a request only if it
  passes the 1.0 origin rule (the console's own origin, or none) **and** carries the token in
  `x-console-token`, compared in constant time. A web page holding the token is still refused.
- Printing, the test page, health and the printer list never ask for the token, so no website changes.
- `printd` logs where the token file is, never the token. The smoke and simulate scripts read the
  file, and so does the downgrade gate.
- The console in a plain browser (development) takes the token from `?token=` and keeps it for the
  tab. CORS now allows DELETE, so that console can clear the history; before, the browser's preflight
  check stopped it.

### 14.3 App commands are granted, not open

- The build declares every command the app registers in its app manifest (`build.rs`). With a
  manifest, Tauri refuses any command a window has not been granted.
- `capabilities/default.json` grants every command to the `main` window only. No capability names a
  remote URL or another window.
- Two tests keep this true:
  - `scripts/capabilities.spec.mjs` keeps the three command lists in step and checks the window and
    frontend settings.
  - `only_the_main_window_reaches_the_app_commands` builds the app on Tauri's mock runtime with the
    real compiled permissions. Every command reaches the console window, and none reaches another
    window or a web page's URL.
- The connection check and clearing the history are commands in the app: `printer_check` and
  `jobs_clear`.
  - `printer_check` takes `{ printer }` or `{ target }`. A draft is checked exactly as given,
    including a serial printer's speed and handshaking; the HTTP route still checks a draft at 9600
    baud with XON/XOFF, as in 1.0.
  - Both run through the queue's opener and take the printer's turn.
  - `jobs_clear` needs the console unlocked. A check works while the console is locked.

### 14.4 The API's default port is 4381

- 1.0 listened on 14380 by default; 1.1 listens on 4381. IANA lists 4380-4388 as unassigned. Public
  port lists name games on UDP 4380 (Steam among them) and nothing on 4381. The port is below the
  temporary-port ranges of Linux (32768 and up) and Windows (49152 and up).
- 1.0 (schema 1) and 0.1 wrote their default into every settings file, so 14380 in such a file is
  read as that default and moves to 4381 when the file loads. Any other port stays. So does 14380 in
  a file 1.1 wrote (schema 2): there it was set on purpose, for example for a page still on 1.0's
  address.
- Going back to 1.0.3 does not bring 14380 back. 1.1 saves soon after it starts: a successful update
  check, about 10 s after the console opens, saves the settings. 1.0.3 then listens on 4381. Its
  Settings can set 14380 again, or `settings.json.1.0.bak`, which the first save keeps, can be copied
  back.
- The port stays a setting, for a machine where another program holds 4381.
- Landau's production chart leaves `printer.bridgeUrl` empty. Once it is set, it should be
  `http://127.0.0.1:4381`. Landau's e2e suite 17 still assumes 14380; that is for Landau's own plan.
- `a_saved_old_default_port_moves_to_the_new_one`, `a_port_14380_chosen_under_1_1_is_kept` and
  `a_port_chosen_on_purpose_is_kept` pin the move. `scripts/default-port.spec.mjs` keeps the console's fallback addresses on the same port.
