//! Color math — gamma-correct sRGB <-> linear conversion, mean averaging,
//! sRGB → HSV (for NEEWER HSI commands), and a one-pole temporal IIR
//! smoother for Mirror mode.
//!
//! All averaging happens in **linear** RGB via the `palette` crate. The result
//! is re-encoded to sRGB right before it leaves the pipeline.

use palette::{FromColor, Hsv, Srgb};

use crate::ipc::{ColorHsi, ColorRgb};

/// Convert a single sRGB byte (0..=255) to linear-light f32 (0.0..=1.0) using
/// the exact piecewise sRGB transfer function (via `palette`).
#[inline]
pub fn srgb_to_linear_u8(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    // sRGB EOTF (piecewise) — matches palette's Srgb::into_linear.
    if s <= 0.040_448_237 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert linear-light f32 (0.0..=1.0) to sRGB byte (0..=255) using the exact
/// piecewise sRGB OETF.
#[inline]
pub fn linear_to_srgb_u8(f: f32) -> u8 {
    let f = f.clamp(0.0, 1.0);
    let s = if f <= 0.003_130_8 {
        f * 12.92
    } else {
        1.055 * f.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// Convert sRGB to NEEWER-flavored HSI (H in degrees 0..=360, S/V in 0..=100).
///
/// This conversion is "faithful": no saturation floor is applied here. The
/// Mirror mode applies a floor via [`srgb_to_hsi_with_floor`] so desaturated
/// scenes still drive visible color on the panels.
pub fn srgb_to_hsi(rgb: ColorRgb) -> ColorHsi {
    let srgb = Srgb::new(
        rgb.r as f32 / 255.0,
        rgb.g as f32 / 255.0,
        rgb.b as f32 / 255.0,
    );
    let hsv: Hsv = Hsv::from_color(srgb);

    let h_raw = hsv.hue.into_positive_degrees();
    // Normalize hue to [0, 360). `into_positive_degrees` already returns
    // 0..=360 but rounding could push it to 360.
    let mut h = h_raw.round() as i32;
    if h < 0 {
        h += 360;
    }
    if h >= 360 {
        h -= 360;
    }
    let s = (hsv.saturation.clamp(0.0, 1.0) * 100.0).round() as u8;
    let v = (hsv.value.clamp(0.0, 1.0) * 100.0).round() as u8;

    ColorHsi { h: h as u16, s, v }
}

/// Same as [`srgb_to_hsi`] but clamps the saturation to a minimum value so
/// desaturated scenes (e.g., overall-grey screen contents) still drive a
/// visible color on the panel. Recommended floor: `40`.
pub fn srgb_to_hsi_with_floor(rgb: ColorRgb, s_floor: u8) -> ColorHsi {
    let mut hsi = srgb_to_hsi(rgb);
    if hsi.s < s_floor {
        hsi.s = s_floor;
    }
    hsi
}

/// Compute the linear-RGB mean of an `(H, W, 3)` row-major sRGB byte buffer
/// and return the result re-encoded back to sRGB.
///
/// Returns black (0,0,0) for an empty buffer. The buffer length must be a
/// multiple of 3; trailing bytes are ignored.
pub fn average_linear(pixels: &[u8]) -> ColorRgb {
    let n = pixels.len() / 3;
    if n == 0 {
        return ColorRgb { r: 0, g: 0, b: 0 };
    }

    let mut sum_r = 0.0_f64;
    let mut sum_g = 0.0_f64;
    let mut sum_b = 0.0_f64;

    // The hot path: unroll the per-pixel linearize → accumulate.
    let mut i = 0;
    while i + 3 <= pixels.len() {
        sum_r += srgb_to_linear_u8(pixels[i]) as f64;
        sum_g += srgb_to_linear_u8(pixels[i + 1]) as f64;
        sum_b += srgb_to_linear_u8(pixels[i + 2]) as f64;
        i += 3;
    }

    let inv = 1.0 / n as f64;
    // Re-encode the linear mean back to sRGB byte space ourselves so the
    // function has no dependency on palette's conversion direction.
    ColorRgb {
        r: linear_to_srgb_u8((sum_r * inv) as f32),
        g: linear_to_srgb_u8((sum_g * inv) as f32),
        b: linear_to_srgb_u8((sum_b * inv) as f32),
    }
}

/// One-pole low-pass (exponential) IIR smoother for ColorRgb. Operates in
/// **linear** RGB so equal exponential time constants are perceptually fair.
///
/// `alpha` is the weight of each new sample: `out = alpha*in + (1-alpha)*prev`.
/// Lower α → more smoothing / more inertia. Default Mirror α: `0.25`.
#[derive(Debug, Clone)]
pub struct IIRSmoother {
    alpha: f32,
    /// State held in linear-RGB f32. `None` until first sample.
    state: Option<[f32; 3]>,
}

impl IIRSmoother {
    /// Construct with the given α. α is clamped to (0, 1].
    pub fn new(alpha: f32) -> Self {
        let alpha = alpha.clamp(f32::EPSILON, 1.0);
        Self { alpha, state: None }
    }

    /// Push a new sRGB sample and return the smoothed sRGB color.
    pub fn push(&mut self, rgb: ColorRgb) -> ColorRgb {
        let lin = [
            srgb_to_linear_u8(rgb.r),
            srgb_to_linear_u8(rgb.g),
            srgb_to_linear_u8(rgb.b),
        ];

        let smoothed = match self.state {
            None => lin,
            Some(prev) => [
                self.alpha * lin[0] + (1.0 - self.alpha) * prev[0],
                self.alpha * lin[1] + (1.0 - self.alpha) * prev[1],
                self.alpha * lin[2] + (1.0 - self.alpha) * prev[2],
            ],
        };
        self.state = Some(smoothed);

        ColorRgb {
            r: linear_to_srgb_u8(smoothed[0]),
            g: linear_to_srgb_u8(smoothed[1]),
            b: linear_to_srgb_u8(smoothed[2]),
        }
    }

    /// Forget the previous state. The next `push` will pass through unchanged.
    pub fn reset(&mut self) {
        self.state = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_linear_roundtrip_is_stable() {
        for v in 0u8..=255 {
            let back = linear_to_srgb_u8(srgb_to_linear_u8(v));
            assert!(
                back.abs_diff(v) <= 1,
                "roundtrip drift at {v}: got {back}"
            );
        }
    }

    #[test]
    fn average_of_constant_is_constant() {
        let pixels = vec![128u8; 3 * 1000];
        let avg = average_linear(&pixels);
        // Linear-RGB mean of constant sRGB 128 should re-encode close to 128.
        assert!((avg.r as i16 - 128).abs() <= 1);
        assert!((avg.g as i16 - 128).abs() <= 1);
        assert!((avg.b as i16 - 128).abs() <= 1);
    }

    #[test]
    fn smoother_first_sample_passthrough() {
        let mut s = IIRSmoother::new(0.25);
        let c = ColorRgb { r: 200, g: 100, b: 50 };
        let out = s.push(c);
        assert!((out.r as i16 - 200).abs() <= 1);
        assert!((out.g as i16 - 100).abs() <= 1);
        assert!((out.b as i16 - 50).abs() <= 1);
    }

    #[test]
    fn smoother_converges() {
        let mut s = IIRSmoother::new(0.5);
        s.push(ColorRgb { r: 0, g: 0, b: 0 });
        let target = ColorRgb { r: 255, g: 255, b: 255 };
        for _ in 0..30 {
            s.push(target);
        }
        let out = s.push(target);
        assert!(out.r >= 250 && out.g >= 250 && out.b >= 250);
    }

    #[test]
    fn hsi_floor_clamps_low_saturation() {
        // Near-grey sRGB sample.
        let grey = ColorRgb { r: 130, g: 128, b: 127 };
        let hsi = srgb_to_hsi_with_floor(grey, 40);
        assert!(hsi.s >= 40);
    }

    #[test]
    fn hsi_red_is_red() {
        let red = ColorRgb { r: 255, g: 0, b: 0 };
        let hsi = srgb_to_hsi(red);
        assert!(hsi.h == 0 || hsi.h == 360);
        assert_eq!(hsi.s, 100);
        assert_eq!(hsi.v, 100);
    }
}
