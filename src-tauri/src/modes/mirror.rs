//! Mirror mode. Implemented by Team B.
//!
//! Holds a Source + IIR smoother. Each tick: read frame, average in linear
//! RGB, smooth, emit ColorRgb.

use async_trait::async_trait;

use crate::ipc::SourceConfig;
use crate::modes::{Emit, Mode};
use crate::sources::Source;

pub struct MirrorMode {
    source: Box<dyn Source>,
    // TODO(team-b): IIRSmoother state, last emitted color
}

impl MirrorMode {
    pub fn from_config(config: SourceConfig) -> anyhow::Result<Self> {
        let source: Box<dyn Source> = match config {
            SourceConfig::Screen { region, display_id } => {
                Box::new(crate::sources::screen::ScreenSource::new(region, display_id))
            }
            SourceConfig::Image { path, crop } => {
                Box::new(crate::sources::image::ImageSource::new(path, crop))
            }
            SourceConfig::Video { path } => {
                Box::new(crate::sources::video::VideoSource::new(path))
            }
        };
        Ok(Self { source })
    }
}

#[async_trait]
impl Mode for MirrorMode {
    async fn tick(&mut self) -> anyhow::Result<Emit> {
        let _frame = self.source.next_frame().await?;
        // TODO(team-b): average linear, smooth, return Emit::Color
        Ok(Emit::None)
    }

    async fn close(&mut self) {
        self.source.close().await;
    }
}
