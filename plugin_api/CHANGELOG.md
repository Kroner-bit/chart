# Changelog

All notable changes to `kroner_plugin_api` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.0.0] - 2026-12-08

First stable, published release.

### Added
- C-ABI compatible `HostApi` struct passed to native Rust plugins on
  `plugin_init`, plus the `PluginInitFn` / `PluginShutdownFn` entry point
  signatures.
- Declarative UI protocol: `UiNode` tree, `UiEvent` interaction events and the
  `ui.event.<panel_id>` topic convention (`ui_event_topic`,
  `UI_EVENT_TOPIC_PREFIX`).
- `RunnerMessage` JSON-line protocol between the host and an out-of-process
  `kroner_plugin_runner`.
- `PythonIpcMessage` stdin/stdout protocol for standalone Python plugins.
- `MenuItem` / `MenuEvent` and the `ui.menu` topic for plugin menu entries.
- `encode_payload` / `decode_payload` (base64) for raw bus payloads in the
  JSON protocol.
- Style primitives shared with `kroner_ui_kit`: `TextStyle`, `Tone`,
  `ButtonVariant`.
