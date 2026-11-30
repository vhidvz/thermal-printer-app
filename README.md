# Thermal Printer (چاپگر حرارتی)

Prints a web page's receipt on the shop's **thermal printer** with one press — no print dialog, and Persian
text exactly as the browser drew it. The page renders the receipt as a PNG and sends it to this app's
**local REST API**; the app turns the pixels into ESC/POS raster commands and sends them to the printer.

Built for Landau's counter sale, and works for any web page you allow. Most shops run **Windows with a USB
printer**: that path goes through the Windows print spooler in RAW mode, so any ESC/POS printer installed in
Windows works (Xprinter, Sewoo, Bixolon, Epson TM and their kin).

## Install

Download the installer for your system from the
[GitHub releases](https://github.com/vhidvz/thermal-printer-app/releases): `.exe` or `.msi` for Windows,
`.AppImage`, `.deb` or `.rpm` for Linux. The app starts at login and lives in the tray; closing its window keeps
it printing.

1. Connect the USB printer and install its driver in Windows.
2. Open **Printers**, choose it, and set the paper width: 58 mm (384 dots) or 80 mm (576 dots).
3. Press **Print the test page**, then **Print a Persian sample**.
4. The first time a site such as landau.ir prints, Chrome may ask whether it may reach devices on the local
   network — choose **Allow**.

## The API

It listens on `http://127.0.0.1:14380` (127.0.0.1 only; the port is a setting). OpenAPI and a try-it page:
`http://127.0.0.1:14380/api/docs`.

| Route | What it does |
| --- | --- |
| `GET /api/v1/health` | `{ ok, version, printer, printers, default_printer, ready, problem }` — where a print would go |
| `POST /api/v1/print` | prints a PNG; answers the job record |
| `POST /api/v1/test` | prints the drawn test page (on `printer`, else the default) |
| `GET /api/v1/printers` | the printers this machine offers |
| `GET /api/v1/jobs?limit=` | recent jobs, newest first |
| `GET`, `PUT /api/v1/settings` | the settings — from the app's own window only |

```js
const res = await fetch('http://127.0.0.1:14380/api/v1/print', {
  method: 'POST',
  headers: { 'content-type': 'application/json' },
  body: JSON.stringify({
    image: canvas.toDataURL('image/png'), // the receipt, drawn at the paper's width
    job_id: 'C-140509-7F3K',              // repeated within 10 minutes: answers the first job, prints nothing
    drawer: true,                         // optional: open the cash drawer wired to the printer
  }),
})
const job = await res.json()
```

```sh
curl -H 'content-type: application/json' \
  -d "{\"image\":\"$(base64 -w0 receipt.png)\"}" http://127.0.0.1:14380/api/v1/print
```

`POST /api/v1/print` takes `image` (base64 or a `data:image/png;base64,` URL) and, optionally, `printer` (a printer's name; the default when absent), `width_dots`,
`mode` (`text` — a sharp threshold, the default — or `photo` — Floyd–Steinberg dithering), `threshold` (0–255),
`cut` (`partial`, `full`, `none`), `drawer`, `copies` (1–5), `feed_lines` and `job_id`.

**What the answer means.** `200` with `state`:

- `SPOOLED` — the Windows spooler (or CUPS) accepted the job. Whether paper came out is the spooler's to know.
- `SENT` — a device file or a network printer took every byte.
- `SANDBOXED` — written to the sandbox folder, with a preview PNG.

`502` with `state: FAILED` and an `error` when the printer refused it. Nothing was attempted on `400`
(`BAD_IMAGE`, `BAD_REQUEST`), `403` (`ORIGIN_NOT_ALLOWED`, `CONSOLE_ONLY`), `409` (`NO_PRINTER`), `413` (over
5 MB) or `415` (not JSON). Every refusal is `{ code, error }`.

**Who may print.** A web page may print only when its origin is on the list in **Settings** (by default
`https://landau.ir`, `https://www.landau.ir` and `http://localhost:3105`). The server checks the `Origin` itself
— CORS alone would still let a page send a `text/plain` request — and accepts only JSON. A local program that
sends no `Origin` may print.

## Two printers at once

A shop may run several printers, as it may run two card readers — one at the counter, one in the store room. Each is
added under **Printers** with a name a page asks for (`a-z`, `0-9`, `-`, such as `counter` or `kitchen`), a label and its
paper width; one of them is the default. A print names its printer with `"printer": "kitchen"`; one that names none goes to
the default, and an unknown name answers `404` (`NO_SUCH_PRINTER`) and prints nothing. Each printer has its own queue, so
two printers print at the same time while each keeps its own jobs in order. A `job_id` is remembered across all printers.
Settings from version 0.1, with a single printer, become one printer named `default`.

## Connections

| Connection | Name to enter | Answer |
| --- | --- | --- |
| Printer installed in Windows | its Windows name | `SPOOLED` |
| CUPS queue (Linux, macOS) | the queue name | `SPOOLED` |
| Device file | `/dev/usb/lp0` | `SENT` |
| Network printer | `192.168.1.50:9100` | `SENT` |
| Sandbox folder | a folder, or empty for the default | `SANDBOXED` |

## Headless

`printd` runs the same API with no window, for a terminal or a systemd user service:
`printd --settings /path/to/settings.json`. The desktop app keeps its settings in
`<config dir>/thermal-printer/settings.json`.

## Build from source

Node 22, pnpm 10 and Rust, plus the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev          # the app, with the console on http://127.0.0.1:14381
cargo test --manifest-path src-tauri/Cargo.toml
pnpm tauri build        # installers in src-tauri/target/release/bundle
```

Releases: push a `vX.Y.Z` tag; `.github/workflows/release.yml` builds every installer into a draft release.

## License

MIT
