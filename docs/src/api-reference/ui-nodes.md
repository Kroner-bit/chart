# UiNode JSON séma

A deklaratív UI-fa teljes referenciája a
[Plugin fejlesztés / UiNode referencia](../plugin-development/ui-nodes.md)
fejezetben — itt a JSON-séma összefoglalója a gépi feldolgozáshoz.

* **Sorosítás:** `#[serde(tag = "type")]`, snake_case típusnevek.
* **Gépi séma:** az OpenAPI spec (`/docs/api/openapi.json` a futó hostban)
  a `UiNode`, `RichRow`, `RichAction`, `LogLine`, `BusEdge`,
  `TextStyle`, `Tone`, `ButtonVariant` sémákat tartalmazza.
* **Dokumentáció a forrásból:** `cargo doc -p kroner_plugin_api --open`.

## Típus-nevek a JSON-ban

| Rust változat | JSON `type` |
|---|---|
| `UiNode::Column` | `column` |
| `UiNode::Row` | `row` |
| `UiNode::Card` | `card` |
| `UiNode::Heading` | `heading` |
| `UiNode::Label` | `label` |
| `UiNode::Badge` | `badge` |
| `UiNode::Button` | `button` |
| `UiNode::TextInput` | `text_input` |
| `UiNode::Checkbox` | `checkbox` |
| `UiNode::Select` | `select` |
| `UiNode::Slider` | `slider` |
| `UiNode::Progress` | `progress` |
| `UiNode::KeyValue` | `key_value` |
| `UiNode::Table` | `table` |
| `UiNode::RichTable` | `rich_table` |
| `UiNode::LogView` | `log_view` |
| `UiNode::BusGraph` | `bus_graph` |
| `UiNode::Code` | `code` |
| `UiNode::Separator` | `separator` |
| `UiNode::Spacer` | `spacer` |

## Enum-értékek

| Enum | JSON értékek |
|---|---|
| `TextStyle` | `normal` (default), `muted`, `strong`, `mono`, `small` |
| `Tone` | `neutral` (default), `accent`, `success`, `warning`, `danger` |
| `ButtonVariant` | `primary`, `secondary` (default), `danger`, `ghost` |

## Hiányzó mezők

* `#[serde(default)]`-dal ellátott mezők elhagyhatók: `title`, `children`,
  `style`, `tone`, `variant`, `value`, `hint`, `checked`, `selected`,
  `text` (progress), `size` (spacer), `subscriptions`, RichRow `actions`/
  `key`, LogLine `tone`.
* Ismeretlen mezők **megtagadják** a deszerializációt (serde alapértelmezés,
  `deny_unknown_fields` nincs engedélyezve — de az ismert típusú mezők
  típushibája igen).

## Példa: teljes fa

```json
{
  "type": "column",
  "children": [
    {"type": "card", "title": "Státusz", "children": [
      {"type": "key_value", "items": [["Díj", "1.23"], ["Idő", "12:00"]]},
      {"type": "progress", "value": 0.42, "text": "42%"}
    ]},
    {"type": "row", "children": [
      {"type": "text_input", "id": "q", "hint": "Keresés…"},
      {"type": "button", "id": "go", "text": "Mehet", "variant": "primary"}
    ]},
    {"type": "rich_table", "columns": ["Név", ""], "rows": [
      {"cells": ["első"], "actions": [{"id": "open", "label": "Open"}], "key": "1"}
    ]},
    {"type": "log_view", "lines": [
      {"text": "kész", "tone": "success"}
    ]},
    {"type": "separator"},
    {"type": "code", "text": "let x = 1;"}
  ]
}
```
