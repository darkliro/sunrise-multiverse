#![allow(dead_code)]

use std::path::{Path, PathBuf};

use sunrise_multiverse::{MemoryHost, MultiverseEngine, WorldName};

pub fn engine() -> MultiverseEngine<MemoryHost> {
    MultiverseEngine::in_memory(MemoryHost::new())
}

pub fn world(name: &str) -> WorldName {
    WorldName::parse(name).expect("test world name is valid")
}

pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(label: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("sunrise-multiverse-{}-{label}", std::process::id()));
        std::fs::remove_dir_all(&path).ok();
        std::fs::create_dir_all(&path).expect("temporary directory can be created");
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn join(&self, file: &str) -> PathBuf {
        self.path.join(file)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.path).ok();
    }
}
