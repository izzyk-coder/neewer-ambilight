//! Region picker — multi-display enumeration + transparent overlay window
//! that lets the user drag-to-select a rectangle in absolute screen coords.
//!
//! Flow:
//!   1. `pick_region(app, display_id)` stashes a oneshot `Sender` in a
//!      process-global slot and opens a fullscreen, transparent, decoration-
//!      less Tauri webview window (URL: `index.html?picker=region&...`) at
//!      the bounds of the requested display.
//!   2. The webview (see `src/routes/RegionPicker.tsx`) renders the overlay,
//!      handles drag-to-select / Esc-to-cancel, and calls
//!      `report_region_pick(rect)` with the result.
//!   3. `report_region_pick` pulls the sender out of the slot and forwards
//!      the rect through it; the picker window is closed.
//!   4. `pick_region` awaits the oneshot (with a 60 s timeout) and returns.
//!
//! Display enumeration uses `screencapturekit`'s `SCDisplay` on macOS (same
//! API the capture pipeline already depends on); other platforms get a
//! single-display fallback that satisfies the IPC contract.

use std::sync::Mutex;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use once_cell::sync::Lazy;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

use crate::ipc::{DisplayInfo, Rect};

/// Process-wide slot for the pending region pick. Only one picker can be
/// open at a time; subsequent calls cancel the previous one.
static PENDING: Lazy<Mutex<Option<oneshot::Sender<Option<Rect>>>>> =
    Lazy::new(|| Mutex::new(None));

const PICKER_WINDOW_LABEL: &str = "region-picker";
const PICK_TIMEOUT: Duration = Duration::from_secs(60);

// ---------------------------------------------------------------------------
// Display enumeration
// ---------------------------------------------------------------------------

/// Enumerate displays attached to this machine, with bounds in absolute
/// screen coordinates (top-left origin) and a friendly name.
pub fn list_displays() -> Result<Vec<DisplayInfo>> {
    platform::list_displays()
}

// ---------------------------------------------------------------------------
// Region picker
// ---------------------------------------------------------------------------

/// Open the picker overlay on the given display (or primary if `None`),
/// await the user's selection, and return the chosen rectangle in absolute
/// screen coordinates. Returns `Ok(None)` if the user cancels or the picker
/// times out.
pub async fn pick_region(app: AppHandle, display_id: Option<u32>) -> Result<Option<Rect>> {
    // If a picker is already open, cancel it before spawning a new one.
    cancel_pending();

    let displays = list_displays().unwrap_or_default();
    let target = match display_id {
        Some(want) => displays
            .iter()
            .find(|d| d.id == want)
            .cloned()
            .or_else(|| displays.iter().find(|d| d.primary).cloned())
            .or_else(|| displays.first().cloned()),
        None => displays
            .iter()
            .find(|d| d.primary)
            .cloned()
            .or_else(|| displays.first().cloned()),
    };

    let (tx, rx) = oneshot::channel::<Option<Rect>>();
    *PENDING.lock().expect("region picker slot poisoned") = Some(tx);

    // Build the URL: we share index.html with the main app and route on
    // `?picker=region` in the frontend.
    let display_id_q = target.as_ref().map(|d| d.id).unwrap_or(0);
    let url = format!("index.html?picker=region&displayId={display_id_q}");

    // Close any leftover picker window (e.g. from a prior crash) before
    // opening a fresh one. Otherwise WebviewWindowBuilder errors on dup label.
    if let Some(existing) = app.get_webview_window(PICKER_WINDOW_LABEL) {
        let _ = existing.close();
    }

    let parsed_url = url
        .parse()
        .map_err(|e| anyhow!("bad picker URL {url:?}: {e}"))?;
    let mut builder = WebviewWindowBuilder::new(
        &app,
        PICKER_WINDOW_LABEL,
        WebviewUrl::App(parsed_url),
    )
    .title("Pick a region")
    .decorations(false)
    .transparent(true)
    .always_on_top(true)
    .resizable(false)
    .skip_taskbar(true)
    .shadow(false)
    .focused(true);

    if let Some(disp) = &target {
        // Position the overlay over the requested display so it covers the
        // exact pixels the user is selecting from.
        builder = builder
            .position(disp.bounds.x as f64, disp.bounds.y as f64)
            .inner_size(disp.bounds.w as f64, disp.bounds.h as f64);
    } else {
        // No display info: fall back to fullscreen on the primary.
        builder = builder.fullscreen(true);
    }

    builder.build().context("failed to open region picker window")?;

    // Await the user's choice with a hard timeout so a forgotten picker can
    // never leak forever.
    let result = match tokio::time::timeout(PICK_TIMEOUT, rx).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(_)) => Ok(None),     // sender dropped
        Err(_) => Ok(None),         // timed out
    };

    // Make sure the picker window is gone regardless of how we exited.
    if let Some(window) = app.get_webview_window(PICKER_WINDOW_LABEL) {
        let _ = window.close();
    }
    // Clear the slot in case timeout fired before the report came in.
    let _ = PENDING.lock().expect("region picker slot poisoned").take();

    result
}

