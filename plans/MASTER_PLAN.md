# Master Plan: Chart Modular Host - Production Ready

## Vízió
Egy **stabil, kiterjeszthető, biztonságos** moduláris asztali alkalmazás keretrendszer, ahol a host "kernel" minimalista, és minden domain funkció plugin.

---

## Állapot Összegzés

| Komponens | Állapot | Megjegyzés |
|-----------|---------|------------|
| Kernel Refactor | 🔄 Tervezés kész | K-1...K-10 feladatok |
| SDK Publish | 🔄 Tervezés kész | 3 crate: plugin_api, ui_kit, plugin_runner |
| Plugin Migration | 🔄 Tervezés kész | 6 core plugin áttelepítése |
| Permission System | 📋 Tervezés kész | Capability-based sandbox |
| Hot Reload | 📋 Tervezés kész | File watcher + auto rebuild |
| Marketplace | 📋 Tervezés kész | Index server + signature verify |
| Docs | 📋 Tervezés kész | mdBook + OpenAPI + Swagger UI |

---

## Master Timeline

| Sprint | Hét | Cél | Deliverable |
|--------|-----|-----|-------------|
| 1 | 1-2 | **Kernel Refactor** | Host kernel modulok, main.rs < 300 sor, 14 teszt pass |
| 2 | 3 | **SDK Publish** | 3 crate crates.io-n, GitHub Release v1.0.0-sdk |
| 3 | 4-5 | **Plugin Migration** | 6 core plugin átköltözése, host kernel tisztítás |
| 4 | 6 | **Permission System** | Capability system, plugin.toml, sandbox |
| 5 | 7-8 | **Hot Reload** | File watcher, auto rebuild, UI integráció |
| 6 | 9-10 | **Marketplace** | Index server, signature verify, install flow |
| 7 | 11-12 | **Documentation** | mdBook, OpenAPI, Swagger UI, CI/CD |

**Összes Becslés: ~124h (~15-16 munkanap)**

---

## Sprint Részletek

### Sprint 1: Kernel Refactor (1-2. hét)
| Nap | Feladat |
|-----|---------|
| 1 | K-1: kernel/ mappa, mod.rs exports |
| 2 | K-2: app.rs (App lifecycle) |
| 3 | K-3: dock.rs (add_tab fix + workspace abstraction) |
| 4 | K-4: plugin_host.rs (PluginManager export) |
| 5 | K-5..K-7: bus/layout/session/logging/process move |
| 6 | K-8: main.rs bootstrap (~200 sor) |
| 7 | K-9: Cargo.toml update |
| 8 | K-10: Tesztlefedettség, 14/14 teszt, build |

**Kimenet**: `host/src/main.rs` ≤ 300 sor, `host/src/kernel/` modulok, 14/14 teszt pass

---

### Sprint 2: SDK Publish (3. hét)
| Nap | Feladat |
|-----|---------|
| 1 | S-1: plugin_api Cargo.toml + metadata |
| 2 | S-2: ui_kit Cargo.toml + metadata |
| 3 | S-3: plugin_runner Cargo.toml + build.rs |
| 4 | S-4: CHANGELOG.md mindháromban |
| 5 | S-5: README.md mindháromban |
| 5 | S-6: `cargo publish --dry-run` |
| 6 | S-7: `cargo publish` (CRATES_IO_TOKEN) |
| 6 | S-8: Git tag `v1.0.0-sdk` |
| 7 | S-9: GitHub Release binárisokkal |

---

### Sprint 3: Plugin Migration (4-5. hét)
| Hét | Cél |
|-----|-----|
| 4 | PM-1..PM-4: log_viewer, process_explorer, bus_inspector, plugin_manager_ui |
| 5 | PM-5..PM-7: webview_host, bus_graph, host kernel tisztítás |
| 5 | PM-8: Host main.rs tisztítás |
| 5 | PM-9: Plugin registration/discovery |
| 5 | PM-10: Tesztelés, host indítás, plugin load/unload |

**Kimenet**: Host kernel tisztítva, 6 plugin önállóan fut, `main.rs` ≤ 2000 sor

---

### Sprint 4: Permission System (6. hét)
| Nap | Feladat |
|-----|---------|
| 1-2 | P-1: Capability enum + HostApi::has_capability |
| 2-3 | P-2: HostApi metódusok capability check |
| 3 | P-3: plugin.toml [capabilities] parsing |
| 4 | P-4: LoadedPlugin capability tárolás |
| 5 | P-5: session.rs capability mentés/betöltés |
| 5 | P-6, P-7: Tesztelés (capability nélkül/vel) |

---

### Sprint 5: Hot Reload (7-8. hét)
| Hét | Cél |
|-----|-----|
| 7 | HR-1..HR-4: File watcher, reload flow, build pipeline |
| 8 | HR-5..HR-9: UI integráció, tesztek, polish |

