use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::world::WorldName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryError(pub String);

impl std::fmt::Display for InventoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InventoryError {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    #[serde(default)]
    pub items: Vec<String>,
}

impl Inventory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_items(items: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            items: items.into_iter().map(Into::into).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

pub trait InventoryIsolation: Send {
    fn save(
        &mut self,
        player: &str,
        world: &WorldName,
        inventory: &Inventory,
    ) -> Result<(), InventoryError>;
    fn load(&mut self, player: &str, world: &WorldName) -> Result<Inventory, InventoryError>;
    fn purge_world(&mut self, world: &WorldName) -> Result<(), InventoryError>;
}

#[derive(Debug, Clone, Default)]
pub struct PerWorldInventory {
    buckets: BTreeMap<(String, WorldName), Inventory>,
    path: Option<PathBuf>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
struct InventoriesFile {
    #[serde(default)]
    entries: Vec<InventoryEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct InventoryEntry {
    player: String,
    world: WorldName,
    inventory: Inventory,
}

impl PerWorldInventory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens a disk-backed store, reading any existing buckets from `path`.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, InventoryError> {
        let path = path.into();
        let mut store = Self {
            buckets: BTreeMap::new(),
            path: Some(path.clone()),
        };
        if path.exists() {
            let text = std::fs::read_to_string(&path).map_err(|error| {
                InventoryError(format!("could not read {}: {error}", path.display()))
            })?;
            let file: InventoriesFile = toml::from_str(&text).map_err(|error| {
                InventoryError(format!("could not parse {}: {error}", path.display()))
            })?;
            for entry in file.entries {
                store
                    .buckets
                    .insert((entry.player, entry.world), entry.inventory);
            }
        }
        Ok(store)
    }

    pub fn stored_worlds(&self, player: &str) -> Vec<&WorldName> {
        self.buckets
            .keys()
            .filter(|(owner, _)| owner == player)
            .map(|(_, world)| world)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.buckets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buckets.is_empty()
    }

    fn persist(&self) -> Result<(), InventoryError> {
        let Some(path) = self.path.as_ref() else {
            return Ok(());
        };
        let file = InventoriesFile {
            entries: self
                .buckets
                .iter()
                .map(|((player, world), inventory)| InventoryEntry {
                    player: player.clone(),
                    world: world.clone(),
                    inventory: inventory.clone(),
                })
                .collect(),
        };
        let text = toml::to_string_pretty(&file)
            .map_err(|error| InventoryError(format!("could not serialize inventories: {error}")))?;
        write_atomic(path, &text)
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<(), InventoryError> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            InventoryError(format!("could not create {}: {error}", parent.display()))
        })?;
    }
    let temporary = path.with_extension("toml.tmp");
    std::fs::write(&temporary, text).map_err(|error| {
        InventoryError(format!("could not write {}: {error}", temporary.display()))
    })?;
    std::fs::rename(&temporary, path)
        .map_err(|error| InventoryError(format!("could not replace {}: {error}", path.display())))
}

impl InventoryIsolation for PerWorldInventory {
    fn save(
        &mut self,
        player: &str,
        world: &WorldName,
        inventory: &Inventory,
    ) -> Result<(), InventoryError> {
        self.buckets
            .insert((player.to_string(), world.clone()), inventory.clone());
        self.persist()
    }

    fn load(&mut self, player: &str, world: &WorldName) -> Result<Inventory, InventoryError> {
        Ok(self
            .buckets
            .get(&(player.to_string(), world.clone()))
            .cloned()
            .unwrap_or_default())
    }

    fn purge_world(&mut self, world: &WorldName) -> Result<(), InventoryError> {
        self.buckets.retain(|(_, stored), _| stored != world);
        self.persist()
    }
}
