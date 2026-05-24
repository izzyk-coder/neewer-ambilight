//! Tauri command surface (Team C).
//!
//! Every `#[tauri::command]` is a thin shim that:
//!   1. Pulls the shared [`RunnerRegistry`] out of Tauri state.
//!   2. Forwards to a single registry method.
//!   3. Maps `anyhow::Error` -> `String` so the JS bridge can `serde` the
//!      result. (Tauri commands must return a `Result` whose error type is
//!      `Serialize` + the convention here is just a human-readable string.)
//!
//! Commands are aggregated and registered in `lib.rs` via
//! `tauri::generate_handler!`.

use std::sync::Arc;

use tauri::{AppHandle, State};

use crate::ipc::{DisplayInfo, LightType, ModeConfig, Panel, PickRegionResult, Rect};
use crate::region_picker;
use crate::runtime::registry::RunnerRegistry;

/// Adapter — every command returns `Result<T, String>` for the JS bridge.
fn to_err(e: anyhow::Error) -> String {
    e.to_string()
}

// ---------------------------------------------------------------------------
// Panel inventory
// ---------------------------------------------------------------------------

/// Snapshot of every paired panel and its persisted state.
#[tauri::command]
pub async fn list_panels(reg: State<'_, Arc<RunnerRegistry>>) -> Result<Vec<Panel>, String> {
    Ok(reg.list_panels().await)
}

// ---------------------------------------------------------------------------
// BLE discovery
// ---------------------------------------------------------------------------

/// Start scanning for BLE devices. Returns immediately; results stream
/// via the `scan-result` event. Auto-stops after `timeout_ms` (default 8s).
#[tauri::command]
pub async fn start_scan(
    reg: State<'_, Arc<RunnerRegistry>>,
    timeout_ms: Option<u64>,
) -> Result<(), String> {
    reg.start_scan(timeout_ms.unwrap_or(8_000))
        .await
        .map_err(to_err)
}

/// Stop a running scan early.
#[tauri::command]
pub async fn stop_scan(reg: State<'_, Arc<RunnerRegistry>>) -> Result<(), String> {
    reg.stop_scan().await.map_err(to_err)
}

// ---------------------------------------------------------------------------
// Pairing
// ---------------------------------------------------------------------------

/// Register a new panel by BLE address. Persists immediately; status starts
/// as `Disconnected`.
#[tauri::command]
pub async fn pair_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    address: String,
    name: String,
    light_type: LightType,
) -> Result<Panel, String> {
    reg.pair(address, name, light_type).await.map_err(to_err)
}

/// Forget a panel. Disconnects + shuts down its runner.
#[tauri::command]
pub async fn unpair_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
) -> Result<(), String> {
    reg.unpair(&panel_id).await.map_err(to_err)
}

/// Change a panel's user-visible name.
#[tauri::command]
pub async fn rename_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
    name: String,
) -> Result<(), String> {
    reg.rename(&panel_id, name).await.map_err(to_err)
}

// ---------------------------------------------------------------------------
// Connection lifecycle
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn connect_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
) -> Result<(), String> {
    reg.connect(&panel_id).await.map_err(to_err)
}

#[tauri::command]
pub async fn disconnect_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
) -> Result<(), String> {
    reg.disconnect(&panel_id).await.map_err(to_err)
}

// ---------------------------------------------------------------------------
// Mode hot-swap
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn set_panel_mode(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
    mode: ModeConfig,
) -> Result<(), String> {
    reg.set_mode(&panel_id, mode).await.map_err(to_err)
}

// ---------------------------------------------------------------------------
// Per-panel + bulk start/stop
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn start_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
) -> Result<(), String> {
    reg.start(&panel_id).await.map_err(to_err)
}

#[tauri::command]
pub async fn stop_panel(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
) -> Result<(), String> {
    reg.stop(&panel_id).await.map_err(to_err)
}

#[tauri::command]
pub async fn start_all(reg: State<'_, Arc<RunnerRegistry>>) -> Result<(), String> {
    reg.start_all().await.map_err(to_err)
}

#[tauri::command]
pub async fn stop_all(reg: State<'_, Arc<RunnerRegistry>>) -> Result<(), String> {
    reg.stop_all().await.map_err(to_err)
}

// ---------------------------------------------------------------------------
// Brightness
// ---------------------------------------------------------------------------

/// Set the per-panel master brightness (0..=100). Affects Mirror and Solid
/// modes; Scene presets and Off are unaffected.
#[tauri::command]
pub async fn set_panel_brightness(
    reg: State<'_, Arc<RunnerRegistry>>,
    panel_id: String,
    brightness: u8,
) -> Result<(), String> {
    reg.set_brightness(&panel_id, brightness)
        .await
        .map_err(to_err)
}

// ---------------------------------------------------------------------------
// Display enumeration
// ---------------------------------------------------------------------------

/// Enumerate displays attached to the machine. Returns at least one entry on
/// every supported platform so the UI can always render a picker.
#[tauri::command]
pub async fn list_displays() -> Result<Vec<DisplayInfo>, String> {
    tokio::task::spawn_blocking(region_picker::list_displays)
        .await
        .map_err(|e| e.to_string())?
        .map_err(to_err)
}

// ---------------------------------------------------------------------------
// Screen-region picker
// ---------------------------------------------------------------------------

/// Open the fullscreen transparent overlay on the given display and return
/// whatever rectangle the user drew (or `None` if cancelled / timed out).
///
/// The overlay lives in the same web bundle as the main UI; the frontend
/// routes on `?picker=region` and reports the result back via the
/// `report_region_pick` command.
#[tauri::command]
pub async fn pick_screen_region(
    app: AppHandle,
    display_id: Option<u32>,
) -> Result<PickRegionResult, String> {
    let region = region_picker::pick_region(app, display_id)
        .await
        .map_err(to_err)?;
    Ok(PickRegionResult { region })
}

/// Called from the overlay window when the user finishes (or cancels) a
/// drag-to-select. `rect: None` means cancellation. Always returns Ok — the
/// picker window can close itself even if the awaiting `pick_screen_region`
/// has already gone away.
#[tauri::command]
pub async fn report_region_pick(rect: Option<Rect>) -> Result<(), String> {
    region_picker::report_pick(rect);
    Ok(())
}
