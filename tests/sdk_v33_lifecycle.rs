mod common;

use std::sync::Arc;

use common::TempDir;
use sunrise_multiverse::{
    Actor, Inventory, InventoryIsolation, MultiversePlugin, PerWorldInventory, WorldManagerService,
    WorldName,
};
use sunrise_plugin_sdk::actor::VecMessageSink;
use sunrise_plugin_sdk::prelude::{
    CommandActor, CommandResult, LiveServerHost, PluginManager, PluginState, SdkError, SdkResult,
    ServerContext, WorldId,
};

fn host_with_data_dir(dir: &TempDir) -> LiveServerHost {
    let mut host = LiveServerHost::new();
    host.server_mut().set_data_dir(dir.path());
    host
}

fn has_world(host: &LiveServerHost, name: &str) -> bool {
    ServerContext::world_ids(host)
        .iter()
        .any(|id| id.as_str() == name)
}

fn run(service: &WorldManagerService, host: &mut LiveServerHost, line: &str) -> SdkResult<()> {
    service
        .dispatch(host, &Actor::console(), line)
        .map(|_| ())
        .map_err(|error| SdkError::PluginError(error.to_string()))
}

#[test]
fn multiverse_plugin_registers_service_and_command_in_live_host() -> SdkResult<()> {
    let dir = TempDir::new("sdk-command");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = host_with_data_dir(&dir);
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
    let mut target = host_with_data_dir(&dir);
    let created =
        host.commands()
            .dispatch(&actor, &mut target, "/mv create lobby normal", &mut sink)?;
    assert!(
        matches!(created, CommandResult::Ok(Some(ref message)) if message.contains("Created")),
        "{created:?}"
    );
    assert!(
        has_world(&target, "lobby"),
        "target host should own the world"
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
fn worlds_are_created_unloaded_and_deleted_on_the_server() -> SdkResult<()> {
    let dir = TempDir::new("sdk-lifecycle");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = host_with_data_dir(&dir);
    manager.enable_all(&mut host)?;

    run(&service, &mut host, "/mv create alpha normal")?;
    run(&service, &mut host, "/mv create beta normal")?;
    run(&service, &mut host, "/mv create gamma nether")?;
    assert!(has_world(&host, "alpha"));
    assert!(has_world(&host, "beta"));
    assert!(has_world(&host, "gamma"));

    run(&service, &mut host, "/mv unload beta")?;
    assert!(!has_world(&host, "beta"), "unload should detach the world");
    assert!(service.world_names().contains(&"beta".to_string()));

    run(&service, &mut host, "/mv delete gamma")?;
    run(&service, &mut host, "/mv confirm")?;
    assert!(!has_world(&host, "gamma"), "delete should remove the world");
    assert!(!service.world_names().contains(&"gamma".to_string()));

    assert!(has_world(&host, "alpha"));
    Ok(())
}

#[test]
fn import_loads_an_unloaded_world_through_the_chunk_world_host() -> SdkResult<()> {
    let dir = TempDir::new("sdk-import");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = host_with_data_dir(&dir);
    manager.enable_all(&mut host)?;
    assert!(!has_world(&host, "legacy"), "world starts unloaded");

    run(&service, &mut host, "/mv import legacy normal")?;
    assert!(
        has_world(&host, "legacy"),
        "import should call ChunkWorldHost::load_world for an unloaded world"
    );
    assert_eq!(service.world_names(), vec!["legacy".to_string()]);
    assert!(service.world_uuid("legacy").is_some());
    Ok(())
}

#[test]
fn persisted_inventories_file_survives_plugin_re_enable() -> SdkResult<()> {
    let dir = TempDir::new("sdk-inventory-persist");
    let path = dir
        .path()
        .join(MultiversePlugin::NAME)
        .join("inventories.toml");
    let alpha =
        WorldName::parse("alpha").map_err(|error| SdkError::PluginError(error.to_string()))?;
    {
        let mut store = PerWorldInventory::open(&path)
            .map_err(|error| SdkError::PluginError(error.to_string()))?;
        store
            .save("Steve", &alpha, &Inventory::with_items(["diamond_sword"]))
            .map_err(|error| SdkError::PluginError(error.to_string()))?;
    }

    let plugin = MultiversePlugin::new();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;
    let mut host = host_with_data_dir(&dir);
    manager.enable_all(&mut host)?;
    manager.disable_all(&mut host)?;
    manager.enable_all(&mut host)?;

    let mut reopened =
        PerWorldInventory::open(&path).map_err(|error| SdkError::PluginError(error.to_string()))?;
    assert_eq!(
        reopened
            .load("Steve", &alpha)
            .map_err(|error| SdkError::PluginError(error.to_string()))?,
        Inventory::with_items(["diamond_sword"])
    );
    Ok(())
}

#[test]
fn persisted_worlds_are_restored_after_re_enable() -> SdkResult<()> {
    let dir = TempDir::new("sdk-persist");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = host_with_data_dir(&dir);
    manager.enable_all(&mut host)?;
    run(&service, &mut host, "/mv create lobby normal")?;
    assert!(has_world(&host, "lobby"));

    manager.disable_all(&mut host)?;
    assert!(
        !has_world(&host, "lobby"),
        "disable should unload the world"
    );
    assert!(service.is_empty());
    let persisted = dir.path().join(MultiversePlugin::NAME).join("worlds.toml");
    assert!(
        persisted.exists(),
        "worlds.toml should be written on disable"
    );

    manager.enable_all(&mut host)?;
    assert!(
        has_world(&host, "lobby"),
        "re-enable should recreate the world"
    );
    assert_eq!(service.world_names(), vec!["lobby".to_string()]);
    Ok(())
}

#[test]
fn disabling_the_plugin_leaves_no_registrations_or_worlds_behind() -> SdkResult<()> {
    let dir = TempDir::new("sdk-disable");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;

    let mut host = host_with_data_dir(&dir);
    manager.enable_all(&mut host)?;
    assert_eq!(host.commands().command_count(), 1);
    assert!(host.services().contains::<WorldManagerService>());

    run(&service, &mut host, "/mv create alpha normal")?;
    assert_eq!(service.len(), 1);
    assert!(has_world(&host, "alpha"));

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
    assert!(!has_world(&host, "alpha"));
    Ok(())
}

#[test]
fn adopts_chunk_world_host_and_tracks_world_uuids_until_disable() -> SdkResult<()> {
    let dir = TempDir::new("sdk-adopt");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;
    let mut host = host_with_data_dir(&dir);
    assert!(ServerContext::chunk_world_host(&mut host).is_some());
    manager.enable_all(&mut host)?;
    assert!(service.has_owner());

    run(&service, &mut host, "/mv create alpha normal")?;
    let id = WorldId::new("alpha").map_err(|error| SdkError::PluginError(error.to_string()))?;
    let host_uuid = host
        .chunk_world_host()
        .and_then(|chunks| chunks.world_uuid(&id))
        .expect("host tracks the created world uuid");
    assert_eq!(service.world_uuid("alpha"), Some(host_uuid));
    assert!(has_world(&host, "alpha"));

    manager.disable_all(&mut host)?;
    assert_eq!(
        manager.state(MultiversePlugin::NAME),
        Some(&PluginState::Disabled)
    );
    assert!(!service.has_owner());
    assert!(service.world_uuid("alpha").is_none());
    assert!(service.is_empty());
    assert!(!has_world(&host, "alpha"));
    assert_eq!(host.commands().command_count(), 0);
    Ok(())
}

#[test]
fn falls_back_without_chunk_world_host_and_cleans_up_on_disable() -> SdkResult<()> {
    let dir = TempDir::new("sdk-fallback");
    let plugin = MultiversePlugin::new();
    let service = plugin.service();
    let mut manager = PluginManager::new();
    manager.register(Box::new(plugin))?;
    let mut host = common::ForeignHost::new();
    host.set_data_dir(dir.path());
    manager.enable_all(&mut host)?;
    assert_eq!(
        manager.state(MultiversePlugin::NAME),
        Some(&PluginState::Enabled)
    );
    assert!(!service.has_owner());

    let mut list_sink = VecMessageSink::new();
    let listed = host.dispatch_command("/mv list", &mut list_sink)?;
    assert!(matches!(listed, CommandResult::Ok(_)), "{listed:?}");

    let mut create_sink = VecMessageSink::new();
    let created = host.dispatch_command("/mv create alpha normal", &mut create_sink)?;
    assert!(matches!(created, CommandResult::Error(_)), "{created:?}");
    assert!(service.world_names().is_empty());

    manager.disable_plugin(MultiversePlugin::NAME, &mut host)?;
    assert_eq!(
        manager.state(MultiversePlugin::NAME),
        Some(&PluginState::Disabled)
    );
    assert!(!service.has_owner());
    assert!(service.is_empty());
    assert_eq!(host.commands().command_count(), 0);

    manager.enable_all(&mut host)?;
    assert!(!service.has_owner());
    manager.disable_all(&mut host)?;
    Ok(())
}
