//! Config persistence (Team C).
//!
//! Storage location is resolved via `directories::ProjectDirs`:
//!   macOS:   ~/Library/Application Support/com.izzykarelin.neewer-ambilight/config.json
//!   Windows: %APPDATA%\izzykarelin\neewer-ambilight\config\config.json
//!
//! Schema is mirrored from `ipc::Panel` so we can `serde_json` the whole thing.
//!
//! Writes go through `save()` which is atomic: dump to `config.json.tmp` then
//! rename so a crash mid-write can't leave a corrupted file behind.

use std::path::{Path, PathBuf};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};

use crate::ipc::Panel;

/// On-disk app state. Currently just the paired panels and their per-panel
/// mode config. Future fields (theme, last-region, etc.) can be added here
/// behind `#[serde(default)]`.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub panels: Vec<Panel>,
}

impl Config {
    /// Return the absolute path to the config file, creating parent dirs as
    /// needed. Idempotent.
    pub fn path() -> anyhow::Result<PathBuf> {
        let proj = directories::ProjectDirs::from("com", "izzykarelin", "neewer-ambilight")
            .ok_or_else(|| anyhow::anyhow!("could not resolve project config dir"))?;
        let dir = proj.config_dir();
        std::fs::create_dir_all(dir)
            .with_context(|| format!("creating config dir {}", dir.display()))?;
        Ok(dir.join("config.json"))
    }

    /// Load from disk. Returns `Config::default()` when the file is missing or
    /// unreadable — we never want a corrupt config to wedge startup.
    pub fn load() -> Self {
        match Self::try_load() {
            Ok(cfg) => {
                info!(panels = cfg.panels.len(), "config loaded");
                cfg
            }
            Err(err) => {
                warn!(error = %err, "config load failed — starting with empty config");
                Self::default()
            }
        }
    }

    fn try_load() -> anyhow::Result<Self> {
        let path = Self::path()?;
        if !path.exists() {
            debug!(path = %path.display(), "no config file yet");
            return Ok(Self::default());
        }
        let bytes = std::fs::read(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let cfg: Self = serde_json::from_slice(&bytes)
            .with_context(|| format!("parsing {}", path.display()))?;
        Ok(cfg)
    }

    /// Atomically write the current config to disk. Writes a sibling
    /// `.tmp` file then renames over the destination.
    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path()?;
        Self::save_to(self, &path)
    }

    fn save_to(&self, path: &Path) -> anyhow::Result<()> {
        let json = serde_json::to_vec_pretty(self).context("serializing config")?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &json)
            .with_context(|| format!("writing {}", tmp.display()))?;
        std::fs::rename(&tmp, path)
            .with_context(|| format!("renaming {} -> {}", tmp.display(), path.display()))?;
        debug!(path = %path.display(), bytes = json.len(), "config saved");
        Ok(())
    }
}
