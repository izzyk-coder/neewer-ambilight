//! Color processing pipeline. All math is gamma-correct (linear-RGB).
//!
//! Pipeline used by Mirror mode:
//!   sRGB frame → linearize → mean over region → re-encode sRGB → HSV
//!   → temporal IIR smooth → emit ColorRgb to PanelRunner.

pub mod color;
