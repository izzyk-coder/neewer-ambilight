//! Image source. Implemented by Team B.
//!
//! Loads once via the `image` crate; `next_frame` returns the cached buffer.
//! Honors an optional crop rect.

use async_trait::async_trait;

use crate::ipc::Rect;
use crate::sources::{Frame, Source};

pub struct ImageSource {
    path: String,
    crop: Option<Rect>,
    // TODO(team-b): cached decoded RgbImage
}

impl ImageSource {
    pub fn new(path: impl Into<String>, crop: Option<Rect>) -> Self {
        Self { path: path.into(), crop }
    }
}

#[async_trait]
impl Source for ImageSource {
    async fn next_frame(&mut self) -> anyhow::Result<Frame> {
        let _ = (&self.path, &self.crop); // TODO(team-b)
        Ok(Frame::empty())
    }
}
