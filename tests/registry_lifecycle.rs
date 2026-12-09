mod common;

use common::world;
use sunrise_multiverse::{Actor, MemoryHost, MultiverseEngine, MultiverseError, WorldHost};

#[test]
fn create_import_load_unload_delete_lifecycle() {
    let mut host = MemoryHost::new();
    host.mark_on_disk(&world("legacy"));
    let mut engine = MultiverseEngine::in_memory(host);
    let admin = Actor::console();

    engine
        .dispatch(&admin, "/mv create world normal")
        .expect("create default works");
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create works");
    assert!(
        engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .loaded
    );

    engine
        .dispatch(&admin, "/mv unload alpha")
        .expect("unload works");
    assert!(
        !engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .loaded
    );

    engine
        .dispatch(&admin, "/mv load alpha")
        .expect("load works");
    assert!(
        engine
            .registry()
            .require(&world("alpha"))
            .expect("alpha")
            .loaded
    );

    engine
        .dispatch(&admin, "/mv import legacy nether")
        .expect("import works");
    assert!(
        engine
            .registry()
            .require(&world("legacy"))
            .expect("legacy")
            .loaded
    );

    engine
        .dispatch(&admin, "/mv delete legacy")
        .expect("delete asks for confirmation");
    engine
        .dispatch(&admin, "/mv confirm")
        .expect("confirmation deletes");
    assert!(engine.registry().get(&world("legacy")).is_none());
    assert!(!engine.host().world_directory_exists(&world("legacy")));
}

#[test]
fn refuses_duplicate_and_missing_worlds() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create works");

    assert!(matches!(
        engine.dispatch(&admin, "/mv create alpha normal"),
        Err(MultiverseError::WorldExists(name)) if name == "alpha"
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv load missing"),
        Err(MultiverseError::WorldNotFound(name)) if name == "missing"
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv import missing normal"),
        Err(MultiverseError::WorldNotOnDisk(name)) if name == "missing"
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv load alpha"),
        Err(MultiverseError::WorldAlreadyLoaded(name)) if name == "alpha"
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv unload missing"),
        Err(MultiverseError::WorldNotFound(name)) if name == "missing"
    ));
}

#[test]
fn refuses_unload_and_delete_of_default_world() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create works");

    assert!(matches!(
        engine.dispatch(&admin, "/mv unload alpha"),
        Err(MultiverseError::DefaultWorld(name)) if name == "alpha"
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv delete alpha"),
        Err(MultiverseError::DefaultWorld(name)) if name == "alpha"
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv confirm"),
        Err(MultiverseError::NothingToConfirm)
    ));
}

#[test]
fn refuses_unload_or_delete_while_players_present() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");
    engine.host_mut().join("Steve", &world("beta"));

    assert!(matches!(
        engine.dispatch(&admin, "/mv unload beta"),
        Err(MultiverseError::WorldInUse { name, players }) if name == "beta" && players == 1
    ));
    assert!(matches!(
        engine.dispatch(&admin, "/mv delete beta"),
        Err(MultiverseError::WorldInUse { name, players }) if name == "beta" && players == 1
    ));
}
