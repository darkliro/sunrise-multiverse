use std::sync::Arc;

use sunrise_multiverse::{MultiversePlugin, WorldManagerService};
use sunrise_plugin_sdk::actor::VecMessageSink;
use sunrise_plugin_sdk::prelude::{
    CommandActor, CommandResult, LiveServerHost, PluginManager, PluginState, SdkError, SdkResult,
};

#[test]
fn multiverse_plugin_registers_service_and_command_in_live_host() -> SdkResult<()> {
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = LiveServerHost::new();
    assert_eq!(manager.enable_all(&mut host)?, vec![MultiversePlugin::NAME]);
    assert_eq!(
        manager.state(MultiversePlugin::NAME),
        Some(&PluginState::Enabled)
    );

    let registered = host.services().require::<WorldManagerService>()?;
    assert!(Arc::ptr_eq(&registered, &service));
    assert!(registered.is_empty());

    let actor = CommandActor::console();
    let mut sink = VecMessageSink::new();
    let mut target = LiveServerHost::new();
    let created =
        host.commands()
            .dispatch(&actor, &mut target, "/mv create lobby normal", &mut sink)?;
    assert!(
        matches!(created, CommandResult::Ok(Some(ref message)) if message.contains("Created")),
        "{created:?}"
    );
    assert_eq!(service.world_names(), vec!["lobby".to_string()]);
    assert_eq!(service.default_world().as_deref(), Some("lobby"));

    let mut alias_sink = VecMessageSink::new();
    let listed =
        host.commands()
            .dispatch(&actor, &mut target, "/multiverse list", &mut alias_sink)?;
    assert!(
        matches!(listed, CommandResult::Ok(Some(ref message)) if message.contains("lobby")),
        "{listed:?}"
    );

    let mut usage_sink = VecMessageSink::new();
    assert!(matches!(
        host.commands()
            .dispatch(&actor, &mut target, "/mv", &mut usage_sink)?,
        CommandResult::Usage(_)
    ));
    Ok(())
}

#[test]
fn disabling_the_plugin_leaves_no_registrations_behind() -> SdkResult<()> {
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = LiveServerHost::new();
    manager.enable_all(&mut host)?;
    assert_eq!(host.commands().command_count(), 1);
    assert!(host.services().contains::<WorldManagerService>());

    service
        .dispatch(
            &sunrise_multiverse::Actor::console(),
            "/mv create alpha normal",
        )
        .map_err(|error| SdkError::PluginError(error.to_string()))?;
    assert_eq!(service.len(), 1);

    manager.disable_all(&mut host)?;
    assert_eq!(
        manager.state(MultiversePlugin::NAME),
        Some(&PluginState::Disabled)
    );
    assert!(host.services().is_empty());
    assert!(host.services().get::<WorldManagerService>().is_none());
    assert_eq!(host.commands().command_count(), 0);
    assert_eq!(host.event_bus().listener_count(), 0);
    assert!(host.folia().folia_handle().is_empty());
    assert!(service.is_empty());
    Ok(())
}