/// Fulfil the pending pick. Called by the `report_region_pick` Tauri command
/// from the picker window's JS.
pub fn report_pick(rect: Option<Rect>) {
    if let Some(tx) = PENDING
        .lock()
        .expect("region picker slot poisoned")
        .take()
    {
        let _ = tx.send(rect);
    }
}

fn cancel_pending() {
    if let Some(tx) = PENDING
        .lock()
        .expect("region picker slot poisoned")
        .take()
    {
        let _ = tx.send(None);
    }
}

// ---------------------------------------------------------------------------
// Platform: macOS — SCShareableContent enumerates displays.
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use screencapturekit::shareable_content::SCShareableContent;

    pub fn list_displays() -> Result<Vec<DisplayInfo>> {
        let content = SCShareableContent::get()
            .map_err(|e| anyhow!("SCShareableContent::get failed: {e:?}"))?;
        let displays = content.displays();
        if displays.is_empty() {
            return Ok(Vec::new());
        }

        let mut out = Vec::with_capacity(displays.len());
        for (i, d) in displays.iter().enumerate() {
            let id = d.display_id();
            let frame = d.frame();
            // SCDisplay's frame is in the global AppKit coordinate space.
            // We model the picker overlay in absolute pixel coords, so cast
            // straight through; multi-display layouts may include negative
            // origins, which `Rect.x: i32` handles.
            let x = frame.origin.x as i32;
            let y = frame.origin.y as i32;
            let w = d.width();
            let h = d.height();

            // Heuristic for "primary": its top-left is at the global origin.
            // CGMainDisplayID would be more authoritative but pulling in
            // `core-graphics` directly just for that constant is overkill.
            let primary = x == 0 && y == 0;
            let name = if primary {
                "Built-in display".to_string()
            } else {
                format!("Display {}", i + 1)
            };

            out.push(DisplayInfo {
                id,
                name,
                bounds: Rect { x, y, w, h },
                primary,
            });
        }

        // If no display landed at origin (rare; shouldn't happen on macOS),
        // promote the first one so the UI always has a default selection.
        if !out.iter().any(|d| d.primary) {
            if let Some(first) = out.first_mut() {
                first.primary = true;
                first.name = "Built-in display".to_string();
            }
        }

        // Put the primary first so the UI defaults to it.
        out.sort_by_key(|d| !d.primary);
        Ok(out)
    }
}

// ---------------------------------------------------------------------------
// Platform: non-macOS — single-display fallback.
// ---------------------------------------------------------------------------

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::*;

    pub fn list_displays() -> Result<Vec<DisplayInfo>> {
        // TODO: enumerate via `windows-capture` / X11 / Wayland once those
        // platforms land. For now report a single virtual display so the UI
        // has something to show.
        Ok(vec![DisplayInfo {
            id: 0,
            name: "Primary display".to_string(),
            bounds: Rect {
                x: 0,
                y: 0,
                w: 1920,
                h: 1080,
            },
            primary: true,
        }])
    }
}
