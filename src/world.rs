use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::MultiverseError;
use crate::gamerules;

const MAX_WORLD_NAME: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct WorldName(String);

impl WorldName {
    pub fn parse(raw: &str) -> Result<Self, MultiverseError> {
        let reason = if raw.is_empty() {
            Some("must not be empty")
        } else if raw.len() > MAX_WORLD_NAME {
            Some("must be at most 64 characters")
        } else if raw.starts_with('.') {
            Some("must not start with a dot")
        } else if raw
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')))
        {
            Some("may only contain letters, digits, '_', '-' and '.'")
        } else {
            None
        };
        match reason {
            Some(reason) => Err(MultiverseError::InvalidWorldName {
                name: raw.to_string(),
                reason,
            }),
            None => Ok(Self(raw.to_string())),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn key(&self) -> String {
        self.0.to_ascii_lowercase()
    }
}

impl fmt::Display for WorldName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for WorldName {
    type Err = MultiverseError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::parse(raw)
    }
}

impl Serialize for WorldName {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for WorldName {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(try_from = "String", into = "String")]
pub enum Environment {
    #[default]
    Normal,
    Nether,
    End,
}

impl Environment {
    pub fn parse(raw: &str) -> Result<Self, MultiverseError> {
        match raw.to_ascii_lowercase().as_str() {
            "normal" | "overworld" => Ok(Self::Normal),
            "nether" | "the_nether" => Ok(Self::Nether),
            "end" | "the_end" => Ok(Self::End),
            _ => Err(MultiverseError::InvalidValue {
                field: "environment",
                value: raw.to_string(),
                expected: "normal, nether or end",
            }),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Nether => "nether",
            Self::End => "end",
        }
    }

