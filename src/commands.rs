use crate::error::MultiverseError;
use crate::gamerules;
use crate::world::{
    Difficulty, Environment, GameRuleValue, Gamemode, GeneratorSpec, SpawnLocation, WorldName,
};

#[derive(Debug, Clone, PartialEq)]
pub enum MvCommand {
    Create(CreateArgs),
    Import(ImportArgs),
    Load { world: WorldName },
    Unload { world: WorldName },
    Delete { world: WorldName },
    Teleport(TeleportArgs),
    List,
    Info { world: WorldName },
    Modify(ModifyArgs),
    GameRule(GameRuleArgs),
    Reload,
    Confirm,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateArgs {
    pub name: WorldName,
    pub environment: Environment,
    pub generator: Option<GeneratorSpec>,
    pub seed: Option<i64>,
    pub difficulty: Option<Difficulty>,
    pub gamemode: Option<Gamemode>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportArgs {
    pub name: WorldName,
    pub environment: Environment,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TeleportArgs {
    pub player: Option<String>,
    pub world: WorldName,
    pub at: Option<SpawnLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModifyArgs {
    Set {
        world: WorldName,
        property: String,
        value: String,
    },
    Reset {
        world: WorldName,
        property: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameRuleArgs {
    pub rule: String,
    pub value: GameRuleValue,
    pub world: Option<WorldName>,
}

impl MvCommand {
    pub fn permission_node(&self) -> &'static str {
        match self {
            Self::Create(_) => "multiverse.core.create",
            Self::Import(_) => "multiverse.core.import",
            Self::Load { .. } => "multiverse.core.load",
            Self::Unload { .. } => "multiverse.core.unload",
            Self::Delete { .. } => "multiverse.core.delete",
            Self::Teleport(_) => "multiverse.core.tp",
            Self::List => "multiverse.core.list",
            Self::Info { .. } => "multiverse.core.info",
            Self::Modify(_) => "multiverse.core.modify",
            Self::GameRule(_) => "multiverse.core.gamerule",
            Self::Reload => "multiverse.core.reload",
            Self::Confirm => "multiverse.core.confirm",
        }
    }

    pub fn teleport_other_node() -> &'static str {
        "multiverse.core.tp.other"
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArgCursor {
    args: Vec<String>,
    position: usize,
}

impl ArgCursor {
    pub fn new(args: Vec<String>) -> Self {
        Self { args, position: 0 }
    }

    pub fn from_tokens(tokens: &[String]) -> Self {
        Self::new(tokens.to_vec())
    }

    pub fn next_arg(&mut self) -> Option<String> {
        let value = self.args.get(self.position).cloned();
        if value.is_some() {
            self.position += 1;
        }
        value
    }

    pub fn next_required(&mut self, what: &'static str) -> Result<String, MultiverseError> {
        self.next_arg()
            .ok_or(MultiverseError::MissingArgument(what))
    }

    pub fn remaining(&mut self) -> Vec<String> {
        let rest = self.args.split_off(self.position.min(self.args.len()));
        self.position = self.args.len();
        rest
    }

    pub fn is_empty(&self) -> bool {
        self.position >= self.args.len()
    }
}

pub fn tokenize(input: &str) -> Result<Vec<String>, MultiverseError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for character in input.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        match character {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            character if character.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            character => current.push(character),
        }
    }
    if escaped || in_quotes {
        return Err(MultiverseError::Usage("unterminated quote in command"));
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

pub fn parse(input: &str) -> Result<MvCommand, MultiverseError> {
    let mut tokens = tokenize(input)?;
    if tokens
        .first()
        .is_some_and(|token| token == "/mv" || token == "mv")
    {
        tokens.remove(0);
    }
    let mut cursor = ArgCursor::new(tokens);
    let subcommand = cursor.next_arg().ok_or(MultiverseError::Usage(
        "/mv <create|import|load|unload|delete|tp|list|info|modify|gamerule|reload|confirm>",
    ))?;
    match subcommand.to_ascii_lowercase().as_str() {
        "create" => parse_create(&mut cursor),
        "import" => parse_import(&mut cursor),
        "load" => Ok(MvCommand::Load {
            world: parse_world(cursor.next_required("world")?)?,
        }),
        "unload" => Ok(MvCommand::Unload {
            world: parse_world(cursor.next_required("world")?)?,
        }),
        "delete" => Ok(MvCommand::Delete {
            world: parse_world(cursor.next_required("world")?)?,
        }),
        "tp" | "teleport" => parse_teleport(&mut cursor),
        "list" => {
            if cursor.is_empty() {
                Ok(MvCommand::List)
            } else {
                Err(MultiverseError::Usage("/mv list"))
            }
        }
        "info" => Ok(MvCommand::Info {
            world: parse_world(cursor.next_required("world")?)?,
        }),
        "modify" => parse_modify(&mut cursor),
        "gamerule" => parse_gamerule(&mut cursor),
        "reload" => {
            if cursor.is_empty() {
                Ok(MvCommand::Reload)
            } else {
                Err(MultiverseError::Usage("/mv reload"))
            }
        }
        "confirm" => {
            if cursor.is_empty() {
                Ok(MvCommand::Confirm)
            } else {
                Err(MultiverseError::Usage("/mv confirm"))
            }
        }
        other => Err(MultiverseError::UnknownSubcommand(other.to_string())),
    }
}

fn parse_world(raw: String) -> Result<WorldName, MultiverseError> {
    WorldName::parse(&raw)
}

fn parse_create(cursor: &mut ArgCursor) -> Result<MvCommand, MultiverseError> {
    let name = parse_world(cursor.next_required("world name")?)?;
    let environment = Environment::parse(&cursor.next_required("environment")?)?;
    let mut generator = None;
    let mut seed = None;
    let mut difficulty = None;
    let mut gamemode = None;
    while let Some(flag) = cursor.next_arg() {
        match flag.as_str() {
            "-g" | "--generator" => {
                generator = Some(GeneratorSpec::parse(&cursor.next_required("generator")?)?)
            }
            "-s" | "--seed" => {
                let raw = cursor.next_required("seed")?;
                seed = Some(
                    raw.parse::<i64>()
                        .map_err(|_| MultiverseError::InvalidValue {
                            field: "seed",
                            value: raw.clone(),
                            expected: "a 64-bit integer",
                        })?,
                )
            }
            "-d" | "--difficulty" => {
                difficulty = Some(Difficulty::parse(&cursor.next_required("difficulty")?)?)
            }
            "-m" | "--gamemode" => {
                gamemode = Some(Gamemode::parse(&cursor.next_required("gamemode")?)?)
            }
            other => return Err(MultiverseError::UnknownFlag(other.to_string())),
        }
    }
    Ok(MvCommand::Create(CreateArgs {
        name,
        environment,
        generator,
        seed,
        difficulty,
        gamemode,
    }))
}

fn parse_import(cursor: &mut ArgCursor) -> Result<MvCommand, MultiverseError> {
    let name = parse_world(cursor.next_required("world name")?)?;
    let environment = Environment::parse(&cursor.next_required("environment")?)?;
    if !cursor.is_empty() {
        return Err(MultiverseError::Usage("/mv import <world> <environment>"));
    }
    Ok(MvCommand::Import(ImportArgs { name, environment }))
}

fn parse_teleport(cursor: &mut ArgCursor) -> Result<MvCommand, MultiverseError> {
    let positionals = cursor.remaining();
    let (player, target) = match positionals.as_slice() {
        [target] => (None, target.clone()),
        [player, target] => (Some(player.clone()), target.clone()),
        _ => {
            return Err(MultiverseError::Usage(
                "/mv tp [player] <world>[:x,y,z[:yaw,pitch]]",
            ));
        }
    };
    if player.as_deref().is_some_and(|name| name.trim().is_empty()) {
        return Err(MultiverseError::MissingArgument("player"));
    }
    let (world, at) = parse_world_target(&target)?;
    Ok(MvCommand::Teleport(TeleportArgs { player, world, at }))
}

fn parse_world_target(raw: &str) -> Result<(WorldName, Option<SpawnLocation>), MultiverseError> {
    match raw.split_once(':') {
        Some((world, coordinates)) => {
            let world = parse_world(world.to_string())?;
            let at = SpawnLocation::parse(coordinates)?;
            Ok((world, Some(at)))
        }
        None => Ok((parse_world(raw.to_string())?, None)),
    }
}

fn parse_modify(cursor: &mut ArgCursor) -> Result<MvCommand, MultiverseError> {
    let world = parse_world(cursor.next_required("world")?)?;
    let operation = cursor.next_required("set or reset")?;
    let property = cursor.next_required("property")?;
    match operation.to_ascii_lowercase().as_str() {
        "set" => {
            let value = cursor.next_required("property value")?;
            if !cursor.is_empty() {
                return Err(MultiverseError::Usage(
                    "/mv modify <world> set <property> <value>",
                ));
            }
            Ok(MvCommand::Modify(ModifyArgs::Set {
                world,
                property,
                value,
            }))
        }
        "reset" => {
            if !cursor.is_empty() {
                return Err(MultiverseError::Usage(
                    "/mv modify <world> reset <property>",
                ));
            }
            Ok(MvCommand::Modify(ModifyArgs::Reset { world, property }))
        }
        "add" | "remove" | "clear" => Err(MultiverseError::Usage(
            "only 'set' and 'reset' are supported by /mv modify",
        )),
        _ => Err(MultiverseError::Usage(
            "/mv modify <world> <set|reset> <property> [value]",
        )),
    }
}

fn parse_gamerule(cursor: &mut ArgCursor) -> Result<MvCommand, MultiverseError> {
    let mut world = None;
    let mut positionals = Vec::new();
    while let Some(argument) = cursor.next_arg() {
        match argument.as_str() {
            "-w" | "--world" => {
                world = Some(parse_world(cursor.next_required("world")?)?);
            }
            other => positionals.push(other.to_string()),
        }
    }
    let [rule, value] = positionals.as_slice() else {
        return Err(MultiverseError::Usage(
            "/mv gamerule <rule> <value> [-w <world>]",
        ));
    };
    let (canonical, value) = gamerules::parse_value(rule, value)?;
    Ok(MvCommand::GameRule(GameRuleArgs {
        rule: canonical.to_string(),
        value,
        world,
    }))
}
