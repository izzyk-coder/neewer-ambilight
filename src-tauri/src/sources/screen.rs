//! Screen capture source.
//!
//! Design:
//!   - One **global** capture task per display, lazy-initialized on first
//!     `ScreenSource::new` for that display. It pushes the latest full-display
//!     BGRA frame into a `tokio::sync::watch::Sender<Arc<RawFrame>>`.
//!   - Each `ScreenSource` holds a watch::Receiver and an absolute `Rect`.
//!     `next_frame` reads the latest cached frame, crops to the rect, and
//!     converts BGRA→RGB into a fresh `Frame`.
//!
//! This lets two panels mirroring different regions of the same display share
//! a single underlying capture pipeline.
//!
//! Platform-gated:
//!   - macOS: `screencapturekit` (ScreenCaptureKit).
//!   - Windows: `windows-capture` — TODO stub (see `windows::start_capture`).
//!   - Other platforms: TODO stub returning empty frames.

use std::sync::Arc;

use async_trait::async_trait;
use once_cell::sync::Lazy;
use tokio::sync::watch;

use crate::ipc::Rect;
use crate::sources::{Frame, Source};

/// A raw captured frame in BGRA8 layout (one byte each, B, G, R, A; the alpha
/// channel is ignored downstream). `bytes_per_row` may be larger than
/// `width * 4` due to alignment.
#[derive(Debug, Clone)]
struct RawFrame {
    width: u32,
    height: u32,
    bytes_per_row: u32,
    /// BGRA pixels.
    data: Arc<Vec<u8>>,
}

impl RawFrame {
    fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            bytes_per_row: 0,
            data: Arc::new(Vec::new()),
        }
    }
}

// ---------------------------------------------------------------------------
// Public ScreenSource
// ---------------------------------------------------------------------------

/// Captures (and crops) a region of a display.
pub struct ScreenSource {
    region: Rect,
    display_id: Option<u32>,
    rx: watch::Receiver<RawFrame>,
}

impl ScreenSource {
    /// Create a new ScreenSource for the given display region. The first call
    /// for a given display lazily starts the background capture; subsequent
    /// calls for that display share it.
    pub fn new(region: Rect, display_id: Option<u32>) -> anyhow::Result<Self> {
        tracing::info!(
            target: "sources::screen",
            ?region,
            ?display_id,
            "creating ScreenSource"
        );
        let rx = capture::subscribe(display_id)?;
        Ok(Self { region, display_id, rx })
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
        let raw = { self.rx.borrow().clone() };
        if raw.width == 0 || raw.height == 0 || raw.data.is_empty() {
            return Ok(Frame::empty());
        }
        Ok(crop_bgra_to_rgb(&raw, self.region))
    }
}

// ---------------------------------------------------------------------------
// Crop + BGRA → RGB
// ---------------------------------------------------------------------------

/// Crop a BGRA RawFrame to `rect` (clamped against the frame bounds) and
/// return a packed RGB Frame. Allocates one Vec<u8> sized to the crop.
fn crop_bgra_to_rgb(raw: &RawFrame, rect: Rect) -> Frame {
    let fw = raw.width as i32;
    let fh = raw.height as i32;

    // Clamp the requested rect to the captured frame.
    let x0 = rect.x.max(0).min(fw);
    let y0 = rect.y.max(0).min(fh);
    let x1 = (rect.x.saturating_add(rect.w as i32)).max(0).min(fw);
    let y1 = (rect.y.saturating_add(rect.h as i32)).max(0).min(fh);

    let cw = (x1 - x0).max(0) as u32;
    let ch = (y1 - y0).max(0) as u32;
    if cw == 0 || ch == 0 {
        return Frame::empty();
    }

    let bpr = raw.bytes_per_row as usize;
    let mut out = vec![0u8; (cw * ch * 3) as usize];

    for row in 0..ch {
        let src_y = (y0 as u32 + row) as usize;
        let src_off = src_y * bpr + (x0 as usize) * 4;
        let dst_off = (row * cw * 3) as usize;
        let src_row = &raw.data[src_off..src_off + (cw as usize) * 4];
        let dst_row = &mut out[dst_off..dst_off + (cw as usize) * 3];
        // BGRA -> RGB
        for x in 0..cw as usize {
            let b = src_row[x * 4];
            let g = src_row[x * 4 + 1];
            let r = src_row[x * 4 + 2];
            dst_row[x * 3] = r;
            dst_row[x * 3 + 1] = g;
            dst_row[x * 3 + 2] = b;
        }
    }

    Frame { width: cw, height: ch, pixels: out }
}

