use std::collections::BTreeMap;

use crate::error::MultiverseError;
use crate::world::{WorldName, WorldSettings};

#[derive(Debug, Clone, PartialEq)]
pub struct WorldRecord {
    pub name: WorldName,
    pub settings: WorldSettings,
    pub loaded: bool,
}

#[derive(Debug, Clone, Default)]
pub struct WorldRegistry {
    worlds: BTreeMap<String, WorldRecord>,
    default_world: Option<String>,
}

impl WorldRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(
        &mut self,
        name: WorldName,
        settings: WorldSettings,
        loaded: bool,
    ) -> Result<(), MultiverseError> {
        let key = name.key();
        if self.worlds.contains_key(&key) {
            return Err(MultiverseError::WorldExists(name.to_string()));
        }
        if self.default_world.is_none() {
            self.default_world = Some(key.clone());
        }
        self.worlds.insert(
            key,
            WorldRecord {
                name,
                settings,
                loaded,
            },
        );
        Ok(())
    }

    pub fn remove(&mut self, name: &WorldName) -> Result<WorldRecord, MultiverseError> {
        let key = name.key();
        if self.default_world.as_deref() == Some(key.as_str()) {
            return Err(MultiverseError::DefaultWorld(name.to_string()));
        }
        self.worlds
            .remove(&key)
            .ok_or_else(|| MultiverseError::WorldNotFound(name.to_string()))
    }

    pub fn get(&self, name: &WorldName) -> Option<&WorldRecord> {
        self.worlds.get(&name.key())
    }

    pub fn get_mut(&mut self, name: &WorldName) -> Option<&mut WorldRecord> {
        self.worlds.get_mut(&name.key())
    }

    pub fn require(&self, name: &WorldName) -> Result<&WorldRecord, MultiverseError> {
        self.get(name)
            .ok_or_else(|| MultiverseError::WorldNotFound(name.to_string()))
    }

    pub fn require_mut(&mut self, name: &WorldName) -> Result<&mut WorldRecord, MultiverseError> {
        self.get_mut(name)
            .ok_or_else(|| MultiverseError::WorldNotFound(name.to_string()))
    }

    pub fn contains(&self, name: &WorldName) -> bool {
        self.worlds.contains_key(&name.key())
    }

    pub fn len(&self) -> usize {
        self.worlds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.worlds.is_empty()
    }

    pub fn records(&self) -> impl Iterator<Item = &WorldRecord> {
        self.worlds.values()
    }

    pub fn names(&self) -> impl Iterator<Item = &WorldName> {
        self.worlds.values().map(|record| &record.name)
    }

    pub fn loaded_names(&self) -> impl Iterator<Item = &WorldName> {
        self.worlds
            .values()
            .filter(|record| record.loaded)
            .map(|record| &record.name)
    }

    pub fn set_loaded(&mut self, name: &WorldName, loaded: bool) -> Result<(), MultiverseError> {
        let record = self.require_mut(name)?;
        record.loaded = loaded;
        Ok(())
    }

    pub fn default_world(&self) -> Option<&WorldRecord> {
        self.default_world
            .as_ref()
            .and_then(|key| self.worlds.get(key))
    }

    pub fn default_name(&self) -> Option<&WorldName> {
        self.default_world().map(|record| &record.name)
    }

    pub fn is_default(&self, name: &WorldName) -> bool {
        self.default_world
            .as_deref()
            .is_some_and(|key| key.eq_ignore_ascii_case(name.as_str()))
    }

    pub fn set_default(&mut self, name: &WorldName) -> Result<(), MultiverseError> {
        if !self.contains(name) {
            return Err(MultiverseError::WorldNotFound(name.to_string()));
        }
        self.default_world = Some(name.key());
        Ok(())
    }

    pub fn clear_default(&mut self) {
        self.default_world = None;
    }
}
