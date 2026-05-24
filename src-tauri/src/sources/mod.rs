//! Source trait — producer of image frames consumed by Mirror mode.
//!
//! v1 implementors:
//!   - [`screen::ScreenSource`] — region of a display
//!   - [`image::ImageSource`]   — static image file (loaded once)
//!   - [`video::VideoSource`]   — looping video file

use async_trait::async_trait;

pub mod image;
pub mod screen;
pub mod video;

/// An (H, W, 3) sRGB frame. Channel order: R, G, B, byte each.
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// row-major RGB pixels: `pixels[(y * width + x) * 3 + 0..3]`
    pub pixels: Vec<u8>,
}

impl Frame {
    pub fn empty() -> Self {
        Self { width: 0, height: 0, pixels: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }
}

#[async_trait]
pub trait Source: Send + Sync {
    /// Produce the next frame.
    async fn next_frame(&mut self) -> anyhow::Result<Frame>;

    /// Optional cleanup hook called when the mode is torn down.
    async fn close(&mut self) {}
}