// ---------------------------------------------------------------------------
// Per-display capture singleton
// ---------------------------------------------------------------------------

mod capture {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Key into the per-display capture map. `None` is the "primary display"
    /// pseudo-key — most users only have one display, and not every backend
    /// exposes a stable u32 display ID.
    type Key = Option<u32>;

    struct Entry {
        rx: watch::Receiver<RawFrame>,
    }

    // std::sync::Mutex (not tokio's) — the critical section is a HashMap
    // lookup with no awaits, so a sync mutex is correct and avoids the
    // `blocking_lock` panic when called from inside a tokio worker.
    static REGISTRY: Lazy<Mutex<HashMap<Key, Entry>>> =
        Lazy::new(|| Mutex::new(HashMap::new()));

    /// Subscribe to the (lazy-initialized) capture stream for `display_id`.
    pub fn subscribe(display_id: Key) -> anyhow::Result<watch::Receiver<RawFrame>> {
        let mut reg = REGISTRY.lock().expect("screen capture registry mutex poisoned");
        if let Some(entry) = reg.get(&display_id) {
            return Ok(entry.rx.clone());
        }

        let (tx, rx) = watch::channel(RawFrame::empty());
        platform::start(display_id, tx)?;
        reg.insert(display_id, Entry { rx: rx.clone() });
        Ok(rx)
    }
}

