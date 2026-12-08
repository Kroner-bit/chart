# Changelog

All notable changes to `kroner_plugin_runner` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-08

First stable, published release.

### Added
- Out-of-process plugin execution: the host starts `plugin_runner <port>` and
  the runner loads one native Rust plugin DLL (`plugin_init` /
  `plugin_shutdown` entry points) via `libloading`.
- `kroner_plugin_api::RunnerMessage` JSON-line protocol over localhost TCP
  between host and runner (`Load`, `BusEvent`, `Shutdown` in, host API calls
  out).
- C-ABI bus callback forwarding with raw byte payloads.
- Windows build script: optional EXE icon embedding (`assets/icon.ico`) and
  per-monitor DPI-aware manifest, both best-effort.
