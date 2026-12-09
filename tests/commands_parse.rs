mod common;

use common::world;
use sunrise_multiverse::{
    Difficulty, Environment, GameRuleValue, Gamemode, MvCommand, SpawnLocation,
    commands::ModifyArgs, parse, tokenize,
};

#[test]
fn parses_create_with_flags() {
    let command = parse("/mv create nether nether -s 123 -g paper:noise -d hard -m creative")
        .expect("create parses");
    match command {
        MvCommand::Create(args) => {
            assert_eq!(args.name, world("nether"));
            assert_eq!(args.environment, Environment::Nether);
            assert_eq!(args.seed, Some(123));
            assert_eq!(
                args.generator.as_ref().map(ToString::to_string),
                Some("paper:noise".to_string())
            );
            assert_eq!(args.difficulty, Some(Difficulty::Hard));
            assert_eq!(args.gamemode, Some(Gamemode::Creative));
        }
        other => panic!("expected create, got {other:?}"),
    }

    let bare = parse("mv create end the_end").expect("create without flags parses");
    assert!(matches!(
        bare,
        MvCommand::Create(args) if args.environment == Environment::End && args.seed.is_none()
    ));
}

#[test]
fn parses_teleport_player_and_coordinates() {
    let command = parse("/mv tp Steve nether:10,64,-5,90,15").expect("teleport parses");
    match command {
        MvCommand::Teleport(args) => {
            assert_eq!(args.player.as_deref(), Some("Steve"));
            assert_eq!(args.world, world("nether"));
            assert_eq!(
                args.at,
                Some(SpawnLocation {
                    x: 10.0,
                    y: 64.0,
                    z: -5.0,
                    yaw: 90.0,
                    pitch: 15.0,
                })
            );
        }
        other => panic!("expected teleport, got {other:?}"),
    }

    let self_only = parse("/mv tp spawn").expect("world-only teleport parses");
    assert!(matches!(
        self_only,
        MvCommand::Teleport(args) if args.player.is_none() && args.at.is_none()
    ));
}

#[test]
fn parses_gamerule_with_world_flag() {
    let command = parse("/mv gamerule randomtickspeed 7 -w nether").expect("gamerule parses");
    match command {
        MvCommand::GameRule(args) => {
            assert_eq!(args.rule, "randomTickSpeed");
            assert_eq!(args.value, GameRuleValue::Int(7));
            assert_eq!(args.world, Some(world("nether")));
        }
        other => panic!("expected gamerule, got {other:?}"),
    }

    let flag_first = parse("/mv gamerule -w alpha doFireTick false").expect("flag-first parses");
    assert!(matches!(
        flag_first,
        MvCommand::GameRule(args)
            if args.world == Some(world("alpha"))
                && args.value == GameRuleValue::Bool(false)
    ));
}

#[test]
fn parses_modify_set_reset_and_rejects_add() {
    let set = parse("/mv modify alpha set spawn -10,70,4").expect("set parses");
    match set {
        MvCommand::Modify(ModifyArgs::Set {
            world: name,
            property,
            value,
        }) => {
            assert_eq!(name, world("alpha"));
            assert_eq!(property, "spawn");
            assert_eq!(value, "-10,70,4");
        }
        other => panic!("expected modify set, got {other:?}"),
    }

    let reset = parse("/mv modify alpha reset difficulty").expect("reset parses");
    assert!(matches!(
        reset,
        MvCommand::Modify(ModifyArgs::Reset { world: name, property })
            if name == world("alpha") && property == "difficulty"
    ));

    let add = parse("/mv modify alpha add alias lobby");
    assert!(add.is_err());
}

#[test]
fn rejects_unknown_subcommand_and_bad_flags() {
    assert!(matches!(
        parse("/mv explode alpha"),
        Err(sunrise_multiverse::MultiverseError::UnknownSubcommand(sub)) if sub == "explode"
    ));
    assert!(parse("/mv create alpha normal -z 1").is_err());
    assert!(parse("/mv tp one two three").is_err());
    assert!(parse("/mv create bad/name normal").is_err());
    assert!(parse("/mv create alpha normal -s not-a-number").is_err());
    assert!(parse("/mv gamerule doFireTick").is_err());
}

#[test]
fn tokenizer_handles_quotes_and_rejects_unterminated() {
    let tokens = tokenize("say \"hello world\" tail").expect("quoted input tokenizes");
    assert_eq!(tokens, vec!["say", "hello world", "tail"]);

    let escaped = tokenize("say \"hello \\\"world\\\"\"").expect("escaped quotes tokenize");
    assert_eq!(escaped, vec!["say", "hello \"world\""]);

    assert!(tokenize("say \"unterminated").is_err());
    assert!(tokenize("say trailing\\").is_ok());
}
