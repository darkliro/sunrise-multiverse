# `sunrise-multiverse` Master Plan

Execution plan for Multiverse-Core parity in pure, transport-agnostic Rust.
One lane, three passes; every pass ends green on `cargo test` before the next.

## Pass 0 — Shared seam

- `Cargo.toml`, `src/lib.rs`
- Shared types: `WorldName`, `Environment`, `Difficulty`, `Gamemode`,
  `GeneratorSpec`, `SpawnLocation`, `GameRuleValue`, `WorldSettings`,
  `MultiverseError`
- `src/host.rs` `WorldHost` trait plus `MemoryHost` so command work never needs
  a live server.

## Pass 1 — Model, config and registry

| Files | Ledger rows |
|---|---|
| `src/world.rs`, `src/gamerules.rs` | `model.world_name`, `model.settings`, `model.gamerules` |
| `src/config.rs` | `config.worlds_file`, `config.validation` |
| `src/registry.rs` | `registry.lifecycle`, `registry.default_world`, `registry.players` |

Verification: `cargo test` — config roundtrip, case-insensitive duplicates,
path-traversal refusal, spawn bounds, gamerule typing, registry lifecycle.

## Pass 2 — Commands and engine

| Files | Ledger rows |
|---|---|
| `src/commands.rs` | `parse.tokenizer`, every `cmd.*` row |
| `src/engine.rs` | `engine.persistence`, `engine.permissions`, `cmd.reload`, `cmd.confirm` |

Verification: `cargo test` — parser forms, permission gates, confirmation TTL,
reload add/update/remove and default replacement, persistence roundtrip.

## Pass 3 — Inventory seam and paperwork

| Files | Ledger rows |
|---|---|
| `src/inventory.rs`, `src/engine.rs` | `inventory.isolation`, `inventory.shared`, `inventory.purge` |
| `PARITY_LEDGER.toml`, `tools/parity_check.py`, `parity/README.md` | every row |

Verification: `python3 tools/parity_check.py` — schema, weights, and every
`done` row names a test that exists.

## Final gate

```sh
CARGO_TARGET_DIR=/srv/build/t3-target/multiverse cargo test
CARGO_TARGET_DIR=/srv/build/t3-target/multiverse cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
python3 tools/parity_check.py
```
