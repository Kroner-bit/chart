# chart plugin template

Cookiecutter sablon: percd Google-szinten induló chart plugin.

## Használat

```bash
pip install cookiecutter
cookiecutter gh:Kroner-bit/chart --directory templates/cookiecutter-chart-plugin
# vagy lokálisan:
cookiecutter templates/cookiecutter-chart-plugin
```

A varázsló bekéri a nevet, típust (rust/python) és alapértelmezett capability-ket,
majd legenerál egy futtatható vázat:

```text
my_plugin/
├── README.md
├── plugin.toml                  # manifest (capabilities + hot_reload)
├── [rust] Cargo.toml
├── [rust] src/lib.rs            # plugin_init / plugin_shutdown váz
└── [python] plugin.py           # JSON IPC sablon stdin/stdout-ra
```

A generált plugin azonnal betölthető a hostba: másold a `plugins/` mappába
(README az utasításokat tartalmazza), és a host plugin sessionje felveszi.
