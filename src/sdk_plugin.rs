//! `sunrise-plugin-sdk` 8.1.2 host binding for the multiverse world manager engine.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use sunrise_plugin_sdk::chunk_world::{ChunkTicketOwner, WorldCreateOptions};
use sunrise_plugin_sdk::prelude::{
    ApiVersion, ArgSpec, ArgumentType, CommandActor, CommandContext, CommandResult, CommandSpec,
    Difficulty, GameRuleValue as SdkGameRuleValue, Location, Plugin, PluginContext, PluginMeta,
    SdkError, SdkResult, ServerContext, WorldId, WorldUuid,
};

use crate::config::WorldsFile;
use crate::engine::{Actor, CommandResponse, MultiverseEngine, PendingDelete};
use crate::error::MultiverseError;
use crate::host::{HostError, WorldHost};
use crate::inventory::PerWorldInventory;
use crate::registry::WorldRegistry;
use crate::world::{
    Difficulty as WorldDifficulty, GameRuleValue, SpawnLocation, WorldName, WorldSettings,
};

/// Permission nodes the engine gates on, mirrored here so a player actor can be rebuilt for it.
const PERMISSION_NODES: &[&str] = &[
    "multiverse.core.create",
    "multiverse.core.import",
    "multiverse.core.load",
    "multiverse.core.unload",
    "multiverse.core.delete",
    "multiverse.core.tp",
    "multiverse.core.list",
    "multiverse.core.info",
    "multiverse.core.modify",
    "multiverse.core.gamerule",
    "multiverse.core.reload",
    "multiverse.core.confirm",
    "multiverse.core.tp.other",
];

struct ServiceState {
    registry: WorldRegistry,
    config_path: Option<PathBuf>,
    pending: Option<PendingDelete>,
    owner: Option<ChunkTicketOwner>,
    uuids: BTreeMap<String, WorldUuid>,
}

impl Default for ServiceState {
    fn default() -> Self {
        Self {
            registry: WorldRegistry::new(),
            config_path: None,
            pending: None,
            owner: None,
            uuids: BTreeMap::new(),
        }
    }
}

/// Thread-safe facade over [`MultiverseEngine`] shared between the service registry and `/mv`.
///
/// The engine is rebuilt per dispatch around the live [`ServerContext`], so every world mutation
/// lands on the server instead of a private mock.
pub struct WorldManagerService {
    state: Mutex<ServiceState>,
}

