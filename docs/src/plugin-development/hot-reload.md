# Hot Reload

A betöltött pluginok **forráskód-változtatás után automatikusan
újratöltődnek** anélkül, hogy a hostot újra kellene indítani. A
megvalósítás a `host/src/kernel/hot_reload.rs` modulban él (`notify`
crate + debounce + build pipeline), a `PluginManager` vezérli
frame-enként.

## Folyamat

```mermaid
sequenceDiagram
    participant FS as Fájlrendszer
    participant W as File Watcher (notify)
    participant PM as PluginManager
    participant B as Build (bg thread)
    participant P as Régi plugin folyamat

    FS->>W: .rs / .toml / .py módosítás
    W->>PM: event (channel)
    PM->>PM: debounce (500 ms alap)
    PM->>B: cargo build / py_compile
    alt Build sikeres
        B-->>PM: artifact
        PM->>PM: staging (rollback pont)
        PM->>P: unload (session megmarad, panelek NYITVA maradnak)
        PM->>P: vár a kilépésre (max 3 s, utána kill)
        PM->>PM: új fájl telepítése + load
        PM-->>UI: "Reloaded <név>" badge (3 mp)
    else Build hiba
        B-->>PM: hiba (stderr utolsó 40 sora)
        PM-->>UI: "Error: reload failed: …" - a plugin NEM unloadolódik
    end
```

* **Rust pluginok:** a host megkeresi a plugin crate könyvtárát (a
  manifest mellett lévő `Cargo.toml`, vagy a workspace gyöke alatt
  `plugins/<név>` / `examples/<név>`) és futtatja a `cargo build <args>`
  parancsot. Az artifactot (`<workspace>/target/<profile>/<név>.dll`)
  csak a régi folyamat kilépése után másolja a betöltött plugin fájlja
  helyére (Windows-on a betöltött DLL zárolva van).
* **Python pluginok:** `python -m py_compile` szintaxis-ellenőrzés, majd
  újraindítás. Szintaxis hiba esetén a futó plugin érintetlen marad.
* **Rollback:** az új fájl és az előző DLLről készített mentés is staging
  `.tmp` fájlba kerül, mielőtt bármi unloadolódna. Telepítési hibánál az
  előző fájl visszaáll és a plugin újratöltődik.
* **Panelek megmaradnak:** a reload **nem** küld `ClosePluginPanels`
  parancsot; az újraindult plugin ugyanazokba a `panel_id`-kba renderel,
  így a fülek helyben frissülnek. A session bejegyzés megmarad.
* **Dupla trigger védelem:** pluginonként egyszerre egy reload futhat; a
  build alatt érkező fájlesemények az állapottól függően egy későbbi
  reloadot indítanak.

## Konfiguráció (`plugin.toml`)

```toml
[hot_reload]
enabled = true               # hiányzó section esetén is be van kapcsolva
debounce_ms = 500            # minimum 50
cargo_args = ["--release"]   # a cargo build extra argumentumai
watch_paths = []             # üres = az egész crate / a .py mappája
ignore_paths = ["target", ".git"]   # relatív komponensek a watch gyökérhez
```

* A `watch_paths` a crate (Rust), illetve a script mappája (Python)
  **relatív** útvonalai; könyvtárak rekurzívan, fájlok közvetlenül
  figyelnek.
* Python pluginnál alapból a saját `.py` fájlja (és a manifest) váltja ki
  a reloadot; Rust pluginnál a `.rs` és `.toml` fájlok a crate
  könyvtárában.
* Figyelmeztetés a logba kerül, ha egy Rust pluginhoz nem található crate
  (pl. deployolt DLL manifest nélkül) — az ilyen plugin nincs watcholva.

## Busz topicok és UI

| Topic | Irány | Payload |
|---|---|---|
| `plugin.reload` | plugin → host | `{"path": "..."}` — manuális reload kérés |
| `plugin.autoreload` | plugin → host | `{"enabled": bool}` — globális kapcsoló |

A `plugin.registry` snapshot a `auto_reload` (globális állapot) és a
loaded soronkénti `reloading` (folyamatban lévő reload) mezőket hordozza.
A **Plugins** panel fejlécén az **Auto Reload** checkbox, a betöltött
pluginok sorában a **Reload** gomb él ezen a topikon.
