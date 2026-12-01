# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[unreleased]: https://github.com/vhidvz/thermal-printer-app/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/vhidvz/thermal-printer-app/releases/tag/v0.1.0
