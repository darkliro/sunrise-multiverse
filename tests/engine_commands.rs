mod common;

use common::{TempDir, world};
use sunrise_multiverse::engine::CONFIRM_TTL_MS;
use sunrise_multiverse::{
    Actor, Inventory, MemoryHost, MultiverseEngine, MultiverseError, WorldHost, WorldsFile,
};

#[test]
fn create_persists_world_and_loads_it() {
    let dir = TempDir::new("create");
    let path = dir.join("worlds.toml");
    let mut engine = MultiverseEngine::open(MemoryHost::new(), &path).expect("engine opens");
    engine
        .dispatch(
            &Actor::console(),
            "/mv create alpha normal -s 7 -d hard -g paper:flat",
        )
        .expect("create works");

    assert!(path.exists());
    let file = WorldsFile::read(&path).expect("file is written");
    let settings = file.worlds.get(&world("alpha")).expect("world persisted");
    assert_eq!(settings.seed, Some(7));
    assert_eq!(settings.difficulty, sunrise_multiverse::Difficulty::Hard);
    assert_eq!(
        settings.generator.as_ref().map(ToString::to_string),
        Some("paper:flat".to_string())
    );
    assert!(
        engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .loaded
    );
}

#[test]
fn import_requires_existing_directory() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    assert!(matches!(
        engine.dispatch(&admin, "/mv import legacy normal"),
        Err(MultiverseError::WorldNotOnDisk(name)) if name == "legacy"
    ));

    engine.host_mut().mark_on_disk(&world("legacy"));
    engine
        .dispatch(&admin, "/mv import legacy nether")
        .expect("import works once the folder exists");
    assert!(
        engine
            .registry()
            .require(&world("legacy"))
            .expect("legacy")
            .loaded
    );
}

#[test]
fn delete_requires_confirmation_and_expires() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");

    let request = engine
        .dispatch(&admin, "/mv delete beta")
        .expect("delete asks for confirmation");
    assert!(request.messages[0].contains("/mv confirm"));
    assert!(engine.registry().get(&world("beta")).is_some());

    engine
        .dispatch(&admin, "/mv confirm")
        .expect("confirmation deletes");
    assert!(engine.registry().get(&world("beta")).is_none());

    engine
        .dispatch(&admin, "/mv create gamma normal")
        .expect("create gamma");
    engine
        .dispatch(&admin, "/mv delete gamma")
        .expect("delete asks again");
    engine.advance_time(CONFIRM_TTL_MS + 1);
    assert!(matches!(
        engine.dispatch(&admin, "/mv confirm"),
        Err(MultiverseError::ConfirmationExpired)
    ));
    assert!(engine.registry().get(&world("gamma")).is_some());
}

#[test]
fn modify_updates_property_and_persists() {
    let dir = TempDir::new("modify");
    let path = dir.join("worlds.toml");
    let mut engine = MultiverseEngine::open(MemoryHost::new(), &path).expect("engine opens");
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create works");

    engine
        .dispatch(&admin, "/mv modify alpha set difficulty hard")
        .expect("set difficulty");
    engine
        .dispatch(&admin, "/mv modify alpha set pvp false")
        .expect("set pvp");
    engine
        .dispatch(&admin, "/mv modify alpha set keep_spawn_in_memory true")
        .expect("set keep-spawn alias");
    engine
        .dispatch(&admin, "/mv modify alpha set autoLoad false")
        .expect("set auto-load alias");

    let settings = engine
        .registry()
        .require(&world("alpha"))
        .expect("alpha")
        .settings
        .clone();
    assert_eq!(settings.difficulty, sunrise_multiverse::Difficulty::Hard);
    assert!(!settings.pvp);
    assert!(settings.keep_spawn_in_memory);
    assert!(!settings.auto_load);

    let persisted = WorldsFile::read(&path).expect("file is written");
    let persisted = persisted
        .worlds
        .get(&world("alpha"))
        .expect("world persisted");
    assert!(!persisted.pvp);

    engine
        .dispatch(&admin, "/mv modify alpha reset difficulty")
        .expect("reset difficulty");
    assert_eq!(
        engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .settings
            .difficulty,
        sunrise_multiverse::Difficulty::Normal
    );

    assert!(matches!(
        engine.dispatch(&admin, "/mv modify alpha set environment nether"),
        Err(MultiverseError::ImmutableProperty("environment"))
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv modify alpha set nonsense true"),
        Err(MultiverseError::UnknownProperty(property)) if property == "nonsense"
    ));
}

#[test]
fn gamerule_uses_actor_world_and_validates_rule() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");
    engine.host_mut().join("Steve", &world("beta"));

    let steve = Actor::player("Steve").grant("multiverse.core.gamerule");
    engine
        .dispatch(&steve, "/mv gamerule randomTickSpeed 5")
        .expect("gamerule uses the actor world");
    let settings = &engine
        .registry()
        .require(&world("beta"))
        .expect("beta")
        .settings;
    assert_eq!(
        settings.gamerules.get("randomTickSpeed"),
        Some(&sunrise_multiverse::GameRuleValue::Int(5))
    );

    engine
        .dispatch(&admin, "/mv gamerule doFireTick false -w alpha")
        .expect("explicit world works");
    assert_eq!(
        engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .settings
            .gamerules
            .get("doFireTick"),
        Some(&sunrise_multiverse::GameRuleValue::Bool(false))
    );

    assert!(matches!(
        engine.dispatch(&admin, "/mv gamerule randomTickSpeed true"),
        Err(MultiverseError::GameRuleType {
            expected: "an integer",
            ..
        })
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv gamerule notARule true"),
        Err(MultiverseError::UnknownGameRule(rule)) if rule == "notARule"
    ));
}

