use std::collections::{BTreeMap, BTreeSet};

use crate::world::{SpawnLocation, WorldName, WorldSettings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostError(pub String);

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HostError {}

pub trait WorldHost {
    fn world_directory_exists(&self, name: &WorldName) -> bool;
    fn world_importable(&mut self, name: &WorldName) -> bool {
        self.world_directory_exists(name)
    }
    fn create_world(&mut self, name: &WorldName, settings: &WorldSettings)
    -> Result<(), HostError>;
    fn load_world(&mut self, name: &WorldName, settings: &WorldSettings) -> Result<(), HostError>;
    fn unload_world(&mut self, name: &WorldName) -> Result<(), HostError>;
    fn delete_world(&mut self, name: &WorldName) -> Result<(), HostError>;
    fn apply_settings(
        &mut self,
        name: &WorldName,
        settings: &WorldSettings,
    ) -> Result<(), HostError>;
    fn teleport_player(
        &mut self,
        player: &str,
        name: &WorldName,
        at: SpawnLocation,
    ) -> Result<(), HostError>;
    fn player_world(&self, player: &str) -> Option<WorldName>;
    fn players_in_world(&self, name: &WorldName) -> usize;
    fn player_leave(&mut self, player: &str);
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeleportRecord {
    pub player: String,
    pub world: WorldName,
    pub at: SpawnLocation,
}

#[derive(Debug, Clone, Default)]
pub struct MemoryHost {
    on_disk: BTreeSet<String>,
    loaded: BTreeSet<String>,
    players: BTreeMap<String, WorldName>,
    teleports: Vec<TeleportRecord>,
    applied: BTreeMap<String, WorldSettings>,
}

impl MemoryHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_on_disk(&mut self, name: &WorldName) {
        self.on_disk.insert(name.key());
    }

    pub fn join(&mut self, player: &str, world: &WorldName) {
        self.players.insert(player.to_string(), world.clone());
    }

    pub fn teleports(&self) -> &[TeleportRecord] {
        &self.teleports
    }

    pub fn applied_settings(&self, name: &WorldName) -> Option<&WorldSettings> {
        self.applied.get(&name.key())
    }

    pub fn is_loaded(&self, name: &WorldName) -> bool {
        self.loaded.contains(&name.key())
    }
}

impl WorldHost for MemoryHost {
    fn world_directory_exists(&self, name: &WorldName) -> bool {
        self.on_disk.contains(&name.key())
    }

    fn create_world(
        &mut self,
        name: &WorldName,
        settings: &WorldSettings,
    ) -> Result<(), HostError> {
        let key = name.key();
        if self.on_disk.contains(&key) {
            return Err(HostError(format!(
                "world folder '{}' already exists",
                name.as_str()
            )));
        }
        self.on_disk.insert(key.clone());
        self.loaded.insert(key.clone());
        self.applied.insert(key, settings.clone());
        Ok(())
    }

    fn load_world(&mut self, name: &WorldName, settings: &WorldSettings) -> Result<(), HostError> {
        let key = name.key();
        if !self.on_disk.contains(&key) {
            return Err(HostError(format!(
                "world folder '{}' does not exist",
                name.as_str()
            )));
        }
        self.loaded.insert(key.clone());
        self.applied.insert(key, settings.clone());
        Ok(())
    }

    fn unload_world(&mut self, name: &WorldName) -> Result<(), HostError> {
        let key = name.key();
        if !self.loaded.contains(&key) {
            return Err(HostError(format!(
                "world '{}' is not loaded",
                name.as_str()
            )));
        }
        if self.players_in_world(name) > 0 {
            return Err(HostError(format!(
                "world '{}' still has players inside",
                name.as_str()
            )));
        }
        self.loaded.remove(&key);
        Ok(())
    }

    fn delete_world(&mut self, name: &WorldName) -> Result<(), HostError> {
        let key = name.key();
        if self.loaded.contains(&key) {
            return Err(HostError(format!("world '{}' is loaded", name.as_str())));
        }
        if !self.on_disk.remove(&key) {
            return Err(HostError(format!(
                "world folder '{}' does not exist",
                name.as_str()
            )));
        }
        self.applied.remove(&key);
        Ok(())
    }

    fn apply_settings(
        &mut self,
        name: &WorldName,
        settings: &WorldSettings,
    ) -> Result<(), HostError> {
        if !self.on_disk.contains(&name.key()) {
            return Err(HostError(format!(
                "world folder '{}' does not exist",
                name.as_str()
            )));
        }
        self.applied.insert(name.key(), settings.clone());
        Ok(())
    }

    fn teleport_player(
        &mut self,
        player: &str,
        name: &WorldName,
        at: SpawnLocation,
    ) -> Result<(), HostError> {
        if !self.loaded.contains(&name.key()) {
            return Err(HostError(format!(
                "world '{}' is not loaded",
                name.as_str()
            )));
        }
        self.players.insert(player.to_string(), name.clone());
        self.teleports.push(TeleportRecord {
            player: player.to_string(),
            world: name.clone(),
            at,
        });
        Ok(())
    }

    fn player_world(&self, player: &str) -> Option<WorldName> {
        self.players.get(player).cloned()
    }

    fn players_in_world(&self, name: &WorldName) -> usize {
        let key = name.key();
        self.players
            .values()
            .filter(|world| world.key() == key)
            .count()
    }

    fn player_leave(&mut self, player: &str) {
        self.players.remove(player);
    }
}