impl WorldManagerService {
    pub fn new() -> Self {
        Self {
            state: Mutex::new(ServiceState::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ServiceState> {
        match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn len(&self) -> usize {
        self.lock().registry.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().registry.is_empty()
    }

    pub fn world_names(&self) -> Vec<String> {
        self.lock()
            .registry
            .names()
            .map(std::string::ToString::to_string)
            .collect()
    }

    pub fn default_world(&self) -> Option<String> {
        self.lock()
            .registry
            .default_name()
            .map(std::string::ToString::to_string)
    }

    /// Replaces the tracked registry, typically from the persisted worlds file in `on_enable`.
    pub fn set_owner(&self, owner: ChunkTicketOwner) {
        self.lock().owner = Some(owner);
    }

    pub fn clear_owner(&self) {
        self.lock().owner = None;
    }

    pub fn has_owner(&self) -> bool {
        self.lock().owner.is_some()
    }

    pub fn replace_uuids(&self, uuids: BTreeMap<String, WorldUuid>) {
        self.lock().uuids = uuids;
    }

    pub fn world_uuid(&self, name: &str) -> Option<WorldUuid> {
        self.lock().uuids.get(&name.to_ascii_lowercase()).copied()
    }

    pub fn configure(&self, registry: WorldRegistry, config_path: PathBuf) {
        let mut state = self.lock();
        state.registry = registry;
        state.config_path = Some(config_path);
        state.pending = None;
    }

    /// Writes the tracked registry back to `worlds.toml` with an atomic replace.
    pub fn save(&self) -> Result<(), MultiverseError> {
        let state = self.lock();
        let Some(path) = state.config_path.as_ref() else {
            return Ok(());
        };
        let file = WorldsFile {
            worlds: state
                .registry
                .records()
                .map(|record| (record.name.clone(), record.settings.clone()))
                .collect(),
        };
        file.write(path)
    }

    /// Unloads tracked worlds from the live server, persists, and forgets all state.
    pub fn shutdown(&self, server: &mut dyn ServerContext) -> Result<(), MultiverseError> {
        let (names, owner) = {
            let state = self.lock();
            (
                state.registry.loaded_names().cloned().collect::<Vec<_>>(),
                state.owner.clone(),
            )
        };
        if let Some(owner) = owner {
            for name in names {
                if let Ok(id) = WorldId::new(name.as_str())
                    && let Some(host) = server.chunk_world_host()
                {
                    let _ = host.unload_world(&owner, &id);
                }
            }
        }
        let saved = self.save();
        self.clear();
        saved
    }

    pub fn dispatch(
        &self,
        server: &mut dyn ServerContext,
        actor: &Actor,
        input: &str,
    ) -> Result<CommandResponse, MultiverseError> {
        let mut state = self.lock();
        let owner = state.owner.clone();
        let registry = std::mem::take(&mut state.registry);
        let mut uuids = std::mem::take(&mut state.uuids);
        let mut engine = MultiverseEngine::from_registry(
            ServerHost::new(server, owner, &mut uuids),
            registry,
            state.config_path.clone(),
        );
        if let Some(dir) = state.config_path.as_ref().and_then(|path| path.parent()) {
            let inventory = PerWorldInventory::open(dir.join("inventories.toml"))?;
            engine = engine.with_inventory_isolation(Box::new(inventory));
        }
        engine.set_pending(state.pending.take());
        let result = engine.dispatch(actor, input);
        let (registry, pending) = engine.into_parts();
        state.registry = registry;
        state.pending = pending;
        state.uuids = uuids;
        result
    }

    /// Normal teardown: forget every world so a re-enable starts from a clean engine.
    pub fn clear(&self) {
        let mut state = self.lock();
        *state = ServiceState::default();
    }
}

impl Default for WorldManagerService {
    fn default() -> Self {
        Self::new()
    }
}

/// `sunrise-plugin-sdk` 8.1.2 host binding for `sunrise-multiverse`.
pub struct MultiversePlugin {
    meta: PluginMeta,
    service: Arc<WorldManagerService>,
}

impl MultiversePlugin {
    pub const NAME: &'static str = "sunrise-multiverse";
    pub const USAGE: &'static str =
        "/mv <create|import|load|unload|delete|tp|list|info|modify|gamerule|reload|confirm>";

    pub fn new() -> Self {
        Self::with_service(Arc::new(WorldManagerService::new()))
    }

    pub fn with_service(service: Arc<WorldManagerService>) -> Self {
        Self {
            meta: PluginMeta::new(Self::NAME, env!("CARGO_PKG_VERSION"))
                .with_api_version(ApiVersion::new(8, 0)),
            service,
        }
    }

    pub fn service(&self) -> Arc<WorldManagerService> {
        Arc::clone(&self.service)
    }
}

impl Default for MultiversePlugin {
    fn default() -> Self {
        Self::new()
    }
}

impl Plugin for MultiversePlugin {
    fn meta(&self) -> &PluginMeta {
        &self.meta
    }

    fn on_enable(&mut self, ctx: &mut PluginContext<'_>) -> SdkResult<()> {
        let data_dir = ctx.data_dir();
        let owner = if ctx.server().chunk_world_host().is_some() {
            Some(ctx.chunk_ticket_owner())
        } else {
            None
        };
        let (registry, path, uuids) = load_persisted_state(&data_dir, ctx.server(), owner.clone())?;
        if let Some(owner) = owner {
            self.service.set_owner(owner);
        } else {
            self.service.clear_owner();
        }
        self.service.configure(registry, path);
        self.service.replace_uuids(uuids);

        ctx.register_service(Arc::clone(&self.service))?;

        let service = Arc::clone(&self.service);
        ctx.register_command(
            CommandSpec::new("mv")
                .alias("multiverse")
                .description("Manage Sunrise worlds with Multiverse-Core parity")
                .usage(Self::USAGE)
                .arg(ArgSpec::optional("action"))
                .arg(ArgSpec::optional("arguments").with_type(ArgumentType::GreedyString)),
            Box::new(move |context, server, _sink| dispatch(&service, context, server)),
        )
    }

    fn on_disable(&mut self, ctx: &mut PluginContext<'_>) -> SdkResult<()> {
        self.service
            .shutdown(ctx.server())
            .map_err(|error| SdkError::PluginError(error.to_string()))
    }
}

fn load_persisted_state(
    data_dir: &std::path::Path,
    server: &mut dyn ServerContext,
    owner: Option<ChunkTicketOwner>,
) -> SdkResult<(WorldRegistry, PathBuf, BTreeMap<String, WorldUuid>)> {
    std::fs::create_dir_all(data_dir).map_err(|error| {
        SdkError::ConfigError(format!("could not create {}: {error}", data_dir.display()))
    })?;
    let path = data_dir.join("worlds.toml");
    PerWorldInventory::open(data_dir.join("inventories.toml"))
        .map_err(|error| SdkError::PluginError(error.to_string()))?;
    let mut uuids = BTreeMap::new();
    let registry = {
        let engine =
            MultiverseEngine::open(ServerHost::new(server, owner, &mut uuids), path.clone())
                .map_err(|error| SdkError::PluginError(error.to_string()))?;
        engine.into_registry()
    };
    Ok((registry, path, uuids))
}

/// Bridges the SDK actor/permission pair onto the engine's [`Actor`].
fn engine_actor(actor: &CommandActor, server: &dyn ServerContext) -> Actor {
    if actor.is_console() {
        return Actor::console();
    }
    let provider = server.permissions();
    let mut engine = Actor::player(actor.name());
    for node in PERMISSION_NODES {
        if actor.has_permission(provider, node) {
            engine = engine.grant(*node);
        }
    }
    engine
}

fn dispatch(
    service: &WorldManagerService,
    context: &CommandContext<'_>,
    server: &mut dyn ServerContext,
) -> CommandResult {
    if context.args.is_empty() {
        return CommandResult::Usage(MultiversePlugin::USAGE.to_string());
    }
    let actor = engine_actor(context.actor, server);
    match service.dispatch(server, &actor, &format!("/mv {}", context.args.join(" "))) {
        Ok(response) => CommandResult::Ok(Some(render(response))),
        Err(error) => error_result(error),
    }
}

fn render(response: CommandResponse) -> String {
    let mut lines = response.messages;
    lines.extend(
        response
            .warnings
            .into_iter()
            .map(|warning| format!("warning: {warning}")),
    );
    lines.join("\n")
}

fn error_result(error: MultiverseError) -> CommandResult {
    match &error {
        MultiverseError::PermissionDenied(_) => CommandResult::Denied(error.to_string()),
        MultiverseError::Usage(_)
        | MultiverseError::MissingArgument(_)
        | MultiverseError::UnknownSubcommand(_)
        | MultiverseError::UnknownFlag(_) => CommandResult::Usage(error.to_string()),
        _ => CommandResult::Error(error.to_string()),
    }
}

/// [`WorldHost`] adapter that drives the live server's world lifecycle and player state.
struct ServerHost<'a> {
    server: &'a mut dyn ServerContext,
    players: BTreeMap<String, WorldName>,
    owner: Option<ChunkTicketOwner>,
    uuids: &'a mut BTreeMap<String, WorldUuid>,
}

impl<'a> ServerHost<'a> {
    fn new(
        server: &'a mut dyn ServerContext,
        owner: Option<ChunkTicketOwner>,
        uuids: &'a mut BTreeMap<String, WorldUuid>,
    ) -> Self {
        let mut players = BTreeMap::new();
        for reference in server.online_players() {
            let mut world = None;
            if server.with_player(reference.id, &mut |player| {
                if let Ok(name) = WorldName::parse(player.location().world.as_str()) {
                    world = Some(name);
                }
            }) && let Some(world) = world
            {
                players.insert(reference.name, world);
            }
        }
        Self {
            server,
            players,
            owner,
            uuids,
        }
    }

    fn world_id(name: &WorldName) -> Result<WorldId, HostError> {
        WorldId::new(name.as_str()).map_err(|error| HostError(error.to_string()))
    }

    fn is_loaded(&self, name: &WorldName) -> bool {
        self.server
            .world_ids()
            .iter()
            .any(|id| id.as_str() == name.key())
    }

    fn apply(&mut self, name: &WorldName, settings: &WorldSettings) -> Result<(), HostError> {
        let id = Self::world_id(name)?;
        let difficulty = sdk_difficulty(settings.difficulty);
        let rules: Vec<(String, SdkGameRuleValue)> = settings
            .gamerules
            .iter()
            .map(|(rule, value)| (rule.clone(), sdk_rule(*value)))
            .collect();
        let mut rules_error = None;
        let mut found = false;
        self.server.with_world(&id, &mut |world| {
            found = true;
            world.set_difficulty(difficulty);
            for (rule, value) in &rules {
                if let Err(error) = world.set_game_rule(rule, *value) {
                    rules_error = Some(error);
                    break;
                }
            }
        });
        if let Some(error) = rules_error {
            return Err(HostError(error.to_string()));
        }
        if !found {
            return Err(HostError(format!(
                "world '{}' is not loaded",
                name.as_str()
            )));
        }
        Ok(())
    }
}

impl WorldHost for ServerHost<'_> {
    fn world_directory_exists(&self, name: &WorldName) -> bool {
        self.is_loaded(name)
    }

    fn world_importable(&mut self, name: &WorldName) -> bool {
        self.is_loaded(name) || self.server.chunk_world_host().is_some()
    }

    fn create_world(
        &mut self,
        name: &WorldName,
        settings: &WorldSettings,
    ) -> Result<(), HostError> {
        let id = Self::world_id(name)?;
        let owner = self
            .owner
            .clone()
            .ok_or_else(|| HostError("world lifecycle requires a plugin owner".to_owned()))?;
        let uuid = self
            .server
            .chunk_world_host()
            .ok_or_else(|| HostError("chunk world host is unavailable".to_owned()))?
            .create_world(&owner, &id, WorldCreateOptions::new())
            .map_err(|error| HostError(error.to_string()))?;
        self.uuids.insert(name.key(), uuid);
        self.apply(name, settings)
    }

    fn load_world(&mut self, name: &WorldName, settings: &WorldSettings) -> Result<(), HostError> {
        let already_loaded = self.is_loaded(name);
        let id = Self::world_id(name)?;
        if !already_loaded {
            let owner = self
                .owner
                .clone()
                .ok_or_else(|| HostError("world lifecycle requires a plugin owner".to_owned()))?;
            let uuid = self
                .server
                .chunk_world_host()
                .ok_or_else(|| HostError("chunk world host is unavailable".to_owned()))?
                .load_world(&owner, &id)
                .map_err(|error| HostError(error.to_string()))?;
            self.uuids.insert(name.key(), uuid);
        } else {
            let uuid = self
                .server
                .chunk_world_host()
                .and_then(|host| host.world_uuid(&id));
            if let Some(uuid) = uuid {
                self.uuids.insert(name.key(), uuid);
            }
        }
        self.apply(name, settings)
    }

    fn unload_world(&mut self, name: &WorldName) -> Result<(), HostError> {
        let id = Self::world_id(name)?;
        let owner = self
            .owner
            .clone()
            .ok_or_else(|| HostError("world lifecycle requires a plugin owner".to_owned()))?;
        match self
            .server
            .chunk_world_host()
            .ok_or_else(|| HostError("chunk world host is unavailable".to_owned()))?
            .unload_world(&owner, &id)
        {
            Ok(true) => {
                self.uuids.remove(&name.key());
                Ok(())
            }
            Ok(false) => Err(HostError(format!(
                "world '{}' is not loaded on the server",
                name.as_str()
            ))),
            Err(error) => Err(HostError(error.to_string())),
        }
    }

    fn delete_world(&mut self, name: &WorldName) -> Result<(), HostError> {
        let id = Self::world_id(name)?;
        let owner = self
            .owner
            .clone()
            .ok_or_else(|| HostError("world lifecycle requires a plugin owner".to_owned()))?;
        let deleted = self
            .server
            .chunk_world_host()
            .ok_or_else(|| HostError("chunk world host is unavailable".to_owned()))?
            .delete_world(&owner, &id)
            .map_err(|error| HostError(error.to_string()))?;
        if deleted {
            self.uuids.remove(&name.key());
        }
        Ok(())
    }

    fn apply_settings(
        &mut self,
        name: &WorldName,
        settings: &WorldSettings,
    ) -> Result<(), HostError> {
        self.apply(name, settings)
    }

    fn teleport_player(
        &mut self,
        player: &str,
        name: &WorldName,
        at: SpawnLocation,
    ) -> Result<(), HostError> {
        let id = Self::world_id(name)?;
        let Some(player_id) = self.server.player_by_name(player) else {
            return Err(HostError(format!("player '{player}' is not online")));
        };
        let destination = Location::new(
            id,
            f64::from(at.x),
            f64::from(at.y),
            f64::from(at.z),
            at.yaw,
            at.pitch,
        );
        let mut teleported = false;
        self.server.with_player(player_id, &mut |live| {
            teleported = live.teleport(destination.clone()).is_ok();
        });
        if !teleported {
            return Err(HostError(format!("could not teleport '{player}'")));
        }
        self.players.insert(player.to_string(), name.clone());
        Ok(())
    }

    fn player_world(&self, player: &str) -> Option<WorldName> {
        self.players
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(player))
            .map(|(_, world)| world.clone())
    }

    fn players_in_world(&self, name: &WorldName) -> usize {
        let key = name.key();
        self.players
            .values()
            .filter(|world| world.key() == key)
            .count()
    }

    fn player_leave(&mut self, player: &str) {
        self.players
            .retain(|name, _| !name.eq_ignore_ascii_case(player));
    }
}

fn sdk_difficulty(difficulty: WorldDifficulty) -> Difficulty {
    match difficulty {
        WorldDifficulty::Peaceful => Difficulty::Peaceful,
        WorldDifficulty::Easy => Difficulty::Easy,
        WorldDifficulty::Normal => Difficulty::Normal,
        WorldDifficulty::Hard => Difficulty::Hard,
    }
}

fn sdk_rule(value: GameRuleValue) -> SdkGameRuleValue {
    match value {
        GameRuleValue::Bool(value) => SdkGameRuleValue::Bool(value),
        GameRuleValue::Int(value) => SdkGameRuleValue::Int(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sunrise_plugin_sdk::manager::PluginManager;
    use sunrise_plugin_sdk::prelude::LiveServerHost;

    #[test]
    fn service_starts_empty_and_reports_defaults() {
        let service = WorldManagerService::new();
        assert_eq!(service.len(), 0);
        assert!(service.is_empty());
        assert!(service.world_names().is_empty());
        assert!(service.default_world().is_none());
    }

    #[test]
    fn console_dispatch_creates_and_lists_worlds() {
        let dir = std::env::temp_dir().join(format!(
            "sunrise-multiverse-dispatch-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let plugin = MultiversePlugin::new();
        let service = plugin.service();
        let mut manager = PluginManager::new();
        manager
            .register(Box::new(plugin))
            .expect("plugin registers");
        let mut host = LiveServerHost::new();
        host.server_mut().set_data_dir(&dir);
        manager.enable_all(&mut host).expect("plugin enables");
        let console = Actor::console();
        let created = service.dispatch(&mut host, &console, "/mv create alpha normal");
        let Ok(created) = created else {
            panic!("console should be allowed to create worlds: {created:?}");
        };
        assert!(created.messages[0].contains("Created"));
        assert_eq!(service.world_names(), vec!["alpha".to_string()]);
        assert_eq!(service.default_world().as_deref(), Some("alpha"));
        assert!(
            host.world_ids().iter().any(|id| id.as_str() == "alpha"),
            "the live server should hold the created world"
        );

        let listed = service.dispatch(&mut host, &console, "/mv list");
        let Ok(listed) = listed else {
            panic!("console should be allowed to list worlds: {listed:?}");
        };
        assert!(listed.messages[0].contains("alpha [default, loaded]"));
        manager.disable_all(&mut host).expect("plugin disables");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn player_without_permission_is_denied() {
        let service = WorldManagerService::new();
        let mut host = LiveServerHost::new();
        let denied = service.dispatch(&mut host, &Actor::player("Steve"), "/mv list");
        assert!(matches!(denied, Err(MultiverseError::PermissionDenied(_))));
    }
}

#[cfg(test)]
mod generation_tests {
    use super::*;
    use sunrise_plugin_sdk::manager::PluginManager;
    use sunrise_plugin_sdk::prelude::LiveServerHost;

    #[test]
    fn reenable_mints_new_owner_generation_and_revokes_old_owner() -> SdkResult<()> {
        let dir = std::env::temp_dir().join(format!(
            "sunrise-multiverse-generation-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let plugin = MultiversePlugin::new();
        let service = plugin.service();
        let mut manager = PluginManager::new();
        manager.register(Box::new(plugin))?;
        let mut host = LiveServerHost::new();
        host.server_mut().set_data_dir(&dir);
        manager.enable_all(&mut host)?;
        let old_owner = service.lock().owner.clone().expect("owner adopted");
        assert_eq!(old_owner.plugin_name(), MultiversePlugin::NAME);
        let id = WorldId::new("alpha").map_err(|error| SdkError::PluginError(error.to_string()))?;
        let created = host.chunk_world_host().expect("chunk host").create_world(
            &old_owner,
            &id,
            WorldCreateOptions::new(),
        );
        assert!(created.is_ok(), "{created:?}");
        manager.disable_plugin(MultiversePlugin::NAME, &mut host)?;
        assert!(service.lock().owner.is_none());
        assert!(service.lock().uuids.is_empty());
        let stale = host.chunk_world_host().expect("chunk host").create_world(
            &old_owner,
            &id,
            WorldCreateOptions::new(),
        );
        assert!(stale.is_err(), "old generation owner must be revoked");
        manager.enable_plugin(MultiversePlugin::NAME, &mut host)?;
        let new_owner = service.lock().owner.clone().expect("new owner");
        assert_eq!(new_owner.plugin_name(), MultiversePlugin::NAME);
        assert_ne!(new_owner.generation(), old_owner.generation());
        manager.disable_all(&mut host)?;
        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
