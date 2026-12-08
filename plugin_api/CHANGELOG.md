# Changelog

All notable changes to `kroner_plugin_api` are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/) and the
project adheres to [Semantic Versioning](https://semver.org/).

## [1.1.0] - 2026-12-08

Plugin migration release: the host's built-in panels (Logs, Process
Monitor, Message Bus, Plugin Manager, Bus Graph) move into plugins, which
need richer declarative UI nodes. Additive only - the C ABI and every 1.0.0
payload keep working unchanged.

### Added
- `UiNode::RichTable`: table rows with action buttons and a stable row key;
  action clicks arrive as `click` events with the action id and row key.
- `UiNode::LogView`: virtualized, colour-coded log view for large buffers.
- `UiNode::BusGraph`: three-column bus graph (publishers -> topics ->
  subscribers), rendered by the host with crossing-minimised ordering.
- `support` module: convenience wrappers (`init`, `publish`, `subscribe`,
  `render`, `register_menu`, `open_webview`, `register_process`,
  `decode_event`, `render_loop`) so plugins no longer hand-write the C FFI
  boilerplate.

### Changed
- Requires `kroner_plugin_runner` 1.1.0+ to forward the new `UiNode`
  variants (the runner parses the panel JSON). 1.0.0 plugins keep working
  with the new runner.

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
