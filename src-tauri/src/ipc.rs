//! IPC types and command surface between the Rust backend and the React frontend.
//!
//! Every type that crosses the IPC boundary lives in this module and must:
//!   - derive `Serialize` and `Deserialize`
//!   - use camelCase via `#[serde(rename_all = "camelCase")]`
//!   - have an exact mirror in `src/types/ipc.ts` on the frontend
//!
//! Commands defined here are registered with Tauri in `lib.rs`.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Core value types
// ---------------------------------------------------------------------------

/// 8-bit per-channel sRGB color used at the IPC boundary.
/// Backend internals work in linear-RGB f32; we only convert at the seams.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColorRgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// HSI as used by the NEEWER panel (matches NEEWER's command-byte semantics).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ColorHsi {
    /// Hue in degrees, 0..=360
    pub h: u16,
    /// Saturation 0..=100
    pub s: u8,
    /// Intensity 0..=100
    pub v: u8,
}

/// Screen region in absolute display coordinates.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

// ---------------------------------------------------------------------------
// Lights
// ---------------------------------------------------------------------------

/// Which kind of light backend a panel uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LightType {
    /// NEEWER 660 PRO / 660 RGB / etc. over BLE
    NeewerBle,
    /// v1.5: WLED-driven HD107s strip/panel over Art-Net
    Wled,
}

/// Connection lifecycle state for one panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelStatus {
    Disconnected,
    Connecting,
    Connected,
    Error,
}

// ---------------------------------------------------------------------------
// Sources (where color comes from in Mirror mode)
// ---------------------------------------------------------------------------

/// Tagged union of all source kinds. Frontend picks via dropdown.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum SourceConfig {
    /// Capture a rectangular region of a monitor.
    Screen { region: Rect, display_id: Option<u32> },
    /// Load a still image; optional inner crop in pixel coords.
    Image { path: String, crop: Option<Rect> },
    /// Loop a video file at native fps.
    Video { path: String },
}

// ---------------------------------------------------------------------------
// Modes
// ---------------------------------------------------------------------------

/// Per-panel mode config (tagged union). One of these per panel at a time.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ModeConfig {
    /// Pull color from a Source.
    Mirror { source: SourceConfig },
    /// Drive a fixed color picked in the UI.
    Solid { color: ColorRgb },
    /// One of NEEWER's built-in scene effects (1..=9).
    Scene { preset: u8 },
    /// Powered, but no color updates being sent.
    Off,
}

impl ModeConfig {
    pub fn kind(&self) -> &'static str {
        match self {
            ModeConfig::Mirror { .. } => "mirror",
            ModeConfig::Solid { .. } => "solid",
            ModeConfig::Scene { .. } => "scene",
            ModeConfig::Off => "off",
        }
    }
}

// ---------------------------------------------------------------------------
// Panel (the unit the user pairs and configures)
// ---------------------------------------------------------------------------

/// Persistent, identifying info about a paired panel.
/// `id` is a stable UUID we assign at pair time (not the BLE MAC, which can be
/// privacy-randomized on some platforms). `address` is the platform's
/// BLE peripheral identifier (string form).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Panel {
    pub id: String,
    pub name: String,
    pub light_type: LightType,
    /// For NeewerBle: the BLE peripheral address string.
    /// For Wled: the host:port or just IP.
    pub address: String,
    pub mode: ModeConfig,
    pub auto_start: bool,
    pub status: PanelStatus,
    /// Per-panel master brightness gain (0..=100). Applied to every color
    /// emitted in Mirror and Solid modes; Scene and Off are unaffected.
    /// Older configs missing this field default to 100.
    #[serde(default = "default_brightness")]
    pub brightness: u8,
}

fn default_brightness() -> u8 {
    100
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

/// A device discovered during a BLE scan that isn't paired yet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredDevice {
    pub address: String,
    pub name: Option<String>,
    pub rssi: Option<i16>,
    pub looks_like_neewer: bool,
}

// ---------------------------------------------------------------------------
// Event payloads (backend -> frontend)
// ---------------------------------------------------------------------------

/// Emitted whenever a panel's connection state changes.
/// Event name: `panel-status-changed`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelStatusChanged {
    pub panel_id: String,
    pub status: PanelStatus,
    pub message: Option<String>,
}

/// Emitted as the live current color updates (throttled by backend).
/// Event name: `panel-color-update`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelColorUpdate {
    pub panel_id: String,
    pub color: ColorRgb,
}

/// Emitted while a scan is running.
/// Event name: `scan-result`.
#[derive(Debug, Clone, Serialize)]
pub struct ScanResult {
    #[serde(flatten)]
    pub device: DiscoveredDevice,
}

/// Emitted for any toast-worthy error.
/// Event name: `app-error`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub message: String,
    pub kind: String,
}

// ---------------------------------------------------------------------------
// Command stub registration
// ---------------------------------------------------------------------------
//
// Each #[tauri::command] handler is defined in its own backend module
// (`runtime/registry.rs`, etc.). They are aggregated and registered in
// `lib.rs` via `tauri::generate_handler!`.

/// Returned by `pick_screen_region` after the overlay window closes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickRegionResult {
    pub region: Option<Rect>,
}

/// One attached display (monitor). Bounds are in absolute, top-left-origin
/// screen coordinates.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    /// Platform display identifier (`CGDirectDisplayID` on macOS). Stable
    /// across queries within a session.
    pub id: u32,
    /// Friendly name suitable for a dropdown ("Built-in display", "DELL U2723QE").
    pub name: String,
    /// Absolute screen-coordinate bounds of this display.
    pub bounds: Rect,
    /// True for the user's primary / main display.
    pub primary: bool,
}
