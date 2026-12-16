# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.0] - 2026-12-16

### Added

- Each printer keeps its own print settings; a 1.0 file migrates with every printer on the shared ones it printed with. @vhidvz
- Printers added through the new printer commands get an id from the label that later edits never change. @vhidvz
- Going back to 1.0.3 and forward again loses no print settings: `printer-profiles.json` keeps each printer's. @vhidvz
- A print answers `replayed: true` when its `job_id` repeats an earlier print, and `false` for a new one. @vhidvz

### Changed

- The test page, from the console or the tray, feeds and cuts as the printer is set up, not with the defaults. @vhidvz
- A request wider than the printer prints scaled to the printer's width, with a warning, instead of overflowing. @vhidvz
- Settings, diagnostics, clearing history and the check over HTTP need the token in `console.token`. @vhidvz
- The app checks a connection and clears history through its own commands, granted to its window alone. @vhidvz
- The API listens on 127.0.0.1:4381, a port no service registers; a saved 1.0 default of 14380 moves there. @vhidvz

### Fixed

- A console in a plain browser can clear the history: the API's CORS now allows DELETE. @vhidvz

## [1.0.3] - 2026-12-08

### Fixed

- The menu entry shows its icon at once: the icon cache GTK trusts is rebuilt, not left from before the icon. @vhidvz
- Removing the menu entry clears it from that cache too, so nothing names an icon whose file is gone. @vhidvz
- The Linux release signs and uploads the repacked AppImage, so the shipped build starts on a current Mesa. @vhidvz

### Changed

- Linux releases are x86_64 only: the arm64 build is dropped. @vhidvz

## [1.0.2] - 2026-12-08

### Added

- A newer AppImage you run installs itself over the installed copy, keeping `.previous`; no second download. @vhidvz

### Fixed

- A reset connection is no longer one silent check per six hours: three bounded tries, and Settings shows the failure. @vhidvz
- The tray's Check for updates reaches the console and asks even when the automatic check is off. @vhidvz
- A running older window says once that a newer copy replaced the installed app, and how to switch. @vhidvz

## [1.0.1] - 2026-12-08

### Changed

- Settings are one column, one section per row, instead of two on wide windows. @vhidvz
- The console is English-only and LTR; Persian stays on the printed path. @vhidvz

### Fixed

- The generated index.html is no longer overwritten by a second prerender, removing the stray text at the page bottom. @vhidvz
- The Linux menu entry carries a startup class and a high-resolution window icon, so the app list and GNOME show it. @vhidvz

## [1.0.0] - 2026-12-08

### Added

- A signed in-app updater: checks GitHub, waits for a quiet print queue, keeps the previous AppImage, and restarts. @vhidvz
- Serial printing (COM, ttyUSB, ttyACM) with selectable speed and XON/XOFF or RTS/CTS flow control. @vhidvz
- The printer's real state over network and serial — paper out, cover open, offline — never guessed. @vhidvz
- A connection check that opens a printer without printing, and a validated network address before saving. @vhidvz
- The Ink & Brass console: dashboard, printers, jobs, allowed sites, settings and guide, Persian-first with English. @vhidvz
- A self-ticking getting-started checklist, toasts, weak-GPU fx-lite mode and a mirrored RTL layout. @vhidvz
- An optional Argon2id console password with an idle auto-lock; printing stays available while locked. @vhidvz
- Durable job history with an in-flight state, rebuilt idempotency and origin/width warnings. @vhidvz
- Settings backup, restore and two reset scopes that never silently lose printers or sites. @vhidvz
- A hash-free diagnostics bundle and a daily log kept for seven days. @vhidvz
- Add to the applications menu from the AppImage, and remove exactly those files. @vhidvz
- The port can be changed and applied in place, so a busy port is repairable without quitting. @vhidvz
- Linux arm64 in CI and releases, and a headless smoke suite on all three systems. @vhidvz

### Changed

- The console is rebuilt on the Ledger POS design system; the light theme is gone. @vhidvz
- Windows ships the NSIS installer only, per user and without elevation. @vhidvz
- Settings moved to schema 1, with a one-time notice and a preserved 0.1 backup. @vhidvz
- The HTTP settings body is the editable input only, so a dev client cannot set a password hash. @vhidvz

### Fixed

- A failed print no longer blocks a retry with the same job id. @vhidvz
- An interrupted job is visible as failed after a restart instead of vanishing. @vhidvz
- Autostart follows the installed copy and the switch, every start. @vhidvz
- A reset or restore that changes the port moves the listener with it, so the API keeps answering. @vhidvz
- The update dialog is reachable again, with its notes, progress and failure branch. @vhidvz
- A connection check waits for the printer's current job instead of writing into its raster. @vhidvz

## [0.1.0] - 2026-12-01

### Added

- A local REST API that prints a caller's PNG on a thermal printer as ESC/POS raster, 58 or 80 mm. @vhidvz
- The Windows print spooler (RAW), CUPS, device-file, network (9100) and sandbox connections. @vhidvz
- A job_id that prints once within ten minutes, and job states that say how far a job got. @vhidvz
- An origin list and a JSON-only print route, so only allowed sites can print. @vhidvz
- A Persian-first console in the tray: printers, test page, Persian sample, jobs, settings, guide. @vhidvz
- printd, the same API with no window, and CI and release workflows for Windows and Linux. @vhidvz
- Several printers under names a page asks for, each with its own queue, so two print at once. @vhidvz
- The console lists every printer with its own test buttons and sets the default. @vhidvz

[unreleased]: https://github.com/vhidvz/thermal-printer-app/compare/v1.1.0...HEAD
[1.1.0]: https://github.com/vhidvz/thermal-printer-app/compare/v1.0.3...v1.1.0
[1.0.3]: https://github.com/vhidvz/thermal-printer-app/compare/v1.0.2...v1.0.3
[1.0.2]: https://github.com/vhidvz/thermal-printer-app/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/vhidvz/thermal-printer-app/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/vhidvz/thermal-printer-app/compare/v0.1.0...v1.0.0
[0.1.0]: https://github.com/vhidvz/thermal-printer-app/releases/tag/v0.1.0
