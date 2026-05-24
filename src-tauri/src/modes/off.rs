//! Off mode — no-op.

use async_trait::async_trait;

use crate::modes::{Emit, Mode};

pub struct OffMode;

#[async_trait]
impl Mode for OffMode {
    async fn tick(&mut self) -> anyhow::Result<Emit> {
        Ok(Emit::None)
    }
}
