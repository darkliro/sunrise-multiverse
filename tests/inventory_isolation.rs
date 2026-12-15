mod common;

use common::{TempDir, world};
use sunrise_multiverse::{
    Actor, Inventory, InventoryIsolation, MemoryHost, MultiverseEngine, PerWorldInventory,
    WorldHost,
};

#[test]
fn per_world_inventory_saves_and_restores_on_teleport() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new())
        .with_inventory_isolation(Box::new(PerWorldInventory::new()));
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create nether nether")
        .expect("create nether");

    engine.host_mut().join("Steve", &world("alpha"));
    engine.set_player_inventory("Steve", Inventory::with_items(["diamond_sword"]));

    engine
        .dispatch(&admin, "/mv tp Steve nether")
        .expect("teleport to nether");
    assert!(
        engine
            .player_inventory("Steve")
            .expect("inventory tracked")
            .is_empty()
    );

    engine.set_player_inventory("Steve", Inventory::with_items(["blaze_rod"]));
    engine
        .dispatch(&admin, "/mv tp Steve alpha")
        .expect("teleport back");
    assert_eq!(
        engine
            .player_inventory("Steve")
            .expect("inventory tracked")
            .items,
        vec!["diamond_sword".to_string()]
    );

    engine
        .dispatch(&admin, "/mv tp Steve nether")
        .expect("teleport to nether again");
    assert_eq!(
        engine
            .player_inventory("Steve")
            .expect("inventory tracked")
            .items,
        vec!["blaze_rod".to_string()]
    );
}

#[test]
fn shared_inventory_is_preserved_across_worlds() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new());
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create nether nether")
        .expect("create nether");
    engine.host_mut().join("Steve", &world("alpha"));
    engine.set_player_inventory("Steve", Inventory::with_items(["diamond"]));

    engine
        .dispatch(&admin, "/mv tp Steve nether")
        .expect("teleport works");
    assert_eq!(
        engine
            .player_inventory("Steve")
            .expect("inventory tracked")
            .items,
        vec!["diamond".to_string()]
    );
}

#[test]
fn purge_world_drops_only_that_world() {
    let mut store = PerWorldInventory::new();
    store
        .save(
            "Steve",
            &world("alpha"),
            &Inventory::with_items(["diamond"]),
        )
        .expect("save alpha");
    store
        .save("Steve", &world("beta"), &Inventory::with_items(["emerald"]))
        .expect("save beta");
    assert_eq!(store.len(), 2);

    store.purge_world(&world("beta")).expect("purge beta");
    assert_eq!(
        store.load("Steve", &world("alpha")).expect("load alpha"),
        Inventory::with_items(["diamond"])
    );
    assert!(
        store
            .load("Steve", &world("beta"))
            .expect("load beta")
            .is_empty()
    );
    assert_eq!(store.stored_worlds("Steve"), vec![&world("alpha")]);
}

#[test]
fn player_quit_persists_current_inventory() {
    let mut engine = MultiverseEngine::in_memory(MemoryHost::new())
        .with_inventory_isolation(Box::new(PerWorldInventory::new()));
    let admin = Actor::console();
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha");
    engine
        .dispatch(&admin, "/mv create beta normal")
        .expect("create beta");
    engine.host_mut().join("Steve", &world("alpha"));
    engine.set_player_inventory("Steve", Inventory::with_items(["diamond"]));

    engine.player_quit("Steve").expect("quit persists");
    assert!(engine.player_inventory("Steve").is_none());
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

#[test]
fn per_world_inventories_persist_across_engine_reload() {
    let dir = TempDir::new("inventory-persist");
    let path = dir.join("inventories.toml");
    let admin = Actor::console();

    {
        let store = PerWorldInventory::open(&path).expect("open persistent store");
        let mut engine = MultiverseEngine::in_memory(MemoryHost::new())
            .with_inventory_isolation(Box::new(store));
        engine
            .dispatch(&admin, "/mv create alpha normal")
            .expect("create alpha");
        engine
            .dispatch(&admin, "/mv create nether nether")
            .expect("create nether");
        engine.host_mut().join("Steve", &world("alpha"));
        engine.set_player_inventory("Steve", Inventory::with_items(["diamond_sword"]));
        engine
            .dispatch(&admin, "/mv tp Steve nether")
            .expect("teleport to nether");
        engine.set_player_inventory("Steve", Inventory::with_items(["blaze_rod"]));
        engine.player_quit("Steve").expect("quit persists");
    }
    assert!(path.exists(), "inventories.toml should be written");

    let store = PerWorldInventory::open(&path).expect("reopen persistent store");
    let mut engine =
        MultiverseEngine::in_memory(MemoryHost::new()).with_inventory_isolation(Box::new(store));
    engine
        .dispatch(&admin, "/mv create alpha normal")
        .expect("create alpha after reload");
    engine
        .dispatch(&admin, "/mv create nether nether")
        .expect("create nether after reload");
    engine.host_mut().join("Steve", &world("alpha"));
    engine
        .dispatch(&admin, "/mv tp Steve nether")
        .expect("teleport to nether after reload");
    assert_eq!(
        engine
            .player_inventory("Steve")
            .expect("nether inventory loaded")
            .items,
        vec!["blaze_rod".to_string()]
    );
    engine
        .dispatch(&admin, "/mv tp Steve alpha")
        .expect("teleport back to alpha");
    assert_eq!(
        engine
            .player_inventory("Steve")
            .expect("alpha inventory loaded")
            .items,
        vec!["diamond_sword".to_string()]
    );
}

#[test]
fn purge_world_persists_removal_to_disk() {
    let dir = TempDir::new("inventory-purge-persist");
    let path = dir.join("inventories.toml");
    {
        let mut store = PerWorldInventory::open(&path).expect("open persistent store");
        store
            .save(
                "Steve",
                &world("alpha"),
                &Inventory::with_items(["diamond"]),
            )
            .expect("save alpha");
        store
            .save("Steve", &world("beta"), &Inventory::with_items(["emerald"]))
            .expect("save beta");
        store.purge_world(&world("beta")).expect("purge beta");
    }
    let mut reopened = PerWorldInventory::open(&path).expect("reopen persistent store");
    assert_eq!(
        reopened.load("Steve", &world("alpha")).expect("load alpha"),
        Inventory::with_items(["diamond"])
    );
    assert!(
        reopened
            .load("Steve", &world("beta"))
            .expect("load beta")
            .is_empty()
    );
}
