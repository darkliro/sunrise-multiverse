use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::commands::{self, ModifyArgs, MvCommand};
use crate::config::WorldsFile;
use crate::error::MultiverseError;
use crate::gamerules;
use crate::host::WorldHost;
use crate::inventory::{Inventory, InventoryIsolation};
use crate::registry::WorldRegistry;
use crate::world::{GameRuleValue, WorldName, WorldSettings};

pub const CONFIRM_TTL_MS: u64 = 30_000;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Actor {
    pub name: String,
    pub is_player: bool,
    pub admin: bool,
    pub permissions: BTreeSet<String>,
}

impl Actor {
    pub fn console() -> Self {
        Self {
            name: "console".to_string(),
            is_player: false,
            admin: true,
            permissions: BTreeSet::new(),
        }
    }

    pub fn player(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            is_player: true,
            admin: false,
            permissions: BTreeSet::new(),
        }
    }

    pub fn op(name: impl Into<String>) -> Self {
        Self {
            admin: true,
            ..Self::player(name)
        }
    }

    pub fn grant(mut self, node: impl Into<String>) -> Self {
        self.permissions.insert(node.into());
        self
    }

    pub fn allowed(&self, node: &str) -> bool {
        self.admin || self.permissions.contains(node)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandResponse {
    pub messages: Vec<String>,
    pub warnings: Vec<String>,
}

impl CommandResponse {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            messages: vec![message.into()],
            warnings: Vec::new(),
        }
    }

    pub fn push(&mut self, message: impl Into<String>) {
        self.messages.push(message.into());
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
}

#[derive(Debug, Clone)]
pub struct PendingDelete {
    pub world: WorldName,
    pub actor: String,
    pub expires_at: u64,
}

pub struct MultiverseEngine<H: WorldHost> {
    host: H,
    registry: WorldRegistry,
    inventory: Option<Box<dyn InventoryIsolation>>,
    inventories: BTreeMap<String, Inventory>,
    config_path: Option<PathBuf>,
    now_ms: u64,
    pending: Option<PendingDelete>,
    startup_warnings: Vec<String>,
}

impl<H: WorldHost> MultiverseEngine<H> {
    pub fn in_memory(host: H) -> Self {
        Self {
            host,
            registry: WorldRegistry::new(),
            inventory: None,
            inventories: BTreeMap::new(),
            config_path: None,
            now_ms: 0,
            pending: None,
            startup_warnings: Vec::new(),
        }
    }

    pub fn from_registry(host: H, registry: WorldRegistry, config_path: Option<PathBuf>) -> Self {
        Self {
            host,
            registry,
            inventory: None,
            inventories: BTreeMap::new(),
            config_path,
            now_ms: 0,
            pending: None,
            startup_warnings: Vec::new(),
        }
    }

    pub fn open(host: H, path: impl Into<PathBuf>) -> Result<Self, MultiverseError> {
        let path = path.into();
        let mut engine = Self {
            host,
            registry: WorldRegistry::new(),
            inventory: None,
            inventories: BTreeMap::new(),
            config_path: Some(path.clone()),
            now_ms: 0,
            pending: None,
            startup_warnings: Vec::new(),
        };
        if path.exists() {
            let file = WorldsFile::read(&path)?;
            engine.bootstrap(file);
        } else {
            engine.startup_warnings.push(format!(
                "no worlds.toml at {}; starting empty",
                path.display()
            ));
        }
        Ok(engine)
    }

