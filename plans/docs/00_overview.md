# Dokumentáció Terv

## Cél
Összefoglaló, kereshető, verziózott dokumentáció minden fejlesztő és felhasználó számára.

## Célformátumok

| Formátum | Cél | Eszköz |
|----------|-----|--------|
| **mdBook** | Online könyv (docs.rs-szerű) | `mdbook` |
| **OpenAPI/Swagger** | REST/Bus API referencia | `utoipa` + `swagger-ui` |
| **Markdown** | GitHub repo / docs.rs | `mdbook` + `cargo doc` |
| **PDF** | Offline/nyomtatás | `mdbook-pdf` |
| **Man pages** | CLI referenciák | `mandoc` |

## Célállapot

### 1. mdBook (fő dokumentáció)
```
docs/
├── book.toml
├── SUMMARY.md
├── book.css
├── theme/
│   └── custom.css
├── src/
│   ├── introduction.md
│   ├── getting-started.md
│   ├── architecture/
│   │   ├── overview.md
│   │   ├── plugin-model.md
│   │   ├── message-bus.md
│   │   ├── workspaces.md
│   │   └── security.md
│   ├── user-guide/
│   │   ├── installation.md
│   │   ├── workspaces.md
│   │   ├── message-bus.md
│   │   ├── processes.md
│   │   ├── logs.md
│   │   └── plugins.md
│   ├── plugin-development/
│   │   ├── getting-started.md
│   │   ├── rust-plugin.md
│   │   ├── python-plugin.md
│   │   ├── plugin-api.md
│   │   ├── ui-kit.md
│   │   ├── ui-nodes.md
│   │   ├── events.md
│   │   ├── capabilities.md
│   │   ├── hot-reload.md
│   │   ├── testing.md
│   │   └── publishing.md
│   ├── api-reference/
│   │   ├── host-api.md
│   │   ├── ui-nodes.md
│   │   ├── ui-events.md
│   │   ├── bus-messages.md
│   │   ├── runner-messages.md
│   │   └── python-ipc.md
│   ├── operations/
│   │   ├── deployment.md
│   │   ├── configuration.md
│   │   ├── logging.md
│   │   ├── troubleshooting.md
│   │   └── performance.md
│   └── contributing/
│       ├── code-style.md
│       ├── testing.md
│       ├── release-process.md
│       └── security.md
```

### 2. OpenAPI/Swagger (API Reference)
- `plugin_api` crate: `utoipa` annotációk → OpenAPI 3.0 spec
- Swagger UI beágyazva a hostban (`/docs/api`)

### 3. Plugin Sablon Dokumentáció
- Cookiecutter template dokumentáció
- Plugin.toml séma referencia

### 4. Changelog & Release Notes
- `CHANGELOG.md` minden crate-ben
- GitHub Release notes auto-generálás

---

## Fogadási Kritériumok

### AC-1: mdBook
- [ ] `mdbook build` sikeres
- [ ] `mdbook serve` lokálisan fut
- [ ] Minden fejezet renderelődik hiba nélkül
- [ ] Keresés működik
- [ ] Téma egyedi (branding)

### AC-2: OpenAPI/Swagger
- [ ] `plugin_api` crate `utoipa` annotációkkal
- [ ] `cargo doc` generál OpenAPI spec
- [ ] Swagger UI beágyazva hostban (`/docs/api`)
- [ ] Semantic versioning az API-ban

### AC-3: Plugin Template Docs
- [ ] Cookiecutter template dokumentáció
- [ ] `plugin.toml` séma referencia (JSON Schema)
- [ ] Plugin fejlesztői útmutató

### AC-4: CI/CD Integráció
- [ ] GitHub Action: `mdbook build` + deploy GitHub Pages
- [ ] `cargo doc` + deploy docs.rs
- [ ] Link checker (lychee) CI-ban

### AC-4: PDF Export
- [ ] `mdbook-pdf` build sikeres
- [ ] PDF letölthető GitHub Releases-ből

---

## Feladatok

| ID | Feladat | Prioritás | Becslés |
|----|---------|-----------|---------|
| D-1 | `mdbook init docs` + `book.toml` + `SUMMARY.md` | P0 | 1h |
| D-2 | Fejezetek írása: bevezetés, architektúra, plugin-dev | P0 | 8h |
| D-3 | User Guide fejezetek | P1 | 4h |
| D-4 | Plugin Development Guide | P0 | 6h |
| D-5 | API Reference (utoipa annotációk plugin_api-ban) | P0 | 4h |
| D-6 | Swagger UI integráció hostban (`/docs/api`) | P1 | 2h |
| D-7 | Cookiecutter template docs + plugin.toml schema | P1 | 2h |
| D-8 | GitHub Actions: mdBook build + deploy Pages | P1 | 2h |
| D-9 | `cargo doc` + deploy docs.rs | P1 | 1h |
| D-10 | Link checker (lychee) CI-ban | P1 | 1h |
| D-11 | PDF export (`mdbook-pdf`) | P2 | 1h |
| D-12 | Man pages CLI-hez | P2 | 1h |

