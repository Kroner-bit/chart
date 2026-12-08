# SDK Publish Terv

## Cél
Három crate közzététele `crates.io`-ra stabil v1.0.0 verzióval:
1. `plugin_api` - Közös protokoll, C-ABI, UiNode, UiEvent, RunnerMessage
2. `ui_kit` - Közös UI komponensek, theming, docking stílus
3. `plugin_runner` - Rust plugin futtató bináris

## Jelenlegi állapot
- `plugin_api` - kész, de nincs verziózva, nincs `Cargo.toml` `publish` beállítva
- `ui_kit` - kész, de nincs `Cargo.toml` `publish` beállítva
- `plugin_runner` - kész, de nincs `Cargo.toml` publish beállítva, nincs `build.rs` a bináris méret optimalizálásához

## Fogadási Kritériumok

### AC-1: Crate metadata
- [ ] `plugin_api/Cargo.toml`: `version = "1.0.0"`, `publish = true`, `categories = ["gui", "plugin"]`, `keywords = ["plugin", "abi", "ipc"]`, `repository`, `documentation`, `license`, `readme`
- [ ] `ui_kit/Cargo.toml`: `version = "1.0.0"`, `publish = true`, `categories = ["gui", "ui"]`, `features = ["default", "dock"]`
- [ ] `plugin_runner/Cargo.toml`: `version = "1.0.0"`, `publish = true`, `[[bin]]`, `build.rs` méret optimalizálással

### AC-2: Dokumentáció
- [ ] Minden public item `///` dokumentációval
- [ ] `README.md` minden crate-ben (usage példák)
- [ ] `CHANGELOG.md` v1.0.0

### AC-3: Teszt és Publikálás
- [ ] `cargo test --workspace` 14/14 átmegy
- [ ] `cargo publish --dry-run` mindhárom crate-re sikeres
- [ ] `cargo publish` mindhárom crate-re sikeres (CRATES_IO_TOKEN környezeti változóval)

### AC-4: GitHub Release
- [ ] Git tag `v1.0.0-sdk`
- [ ] GitHub Release `v1.0.0-sdk` binárisokkal (`plugin_runner.exe`, `plugin_runner`)
- [ ] `plugin_runner` bináris GitHub Release asset-ként

## Feladatok

| ID | Feladat | Prioritás | Becslés |
|----|---------|-----------|---------|
| S-1 | `plugin_api/Cargo.toml` metadata + `publish = true` | P0 | 0.5h |
| S-2 | `ui_kit/Cargo.toml` metadata + `publish = true` | P0 | 0.5h |
| S-3 | `plugin_runner/Cargo.toml` + `build.rs` | P0 | 1h |
| S-4 | `CHANGELOG.md` minden crate-ben | P1 | 0.5h |
| S-5 | `README.md` minden crate-ben | P1 | 1h |
| S-6 | `cargo publish --dry-run` mindhárom | P0 | 0.5h |
| S-7 | `cargo publish` (CRATES_IO_TOKEN) | P0 | 0.5h |
| S-8 | Git tag `v1.0.0-sdk` + push | P0 | 0.25h |
| S-9 | GitHub Release `v1.0.0-sdk` binárisokkal | P1 | 0.5h |

**Összes becslés: ~5.5h**

---

## K-1: plugin_api/Cargo.toml
```toml
[package]
name = "plugin_api"
version = "1.0.0"
edition = "2021"
description = "Common plugin protocol, C-ABI, UiNode, UiEvent, RunnerMessage for modular Rust host"
documentation = "https://docs.rs/plugin_api"
repository = "https://github.com/Kroner-bit/chart"
homepage = "https://github.com/Kroner-bit/chart"
license = "MIT OR Apache-2.0"
readme = "README.md"
keywords = ["plugin", "abi", "ipc", "plugin-system"]
categories = ["gui", "plugin", "ipc"]
publish = true
license = "MIT OR Apache-2.0"
edition = "2021"
include = ["src/**/*", "README.md", "CHANGELOG.md", "LICENSE*"]

[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
base64 = "0.22"

[dev-dependencies]
tempfile = "3.0"

[features]
default = []
```

---

## K-2: ui_kit/Cargo.toml
```toml
[package]
name = "ui_kit"
version = "1.0.0"
edition = "2021"
description = "Shared UI components and theming for modular Rust host"
documentation = "https://docs.rs/ui_kit"
repository = "https://github.com/Kroner-bit/chart"
license = "MIT OR Apache-2.0"
readme = "README.md"
keywords = ["egui", "ui", "components", "theme"]
categories = ["gui", "ui"]
publish = true

[dependencies]
eframe = "0.30"
egui = "0.30"
egui_extras = { version = "0.30", default-features = false }
egui_dock = "0.15"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
bincode = "1.3"
plugin_api = { path = "../plugin_api" }

[dev-dependencies]
tempfile = "3.0"

[features]
default = ["dock"]
dock = ["egui_dock"]
```

---

## K-3: plugin_runner/Cargo.toml + build.rs
```toml
[package]
name = "plugin_runner"
version = "1.0.0"
edition = "2021"
description = "Runs a native Rust plugin DLL in its own process"
repository = "https://github.com/Kroner-bit/chart"
license = "MIT OR Apache-2.0"
publish = true

[[bin]]
name = "plugin_runner"
path = "src/main.rs"

[dependencies]
plugin_api = { path = "../plugin_api" }
libloading = "0.8"
serde_json = "1.0"
bincode = "1.3"

[dev-dependencies]
tempfile = "3.0"

[profile.release]
lto = "fat"
strip = true
codegen-units = 1
opt-level = 3
```

**build.rs:**
```rust
// plugin_runner/build.rs
fn main() {
    // Windows: ikon beágyazása
    #[cfg(windows)]
    {
        use std::env;
        let out_dir = env::var("OUT_DIR").unwrap();
        let res = format!("{}/plugin_runner.res", out_dir);
        // Windows ikon beágyazása ha van
    }
}
```

---

## Fogadási Kritériumök (Definition of Done)

- [ ] `cargo test --workspace` - 14/14 teszt átmegy
- [ ] `cargo publish --dry-run` mindhárom crate-re sikeres
- [ ] `cargo publish` sikeres (CRATES_IO_TOKEN beállítva)
- [ ] `cargo search plugin_api` -> `1.0.0`可见
- [ ] `cargo search ui_kit` -> `1.0.0`可见
- [ ] `cargo search plugin_runner` -> `1.0.0`可见
- [ ] Git tag `v1.0.0-sdk` pushed
- [ ] GitHub Release `v1.0.0-sdk` created with `plugin_runner.exe` and `plugin_runner` binaries