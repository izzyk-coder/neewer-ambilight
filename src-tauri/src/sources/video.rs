//! Video source. Implemented by Team B.
//!
//! Loops a video file. Decoder runs in a background task; the latest decoded
//! frame is exposed via `next_frame`.
//!
//! v1 implementation: ffmpeg-next or alternative pure-Rust crate. Defer if
//! ffmpeg setup is painful — image + screen sources cover most demos.

use async_trait::async_trait;

use crate::sources::{Frame, Source};

pub struct VideoSource {
    path: String,
    // TODO(team-b): decoder task handle + latest-frame watch channel
}

impl VideoSource {
    pub fn new(path: impl Into<String>) -> Self {
        Self { path: path.into() }
    }
}

#[async_trait]
impl Source for VideoSource {
    async fn next_frame(&mut self) -> anyhow::Result<Frame> {
        let _ = &self.path; // TODO(team-b)
        Ok(Frame::empty())
    }
}
