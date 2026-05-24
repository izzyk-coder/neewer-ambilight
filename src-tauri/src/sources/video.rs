//! Video source.
//!
//! v1 status: **TODO / stub.** The Cargo.toml deliberately does not pull in
//! `ffmpeg-next` because requiring libffmpeg headers on every dev machine is
//! fragile (and on Windows ffmpeg-next can be painful to build at all).
//!
//! When we wire up decode in v1.1, the design is:
//!
//!   - Construction spawns a background tokio task that opens the file with
//!     `ffmpeg-next`, decodes frames in a loop, converts each one to packed
//!     RGB at the file's native resolution, and pushes the latest into a
//!     `tokio::sync::watch::Sender<Frame>`. When the decoder reaches EOF it
//!     seeks back to the start (the v1 spec says "loops at native fps").
//!   - `VideoSource::next_frame` simply borrows the watch receiver and clones
//!     out the current frame. The decoder runs at native fps regardless of
//!     how fast/slow the Mirror mode ticks.
//!   - `VideoSource::close` aborts the background task and drops the watch.
//!
//! Until then, `next_frame` returns an empty frame; the Mirror pipeline
//! short-circuits empty frames upstream, so the panel will stay at whatever
//! its last color was (or remain unchanged from Solid/Off transitions).
//!
//! To enable real decode, add the following and replace the stub below:
//!
//! ```toml
//! [target.'cfg(any(target_os = "macos", target_os = "windows"))'.dependencies]
//! ffmpeg-next = "7"
//! ```
//!
//! and run `brew install ffmpeg` (macOS) / `vcpkg install ffmpeg` (Windows)
//! to get the system libraries.

use async_trait::async_trait;

use crate::sources::{Frame, Source};

pub struct VideoSource {
    path: String,
    warned: bool,
    // Future: tokio::sync::watch::Receiver<Frame> + JoinHandle<()>
}

impl VideoSource {
    pub fn new(path: impl Into<String>) -> anyhow::Result<Self> {
        let path = path.into();
        tracing::warn!(
            target: "sources::video",
            path = %path,
            "VideoSource is a v1 stub — no ffmpeg decode wired yet. Frames will be empty."
        );
        Ok(Self { path, warned: false })
    }

    pub fn path(&self) -> &str {
        &self.path
    }
}

#[async_trait]
impl Source for VideoSource {
    async fn next_frame(&mut self) -> anyhow::Result<Frame> {
        if !self.warned {
            tracing::warn!(
                target: "sources::video",
                path = %self.path,
                "VideoSource::next_frame stub: returning empty frame (v1.1 ships real decode)"
            );
            self.warned = true;
        }
        Ok(Frame::empty())
    }

    async fn close(&mut self) {
        tracing::info!(target: "sources::video", path = %self.path, "VideoSource closed");
    }
}
