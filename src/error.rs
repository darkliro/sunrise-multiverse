use std::fmt;

use crate::host::HostError;
use crate::inventory::InventoryError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiverseError {
    InvalidWorldName {
        name: String,
        reason: &'static str,
    },
    InvalidValue {
        field: &'static str,
        value: String,
        expected: &'static str,
    },
    WorldExists(String),
    WorldNotFound(String),
    WorldAlreadyLoaded(String),
    WorldNotLoaded(String),
    WorldOnDisk(String),
    WorldNotOnDisk(String),
    WorldInUse {
        name: String,
        players: usize,
    },
    DefaultWorld(String),
    UnknownProperty(String),
    ImmutableProperty(&'static str),
    UnknownGameRule(String),
    GameRuleType {
        rule: String,
        expected: &'static str,
    },
    UnknownSubcommand(String),
    UnknownFlag(String),
    MissingArgument(&'static str),
    Usage(&'static str),
    PermissionDenied(String),
    ConfirmationExpired,
    ConfirmationMismatch,
    NothingToConfirm,
    NoConfigFile,
    Config(String),
    Host(String),
    Inventory(String),
}

impl fmt::Display for MultiverseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWorldName { name, reason } => {
                write!(f, "invalid world name '{name}': {reason}")
            }
            Self::InvalidValue {
                field,
                value,
                expected,
            } => write!(
                f,
                "invalid value '{value}' for {field}: expected {expected}"
            ),
            Self::WorldExists(name) => write!(f, "world '{name}' already exists"),
            Self::WorldNotFound(name) => write!(f, "world '{name}' is not registered"),
            Self::WorldAlreadyLoaded(name) => write!(f, "world '{name}' is already loaded"),
            Self::WorldNotLoaded(name) => write!(f, "world '{name}' is not loaded"),
            Self::WorldOnDisk(name) => {
                write!(
                    f,
                    "world folder '{name}' already exists on disk; use /mv import"
                )
            }
            Self::WorldNotOnDisk(name) => {
                write!(
                    f,
                    "world folder '{name}' does not exist on disk; create it first"
                )
            }
            Self::WorldInUse { name, players } => {
                write!(f, "world '{name}' still has {players} player(s) inside")
            }
            Self::DefaultWorld(name) => {
                write!(
                    f,
                    "world '{name}' is the default world and cannot be changed"
                )
            }
            Self::UnknownProperty(property) => write!(f, "unknown world property '{property}'"),
            Self::ImmutableProperty(property) => {
                write!(f, "world property '{property}' is fixed at creation time")
            }
            Self::UnknownGameRule(rule) => write!(f, "unknown gamerule '{rule}'"),
            Self::GameRuleType { rule, expected } => {
                write!(f, "gamerule '{rule}' expects {expected}")
            }
            Self::UnknownSubcommand(sub) => write!(f, "unknown /mv subcommand '{sub}'"),
            Self::UnknownFlag(flag) => write!(f, "unknown flag '{flag}'"),
            Self::MissingArgument(what) => write!(f, "missing required argument: {what}"),
            Self::Usage(text) => write!(f, "usage: {text}"),
            Self::PermissionDenied(node) => write!(f, "missing permission '{node}'"),
            Self::ConfirmationExpired => {
                write!(f, "confirmation expired; run the command again")
            }
            Self::ConfirmationMismatch => {
                write!(f, "this confirmation belongs to another player")
            }
            Self::NothingToConfirm => write!(f, "nothing is waiting for confirmation"),
            Self::NoConfigFile => write!(f, "this engine was started without a worlds.toml"),
            Self::Config(message) => write!(f, "worlds.toml: {message}"),
            Self::Host(message) => write!(f, "server: {message}"),
            Self::Inventory(message) => write!(f, "inventory store: {message}"),
        }
    }
}

impl std::error::Error for MultiverseError {}

impl From<HostError> for MultiverseError {
    fn from(error: HostError) -> Self {
        Self::Host(error.0)
    }
}

impl From<InventoryError> for MultiverseError {
    fn from(error: InventoryError) -> Self {
        Self::Inventory(error.0)
    }
}
