# sunrise-multiverse

A first-party, transport-agnostic [Multiverse-Core](https://github.com/Multiverse/Multiverse-Core)-parity world manager for [Sunrise](https://github.com/sunrise-org/sunrise) servers.

Multiverse-Core is the Bukkit plugin that owns world creation, loading, teleporting and per-world settings. `sunrise-multiverse` owns the same surface without Bukkit: a validated world registry, `worlds.toml`, the `/mv` parser and dispatcher, and the per-world inventory isolation seam. Filesystem and server operations go through the [`WorldHost`](src/host.rs) trait, so the whole command surface is testable without a running server.

## What it does

- **World lifecycle** — create, import, load, unload and delete worlds with environment, generator, seed, difficulty and gamemode.
- **Settings and validation** — spawn location, PvP, difficulty, environment, gamemodes and the vanilla gamerule catalog, validated before anything touches the server.
- **`worlds.toml`** — parse, validate, serialize and write atomically, with case-insensitive duplicate detection.
- **Registry** — case-insensitive world names, load state, default world, and an in-memory `MemoryHost` for tests.
- **Inventory isolation** — an `InventoryIsolation` hook plus a bundled `PerWorldInventory` that saves and restores one bucket per (player, world). `PerWorldInventory::new()` is in-memory; `PerWorldInventory::open(path)` persists buckets to an atomic `inventories.toml`. Without a hook inventories stay shared, matching Core without Multiverse-Inventories.
- **Delete confirmation** — `/mv delete` arms a pending delete that a second `/mv confirm` (same actor, 30 seconds) executes.

Every implemented and deliberately refused upstream behaviour is tracked in [`PARITY_LEDGER.toml`](PARITY_LEDGER.toml).

## sunrise-plugin-sdk integration

Built against [`sunrise-plugin-sdk`](https://github.com/darkliro/sunrise-plugin-sdk) 8.1.2.

| Item | Value |
|---|---|
| `Plugin` struct | `MultiversePlugin` |
| Declared API version | `ApiVersion::new(8, 0)` |
| Registered service | `Arc<WorldManagerService>` (`ctx.register_service`) |
| `soft_depends` | none |
| Command | `/mv` (alias `/multiverse`) |

The binding drives the live `ServerContext`: worlds are created, loaded, unloaded and deleted through `ChunkWorldHost`, teleports go through the player handle, and every mutation is written back to `worlds.toml`. On enable it adopts a `ChunkTicketOwner`, tracks each world's `WorldUuid`, opens `<data_dir>/worlds.toml` and `<data_dir>/inventories.toml`, and registers the service and command. On disable it unloads the tracked worlds, saves `worlds.toml`, and forgets all registry, owner and UUID state.

`Cargo.toml` requires `sunrise-plugin-sdk ^8.1.2` (local path dependency) and `Cargo.lock` pins 8.1.2. The plugin declares `ApiVersion::new(8, 0)`, which SDK 8.x hosts accept.

## Commands

All commands run under `/mv` (alias `/multiverse`). Console is treated as an administrator.

| Subcommand | Permission | Description |
|---|---|---|
| `/mv create <world> <environment> [-g <plugin[:id]>] [-s <seed>] [-d <difficulty>] [-m <gamemode>]` | `multiverse.core.create` | Creates and loads a new world; refuses an existing folder and points at `/mv import` |
| `/mv import <world> <environment>` | `multiverse.core.import` | Adopts an existing world folder and loads it, including an unloaded world via `ChunkWorldHost::load_world` |
| `/mv load <world>` | `multiverse.core.load` | Loads a registered world |
| `/mv unload <world>` | `multiverse.core.unload` | Unloads a world; refused for the default world or while players are inside |
| `/mv delete <world>` | `multiverse.core.delete` | Arms a deletion that `/mv confirm` completes within 30 seconds |
| `/mv tp [player] <world>[:x,y,z[:yaw,pitch]]` (also `teleport`) | `multiverse.core.tp`, plus `multiverse.core.tp.other` for another player | Teleports to a world or coordinate |
| `/mv list` | `multiverse.core.list` | Lists worlds with default/loaded state |
| `/mv info <world>` | `multiverse.core.info` | Reports settings and load state |
| `/mv modify <world> set\|reset <property> [value]` | `multiverse.core.modify` | Changes a world setting |
| `/mv gamerule <rule> <value> [-w <world>]` | `multiverse.core.gamerule` | Sets a gamerule |
| `/mv reload` | `multiverse.core.reload` | Re-reads and validates `worlds.toml` |
| `/mv confirm` | `multiverse.core.confirm` | Completes a pending deletion |

Documented refusals (`/mv spawn`, `/mv setspawn`, `/mv who`, `/mv purge`, `/mv version`, `/mv config`, …) exist as `out-of-scope` ledger rows so they are not re-opened by accident.

## Persistence

Worlds and their settings live in `<data_dir>/worlds.toml`. The file is read and validated on enable (a missing file starts an empty registry with a warning), rewritten atomically through `worlds.toml.tmp` on every mutation, and saved again on disable after the tracked worlds are unloaded.

Per-world player inventories live in `<data_dir>/inventories.toml`, written atomically through `inventories.toml.tmp` on every save or world purge. The plugin opens that disk-backed `PerWorldInventory` on enable and per dispatch, so isolated inventories survive reloads and restarts. Deleting a world, or removing an unloaded world through `/mv reload`, purges that world's buckets from the file while keeping other worlds intact.

## Folia

No scheduled tasks. All work happens inside the `/mv` command handler and the enable/disable lifecycle, so the plugin behaves identically under a region scheduler or the plain tick loop.

## Usage

```rust
use sunrise_multiverse::{Actor, MemoryHost, MultiverseEngine};

let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
engine.dispatch(&Actor::console(), "/mv create skyblock normal -g skyblock:islands")?;
engine.dispatch(&Actor::console(), "/mv modify skyblock set pvp false")?;
engine.dispatch(&Actor::console(), "/mv tp Steve skyblock:0,80,0")?;
```

Inside a server, embed the plugin and share its service:

```rust
let mut plugin = sunrise_multiverse::MultiversePlugin::new();
let service = plugin.service();
let worlds = service.world_names();
```

## Building

Requires Rust 1.95 and edition 2024. The crate depends on a local `../sunrise-plugin-sdk` checkout, so clone [`sunrise-plugin-sdk`](https://github.com/darkliro/sunrise-plugin-sdk) next to this repository before building.

## Testing

```sh
cargo test --locked
```

## License

PolyForm Shield License 1.0.0, as declared in `Cargo.toml`. This is a source-available license, not an OSI open-source license.
