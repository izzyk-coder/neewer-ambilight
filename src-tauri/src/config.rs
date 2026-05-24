//! Config persistence. Implemented by Team C.
//!
//! Storage location resolution via `directories::ProjectDirs`:
//!   macOS:   ~/Library/Application Support/com.izzykarelin.neewer-ambilight/config.json
//!   Windows: %APPDATA%\izzykarelin\neewer-ambilight\config\config.json
//!
//! Schema is mirrored from `ipc::Panel` for direct serde load/save.

use serde::{Deserialize, Serialize};

use crate::ipc::Panel;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Config {
    pub panels: Vec<Panel>,
}

impl Config {
    pub fn load() -> Self {
        // TODO(team-c): read from disk
        Self::default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let _ = self;
        // TODO(team-c): write to disk
        Ok(())
    }
}
