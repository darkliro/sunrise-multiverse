use crate::error::MultiverseError;
use crate::world::GameRuleValue;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    Bool,
    Int,
}

impl RuleKind {
    pub fn expected(self) -> &'static str {
        match self {
            Self::Bool => "true or false",
            Self::Int => "an integer",
        }
    }

    pub fn check(self, rule: &str, value: &GameRuleValue) -> Result<(), MultiverseError> {
        let matches = matches!(
            (self, value),
            (Self::Bool, GameRuleValue::Bool(_)) | (Self::Int, GameRuleValue::Int(_))
        );
        if matches {
            Ok(())
        } else {
            Err(MultiverseError::GameRuleType {
                rule: rule.to_string(),
                expected: self.expected(),
            })
        }
    }
}

const BOOL_RULES: &[&str] = &[
    "announceAdvancements",
    "blockExplosionDropDecay",
    "commandBlockOutput",
    "disableElytraMovementCheck",
    "disableRaids",
    "doDaylightCycle",
    "doEntityDrops",
    "doFireTick",
    "doImmediateRespawn",
    "doInsomnia",
    "doLimitedCrafting",
    "doMobLoot",
    "doMobSpawning",
    "doPatrolSpawning",
    "doTileDrops",
    "doTraderSpawning",
    "doVinesSpread",
    "doWardenSpawning",
    "doWeatherCycle",
    "drowningDamage",
    "enderPearlsVanishOnDeath",
    "fallDamage",
    "fireDamage",
    "forgiveDeadPlayers",
    "freezeDamage",
    "globalSoundEvents",
    "keepInventory",
    "lavaSourceConversion",
    "logAdminCommands",
    "mobExplosionDropDecay",
    "mobGriefing",
    "naturalRegeneration",
    "projectilesCanBreakBlocks",
    "reducedDebugInfo",
    "sendCommandFeedback",
    "showDeathMessages",
    "spectatorsGenerateChunks",
    "tntExplosionDropDecay",
    "tntExplodes",
    "universalAnger",
    "waterSourceConversion",
];

const INT_RULES: &[&str] = &[
    "maxCommandChainLength",
    "maxCommandForkCount",
    "maxEntityCramming",
    "playersNetherPortalCreativeDelay",
    "playersNetherPortalDefaultDelay",
    "playersSleepingPercentage",
    "randomTickSpeed",
    "snowAccumulationHeight",
    "spawnChunkRadius",
    "spawnRadius",
];

pub fn lookup(rule: &str) -> Option<(&'static str, RuleKind)> {
    let lower = rule.to_ascii_lowercase();
    for candidate in BOOL_RULES {
        if candidate.to_ascii_lowercase() == lower {
            return Some((candidate, RuleKind::Bool));
        }
    }
    for candidate in INT_RULES {
        if candidate.to_ascii_lowercase() == lower {
            return Some((candidate, RuleKind::Int));
        }
    }
    None
}

pub fn known_rules() -> impl Iterator<Item = (&'static str, RuleKind)> {
    BOOL_RULES
        .iter()
        .map(|rule| (*rule, RuleKind::Bool))
        .chain(INT_RULES.iter().map(|rule| (*rule, RuleKind::Int)))
}

pub fn parse_value(
    rule: &str,
    raw: &str,
) -> Result<(&'static str, GameRuleValue), MultiverseError> {
    let (canonical, kind) =
        lookup(rule).ok_or_else(|| MultiverseError::UnknownGameRule(rule.to_string()))?;
    let value = GameRuleValue::parse(raw).ok_or_else(|| MultiverseError::InvalidValue {
        field: "gamerule",
        value: raw.to_string(),
        expected: kind.expected(),
    })?;
    kind.check(canonical, &value)?;
    Ok((canonical, value))
}
