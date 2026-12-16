# Thermal Printer

Print a web page's receipt on the shop's **thermal printer** with one press — no print dialog, and
Persian text exactly as the browser drew it. The page renders the receipt as a PNG and sends it to
this app's **local REST API**; the app turns the pixels into ESC/POS raster commands and sends them
to the printer.

Built for Landau's counter sale and usable by any web page you allow. Most shops run **Windows with a
USB printer**: that path goes through the Windows print spooler in RAW mode, so any ESC/POS printer
installed in Windows works (Xprinter, Sewoo, Bixolon, Epson TM and their kin). On Linux the AppImage
adds itself to the menu; the same API also runs headless as `printd`.

![The Overview screen: API status, the default printer, the getting-started checklist and recent jobs](docs/overview.png)

_The Overview screen._

## What 1.0 brings

- A console in the **Ledger POS** design language: dashboard, printers, jobs, allowed sites, settings
  and a guide — in English, while printed receipts keep the page's Persian text exactly as drawn.
- **Signed in-app updates** that wait for a quiet queue and keep the previous AppImage.
- **Serial printers** (`COM3`, `/dev/ttyUSB0`, `/dev/ttyACM0`) with speed and flow control.
- **The printer's real state** — paper out, cover open, offline — over network and serial.
- An optional **console password** and an idle auto-lock; printing never waits on it.
- Windows x64, Linux x64 and **Linux arm64** (Raspberry-Pi-class counters).

## Install

