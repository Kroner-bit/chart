# Capability-k és engedélyezés

A capability-rendszer alapelvet az [Architektúra / Biztonság](../architecture/security.md)
fejezet adja meg; itt a **plugin fejlesztő** szemszögéből nézzük.

## Milyen hívások vannak védve?

| HostApi hívás | Szükséges capability |
|---|---|
| `publish` | `bus.publish` |
| `subscribe` | `bus.subscribe` |
| `render_panel`, `open_webview_panel` | `webview` |
| `register_menu_item` | `menu.item` |
| `register_process`, `unregister_process` | `process.spawn` |
| `close_panel` | *nincs* (csak saját paneleket lehet bezárni) |
| `has_capability` | *nincs* |

A Python IPC üzenetek ugyanígy leképezettek: `bus_publish` → `bus.publish`,
`bus_subscribe` → `bus.subscribe`, `open_webview`/`ui_render` → `webview`,
`menu_item` → `menu.item`, `register_process` → `process.spawn`.

## Kérelem a manifestben

```toml
[capabilities]
bus_publish = ["demo.topic"]          # csak ez a topic publisholható
bus_subscribe = ["demo.topic", "ui.event.my_panel"]
webview = true
menu_item = true
process_spawn = false                 # nincs rá szükség: ne kérj
```

* **Deny by default:** hiányzó kulcs = tiltott hívás. Ne kérj többet,
  mint amit használsz — a felhasználó láthatja a plugin jogosultságait a
  Plugins panelen.
* **Listás capability-k:** nem üres lista = engedélyezve. `["*"]`
  wildcard = minden topik. A topik-szintű ellenőrzés későbbi fázis.
* **Foglalt capability-k** (`process.kill`, `fs.*`, `network.*`,
  `notification`, `system_info`, `clipboard`): deklarálhatók, de még nincs
  mögöttük API.

## Lekérdezés futásidőben

```rust
if support::has_capability("webview") {
    support::open_webview("w", "Web", "https://example.com", false);
} else {
    // szép lefokozás: natív panel + link megjelenítése
}
```

## Megtagadott hívás

A host `EPERM` naplót ír a plugin nevével és a hiányzó capability-vel
(ugyanezt teszi a runner is, mint második védőréteg). A hívás **nem** panikol:
a callback nincs meghívva, a panel nem nyílik meg — a plugin működése
továbbra is ép.

## Session és újraindítás

A megadott capability-k a `plugins.session.json`-ba kerülnek. Autostartnál
pontosan a korábban engedélyezett jogosultságokkal indul újra a plugin —
ha a manifestben közben *csökkentetted* a kérelemeket, a session
bejegyzése mérséklődik az újraindításnál.
