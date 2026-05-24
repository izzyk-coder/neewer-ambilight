//! Image source — decodes a still image once via the `image` crate, then
//! serves the cached pixels (with the optional crop already applied) every
//! tick. `next_frame` does no decoding and no per-tick allocation beyond the
//! single `Frame` whose buffer is cloned from the cached one.

use std::sync::Arc;

use async_trait::async_trait;

use crate::ipc::Rect;
use crate::sources::{Frame, Source};

/// Static image source. Loads the file once, caches the (optionally cropped)
/// RGB buffer, and replays it.
pub struct ImageSource {
    path: String,
    crop: Option<Rect>,
    /// Cached cropped, packed RGB bytes (row-major). Wrapped in `Arc` so we
    /// can hand out cheap clones if multiple consumers ever subscribe.
    cached: Arc<Vec<u8>>,
    width: u32,
    height: u32,
}

impl ImageSource {
    /// Create a new ImageSource. Decoding happens immediately and synchronously
    /// — failure to decode/open yields an error here, not later on tick.
    pub fn new(path: impl Into<String>, crop: Option<Rect>) -> anyhow::Result<Self> {
        let path = path.into();
        tracing::info!(target: "sources::image", path = %path, ?crop, "loading image");

        let img = image::open(&path)
            .map_err(|e| anyhow::anyhow!("failed to open image '{path}': {e}"))?
            .to_rgb8();

        let (full_w, full_h) = img.dimensions();
        let (cropped, w, h) = match crop {
            None => (img.into_raw(), full_w, full_h),
            Some(rect) => {
                let (cx, cy, cw, ch) = clamp_rect(rect, full_w, full_h);
                if cw == 0 || ch == 0 {
                    tracing::warn!(
                        target: "sources::image",
                        ?rect, full_w, full_h,
                        "image crop rect is empty after clamping; falling back to full image"
                    );
                    (img.into_raw(), full_w, full_h)
                } else {
                    // `crop_imm` returns a SubImage that's a view; copy out the
                    // pixels into a fresh contiguous buffer.
                    let sub = image::imageops::crop_imm(&img, cx, cy, cw, ch).to_image();
                    let (sw, sh) = sub.dimensions();
                    (sub.into_raw(), sw, sh)
                }
            }
        };

        Ok(Self {
            path,
            crop,
            cached: Arc::new(cropped),
            width: w,
            height: h,
        })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn crop(&self) -> Option<Rect> {
        self.crop
    }
}

/// Clamp a (signed) Rect against an image of size (img_w, img_h), returning a
/// non-negative (x, y, w, h) that fits inside the image (possibly w/h = 0).
fn clamp_rect(rect: Rect, img_w: u32, img_h: u32) -> (u32, u32, u32, u32) {
    let x = rect.x.max(0) as u32;
    let y = rect.y.max(0) as u32;
    let x = x.min(img_w);
    let y = y.min(img_h);
    let w = rect.w.min(img_w.saturating_sub(x));
    let h = rect.h.min(img_h.saturating_sub(y));
    (x, y, w, h)
}

#[async_trait]
impl Source for ImageSource {
    async fn next_frame(&mut self) -> anyhow::Result<Frame> {
        // The pixel buffer is immutable after construction. Clone the Vec via
        // the Arc (cheap-ish for typical image sizes, but still an alloc).
        // Callers that need true zero-copy can hold the Arc directly via a
        // future change to the Frame type; v1 keeps Frame.pixels as Vec<u8>.
        Ok(Frame {
            width: self.width,
            height: self.height,
            pixels: (*self.cached).clone(),
        })
    }
}
