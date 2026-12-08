# Changelog

All notable changes to `kroner_plugin_runner` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-12-08

### Added
- Wildcard bus subscriptions: a plugin subscribing to `"*"` now receives
  every published message (used by the Message Bus inspector plugin). The
  host already delivers wildcard events to the runner; the runner now
  dispatches them to `"*"`-subscribed callbacks as well.
- Understands the `kroner_plugin_api` 1.1 `UiNode` variants (`RichTable`,
  `LogView`, `BusGraph`) in `RenderPanel` messages - required for plugins
  built against SDK 1.1. 1.0.0 plugins keep working unchanged.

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
