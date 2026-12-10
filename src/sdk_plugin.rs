//! `sunrise-plugin-sdk` v3.3.0 host binding for the multiverse world manager engine.

use std::sync::{Arc, Mutex, MutexGuard};

use sunrise_plugin_sdk::prelude::{
    ArgSpec, ArgumentType, CommandActor, CommandContext, CommandResult, CommandSpec, Plugin,
    PluginContext, PluginMeta, SdkResult, ServerContext,
};

use crate::engine::{Actor, CommandResponse, MultiverseEngine};
use crate::error::MultiverseError;
use crate::host::MemoryHost;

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

/// Thread-safe facade over [`MultiverseEngine`] shared between the service registry and `/mv`.
pub struct WorldManagerService {
    engine: Mutex<MultiverseEngine<MemoryHost>>,
}

impl WorldManagerService {
    pub fn new() -> Self {
        Self::with_engine(MultiverseEngine::in_memory(MemoryHost::new()))
    }

    pub fn with_engine(engine: MultiverseEngine<MemoryHost>) -> Self {
        Self {
            engine: Mutex::new(engine),
        }
    }

    fn lock(&self) -> MutexGuard<'_, MultiverseEngine<MemoryHost>> {
        match self.engine.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub fn len(&self) -> usize {
        self.lock().registry().len()
    }

    pub fn is_empty(&self) -> bool {
        self.lock().registry().is_empty()
    }

    pub fn world_names(&self) -> Vec<String> {
        self.lock()
            .registry()
            .names()
            .map(std::string::ToString::to_string)
            .collect()
    }

    pub fn default_world(&self) -> Option<String> {
        self.lock()
            .registry()
            .default_name()
            .map(std::string::ToString::to_string)
    }

    pub fn dispatch(&self, actor: &Actor, input: &str) -> Result<CommandResponse, MultiverseError> {
        self.lock().dispatch(actor, input)
    }

    /// Normal teardown: forget every world so a re-enable starts from a clean engine.
    pub fn clear(&self) {
        *self.lock() = MultiverseEngine::in_memory(MemoryHost::new());
    }
}

impl Default for WorldManagerService {
    fn default() -> Self {
        Self::new()
    }
}

/// `sunrise-plugin-sdk` v3.3.0 host binding for `sunrise-multiverse`.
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
            meta: PluginMeta::new(Self::NAME, env!("CARGO_PKG_VERSION")),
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

    fn on_disable(&mut self, _ctx: &mut PluginContext<'_>) -> SdkResult<()> {
        self.service.clear();
        Ok(())
    }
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
    match service.dispatch(&actor, &format!("/mv {}", context.args.join(" "))) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let service = WorldManagerService::new();
        let console = Actor::console();
        let created = service.dispatch(&console, "/mv create alpha normal");
        let Ok(created) = created else {
            panic!("console should be allowed to create worlds: {created:?}");
        };
        assert!(created.messages[0].contains("Created"));
        assert_eq!(service.world_names(), vec!["alpha".to_string()]);
        assert_eq!(service.default_world().as_deref(), Some("alpha"));

        let listed = service.dispatch(&console, "/mv list");
        let Ok(listed) = listed else {
            panic!("console should be allowed to list worlds: {listed:?}");
        };
        assert!(listed.messages[0].contains("alpha [default, loaded]"));
    }

    #[test]
    fn player_without_permission_is_denied() {
        let service = WorldManagerService::new();
        let denied = service.dispatch(&Actor::player("Steve"), "/mv list");
        assert!(matches!(denied, Err(MultiverseError::PermissionDenied(_))));
    }
}
