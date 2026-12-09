# Folyamatok (Processes)

A Processes panel (`process_explorer` plugin) a `process.snapshot` topic
alapján él; a kernel `sysinfo`-val, másodpercenkénti háttérszálban
frissíti (így a lassú OS-lekérdezés sem akasztja a UI-t; `300 ms` feletti
frissítésnél `WARN` napló születik).

## Oszlopok

| Oszlop | Jelentés |
|---|---|
| `PID` | Operációs rendszer folyamatazonosító |
| `Name` | Folyamat neve |
| `Parent` | `System`, `Host`, vagy a regisztráló plugin neve |
| `CPU %` | A folyamat saját processzorhasználata |
| `RAM (KB)` | Fizikai memóriahasználat |
| `Status` | futó / leállított |

## Akciók

* **Unload** (plugin-folyamatoknál: Python és `plugin_runner.exe`):
  rendes leállítás — `plugin_shutdown`, feliratkozások törlése, panelek
  bezárása.
* **Kill** (minden más folyamatnál, amit egy plugin
  `register_process`-szel regisztrált, pl. Python al-plugin).
* A **Host Kernel** saját sora akció nélkül jelenik meg.

Mivel minden Rust plugin külön folyamat, a CPU- és RAM-értékek a plugin
*saját* értékei, nem a hosté.

## Windows Job Object

A plugin-folyamatok a host folyamathoz vannak kötve: a host bezárásakor
vagy összeomlásakor egyikük sem marad hátra.
