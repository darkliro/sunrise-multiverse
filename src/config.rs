use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::MultiverseError;
use crate::world::{WorldName, WorldSettings};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldsFile {
    #[serde(default)]
    pub worlds: BTreeMap<WorldName, WorldSettings>,
}

impl WorldsFile {
    pub fn parse(text: &str) -> Result<Self, MultiverseError> {
        let parsed: Self = toml::from_str(text)
            .map_err(|error| MultiverseError::Config(format!("could not parse: {error}")))?;
        parsed.validated()
    }

    pub fn read(path: &Path) -> Result<Self, MultiverseError> {
        let text = std::fs::read_to_string(path).map_err(|error| {
            MultiverseError::Config(format!("could not read {}: {error}", path.display()))
        })?;
        Self::parse(&text)
    }

    pub fn validated(mut self) -> Result<Self, MultiverseError> {
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for (name, settings) in &mut self.worlds {
            settings.validate()?;
            let key = name.key();
            if let Some(previous) = seen.insert(key.clone(), name.as_str().to_string()) {
                return Err(MultiverseError::Config(format!(
                    "worlds '{previous}' and '{}' differ only by case",
                    name.as_str()
                )));
            }
        }
        Ok(self)
    }

    pub fn to_toml(&self) -> Result<String, MultiverseError> {
        toml::to_string_pretty(self)
            .map_err(|error| MultiverseError::Config(format!("could not serialize: {error}")))
    }

    pub fn write(&self, path: &Path) -> Result<(), MultiverseError> {
        let text = self.to_toml()?;
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).map_err(|error| {
                MultiverseError::Config(format!("could not create {}: {error}", parent.display()))
            })?;
        }
        let temporary = path.with_extension("toml.tmp");
        std::fs::write(&temporary, text).map_err(|error| {
            MultiverseError::Config(format!("could not write {}: {error}", temporary.display()))
        })?;
        std::fs::rename(&temporary, path).map_err(|error| {
            MultiverseError::Config(format!("could not replace {}: {error}", path.display()))
        })
    }
}
