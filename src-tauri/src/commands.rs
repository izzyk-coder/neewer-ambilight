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

use crate::ipc::{LightType, ModeConfig, Panel, PickRegionResult};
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
// Screen-region picker
// ---------------------------------------------------------------------------

/// Open the fullscreen transparent overlay and return whatever rectangle the
/// user drew. v1: stubbed to return `None`; the frontend falls back to a
/// numeric dialog. See plan §22 — the overlay window will call back into a
/// `report_region_pick` command with the rect, and this command awaits a
/// oneshot. Wiring deferred until the overlay window is built.
#[tauri::command]
pub async fn pick_screen_region(_app: AppHandle) -> Result<PickRegionResult, String> {
    // TODO(team-c, post-frontend): open transparent fullscreen window, await
    // oneshot delivery from `report_region_pick`.
    Ok(PickRegionResult { region: None })
}
