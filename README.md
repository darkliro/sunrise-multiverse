# sunrise-multiverse

A first-party, transport-agnostic Multiverse-Core-parity world manager for
Sunrise servers.

The crate owns the parts of Multiverse-Core that are not Bukkit: the world
registry, `worlds.toml`, the `/mv` parser and dispatcher, and the per-world
inventory isolation seam. The host supplies filesystem and server operations
through [`WorldHost`](src/host.rs), so the whole command surface is testable
without a running server.

## Layout

| File | Responsibility |
|---|---|
| `src/world.rs` | validated world names, environment/generator/difficulty/gamemode, spawn, gamerule values, `WorldSettings` |
| `src/gamerules.rs` | the shipped vanilla gamerule catalog with per-rule types |
| `src/config.rs` | `worlds.toml` parse/validate/serialize and atomic writes |
| `src/registry.rs` | case-insensitive world registry, load state, default world |
| `src/commands.rs` | tokenizer and `/mv` parser |
| `src/engine.rs` | command handlers, confirmations, reload, inventory integration |
| `src/host.rs` | `WorldHost` trait and the in-memory host used by tests |
| `src/inventory.rs` | `InventoryIsolation` hook and the per-world store |
| `PARITY_LEDGER.toml` | one row per upstream command or domain area |

## Example

```rust,no_run
use sunrise_multiverse::{Actor, MemoryHost, MultiverseEngine};

let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
engine.dispatch(&Actor::console(), "/mv create skyblock normal -g skyblock:islands")?;
engine.dispatch(&Actor::console(), "/mv modify skyblock set pvp false")?;
engine.dispatch(&Actor::console(), "/mv tp Steve skyblock:0,80,0")?;
# Ok::<(), sunrise_multiverse::MultiverseError>(())
```

## Verification

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
python3 tools/parity_check.py
```
