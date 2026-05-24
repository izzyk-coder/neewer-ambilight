//! Screen capture source. Implemented by Team B.
//!
//! macOS: ScreenCaptureKit via the `screencapturekit` crate
//! Windows: Windows.Graphics.Capture via the `windows-capture` crate
//!
//! Cache strategy: a shared full-screen frame is captured at ~30 Hz; each
//! consuming Mirror mode crops its configured region from the cache (cheap).

use async_trait::async_trait;

use crate::ipc::Rect;
use crate::sources::{Frame, Source};

pub struct ScreenSource {
    region: Rect,
    display_id: Option<u32>,
}

impl ScreenSource {
    pub fn new(region: Rect, display_id: Option<u32>) -> Self {
        Self { region, display_id }
    }

    pub fn region(&self) -> Rect {
        self.region
    }

    pub fn display_id(&self) -> Option<u32> {
        self.display_id
    }
}

#[async_trait]
impl Source for ScreenSource {
    async fn next_frame(&mut self) -> anyhow::Result<Frame> {
        // TODO(team-b): platform-specific capture and crop to self.region
        Ok(Frame::empty())
    }
}
