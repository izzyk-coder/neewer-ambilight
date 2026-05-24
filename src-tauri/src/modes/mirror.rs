//! Mirror mode — pull color from a [`Source`], gamma-correct average, smooth.
//!
//! Pipeline (per tick, see plan §"Pipeline"):
//!   1. `source.next_frame()` → Frame (H, W, 3 sRGB bytes)
//!   2. (ImageSource only) optional inner crop — applied at source construction
//!      so we don't re-crop every tick. Screen/Video crop at the source.
//!   3. Average in **linear** RGB (gamma-correct), re-encode to sRGB.
//!   4. Push through the IIR low-pass smoother.
//!   5. Emit `Emit::Color(sRGB)`.
//!
//! Empty frames are skipped (`Emit::None`) so the runner keeps the previous
//! color.

use async_trait::async_trait;

use crate::ipc::{ColorRgb, SourceConfig};
use crate::modes::{Emit, Mode};
use crate::processing::color::{average_linear, IIRSmoother};
use crate::sources::Source;

/// Default α for the IIR smoother. Lower → more inertia. 0.25 = noticeably
/// smoothed but still responsive at 30 Hz tick.
pub const DEFAULT_ALPHA: f32 = 0.25;

pub struct MirrorMode {
    source: Box<dyn Source>,
    smoother: IIRSmoother,
    last_emitted: Option<ColorRgb>,
}

impl MirrorMode {
    /// Build a MirrorMode from a `SourceConfig`. Constructs the appropriate
    /// `Source` implementation; surfaces source-construction errors here so
    /// they can be reported up to the UI instead of failing silently on tick.
    pub fn from_config(config: SourceConfig) -> anyhow::Result<Self> {
        let source: Box<dyn Source> = match config {
            SourceConfig::Screen { region, display_id } => Box::new(
                crate::sources::screen::ScreenSource::new(region, display_id)?,
            ),
            SourceConfig::Image { path, crop } => Box::new(
                crate::sources::image::ImageSource::new(path, crop)?,
            ),
            SourceConfig::Video { path } => {
                Box::new(crate::sources::video::VideoSource::new(path)?)
            }
        };
        Ok(Self {
            source,
            smoother: IIRSmoother::new(DEFAULT_ALPHA),
            last_emitted: None,
        })
    }

    /// Override the smoother α. Useful for tests or future per-panel tuning.
    pub fn with_alpha(mut self, alpha: f32) -> Self {
        self.smoother = IIRSmoother::new(alpha);
        self
    }

    /// The last color this mode emitted, if any.
    pub fn last_emitted(&self) -> Option<ColorRgb> {
        self.last_emitted
    }
}

#[async_trait]
impl Mode for MirrorMode {
    async fn tick(&mut self) -> anyhow::Result<Emit> {
        let frame = self.source.next_frame().await?;
        if frame.is_empty() || frame.pixels.is_empty() {
            return Ok(Emit::None);
        }

        // Gamma-correct mean in linear RGB, re-encoded to sRGB.
        let mean = average_linear(&frame.pixels);

        // Temporal smoothing.
        let smoothed = self.smoother.push(mean);
        self.last_emitted = Some(smoothed);

        Ok(Emit::Color(smoothed))
    }

    async fn close(&mut self) {
        self.smoother.reset();
        self.source.close().await;
    }
}