#[test]
fn teleport_requires_loaded_world_and_moves_player() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");
    engine
        .dispatch(&admin, "/mv unload beta")
        .expect("unload beta");

    let steve = Actor::player("Steve").grant("multiverse.core.tp");
    assert!(matches!(
        engine.dispatch(&steve, "/mv tp beta"),
        Err(MultiverseError::WorldNotLoaded(name)) if name == "beta"
    ));

    engine.dispatch(&admin, "/mv load beta").expect("load beta");
    engine
        .dispatch(&steve, "/mv tp beta:10,70,-5")
        .expect("teleport works");
    let teleport = engine.host().teleports().last().expect("teleport recorded");
    assert_eq!(teleport.player, "Steve");
    assert_eq!(teleport.world, world("beta"));
    assert_eq!(teleport.at.x, 10.0);
    assert_eq!(teleport.at.y, 70.0);
    assert_eq!(teleport.at.z, -5.0);
}

#[test]
fn list_and_info_report_registry_state() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta nether")
        .expect("create beta");
    engine
        .dispatch(&admin, "/mv unload beta")
        .expect("unload beta");

    let list = engine.dispatch(&admin, "/mv list").expect("list works");
    let line = &list.messages[0];
    assert!(line.contains("Worlds (2)"));
    assert!(line.contains("alpha [default, loaded]"));
    assert!(line.contains("beta [unloaded]"));

    let info = engine
        .dispatch(&admin, "/mv info alpha")
        .expect("info works");
    assert!(info.messages.contains(&"Environment: normal".to_string()));
    assert!(info.messages.contains(&"Seed: random".to_string()));
    assert!(info.messages.contains(&"Status: loaded".to_string()));
    assert!(info.messages.contains(&"Default: yes".to_string()));

    let beta_info = engine
        .dispatch(&admin, "/mv info beta")
        .expect("info works");
    assert!(beta_info.messages.contains(&"Status: unloaded".to_string()));
    assert!(
        beta_info
            .messages
            .contains(&"Environment: nether".to_string())
    );
}

#[test]
fn reload_adds_updates_and_unloads_removed_worlds() {
    let dir = TempDir::new("reload");
    let path = dir.join("worlds.toml");
    std::fs::write(
        &path,
        "[worlds.alpha]\nauto-load = false\n\n[worlds.beta]\nauto-load = false\n",
    )
    .expect("seed config writes");
    let mut host = MemoryHost::new();
    for name in ["alpha", "beta", "gamma"] {
        host.mark_on_disk(&world(name));
    }
    let mut engine = MultiverseEngine::open(host, &path).expect("engine opens");
    assert!(
        !engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .loaded
    );

    std::fs::write(
        &path,
        "[worlds.alpha]\ndifficulty = \"hard\"\nauto-load = false\n\n[worlds.gamma]\nauto-load = true\n",
    )
    .expect("second config writes");
    let response = engine
        .dispatch(&Actor::console(), "/mv reload")
        .expect("reload works");
    let line = &response.messages[0];
    assert!(line.contains("1 added"), "{line}");
    assert!(line.contains("1 updated"), "{line}");
    assert!(line.contains("1 removed"), "{line}");
    assert_eq!(
        engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .settings
            .difficulty,
        sunrise_multiverse::Difficulty::Hard
    );
    assert!(engine.registry().get(&world("beta")).is_none());
    assert!(
        engine
            .registry()
            .require(&world("gamma"))
            .expect("gamma")
            .loaded
    );

    std::fs::write(&path, "[worlds.gamma]\nauto-load = true\n").expect("third config writes");
    engine
        .dispatch(&Actor::console(), "/mv reload")
        .expect("reload works");
    assert!(engine.registry().get(&world("alpha")).is_none());
    assert_eq!(engine.registry().default_name(), Some(&world("gamma")));
}

#[test]
fn permission_nodes_gate_subcommands() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");

    let bob = Actor::player("Bob");
    assert!(matches!(
        engine.dispatch(&bob, "/mv list"),
        Err(MultiverseError::PermissionDenied(node)) if node == "multiverse.core.list"
    ));
    assert!(matches!(
        engine.dispatch(&bob, "/mv create gamma normal"),
        Err(MultiverseError::PermissionDenied(node)) if node == "multiverse.core.create"
    ));

    let lister = Actor::player("Bob").grant("multiverse.core.list");
    engine.dispatch(&lister, "/mv list").expect("list allowed");

    let teleporter = Actor::player("Bob").grant("multiverse.core.tp");
    engine
        .dispatch(&teleporter, "/mv tp alpha")
        .expect("self teleport allowed");
    assert!(matches!(
        engine.dispatch(&teleporter, "/mv tp Steve alpha"),
        Err(MultiverseError::PermissionDenied(node)) if node == "multiverse.core.tp.other"
    ));
}

#[test]
fn console_teleport_requires_player_name_and_quitting_saves_inventory() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new())
        .with_inventory_isolation(Box::new(sunrise_multiverse::PerWorldInventory::new()));
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");

    assert!(matches!(
        engine.dispatch(&admin, "/mv tp alpha"),
        Err(MultiverseError::Usage(_))
    ));

    engine.host_mut().join("Steve", &world("alpha"));
    engine.set_player_inventory("Steve", Inventory::with_items(["diamond"]));
    engine
        .player_quit("Steve")
        .expect("quit persists inventory");
    assert!(engine.host().player_world("Steve").is_none());

    engine.host_mut().join("Steve", &world("beta"));
    engine.set_player_inventory("Steve", Inventory::with_items(["stone"]));
    engine
        .dispatch(&admin, "/mv tp Steve alpha")
        .expect("teleport works");
    assert_eq!(
        engine
            .player_inventory("Steve")
            .expect("inventory tracked")
            .items,
        vec!["diamond".to_string()]
    );
}
