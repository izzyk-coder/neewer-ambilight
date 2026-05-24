//! Color math. Implemented by Team B.
//!
//! Provides a temporary stub for `srgb_to_hsi` so the rest of the crate
//! builds while Team B fills in the real implementation.

use crate::ipc::{ColorHsi, ColorRgb};

/// Convert sRGB to NEEWER-flavored HSI (H in degrees, S/V in 0..=100).
/// TODO(team-b): implement gamma-correct conversion via the `palette` crate.
pub fn srgb_to_hsi(rgb: ColorRgb) -> ColorHsi {
    // Naive HSV from sRGB — temporary placeholder.
    let r = rgb.r as f32 / 255.0;
    let g = rgb.g as f32 / 255.0;
    let b = rgb.b as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    let s = if max == 0.0 { 0.0 } else { delta / max };
    let v = max;

    ColorHsi {
        h: h.round().clamp(0.0, 360.0) as u16,
        s: (s * 100.0).round().clamp(0.0, 100.0) as u8,
        v: (v * 100.0).round().clamp(0.0, 100.0) as u8,
    }
}