    pub fn with_inventory_isolation(mut self, isolation: Box<dyn InventoryIsolation>) -> Self {
        self.inventory = Some(isolation);
        self
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn registry(&self) -> &WorldRegistry {
        &self.registry
    }

    pub fn set_pending(&mut self, pending: Option<PendingDelete>) {
        self.pending = pending;
    }

    pub fn into_parts(self) -> (WorldRegistry, Option<PendingDelete>) {
        (self.registry, self.pending)
    }

    pub fn into_registry(self) -> WorldRegistry {
        self.registry
    }

    pub fn startup_warnings(&self) -> &[String] {
        &self.startup_warnings
    }

    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    pub fn advance_time(&mut self, milliseconds: u64) {
        self.now_ms = self.now_ms.saturating_add(milliseconds);
    }

    pub fn set_player_inventory(&mut self, player: &str, inventory: Inventory) {
        self.inventories.insert(player.to_string(), inventory);
    }

    pub fn player_inventory(&self, player: &str) -> Option<&Inventory> {
        self.inventories.get(player)
    }

    pub fn player_quit(&mut self, player: &str) -> Result<(), MultiverseError> {
        let world = self.host.player_world(player);
        if let Some(world) = world
            && let Some(isolation) = self.inventory.as_mut()
            && let Some(inventory) = self.inventories.get(player).cloned()
        {
            isolation.save(player, &world, &inventory)?;
        }
        self.inventories.remove(player);
        self.host.player_leave(player);
        Ok(())
    }

    pub fn worlds_file(&self) -> WorldsFile {
        WorldsFile {
            worlds: self
                .registry
                .records()
                .map(|record| (record.name.clone(), record.settings.clone()))
                .collect(),
        }
    }

    pub fn dispatch(
        &mut self,
        actor: &Actor,
        input: &str,
    ) -> Result<CommandResponse, MultiverseError> {
        let command = commands::parse(input)?;
        self.execute(actor, command)
    }

    pub fn execute(
        &mut self,
        actor: &Actor,
        command: MvCommand,
    ) -> Result<CommandResponse, MultiverseError> {
        let node = command.permission_node();
        if !actor.allowed(node) {
            return Err(MultiverseError::PermissionDenied(node.to_string()));
        }
        match command {
            MvCommand::Create(args) => self.create(args),
            MvCommand::Import(args) => self.import(args),
            MvCommand::Load { world } => self.load(&world),
            MvCommand::Unload { world } => self.unload(&world),
            MvCommand::Delete { world } => self.request_delete(actor, &world),
            MvCommand::Teleport(args) => self.teleport(actor, args),
            MvCommand::List => Ok(self.list()),
            MvCommand::Info { world } => self.info(&world),
            MvCommand::Modify(args) => self.modify(args),
            MvCommand::GameRule(args) => self.gamerule(actor, args),
            MvCommand::Reload => self.reload(),
            MvCommand::Confirm => self.confirm(actor),
        }
    }

    fn bootstrap(&mut self, file: WorldsFile) {
        for (name, settings) in file.worlds {
            let auto_load = settings.auto_load;
            let name_copy = name.clone();
            let settings_copy = settings.clone();
            if self.registry.insert(name, settings, false).is_err() {
                continue;
            }
            if auto_load {
                match self.host.load_world(&name_copy, &settings_copy) {
                    Ok(()) => {
                        self.registry.set_loaded(&name_copy, true).ok();
                    }
                    Err(error) => self.startup_warnings.push(format!(
                        "could not auto-load '{}': {error}",
                        name_copy.as_str()
                    )),
                }
            }
        }
        if let Ok(primary) = WorldName::parse("world")
            && self.registry.contains(&primary)
        {
            self.registry.set_default(&primary).ok();
        }
    }

    fn persist(&self) -> Option<String> {
        let path = self.config_path.as_ref()?;
        match self.worlds_file().write(path) {
            Ok(()) => None,
            Err(error) => Some(format!("could not save worlds.toml: {error}")),
        }
    }

    fn create(&mut self, args: commands::CreateArgs) -> Result<CommandResponse, MultiverseError> {
        if self.registry.contains(&args.name) {
            return Err(MultiverseError::WorldExists(args.name.to_string()));
        }
        if self.host.world_directory_exists(&args.name) {
            return Err(MultiverseError::WorldOnDisk(args.name.to_string()));
        }
        let mut settings = WorldSettings {
            environment: args.environment,
            generator: args.generator,
            seed: args.seed,
            ..WorldSettings::default()
        };
        if let Some(difficulty) = args.difficulty {
            settings.difficulty = difficulty;
        }
        if let Some(gamemode) = args.gamemode {
            settings.gamemode = gamemode;
        }
        settings.validate()?;
        self.host.create_world(&args.name, &settings)?;
        self.registry.insert(args.name.clone(), settings, true)?;
        let mut response = CommandResponse::new(format!(
            "Created and loaded world '{}' ({})",
            args.name, args.environment
        ));
        if let Some(warning) = self.persist() {
            response.warn(warning);
        }
        Ok(response)
    }

    fn import(&mut self, args: commands::ImportArgs) -> Result<CommandResponse, MultiverseError> {
        if self.registry.contains(&args.name) {
            return Err(MultiverseError::WorldExists(args.name.to_string()));
        }
        if !self.host.world_directory_exists(&args.name) {
            return Err(MultiverseError::WorldNotOnDisk(args.name.to_string()));
        }
        let mut settings = WorldSettings {
            environment: args.environment,
            ..WorldSettings::default()
        };
        settings.validate()?;
        self.host.load_world(&args.name, &settings)?;
        self.registry.insert(args.name.clone(), settings, true)?;
        let mut response =
            CommandResponse::new(format!("Imported and loaded world '{}'", args.name));
        if let Some(warning) = self.persist() {
            response.warn(warning);
        }
        Ok(response)
    }

    fn load(&mut self, world: &WorldName) -> Result<CommandResponse, MultiverseError> {
        let record = self.registry.require(world)?;
        if record.loaded {
            return Err(MultiverseError::WorldAlreadyLoaded(world.to_string()));
        }
        let settings = record.settings.clone();
        self.host.load_world(world, &settings)?;
        self.registry.set_loaded(world, true)?;
        Ok(CommandResponse::new(format!("Loaded world '{world}'")))
    }

    fn unload(&mut self, world: &WorldName) -> Result<CommandResponse, MultiverseError> {
        let record = self.registry.require(world)?;
        if !record.loaded {
            return Err(MultiverseError::WorldNotLoaded(world.to_string()));
        }
        if self.registry.is_default(world) {
            return Err(MultiverseError::DefaultWorld(world.to_string()));
        }
        let players = self.host.players_in_world(world);
        if players > 0 {
            return Err(MultiverseError::WorldInUse {
                name: world.to_string(),
                players,
            });
        }
        self.host.unload_world(world)?;
        self.registry.set_loaded(world, false)?;
        Ok(CommandResponse::new(format!("Unloaded world '{world}'")))
    }

    fn request_delete(
        &mut self,
        actor: &Actor,
        world: &WorldName,
    ) -> Result<CommandResponse, MultiverseError> {
        self.registry.require(world)?;
        if self.registry.is_default(world) {
            return Err(MultiverseError::DefaultWorld(world.to_string()));
        }
        let players = self.host.players_in_world(world);
        if players > 0 {
            return Err(MultiverseError::WorldInUse {
                name: world.to_string(),
                players,
            });
        }
        self.pending = Some(PendingDelete {
            world: world.clone(),
            actor: actor.name.clone(),
            expires_at: self.now_ms.saturating_add(CONFIRM_TTL_MS),
        });
        Ok(CommandResponse::new(format!(
            "Run /mv confirm within {} seconds to delete world '{world}'",
            CONFIRM_TTL_MS / 1000
        )))
    }

    fn confirm(&mut self, actor: &Actor) -> Result<CommandResponse, MultiverseError> {
        let pending = self
            .pending
            .take()
            .ok_or(MultiverseError::NothingToConfirm)?;
        if self.now_ms > pending.expires_at {
            return Err(MultiverseError::ConfirmationExpired);
        }
        if pending.actor != actor.name {
            self.pending = Some(pending);
            return Err(MultiverseError::ConfirmationMismatch);
        }
        self.delete_world(&pending.world)
    }

    fn delete_world(&mut self, world: &WorldName) -> Result<CommandResponse, MultiverseError> {
        let record = self.registry.require(world)?.clone();
        if self.registry.is_default(world) {
            return Err(MultiverseError::DefaultWorld(world.to_string()));
        }
        let players = self.host.players_in_world(world);
        if players > 0 {
            return Err(MultiverseError::WorldInUse {
                name: world.to_string(),
                players,
            });
        }
        if record.loaded {
            self.host.unload_world(world)?;
            self.registry.set_loaded(world, false)?;
        }
        self.host.delete_world(world)?;
        self.registry.remove(world)?;
        if let Some(isolation) = self.inventory.as_mut() {
            isolation.purge_world(world)?;
        }
        let mut response = CommandResponse::new(format!("Deleted world '{world}'"));
        if let Some(warning) = self.persist() {
            response.warn(warning);
        }
        Ok(response)
    }

    fn teleport(
        &mut self,
        actor: &Actor,
        args: commands::TeleportArgs,
    ) -> Result<CommandResponse, MultiverseError> {
        let explicit_player = args.player.clone();
        let player = match explicit_player.clone() {
            Some(player) => player,
            None if actor.is_player => actor.name.clone(),
            None => {
                return Err(MultiverseError::Usage(
                    "/mv tp <player> <world> from the console",
                ));
            }
        };
        if let Some(target) = explicit_player.as_ref()
            && target != &actor.name
            && !actor.allowed(MvCommand::teleport_other_node())
        {
            return Err(MultiverseError::PermissionDenied(
                MvCommand::teleport_other_node().to_string(),
            ));
        }
        let record = self.registry.require(&args.world)?;
        if !record.loaded {
            return Err(MultiverseError::WorldNotLoaded(args.world.to_string()));
        }
        let at = args.at.unwrap_or(record.settings.spawn);
        let from = self.host.player_world(&player);
        self.host.teleport_player(&player, &args.world, at)?;
        if from.as_ref() != Some(&args.world) {
            self.apply_inventory_isolation(&player, from.as_ref(), &args.world)?;
        }
        Ok(CommandResponse::new(format!(
            "Teleported {player} to {} at {at}",
            args.world
        )))
    }

    fn apply_inventory_isolation(
        &mut self,
        player: &str,
        from: Option<&WorldName>,
        to: &WorldName,
    ) -> Result<(), MultiverseError> {
        let Some(isolation) = self.inventory.as_mut() else {
            return Ok(());
        };
        if let Some(from) = from
            && let Some(current) = self.inventories.get(player).cloned()
        {
            isolation.save(player, from, &current)?;
        }
        let next = isolation.load(player, to)?;
        self.inventories.insert(player.to_string(), next);
        Ok(())
    }

    fn list(&self) -> CommandResponse {
        let entries: Vec<String> = self
            .registry
            .records()
            .map(|record| {
                let mut tags = Vec::new();
                if self.registry.is_default(&record.name) {
                    tags.push("default");
                }
                tags.push(if record.loaded { "loaded" } else { "unloaded" });
                format!("{} [{}]", record.name, tags.join(", "))
            })
            .collect();
        CommandResponse::new(format!(
            "Worlds ({}): {}",
            entries.len(),
            entries.join(", ")
        ))
    }

    fn info(&self, world: &WorldName) -> Result<CommandResponse, MultiverseError> {
        let record = self.registry.require(world)?;
        let settings = &record.settings;
        let mut response = CommandResponse::default();
        response.push(format!("World: {}", record.name));
        response.push(format!("Environment: {}", settings.environment));
        response.push(format!(
            "Generator: {}",
            match &settings.generator {
                Some(generator) => generator.to_string(),
                None => "vanilla".to_string(),
            }
        ));
        response.push(format!(
            "Seed: {}",
            match settings.seed {
                Some(seed) => seed.to_string(),
                None => "random".to_string(),
            }
        ));
        response.push(format!("Difficulty: {}", settings.difficulty));
        response.push(format!("Gamemode: {}", settings.gamemode));
        response.push(format!("PvP: {}", settings.pvp));
        response.push(format!("Animals: {}", settings.animals));
        response.push(format!("Monsters: {}", settings.monsters));
        response.push(format!("Auto-load: {}", settings.auto_load));
        response.push(format!(
            "Keep-spawn-in-memory: {}",
            settings.keep_spawn_in_memory
        ));
        response.push(format!("Spawn: {}", settings.spawn));
        response.push(format!(
            "Status: {}",
            if record.loaded { "loaded" } else { "unloaded" }
        ));
        response.push(format!(
            "Default: {}",
            if self.registry.is_default(world) {
                "yes"
            } else {
                "no"
            }
        ));
        if settings.gamerules.is_empty() {
            response.push("Gamerules: none".to_string());
        } else {
            let rules = settings
                .gamerules
                .iter()
                .map(|(rule, value)| format!("{rule}={value}"))
                .collect::<Vec<_>>()
                .join(", ");
            response.push(format!("Gamerules: {rules}"));
        }
        Ok(response)
    }

    fn modify(&mut self, args: ModifyArgs) -> Result<CommandResponse, MultiverseError> {
        let (world, message) = match args {
            ModifyArgs::Set {
                world,
                property,
                value,
            } => {
                self.registry
                    .require_mut(&world)?
                    .settings
                    .set_property(&property, &value)?;
                let message = format!("Set '{property}' to '{value}' on world '{world}'");
                (world, message)
            }
            ModifyArgs::Reset { world, property } => {
                self.registry
                    .require_mut(&world)?
                    .settings
                    .reset_property(&property)?;
                let message = format!("Reset '{property}' on world '{world}'");
                (world, message)
            }
        };
        let settings = self.registry.require(&world)?.settings.clone();
        self.host.apply_settings(&world, &settings)?;
        let mut response = CommandResponse::new(message);
        if let Some(warning) = self.persist() {
            response.warn(warning);
        }
        Ok(response)
    }

    fn gamerule(
        &mut self,
        actor: &Actor,
        args: commands::GameRuleArgs,
    ) -> Result<CommandResponse, MultiverseError> {
        let world = match args.world {
            Some(world) => world,
            None => self.actor_world(actor)?,
        };
        let (canonical, kind) = gamerules::lookup(&args.rule)
            .ok_or_else(|| MultiverseError::UnknownGameRule(args.rule.clone()))?;
        kind.check(canonical, &args.value)?;
        let value: GameRuleValue = args.value;
        self.registry
            .require_mut(&world)?
            .settings
            .gamerules
            .insert(canonical.to_string(), value);
        let settings = self.registry.require(&world)?.settings.clone();
        self.host.apply_settings(&world, &settings)?;
        let mut response = CommandResponse::new(format!(
            "Set gamerule '{canonical}' to '{value}' on world '{world}'"
        ));
        if let Some(warning) = self.persist() {
            response.warn(warning);
        }
        Ok(response)
    }

    fn actor_world(&self, actor: &Actor) -> Result<WorldName, MultiverseError> {
        if actor.is_player
            && let Some(world) = self.host.player_world(&actor.name)
        {
            return Ok(world);
        }
        self.registry
            .default_name()
            .cloned()
            .ok_or_else(|| MultiverseError::WorldNotFound("default".to_string()))
    }

    fn reload(&mut self) -> Result<CommandResponse, MultiverseError> {
        let path = self
            .config_path
            .clone()
            .ok_or(MultiverseError::NoConfigFile)?;
        let file = WorldsFile::read(&path)?;
        let incoming = file.worlds;
        let mut added = 0usize;
        let mut updated = 0usize;
        let mut removed = 0usize;
        let mut load_failures = 0usize;
        let mut response = CommandResponse::default();
        for (name, settings) in &incoming {
            if let Some(record) = self.registry.get_mut(name) {
                if record.settings != *settings {
                    record.settings = settings.clone();
                    if let Err(error) = self.host.apply_settings(name, settings) {
                        response.warn(format!(
                            "could not apply settings to '{}': {error}",
                            name.as_str()
                        ));
                    }
                    updated += 1;
                }
            } else {
                self.registry
                    .insert(name.clone(), settings.clone(), false)?;
                added += 1;
                if settings.auto_load {
                    match self.host.load_world(name, settings) {
                        Ok(()) => {
                            self.registry.set_loaded(name, true).ok();
                        }
                        Err(error) => {
                            load_failures += 1;
                            response.warn(format!("could not load '{}': {error}", name.as_str()));
                        }
                    }
                }
            }
        }
        let stale: Vec<WorldName> = self
            .registry
            .names()
            .filter(|name| !incoming.contains_key(name))
            .cloned()
            .collect();
        for name in stale {
            let loaded = self.registry.require(&name)?.loaded;
            if loaded {
                response.warn(format!(
                    "world '{}' is no longer in worlds.toml but stays loaded",
                    name.as_str()
                ));
                continue;
            }
            if self.registry.is_default(&name) {
                match incoming
                    .keys()
                    .find(|candidate| self.registry.contains(candidate))
                {
                    Some(replacement) => self.registry.set_default(replacement)?,
                    None => self.registry.clear_default(),
                }
            }
            self.registry.remove(&name)?;
            if let Some(isolation) = self.inventory.as_mut() {
                isolation.purge_world(&name)?;
            }
            removed += 1;
        }
        response.push(format!(
            "Reloaded worlds.toml: {added} added, {updated} updated, {removed} removed, {load_failures} load failures"
        ));
        Ok(response)
    }
}