**Összes becslés: ~28h**

---

## Fejlesztési Rendszer

### Lokális fejlesztés
```bash
cd docs
mdbook serve --open
```

### CI Pipeline (`.github/workflows/docs.yml`)
```yaml
name: Docs
on:
  push:
    branches: [main]
    paths:
      - 'docs/**'
      - 'plugin_api/**'
      - 'ui_kit/**'
  pull_request:
    paths:
      - 'docs/**'

jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - name: Install mdbook
        uses: peaceiris/actions-mdbook@v2
        with:
          version: latest
      - name: Build
        run: mdbook build docs
      - name: Link check
        run: |
          cargo install lychee
          lychee docs/book/**/*.html
      - name: Deploy Pages
        if: github.ref == 'refs/heads/main'
        uses: peaceiris/actions-gh-pages@v3
        with:
          github_token: ${{ secrets.GITHUB_TOKEN }}
          publish_dir: ./docs/book
```

### Cargo.toml (plugin_api) - utoipa
```toml
[dependencies]
utoipa = { version = "4", features = ["openapi"] }
utoipa-swagger-ui = { version = "5", features = ["axum"] }

[dev-dependencies]
tempfile = "3.0"
```

### OpenAPI Export (plugin_api)
```rust
// plugin_api/src/lib.rs
use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    paths(
        // API endpoints ha van HTTP API
    ),
    components(schemas(
        plugin_api::HostApi,
        plugin_api::UiNode,
        plugin_api::UiEvent,
        plugin_api::MenuItem,
        plugin_api::MenuEvent,
        plugin_api::RunnerMessage,
        plugin_api::PythonIpcMessage,
        plugin_api::ButtonVariant,
        plugin_api::TextStyle,
        plugin_api::Tone,
        plugin_api::Capability,
    )),
    info(
        title = "Chart Plugin API",
        version = "1.0.0",
        description = "Plugin API specification for Chart modular host"
    )
]
pub struct ApiDoc;
```

### Swagger UI integráció (host)
```rust
// host/src/kernel/app.rs
use utoipa_swagger_ui::SwaggerUi;

impl HostApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // ...
        if self.show_swagger {
            SwaggerUi::new("/docs/api/<_>")
                .url("/api-docs/openapi.json", ApiDoc::openapi())
                .build();
        }
    }
}
```

---

## Tesztelési terv

| Teszt | Leírás |
|-------|--------|
| `mdbook build` | Build sikeres, 0 hiba |
| `mdbook test` | Rust kódblokkok lefordulnak |
| Link check (lychee) | 0 broken link |
| `cargo doc` | Docs.rs renderelődik |
| Swagger UI | `/docs/api` betöltődik, séma látható |
| PDF export | `mdbook-pdf` generál PDF-et |

---

## Prioritás és Időbecslés

| Sprint | Feladatok |
|--------|-----------|
| 1 | mdBook setup +架構 + plugin-dev guide |
| 2 | User Guide + API Reference (utoipa) |
| 3 | Swagger UI + CI/CD + PDF |
| 4 | Template docs + Polish + Deploy |

**Összes becslés: ~28h**

---

## Prioritás és Időbecslés Összefoglalva

| Terv | Becslés |
|------|---------|
| Kernel Refactor | ~9.25h |
| SDK Publish | ~5.5h |
| Plugin Migration | ~18h |
| Permission System | ~10h |
| Hot Reload | ~13h |
| Marketplace | ~22h |
| Docs | ~28h |
| **Összesen** | **~123.75h** (~15-16 nap) |

---

## Prioritási Sorrend

1. **Kernel Refactor** (alapozás mindennek)
2. **SDK Publish** (stabil API a pluginekhez)
3. **Plugin Migration** (host tisztítás, dogfooding)
4. **Permission System** (biztonság)
5. **Hot Reload** (DX)
6. **Marketplace** (terjeszthetőség)
7. **Docs** (használhatóság)

---

## Kockázati Tényezők

| Kockázat | Hatás | Valószínűség | Mitigáció |
|----------|-------|-------------|-----------|
| Kernel refactor regresszió | Magas | Közepes | 14 teszt, CI, feature flag |
| ABI break SDK publish | Kritikus | Alacsony | Semver, compat tesztek |
| Plugin migration idő | Közepes | Magas | Inkrementális, dogfooding |
| Hot reload stabilitás | Közepes | Közepes | Debounce, rollback |
| Marketplace biztonság | Kritikus | Közepes | Audit, sandbox, sig verify |

---

## Következő Lépés

Ha jó ez a terv, elindítom az első Sprint-et: **Kernel Refactor**. 

Első commit: `kernel/` modulok létrehozása + `main.rs` bootstrap-ra redukálása.