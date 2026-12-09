# `sunrise-multiverse` Parity Audit

Audited against Multiverse-Core's `/mv` command surface and its `worlds.yml`
settings model. The authoritative row-by-row statement is
`PARITY_LEDGER.toml`; this page records the decisions behind it.

## Implemented

- **World registry and config.** `worlds.toml` carries environment, generator,
  seed, difficulty, gamemode, spawn, PvP, animals, monsters, auto-load,
  keep-spawn-in-memory and gamerules per world. Parsing validates the whole file
  before the registry is touched; writes are atomic.
- **Commands.** `create`, `import`, `load`, `unload`, `delete`, `tp`, `list`,
  `info`, `modify`, `gamerule`, `reload`, `confirm`, with one permission node
  per subcommand and `tp.other` for teleporting someone else.
- **Confirmation flow.** `delete` returns a 30-second, actor-bound token that
  `/mv confirm` consumes once.
- **Reload.** Adds new worlds, re-applies changed settings, drops unloaded
  worlds that left the file, keeps loaded stale worlds with a warning, and
  replaces a removed default world.
- **Per-world inventory seam.** `InventoryIsolation` is implemented by
  `PerWorldInventory` with one bucket per `(player, world)`; the engine swaps
  inventories on every world change and saves on quit. Without a hook the
  inventory is shared, matching Core without Multiverse-Inventories.
- **Safety.** World names are validated newtypes; `..`, path separators and
  leading dots never reach the host. There is no `unwrap()` outside test
  helpers.

## Refused on purpose

`spawn`, `setspawn`, `who`, `coordinate`, `purge`, `version`, `config`, `debug`,
`env`, `anchor` and `silent` are listed as `out-of-scope`. They either belong to
another Sunrise service (spawn/teleport, player lists, entity purging) or are
surfaced through `worlds.toml`, `/mv info` and the command adapter. Bukkit's
`-t <world type>` enum is likewise refused: environment plus generator describes
the same terrain without a second axis.

## Evidence

```sh
CARGO_TARGET_DIR=/srv/build/t3-target/multiverse cargo test
CARGO_TARGET_DIR=/srv/build/t3-target/multiverse cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
python3 tools/parity_check.py
```

Test files: `tests/config_worlds.rs`, `tests/commands_parse.rs`,
`tests/registry_lifecycle.rs`, `tests/engine_commands.rs`,
`tests/inventory_isolation.rs`.
