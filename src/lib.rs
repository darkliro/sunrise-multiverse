#![forbid(unsafe_code)]

//! `sunrise-multiverse`: transport-agnostic Multiverse-Core-parity world management for Sunrise.
//!
//! The crate is host-agnostic: [`host::WorldHost`] performs the filesystem and server
//! operations, while the registry, config, command and inventory layers stay pure and testable.

pub mod commands;
pub mod config;
pub mod engine;
pub mod error;
pub mod gamerules;
pub mod host;
pub mod inventory;
pub mod registry;
pub mod sdk_plugin;
pub mod world;

pub use commands::{ArgCursor, MvCommand, parse, tokenize};
pub use config::WorldsFile;
pub use engine::{Actor, CommandResponse, MultiverseEngine};
pub use error::MultiverseError;
pub use host::{HostError, MemoryHost, TeleportRecord, WorldHost};
pub use inventory::{Inventory, InventoryError, InventoryIsolation, PerWorldInventory};
pub use registry::{WorldRecord, WorldRegistry};
pub use sdk_plugin::{MultiversePlugin, WorldManagerService};
pub use world::{
    Difficulty, Environment, GameRuleValue, Gamemode, GeneratorSpec, SpawnLocation, WorldName,
    WorldSettings,
};
