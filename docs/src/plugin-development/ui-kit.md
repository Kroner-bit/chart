# ui_kit téma és komponensek

A **`kroner_ui_kit`** crate ([docs.rs](https://docs.rs/kroner_ui_kit)) a
közös egui téma és komponenskészlet — a host saját panelei **és** a
`UiNode`-renderelő ugyanazokat az elemeket rajzolja, így minden ablak
egységes.

## Téma

* `apply_theme(&egui::Context)` — sötét téma, szögletes sarkok
  (`RADIUS = 0.0`), `ROW_HEIGHT = 26.0`.
* `dock_style(&Style) -> egui_dock::Style` — a dock tabok, fejlécek,
  elválasztók stílusozása.
* `color` modul — palette konstansok: `INFO`, `ERROR`, `ACCENT`,
  `PRIMARY`, `SUCCESS`, `WARNING`, `BG`, `FG`, `MUTED`, `LINE`, `HOVER`,
  `SELECTION`.
* `tone_color(Tone) -> Color32` — a `badge`/`LogLine` tone → szín
  leképezés.

## Komponensek (egui-oldali)

| Függvény | Mit rajzol |
|---|---|
| `page_header` | oldalfejléc cimmel és alcímmel |
| `card` / `card_with_actions` | keretezett kártya (opcionális akciógombokkal) |
| `text` / `paragraph` | szöveg / tördelt bekezdés |
| `badge` | színes jelvény (`Tone` szerint) |
| `type_chip` | kis típus-címke (`RUST` / `PYTHON` chipek) |
| `button(text, ButtonVariant)` | primary/secondary/danger/ghost gomb |
| `banner` | sávos figyelmeztetés/hiba |
| `empty_state` | üres állapot illusztráció |
| `key_value` | kétoszlopos kulcs-érték lista |
| `data_table` | `egui_extras` táblázat átméretezhető oszlopokkal (`Col::Auto`/`Col::Fill`) |
| `code_block` | monospace blokk |

## PanelState és a renderelő

A `PanelState` a widget-állapotokat (szövegek, checkboxok, select-ek,
sliderek) tartja panelenként — „ne felülírd amíg gépel” szemantikával.

```rust
// host oldali renderelés (a UiCommand kezelésből):
kroner_ui_kit::render_plugin_ui(ui, panel_id, &root, &mut state, &mut events);
// a `events`-ben összegyűlt UiEventeket a host publikálja a
// `ui.event.<panel_id>` topicra, HostUI küldővel.
```

* A widget-idok stabilak: `(panel_id, kind, id)` kulcsot használnak, így a
  re-render közben a fókusz nem ugrik.
* A `label`-ek túl hosszú szöveget `…`-tal vágnak; hoverre a teljes szöveg
  látszik.
* A `BusGraph` csomópont rajzolása a `ui_kit/src/bus_graph.rs`-ben él
  (barycenter-rendezés, EMA élek) — a `bus_graph` plugin erre épül.