// ---------------------------------------------------------------------------
// Platform: macOS (ScreenCaptureKit)
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    use core_video_rs::cv_pixel_buffer::lock::LockTrait;

    use screencapturekit::{
        shareable_content::SCShareableContent,
        stream::{
            configuration::{
                pixel_format::PixelFormat as ScPixelFormat, SCStreamConfiguration,
            },
            content_filter::SCContentFilter,
            output_trait::SCStreamOutputTrait,
            output_type::SCStreamOutputType,
            SCStream,
        },
    };

    use core_media_rs::cm_sample_buffer::CMSampleBuffer;

    /// SCStream output handler. Receives sample buffers and pushes the latest
    /// BGRA frame into our watch channel.
    struct Output {
        tx: watch::Sender<RawFrame>,
    }

    impl SCStreamOutputTrait for Output {
        fn did_output_sample_buffer(
            &self,
            sample_buffer: CMSampleBuffer,
            of_type: SCStreamOutputType,
        ) {
            if of_type != SCStreamOutputType::Screen {
                return;
            }
            match extract_bgra(&sample_buffer) {
                Ok(raw) => {
                    // Ignore send errors — they mean no one is listening
                    // (registry dropped), which is fine.
                    let _ = self.tx.send(raw);
                }
                Err(e) => {
                    tracing::debug!(
                        target: "sources::screen",
                        error = %e,
                        "failed to extract BGRA from sample buffer (frame skipped)"
                    );
                }
            }
        }
    }

    fn extract_bgra(sample: &CMSampleBuffer) -> anyhow::Result<RawFrame> {
        let pb = sample
            .get_pixel_buffer()
            .map_err(|e| anyhow::anyhow!("get_pixel_buffer failed: {e:?}"))?;

        let width = pb.get_width();
        let height = pb.get_height();
        let bpr = pb.get_bytes_per_row();

        if pb.is_planar() {
            anyhow::bail!("unexpected planar pixel buffer from BGRA-configured stream");
        }

        let guard = pb
            .lock()
            .map_err(|e| anyhow::anyhow!("CVPixelBuffer lock failed: {e:?}"))?;
        // The lock guard derefs to &[u8] for the base plane.
        let bytes: &[u8] = &*guard;
        let needed = (bpr as usize).saturating_mul(height as usize);
        if bytes.len() < needed {
            anyhow::bail!(
                "pixel buffer too small: have {}, need {}",
                bytes.len(),
                needed
            );
        }
        let data = bytes[..needed].to_vec();

        Ok(RawFrame {
            width,
            height,
            bytes_per_row: bpr,
            data: Arc::new(data),
        })
    }

    pub fn start(
        display_id: Option<u32>,
        tx: watch::Sender<RawFrame>,
    ) -> anyhow::Result<()> {
        // ScreenCaptureKit doesn't play well with async; run setup on a
        // dedicated OS thread that owns the SCStream for its lifetime.
        std::thread::Builder::new()
            .name(format!("sck-capture-{:?}", display_id))
            .spawn(move || {
                if let Err(e) = run(display_id, tx) {
                    tracing::error!(
                        target: "sources::screen",
                        ?display_id,
                        error = %e,
                        "screen capture thread exited with error"
                    );
                }
            })?;
        Ok(())
    }

    fn run(
        display_id: Option<u32>,
        tx: watch::Sender<RawFrame>,
    ) -> anyhow::Result<()> {
        let content = SCShareableContent::get()
            .map_err(|e| anyhow::anyhow!("SCShareableContent::get failed: {e:?}"))?;
        let displays = content.displays();
        if displays.is_empty() {
            anyhow::bail!("no displays available for capture");
        }

        // Pick the requested display by id, falling back to the first one.
        let display = match display_id {
            Some(want) => displays
                .iter()
                .find(|d| d.display_id() == want)
                .cloned()
                .unwrap_or_else(|| displays[0].clone()),
            None => displays[0].clone(),
        };

        let width = display.width();
        let height = display.height();
        let did = display.display_id();
        tracing::info!(
            target: "sources::screen",
            display_id = did,
            width,
            height,
            "starting ScreenCaptureKit stream"
        );

        let config = SCStreamConfiguration::new()
            .set_width(width)
            .map_err(|e| anyhow::anyhow!("set_width failed: {e:?}"))?
            .set_height(height)
            .map_err(|e| anyhow::anyhow!("set_height failed: {e:?}"))?
            .set_pixel_format(ScPixelFormat::BGRA)
            .map_err(|e| anyhow::anyhow!("set_pixel_format failed: {e:?}"))?
            .set_shows_cursor(false)
            .map_err(|e| anyhow::anyhow!("set_shows_cursor failed: {e:?}"))?
            .set_queue_depth(3)
            .map_err(|e| anyhow::anyhow!("set_queue_depth failed: {e:?}"))?;

        let filter = SCContentFilter::new().with_display_excluding_windows(&display, &[]);
        let mut stream = SCStream::new(&filter, &config);
        let output = Output { tx };
        stream.add_output_handler(output, SCStreamOutputType::Screen);
        stream
            .start_capture()
            .map_err(|e| anyhow::anyhow!("SCStream::start_capture failed: {e:?}"))?;

        // Keep the thread alive forever so the stream and output handler stay
        // alive. Dropping the SCStream would tear down the capture.
        loop {
            std::thread::sleep(Duration::from_secs(60));
        }
    }
}

// ---------------------------------------------------------------------------
// Platform: Windows — TODO stub
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
mod platform {
    use super::*;

    pub fn start(
        display_id: Option<u32>,
        _tx: tokio::sync::watch::Sender<RawFrame>,
    ) -> anyhow::Result<()> {
        // TODO(team-b): implement Windows.Graphics.Capture via the
        // `windows-capture` crate. Plan:
        //   1. Enumerate monitors with windows-capture's Monitor type.
        //   2. Match `display_id` to a monitor, default to primary.
        //   3. Spawn a thread running the capture, pushing latest BGRA frames
        //      into `_tx` in the same RawFrame shape as the macOS path.
        //   4. Convert windows-capture's pixel layout if needed; that crate
        //      emits BGRA8 by default, which matches us.
        tracing::warn!(
            target: "sources::screen",
            ?display_id,
            "Windows screen capture is a v1 stub — frames will be empty"
        );
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Platform: other — TODO stub
// ---------------------------------------------------------------------------

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::*;

    pub fn start(
        display_id: Option<u32>,
        _tx: tokio::sync::watch::Sender<RawFrame>,
    ) -> anyhow::Result<()> {
        tracing::warn!(
            target: "sources::screen",
            ?display_id,
            "ScreenSource is unsupported on this platform — frames will be empty"
        );
        Ok(())
    }
}
