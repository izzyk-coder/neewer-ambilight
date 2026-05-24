//! Solid color mode.

use async_trait::async_trait;

use crate::ipc::ColorRgb;
use crate::modes::{Emit, Mode};

pub struct SolidMode {
    color: ColorRgb,
    emitted_once: bool,
}

impl SolidMode {
    pub fn new(color: ColorRgb) -> Self {
        Self { color, emitted_once: false }
    }

    pub fn set_color(&mut self, color: ColorRgb) {
        self.color = color;
        self.emitted_once = false;
    }
}

#[async_trait]
impl Mode for SolidMode {
    async fn tick(&mut self) -> anyhow::Result<Emit> {
        // Emit once, then return None until color changes — the runner's
        // heartbeat will still resend every 200 ms.
        if !self.emitted_once {
            self.emitted_once = true;
            return Ok(Emit::Color(self.color));
        }
        Ok(Emit::None)
    }
}