Download the file for your system from the
[GitHub releases](https://github.com/vhidvz/thermal-printer-app/releases) — `setup.exe` for Windows,
`.AppImage`, `.deb` or `.rpm` for Linux.

- **Windows:** run the NSIS installer. It installs per user, starts at login and waits in the tray.
- **Linux, AppImage (recommended):** make it executable and open it, then **Settings → Add to the
  applications menu**. From then on launch *Thermal Printer* from the menu; autostart follows that
  copy. A newer AppImage you download later installs itself over that copy as soon as you run it,
  so a new version never has to be installed twice.
- **Linux, deb/rpm:** install with the package manager; it writes the menu entry itself. Updates for
  these builds come from the package manager, not from inside the app.

1. Connect the USB printer (install its driver on Windows).
2. Open **Printers**, choose it, and set the paper width: 58 mm (384 dots) or 80 mm (576 dots).
3. Press **Test page**, then **Persian sample**.
4. The first time a site prints, Chrome asks whether it may reach devices on the local network —
   choose **Allow**.

## The API

It listens on `http://127.0.0.1:4381` (127.0.0.1 only; the port is a setting). 1.0 listened on 14380:
an install updated from 1.0 moves to 4381 unless someone chose another port, and a page still on
14380 needs its address changed, or the port set back to 14380 in Settings. OpenAPI and a try-it
page: `http://127.0.0.1:4381/api/docs`.

| Route | What it does |
| --- | --- |
| `GET /api/v1/health` | version, uptime, where a print would go, and the last known state per printer |
| `POST /api/v1/print` | prints a PNG; answers the job record and `replayed` |
| `POST /api/v1/test` | prints the drawn test page |
| `GET /api/v1/printers` | the printers this machine offers |
| `GET /api/v1/printers/status` | the configured printers' state |
| `POST /api/v1/printers/test` | opens a printer without printing (console only) |
| `GET /api/v1/jobs?limit=` | recent jobs, newest first; `DELETE` clears (console only) |
| `GET`, `PUT /api/v1/settings` | settings (console only) |
| `GET /api/v1/diagnostics` | the support bundle (console only) |

```js
const res = await fetch('http://127.0.0.1:4381/api/v1/print', {
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({
    image: canvas.toDataURL('image/png'), // the receipt, drawn at the paper's width
    job_id: 'C-140509-7F3K',              // repeated within 10 minutes: answers the first job
    drawer: true,                         // optional: open the cash drawer
  }),
})
const job = await res.json()
```

`POST /api/v1/print` takes `image` (base64 or a `data:image/png;base64,` URL) and, optionally,
`printer`, `width_dots`, `mode` (`text` or `photo`), `threshold`, `cut`, `drawer`, `copies` (1–5),
`feed_lines` and `job_id`.

**What the answer means.** `200` with `state`:

- `SPOOLED` — the Windows spooler (or CUPS) accepted the job.
- `SENT` — a device file, serial port or network printer took every byte.
- `SANDBOXED` — written to the sandbox folder, with a preview PNG.

`502` with `state: FAILED` and an `error` when the printer refused it. Nothing was attempted on `400`,
`403`, `409`, `413` or `415`; every refusal is `{ code, error }`. A failed attempt may be retried with
the same `job_id`; a successful one answers from the history for ten minutes, across restarts, with
`replayed: true` — the receipt was not printed again. A new print answers `replayed: false`.

**Width.** `width_dots` must be 8–2048, as in 1.0. It may lower the printer's width for one job,
never raise it: a wider request prints at the printer's width, scaled to fit, and the record's
`width_warning` says so.

**Who may print.** A web page may print only when its origin is on the list under **Allowed sites**
(by default `https://landau.ir`, `https://www.landau.ir` and `http://localhost:3105`). The server
checks the `Origin` itself, and accepts only JSON. A local program that sends no `Origin` may print.

**Console only.** The routes marked *console only* answer `403 CONSOLE_ONLY` to a web page, and to a
local program unless it sends the console token in an `x-console-token` header. Each start of the
app (or `printd`) writes a new token to `console.token` beside `settings.json` (in
`<config dir>/thermal-printer/`, below), readable by your user only, once it is serving on its port.
A second start that finds the port taken leaves the file alone. The app removes the file when it
quits, unless a later start has written its own. The app's own window does not use these routes. Printing, the test page, health and the
printer list never need the token.

```sh
curl -H "x-console-token: $(cat ~/.config/thermal-printer/console.token)" \
  http://127.0.0.1:4381/api/v1/diagnostics
```

## Connections

| Connection | Name to enter | Answer |
| --- | --- | --- |
| Printer installed in Windows | its Windows name | `SPOOLED` |
| CUPS queue (Linux) | the queue name | `SPOOLED` |
| Device file | `/dev/usb/lp0` | `SENT` |
| Serial | `COM3`, `/dev/ttyUSB0`, `/dev/ttyACM0` | `SENT` |
| Network printer | `192.168.1.50:9100` | `SENT` |
| Sandbox folder | a folder, or empty for the default | `SANDBOXED` |

A serial printer defaults to 9600 8N1 with XON/XOFF and DTR/RTS asserted; both the speed and the flow
are settings. Paper and cover state are read over network and serial; a spooler, a CUPS queue and a
device file report **unknown** rather than a guess.

## Several printers

A shop may run two printers — one at the counter, one in the store room. Each is added with a name a
page asks for (`a-z`, `0-9`, `-`, such as `counter` or `kitchen`), a label and its paper width; one is
the default. A print names its printer with `"printer": "kitchen"`; one that names none goes to the
default. Each printer has its own queue, so two print at once while each keeps its jobs in order.

## Updating

Updates are signed, come from GitHub, and are installed from **Settings → Updates**. The app waits
for the current receipt to finish, keeps the previous AppImage beside the file (`.previous`), installs
and restarts. If the new version will not start, launch the `.previous` copy and reinstall. A `.deb`
or `.rpm` install updates through the package manager; the app only announces the version.

The AppImage can also be updated by hand, which needs no second copy of the file: download the new
release and run it. If it is newer than the copy in `~/.local/bin`, it replaces that copy (keeping
the old one as `.previous`) and rewrites the menu entry, so the next launch from the menu is the new
version; a running older window says so once — quit it from the tray menu and open the app again,
since closing its window only hides it. An older download is left alone once the installed version
is recorded beside the copy, which every normal launch does, so re-running last month's file does not
downgrade the app. A check that fails on a reset connection is tried again a few times before the
console reports it, and **Check now** (and the tray's *Check for updates*) asks even when the
automatic check is off.

## Headless

`printd` runs the same API with no window, for a terminal or a systemd user service:

```sh
printd --settings /path/to/settings.json
```

The desktop app keeps its settings in `<config dir>/thermal-printer/settings.json`, its job history in
`jobs.json` beside it, and a daily log in `logs/`. Each printer's print settings are also written to
`printer-profiles.json` beside the settings, so going back to an older version and forward again loses
none of them. The file a newer version first replaces is kept once, as `settings.json.1.0.bak` (or
`.0.1.bak`).

## Build from source

Node 22, pnpm 10 and Rust, plus the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
On Linux, serial-port discovery also needs `libudev-dev` and `pkg-config`.

```sh
pnpm install
pnpm tauri dev          # the app, with the console on http://127.0.0.1:14381
cargo test --manifest-path src-tauri/Cargo.toml
node --test scripts/*.spec.mjs
node scripts/smoke.mjs  # the headless API contract, no hardware
node scripts/simulate.mjs  # a fake ESC/POS printer over a socket and a PTY
pnpm tauri build        # installers in src-tauri/target/release/bundle
```

The release needs the updater signing key: generate it with `pnpm tauri signer generate`, keep the
private key out of the repo, and add `TAURI_SIGNING_PRIVATE_KEY` (contents) and
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as repository secrets. Losing that key means installed copies can
no longer be updated.

Releases: push a `vX.Y.Z` tag; the workflow builds every installer into a draft release and checks
that `latest.json` carries all three platforms.

## Troubleshooting

- **The API is offline and the port is taken** — set another port and press **Apply now**; the
  console works even while the API cannot bind.
- **A site is refused** — add its origin under **Allowed sites**; the refusal carries
  `ORIGIN_NOT_ALLOWED`.
- **Settings were corrupt** — a `settings.json.broken-<stamp>` copy is kept and defaults are used
  until you save.
- **Went back to 1.0.3 and forward again** — each printer's print settings come back from
  `printer-profiles.json`. If the shared print settings were changed under 1.0.3, every printer
  prints with them. The earlier settings stay in `printer-profiles.superseded-<stamp>.json`, and the
  notice says so.
- **Password forgotten** — remove the `auth` block from `settings.json` and restart; the lock deters a
  passer-by, it is not encryption.
- **No paper / cover open / offline** — the printer card shows the state when the printer answers.
- **Nothing prints after Windows sleep** — reconnect the printer or restart Windows; the COM port can
  disappear.

## Design

The 1.0 design, including the decisions and their reasons, is in [docs/DESIGN.md](docs/DESIGN.md).

## License

MIT
