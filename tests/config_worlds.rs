mod common;

use common::world;
use sunrise_multiverse::{
    Difficulty, Environment, GameRuleValue, Gamemode, MultiverseError, WorldName, WorldSettings,
    WorldsFile,
};

#[test]
fn parses_full_worlds_file_and_roundtrips() {
    let text = r#"
[worlds."skyblock"]
environment = "nether"
generator = "skyblock:islands"
seed = 42
difficulty = "hard"
gamemode = "creative"
pvp = false
animals = false
monsters = true
auto-load = false
keep-spawn-in-memory = true
spawn = { x = 1.5, y = 80.0, z = -3.0, yaw = 90.0, pitch = 0.0 }

[worlds."skyblock".gamerules]
doFireTick = false
randomTickSpeed = 7
"#;
    let file = WorldsFile::parse(text).expect("config parses");
    let settings = file.worlds.get(&world("skyblock")).expect("world present");
    assert_eq!(settings.environment, Environment::Nether);
    assert_eq!(
        settings.generator.as_ref().map(ToString::to_string),
        Some("skyblock:islands".to_string())
    );
    assert_eq!(settings.seed, Some(42));
    assert_eq!(settings.difficulty, Difficulty::Hard);
    assert_eq!(settings.gamemode, Gamemode::Creative);
    assert!(!settings.pvp);
    assert!(!settings.animals);
    assert!(settings.monsters);
    assert!(!settings.auto_load);
    assert!(settings.keep_spawn_in_memory);
    assert_eq!(settings.spawn.x, 1.5);
    assert_eq!(settings.spawn.y, 80.0);
    assert_eq!(settings.spawn.z, -3.0);
    assert_eq!(settings.spawn.yaw, 90.0);
    assert_eq!(
        settings.gamerules.get("doFireTick"),
        Some(&GameRuleValue::Bool(false))
    );
    assert_eq!(
        settings.gamerules.get("randomTickSpeed"),
        Some(&GameRuleValue::Int(7))
    );

    let serialized = file.to_toml().expect("config serializes");
    let roundtrip = WorldsFile::parse(&serialized).expect("serialized config parses");
    assert_eq!(roundtrip, file);
}

#[test]
fn applies_defaults_for_missing_settings() {
    let file = WorldsFile::parse("[worlds.flat]\n").expect("empty world table parses");
    let settings = file.worlds.get(&world("flat")).expect("world present");
    let defaults = WorldSettings::default();
    assert_eq!(settings.environment, Environment::Normal);
    assert_eq!(settings.difficulty, Difficulty::Normal);
    assert_eq!(settings.gamemode, Gamemode::Survival);
    assert!(settings.pvp);
    assert!(settings.animals);
    assert!(settings.monsters);
    assert!(settings.auto_load);
    assert!(!settings.keep_spawn_in_memory);
    assert_eq!(settings.spawn, defaults.spawn);
    assert!(settings.gamerules.is_empty());
}

#[test]
fn rejects_unknown_gamerule_and_type_mismatch() {
    let unknown = WorldsFile::parse("[worlds.a.gamerules]\nnotARule = true\n");
    assert!(matches!(
        unknown,
        Err(MultiverseError::UnknownGameRule(rule)) if rule == "notARule"
    ));

    let wrong_type = WorldsFile::parse("[worlds.a.gamerules]\nrandomTickSpeed = true\n");
    assert!(matches!(
        wrong_type,
        Err(MultiverseError::GameRuleType { rule, expected })
            if rule == "randomTickSpeed" && expected == "an integer"
    ));

    let normalized = WorldsFile::parse("[worlds.a.gamerules]\nrandomtickspeed = 9\n")
        .expect("case-insensitive rule parses");
    assert_eq!(
        normalized
            .worlds
            .get(&world("a"))
            .and_then(|settings| settings.gamerules.get("randomTickSpeed")),
        Some(&GameRuleValue::Int(9))
    );
}

#[test]
fn rejects_case_insensitive_duplicate_worlds() {
    let duplicate = WorldsFile::parse("[worlds.Alpha]\n[worlds.alpha]\n");
    assert!(matches!(
        duplicate,
        Err(MultiverseError::Config(message)) if message.contains("differ only by case")
    ));
}

#[test]
fn world_name_rejects_path_traversal_and_illegal_characters() {
    assert!(WorldName::parse("..").is_err());
    assert!(WorldName::parse("../etc").is_err());
    assert!(WorldName::parse("a/b").is_err());
    assert!(WorldName::parse("a\\b").is_err());
    assert!(WorldName::parse("").is_err());
    assert!(WorldName::parse(".hidden").is_err());
    assert!(WorldName::parse("has space").is_err());
    assert!(WorldName::parse(&"a".repeat(65)).is_err());
    assert!(WorldName::parse("valid_name-1.2").is_ok());
}

#[test]
fn rejects_invalid_spawn_and_environment_values() {
    let spawn = WorldName::parse("a").expect("valid name");
    assert!(spawn.as_str() == "a");
    assert!(WorldsFile::parse("[worlds.a]\nspawn = { x = 0.0, y = 9000.0, z = 0.0 }\n").is_err());
    assert!(WorldsFile::parse("[worlds.a]\nenvironment = \"moon\"\n").is_err());
    assert!(WorldsFile::parse("[worlds.a]\ndifficulty = \"impossible\"\n").is_err());
    assert!(WorldsFile::parse("[worlds.a]\ngenerator = \":bad\"\n").is_err());
}
