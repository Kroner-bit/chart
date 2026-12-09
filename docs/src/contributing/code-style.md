# Kódstílus

## Rust

* **Edition 2021**, `cargo fmt --all` az elkövetés előtt; a CI
  `cargo clippy --workspace --all-targets -- -D warnings`-t futtathat.
* **Nincs `unwrap()` a host nem-teszt kódjában** oda, ahol a hiba
  helyreállítható — `tracing::error!` + lefokozás.
* A `unsafe` blokkok kommentet kapnak, ami megindokolja a biztonságot.
* A protokoll típusok (`plugin_api`) **additívak**: új mező csak
  `#[serde(default)]`-dal, új vtable mező csak a struktúra végén.

## Dokumentáció

* A **dokumentációs nyelv magyar**, a kódnevek és a API-nevek angolok.
* Minden publikus típus és publikus fn `///` doc-commentet kap
  (a `cargo doc` ezeket rendeli).
* Mermaid diagramok: `architecture`, `plugin-model`, `hot-reload`,
  `events` — a forrás a `docs/src/**` fájlban.

## mdBook

* Minden fejezet a `docs/src/` alatt; a `SUMMARY.md` a fejezetlista.
* A fejezetek kereszthivatkozásokkal (relatív link) dolgoznak — a lychee
  link checker CI-ben ellenőrzi őket.
* Új fejezet bevezetésénél: `SUMMARY.md` sor + fájl létrehozása +
  kereszthivatkozás az érintett fejezetekből.

## Commit és PR

* Konvencionális commit üzenetek: `feat:`, `fix:`, `docs:`, `refactor:`,
  `test:`, `chore:`.
* A PR-ok leírása tartalmazza: mit, miért, hogyan tesztelted; a
  `cargo test --workspace` zöld eredménye kötelező.
