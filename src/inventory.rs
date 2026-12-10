use std::collections::BTreeMap;

use crate::world::WorldName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InventoryError(pub String);

impl std::fmt::Display for InventoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InventoryError {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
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
}

impl PerWorldInventory {
    pub fn new() -> Self {
        Self::default()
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
        Ok(())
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
        Ok(())
    }
}