    pub fn dimension(self) -> &'static str {
        match self {
            Self::Normal => "minecraft:overworld",
            Self::Nether => "minecraft:the_nether",
            Self::End => "minecraft:the_end",
        }
    }
}

impl fmt::Display for Environment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Environment> for String {
    fn from(value: Environment) -> Self {
        value.as_str().to_string()
    }
}

impl TryFrom<String> for Environment {
    type Error = MultiverseError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(try_from = "String", into = "String")]
pub enum Difficulty {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub fn parse(raw: &str) -> Result<Self, MultiverseError> {
        match raw.to_ascii_lowercase().as_str() {
            "peaceful" | "p" => Ok(Self::Peaceful),
            "easy" | "e" => Ok(Self::Easy),
            "normal" | "n" => Ok(Self::Normal),
            "hard" | "h" => Ok(Self::Hard),
            _ => Err(MultiverseError::InvalidValue {
                field: "difficulty",
                value: raw.to_string(),
                expected: "peaceful, easy, normal or hard",
            }),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Peaceful => "peaceful",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }
}

impl fmt::Display for Difficulty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Difficulty> for String {
    fn from(value: Difficulty) -> Self {
        value.as_str().to_string()
    }
}

impl TryFrom<String> for Difficulty {
    type Error = MultiverseError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(try_from = "String", into = "String")]
pub enum Gamemode {
    #[default]
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl Gamemode {
    pub fn parse(raw: &str) -> Result<Self, MultiverseError> {
        match raw.to_ascii_lowercase().as_str() {
            "survival" | "s" => Ok(Self::Survival),
            "creative" | "c" => Ok(Self::Creative),
            "adventure" | "a" => Ok(Self::Adventure),
            "spectator" | "sp" => Ok(Self::Spectator),
            _ => Err(MultiverseError::InvalidValue {
                field: "gamemode",
                value: raw.to_string(),
                expected: "survival, creative, adventure or spectator",
            }),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }
}

impl fmt::Display for Gamemode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<Gamemode> for String {
    fn from(value: Gamemode) -> Self {
        value.as_str().to_string()
    }
}

impl TryFrom<String> for Gamemode {
    type Error = MultiverseError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct GeneratorSpec {
    pub plugin: String,
    pub id: Option<String>,
}

impl GeneratorSpec {
    pub fn new(plugin: impl Into<String>, id: Option<String>) -> Result<Self, MultiverseError> {
        let spec = Self {
            plugin: plugin.into(),
            id,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn parse(raw: &str) -> Result<Self, MultiverseError> {
        let (plugin, id) = match raw.split_once(':') {
            Some((plugin, id)) => (plugin, Some(id.to_string())),
            None => (raw, None),
        };
        Self::new(plugin, id)
    }

    fn validate(&self) -> Result<(), MultiverseError> {
        if self.plugin.is_empty() {
            return Err(MultiverseError::InvalidValue {
                field: "generator",
                value: "{empty}".to_string(),
                expected: "plugin or plugin:id",
            });
        }
        let valid = |text: &str| {
            !text.is_empty()
                && text
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        };
        if !valid(&self.plugin) || self.id.as_deref().is_some_and(|id| !valid(id)) {
            return Err(MultiverseError::InvalidValue {
                field: "generator",
                value: self.to_string(),
                expected: "plugin or plugin:id using letters, digits, '_', '-' and '.'",
            });
        }
        Ok(())
    }
}

impl fmt::Display for GeneratorSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.id {
            Some(id) => write!(f, "{}:{id}", self.plugin),
            None => f.write_str(&self.plugin),
        }
    }
}

impl From<GeneratorSpec> for String {
    fn from(value: GeneratorSpec) -> Self {
        value.to_string()
    }
}

impl TryFrom<String> for GeneratorSpec {
    type Error = MultiverseError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(&value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpawnLocation {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for SpawnLocation {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 64.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
        }
    }
}

impl SpawnLocation {
    pub fn parse(raw: &str) -> Result<Self, MultiverseError> {
        let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
        if parts.len() != 3 && parts.len() != 5 {
            return Err(MultiverseError::InvalidValue {
                field: "spawn",
                value: raw.to_string(),
                expected: "x,y,z or x,y,z,yaw,pitch",
            });
        }
        let mut numbers = Vec::with_capacity(parts.len());
        for part in &parts {
            let number = part
                .parse::<f32>()
                .map_err(|_| MultiverseError::InvalidValue {
                    field: "spawn",
                    value: raw.to_string(),
                    expected: "x,y,z or x,y,z,yaw,pitch",
                })?;
            numbers.push(number);
        }
        let location = Self {
            x: numbers[0],
            y: numbers[1],
            z: numbers[2],
            yaw: numbers.get(3).copied().unwrap_or(0.0),
            pitch: numbers.get(4).copied().unwrap_or(0.0),
        };
        location.validate()?;
        Ok(location)
    }

    pub fn validate(&self) -> Result<(), MultiverseError> {
        let finite = [self.x, self.y, self.z, self.yaw, self.pitch]
            .iter()
            .all(|value| value.is_finite());
        let in_range = self.x.abs() <= 30_000_000.0
            && self.z.abs() <= 30_000_000.0
            && (-2048.0..=2048.0).contains(&self.y);
        if finite && in_range {
            Ok(())
        } else {
            Err(MultiverseError::InvalidValue {
                field: "spawn",
                value: self.to_string(),
                expected: "finite coordinates within the world border and y in -2048..=2048",
            })
        }
    }
}

impl fmt::Display for SpawnLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.yaw == 0.0 && self.pitch == 0.0 {
            write!(f, "{}, {}, {}", self.x, self.y, self.z)
        } else {
            write!(
                f,
                "{}, {}, {}, {}, {}",
                self.x, self.y, self.z, self.yaw, self.pitch
            )
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GameRuleValue {
    Bool(bool),
    Int(i32),
}

impl GameRuleValue {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" => return Some(Self::Bool(true)),
            "false" | "no" | "off" => return Some(Self::Bool(false)),
            _ => {}
        }
        raw.parse::<i32>().ok().map(Self::Int)
    }
}

impl fmt::Display for GameRuleValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bool(value) => write!(f, "{value}"),
            Self::Int(value) => write!(f, "{value}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", default)]
pub struct WorldSettings {
    pub environment: Environment,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub generator: Option<GeneratorSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    pub difficulty: Difficulty,
    pub gamemode: Gamemode,
    pub spawn: SpawnLocation,
    pub pvp: bool,
    pub animals: bool,
    pub monsters: bool,
    pub auto_load: bool,
    pub keep_spawn_in_memory: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gamerules: BTreeMap<String, GameRuleValue>,
}

impl Default for WorldSettings {
    fn default() -> Self {
        Self {
            environment: Environment::Normal,
            generator: None,
            seed: None,
            difficulty: Difficulty::Normal,
            gamemode: Gamemode::Survival,
            spawn: SpawnLocation::default(),
            pvp: true,
            animals: true,
            monsters: true,
            auto_load: true,
            keep_spawn_in_memory: false,
            gamerules: BTreeMap::new(),
        }
    }
}

impl WorldSettings {
    pub fn validate(&mut self) -> Result<(), MultiverseError> {
        self.spawn.validate()?;
        self.normalize_gamerules()
    }

    pub fn normalize_gamerules(&mut self) -> Result<(), MultiverseError> {
        let mut normalized = BTreeMap::new();
        for (rule, value) in std::mem::take(&mut self.gamerules) {
            let (canonical, kind) = gamerules::lookup(&rule)
                .ok_or_else(|| MultiverseError::UnknownGameRule(rule.clone()))?;
            kind.check(canonical, &value)?;
            normalized.insert(canonical.to_string(), value);
        }
        self.gamerules = normalized;
        Ok(())
    }

    pub fn set_property(&mut self, property: &str, value: &str) -> Result<(), MultiverseError> {
        match normalize_property(property).as_str() {
            "difficulty" => self.difficulty = Difficulty::parse(value)?,
            "gamemode" => self.gamemode = Gamemode::parse(value)?,
            "spawn" => self.spawn = SpawnLocation::parse(value)?,
            "pvp" => self.pvp = parse_bool("pvp", value)?,
            "animals" | "spawnanimals" => self.animals = parse_bool("animals", value)?,
            "monsters" | "spawnmonsters" => self.monsters = parse_bool("monsters", value)?,
            "autoload" => self.auto_load = parse_bool("auto-load", value)?,
            "keepspawninmemory" => {
                self.keep_spawn_in_memory = parse_bool("keep-spawn-in-memory", value)?
            }
            "environment" => return Err(MultiverseError::ImmutableProperty("environment")),
            "generator" => return Err(MultiverseError::ImmutableProperty("generator")),
            "seed" => return Err(MultiverseError::ImmutableProperty("seed")),
            _ => return Err(MultiverseError::UnknownProperty(property.to_string())),
        }
        Ok(())
    }

    pub fn reset_property(&mut self, property: &str) -> Result<(), MultiverseError> {
        let defaults = Self::default();
        match normalize_property(property).as_str() {
            "difficulty" => self.difficulty = defaults.difficulty,
            "gamemode" => self.gamemode = defaults.gamemode,
            "spawn" => self.spawn = defaults.spawn,
            "pvp" => self.pvp = defaults.pvp,
            "animals" | "spawnanimals" => self.animals = defaults.animals,
            "monsters" | "spawnmonsters" => self.monsters = defaults.monsters,
            "autoload" => self.auto_load = defaults.auto_load,
            "keepspawninmemory" => self.keep_spawn_in_memory = defaults.keep_spawn_in_memory,
            "environment" => return Err(MultiverseError::ImmutableProperty("environment")),
            "generator" => return Err(MultiverseError::ImmutableProperty("generator")),
            "seed" => return Err(MultiverseError::ImmutableProperty("seed")),
            _ => return Err(MultiverseError::UnknownProperty(property.to_string())),
        }
        Ok(())
    }
}

fn normalize_property(property: &str) -> String {
    property
        .chars()
        .filter(|c| !matches!(c, '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn parse_bool(field: &'static str, value: &str) -> Result<bool, MultiverseError> {
    match value.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Ok(true),
        "false" | "no" | "off" => Ok(false),
        _ => Err(MultiverseError::InvalidValue {
            field,
            value: value.to_string(),
            expected: "true or false",
        }),
    }
}
