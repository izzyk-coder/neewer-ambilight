//! Scene mode — passthrough to vendor-native presets.

use async_trait::async_trait;

use crate::modes::{Emit, Mode};

pub struct SceneMode {
    preset: u8,
    sent: bool,
}

impl SceneMode {
    pub fn new(preset: u8) -> Self {
        Self { preset, sent: false }
    }
}

#[async_trait]
impl Mode for SceneMode {
    async fn tick(&mut self) -> anyhow::Result<Emit> {
        if !self.sent {
            self.sent = true;
            return Ok(Emit::Scene(self.preset));
        }
        Ok(Emit::None)
    }
}
