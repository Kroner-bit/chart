# Teljesítmény

## Fő szempontok

| Terület | Döntés | Miért |
|---|---|---|
| UI thread | plugin I/O és sysinfo-kérés háttérszálon | a lassú OS-lekérdezés ne akassza a UI-t |
| Logolás | `tracing_appender::non_blocking` | a lemez nem blokkol |
| Bus | `Sender<BusEvent>` csatornák, snapshot (nincs delta) | egyszerű, terhelhető |
| Panel render | `UiNode` JSON teljes cseréje | nincs diff/patch — a host gyorsan rajzol |
| Logs panel | virtualizált, csak látható sorok | 2000 sor is sima |
| Bus Graph | EMA sebesség + barycenter rendezés csak ≤ 400 élnél | nagy busz forgalomnál is folyékony |
| Release profil | `lto = "fat"`, `strip`, `codegen-units = 1`, `opt-level = 3` | kisebb, gyorsabb binárisok |

## Mércék a kódban

* `RATE_TAU = 2.0` s — EMA időállandó a busz sebességekhez.
* `HEAVY_BYTES_PER_SEC = 20_000` — a Bus Graph narancssárga küszöbe.
* `MAX_LINKS_FOR_ORDERING = 400` — a keresztezés-minimalizálás limitje.
* `HOST_EDGE_IDLE_TTL = 60 s` — a host-élek eltűnése.
* Panel üzenet-buffer: a Message Bus panel max `300` üzenetet tart;
  a Logs max `2000` sort.
* Watchdog küszöbök: `> 150 ms` frame WARN, `≥ 4 s` stall ERROR.
* Debounce-ok: hot reload `500 ms`, WebView méret-sync `100 ms`,
  layout mentés `2 s`.

## Plugin-fejlesztői tippek

* **Ne blokkolj a callbackekben:** a busz callback a runner szálan fut —
  a hosszú munkát tedd háttérszálra, az eredményt
  `support::render_loop`-pal rendereld.
* **Nagy payloadok:** a busz payloadja bájt; a több MB-os üzenetek
  feladó → feliratkozó csatornákon telítést okozhatnak — darabold
  (chunk) vagy referencia (fájl + path payload).
* **Renderfrekvencia:** a `render_loop`-ot ne felettsd 10 Hz felett
  bő adathalmazzal; a UiNode fa mérete közvetlenül a JSON sorosítás
  költsége.
* **Snapshot-terhelés:** a kernel snapshotjai 1 s-onként járnak; a plugin
  feliratkozása topik-szűkített (ne `"*"`-et kérj feleslegesen, csak
  olvasáshoz).