---

### Sprint 6: Marketplace (9-10. hét)
| Hét | Cél |
|-----|-----|
| 9 | M-1..M-4: Index server, downloader, signature verify, install flow |
| 10 | M-5..M-10: Update check, offline install, security audit |

---

### Sprint 7: Documentation (11-12. hét)
| Hét | Cél |
|-----|-----|
| 11 | mdBook setup, Architektúra + Plugin Dev guide |
| 11-12 | User Guide + API Reference + Swagger UI |
| 12 | CI/CD + PDF + Deploy + Polish |

---

## Parhuzamosítható Feladatok

| Fázis | Parhuzamosítható |
|-------|------------------|
| SDK Publish | Külön crate-ek, párhuzamos írás |
| Plugin Migration | 6 plugin párhuzamosan (külön branch/PR) |
| Permission System | Capability enum + parsing párhuzamos |
| Hot Reload | File watcher + Build pipeline párhuzamos |
| Marketplace | Index server + UI párhuzamos |
| Docs | Fejezetek párhuzamos írása |

---

## Kockázati Mátrix

| Kockázat | Hatás | Valószínűség | Mitigáció |
|----------|-------|-------------|-----------|
| Kernel refactor regresszió | Magas | Közepes | 14 teszt, CI, feature flag |
| ABI break SDK publish | Kritikus | Alacsony | Semver, compat tesztek |
| Plugin migration idő | Közepes | Magas | Inkrementális, dogfooding |
| Hot reload stabilitás | Közepes | Közepes | Debounce, rollback |
| Marketplace biztonság | Kritikus | Közepes | Audit, sandbox, sig verify |
| Docs karbantartás | Alacsony | Magas | CI-ban link checker, auto-deploy |

---

## CI/CD Pipeline (GitHub Actions)

```yaml
# .github/workflows/ci.yml
name: CI
on: [push, pull_request]
jobs:
  test:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - name: Cache cargo
        uses: actions/cache@v4
        with:
          path: |
            ~/.cargo/bin
            ~/.cargo/registry/index
            ~/.cargo/registry/cache
            target
          key: ${{ runner.os }}-cargo-${{ hashFiles('**/Cargo.lock') }}
      - run: cargo test --workspace --locked
      - run: cargo build --workspace --locked --release
      - run: cargo clippy --workspace --locked -- -D warnings
      - run: cargo fmt --all -- --check

  docs:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: peaceiris/actions-mdbook@v2
      - run: mdbook build docs
      - uses: peaceiris/actions-gh-pages@v3
        if: github.ref == 'refs/heads/main'
        with:
          github_token: ${{ secrets.GITHUB_TOKEN }}
          publish_dir: ./docs/book

  publish:
    needs: test
    if: github.event_name == 'push' && startsWith(github.ref, 'refs/tags/v')
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: cargo publish --token ${{ secrets.CRATES_IO_TOKEN }}
```

---

## Release Stratégia

### Verziószámozás (SemVer)
- **MAJOR**: Breaking ABI/API változás (HostApi, RunnerMessage, UiNode)
- **MINOR**: Új funkció, backward compatible (új capability, új UiNode variant)
- **PATCH**: Bugfix, docs, perf

### Release Folyamat
```
1. Feature freeze (main branch)
2. Release branch: release/vX.Y.0
3. CHANGELOG.md frissítés
4. Version bump (Cargo.toml)
3. Tag: git tag vX.Y.0
4. GitHub Release + binaries
5. cargo publish (SDK crate-ek)
6. main-be merge back
```

### Támogatott Verziók
| Verzió | Státusz | Támogatás |
|--------|---------|-----------|
| v1.0.x | Current | Full |
| v0.x.x | Deprecated | Security only |

---

## Kommunikáció és Issue Tracking

### GitHub Projects Board
```
Backlog → Ready → In Progress → In Review → Done
```

### Issue Template
```markdown
## Type
- [ ] Feature
- [ ] Bug
- [ ] Refactor
- [ ] Docs
- [ ] Security

## Description
...

## Acceptance Criteria
- [ ] AC-1
- [ ] AC-2

## Testing
- [ ] Unit test
- [ ] Integration test
- [ ] Manual verify
```

### Labels
- `priority:critical/high/medium/low`
- `area:kernel/sdk/plugins/permissions/hot-reload/marketplace/docs`
- `status:ready/in-progress/review/done`
- `good-first-issue`, `help-wanted`

---

## Következő Lépés

**Készen állsz a Sprint 1 (Kernel Refactor) indítására?**

Ha igen, akkor:
1. `git checkout -b kernel-refactor`
2. Elindítom a K-1 feladatot: `kernel/` mappa + `mod.rs`
2. Commit-onként review, CI check
3. Sprint végére: PR a `main` branch-be

Készen állsz?