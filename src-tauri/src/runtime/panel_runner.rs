//! PanelRunner — one instance per paired panel. Implemented by Team A.
//!
//! Owns the BLE connection (`Box<dyn Light>`) plus the active `Box<dyn Mode>`,
//! and drives them from a private tokio task. The task:
//!
//!   - ticks the mode at ~30 Hz
//!   - applies the protocol-mandated 67 ms minimum write interval
//!   - resends the last color every 200 ms (heartbeat) so a sleepy panel can't
//!     drift out of sync
//!   - skips writes when the perceptual delta from the last sent color is below
//!     a threshold (deduplicates tiny noise without starving the heartbeat)
//!
//! A second task pings the light every 15 s. NEEWER's BLE stack can wedge
//! into a half-dead link state without notifying the controller; an RSSI/props
//! probe nudges it.
//!
//! The runner emits `panel-status-changed` and `panel-color-update` Tauri events
//! when given an `AppHandle`.

use std::sync::Arc;
use std::time::Duration;

use anyhow::anyhow;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, watch, Mutex};
use tokio::task::JoinHandle;
use tracing::{debug, error, info, warn};

use crate::ipc::{ColorRgb, PanelColorUpdate, PanelStatus, PanelStatusChanged};
use crate::lights::Light;
use crate::modes::{Emit, Mode};

/// How often we tick the mode. Hardware can't keep up with much more than
/// ~15 Hz anyway, but ticking faster than that lets the throttle decide which
/// frames to forward and keeps mode-internal smoothing fluid.
const TICK_INTERVAL: Duration = Duration::from_millis(33);

/// Protocol-mandated minimum gap between BLE writes.
const WRITE_MIN_INTERVAL: Duration = Duration::from_millis(67);

/// Re-send the last color this often even if the mode emits nothing new.
const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(200);

/// Keepalive probe interval. Mitigates the half-dead-link bug.
const KEEPALIVE_INTERVAL: Duration = Duration::from_secs(15);

/// Squared-distance threshold below which we treat two colors as equal and
/// skip the write. Chosen empirically to roughly match a perceptual JND in
/// gamma-encoded sRGB; revisit if/when Team B switches us to linear-light ΔE.
const DELTA_SKIP_SQ: u32 = 9; // ~3 units across r/g/b combined

/// Status flow events the writer task can send back to the host.
#[derive(Debug, Clone, Copy)]
enum InternalStatus {
    Connecting,
    Connected,
    Disconnected,
    Errored,
}

/// Commands accepted by the writer task.
enum Command {
    /// Start the writer loop (connects if needed).
    Start,
    /// Stop ticking the mode and stop sending writes (keep the connection alive).
    Stop,
    /// Replace the active mode without disconnecting.
    SwapMode(Box<dyn Mode>),
    /// Disconnect and drop the task.
    Shutdown,
}

/// Public handle for a panel's runtime task. Cheap to clone-by-reference via
/// `Arc` — but this struct itself is owned by the registry, which already
/// wraps it in its own synchronization.
pub struct PanelRunner {
    /// Stable panel id (matches `Panel::id`).
    pub panel_id: String,
    command_tx: mpsc::Sender<Command>,
    /// Latest color the runner intends to display (mirrored from emits).
    /// Frontend swatches subscribe to events; this watch is kept for any
    /// in-process observer (e.g. tests).
    color_rx: watch::Receiver<Option<ColorRgb>>,
    task: Option<JoinHandle<()>>,
    keepalive_task: Option<JoinHandle<()>>,
}

impl PanelRunner {
    /// Spawn a new runner. The runner starts in the *stopped* state — call
    /// [`PanelRunner::start`] to connect and begin ticking.
    ///
    /// `app_handle` is optional: when present, status/color events are emitted
    /// to the frontend. The smoke binary passes `None`.
    pub fn spawn(
        panel_id: impl Into<String>,
        light: Box<dyn Light>,
        mode: Box<dyn Mode>,
        app_handle: Option<AppHandle>,
    ) -> Self {
        let panel_id = panel_id.into();
        let (command_tx, command_rx) = mpsc::channel::<Command>(16);
        let (color_tx, color_rx) = watch::channel::<Option<ColorRgb>>(None);

        let light_arc = Arc::new(Mutex::new(light));
        let mode_arc = Arc::new(Mutex::new(mode));

        let task = tokio::spawn(writer_task(
            panel_id.clone(),
            light_arc.clone(),
            mode_arc.clone(),
            command_rx,
            color_tx,
            app_handle.clone(),
        ));

        let keepalive_task = tokio::spawn(keepalive_task(
            panel_id.clone(),
            light_arc,
            app_handle,
        ));

        Self {
            panel_id,
            command_tx,
            color_rx,
            task: Some(task),
            keepalive_task: Some(keepalive_task),
        }
    }

    /// Start (or restart) the writer loop. Connects on first call.
    pub async fn start(&self) -> anyhow::Result<()> {
        self.command_tx
            .send(Command::Start)
            .await
            .map_err(|_| anyhow!("PanelRunner task dropped"))
    }

    /// Stop ticking and sending writes. Connection stays open.
    pub async fn stop(&self) -> anyhow::Result<()> {
        self.command_tx
            .send(Command::Stop)
            .await
            .map_err(|_| anyhow!("PanelRunner task dropped"))
    }

    /// Replace the active mode atomically without dropping the connection.
    pub async fn swap_mode(&self, mode: Box<dyn Mode>) -> anyhow::Result<()> {
        self.command_tx
            .send(Command::SwapMode(mode))
            .await
            .map_err(|_| anyhow!("PanelRunner task dropped"))
    }

    /// Disconnect and tear the runner down. After this the runner is unusable.
    pub async fn shutdown(mut self) -> anyhow::Result<()> {
        let _ = self.command_tx.send(Command::Shutdown).await;
        if let Some(t) = self.task.take() {
            let _ = t.await;
        }
        if let Some(t) = self.keepalive_task.take() {
            t.abort();
        }
        Ok(())
    }

    /// Most recently produced color, if any. Useful for tests and debug UI.
    pub fn last_color(&self) -> Option<ColorRgb> {
        *self.color_rx.borrow()
    }

    /// Subscribe to live color updates (for in-process observers — the UI uses
    /// the Tauri event stream instead).
    pub fn subscribe(&self) -> watch::Receiver<Option<ColorRgb>> {
        self.color_rx.clone()
    }
}

impl Drop for PanelRunner {
    fn drop(&mut self) {
        // Best-effort abort if the user forgot to call shutdown.
        if let Some(t) = self.task.take() {
            t.abort();
        }
        if let Some(t) = self.keepalive_task.take() {
            t.abort();
        }
    }
}

// ---------------------------------------------------------------------------
// Internals
// ---------------------------------------------------------------------------

fn emit_status(
    app: Option<&AppHandle>,
    panel_id: &str,
    status: PanelStatus,
    message: Option<String>,
) {
    if let Some(app) = app {
        let payload = PanelStatusChanged {
            panel_id: panel_id.to_string(),
            status,
            message,
        };
        if let Err(err) = app.emit("panel-status-changed", payload) {
            warn!(panel_id, ?err, "failed to emit panel-status-changed");
        }
    }
}

fn emit_color(app: Option<&AppHandle>, panel_id: &str, color: ColorRgb) {
    if let Some(app) = app {
        let payload = PanelColorUpdate {
            panel_id: panel_id.to_string(),
            color,
        };
        if let Err(err) = app.emit("panel-color-update", payload) {
            warn!(panel_id, ?err, "failed to emit panel-color-update");
        }
    }
}

fn translate_status(s: InternalStatus) -> PanelStatus {
    match s {
        InternalStatus::Connecting => PanelStatus::Connecting,
        InternalStatus::Connected => PanelStatus::Connected,
        InternalStatus::Disconnected => PanelStatus::Disconnected,
        InternalStatus::Errored => PanelStatus::Error,
    }
}

/// Squared sRGB delta. Cheap stand-in for ΔE; replace if we move filtering
/// into Team B's perceptual pipeline.
fn rgb_delta_sq(a: ColorRgb, b: ColorRgb) -> u32 {
    let dr = a.r as i32 - b.r as i32;
    let dg = a.g as i32 - b.g as i32;
    let db = a.b as i32 - b.b as i32;
    (dr * dr + dg * dg + db * db) as u32
}

async fn writer_task(
    panel_id: String,
    light: Arc<Mutex<Box<dyn Light>>>,
    mode: Arc<Mutex<Box<dyn Mode>>>,
    mut command_rx: mpsc::Receiver<Command>,
    color_tx: watch::Sender<Option<ColorRgb>>,
    app: Option<AppHandle>,
) {
    let mut running = false;
    let mut connected = false;
    let mut last_color_sent: Option<ColorRgb> = None;
    let mut last_write = tokio::time::Instant::now() - WRITE_MIN_INTERVAL;
    let mut last_heartbeat = tokio::time::Instant::now() - HEARTBEAT_INTERVAL;
    let mut ticker = tokio::time::interval(TICK_INTERVAL);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            biased;

            cmd = command_rx.recv() => {
                let Some(cmd) = cmd else { break; };
                match cmd {
                    Command::Start => {
                        if !connected {
                            emit_status(app.as_ref(), &panel_id, translate_status(InternalStatus::Connecting), None);
                            let mut light_lock = light.lock().await;
                            match light_lock.connect().await {
                                Ok(()) => {
                                    connected = true;
                                    info!(panel_id, "panel connected");
                                    // Default to power-on after connect; the
                                    // mode is in charge of color from here.
                                    if let Err(err) = light_lock.set_power(true).await {
                                        warn!(panel_id, ?err, "set_power(true) after connect failed");
                                    }
                                    emit_status(app.as_ref(), &panel_id, translate_status(InternalStatus::Connected), None);
                                }
                                Err(err) => {
                                    error!(panel_id, ?err, "panel connect failed");
                                    emit_status(
                                        app.as_ref(),
                                        &panel_id,
                                        translate_status(InternalStatus::Errored),
                                        Some(format!("{err:#}")),
                                    );
                                    continue;
                                }
                            }
                        }
                        running = true;
                        // Force a fresh write next tick.
                        last_color_sent = None;
                        last_heartbeat = tokio::time::Instant::now() - HEARTBEAT_INTERVAL;
                    }
                    Command::Stop => {
                        running = false;
                        info!(panel_id, "panel runner stopped (connection retained)");
                    }
                    Command::SwapMode(new_mode) => {
                        let mut slot = mode.lock().await;
                        let mut old = std::mem::replace(&mut *slot, new_mode);
                        // Close the old mode outside the swap window so its
                        // teardown doesn't stall the next tick.
                        drop(slot);
                        old.close().await;
                        last_color_sent = None;
                        debug!(panel_id, "mode swapped");
                    }
                    Command::Shutdown => {
                        info!(panel_id, "panel runner shutting down");
                        let mut light_lock = light.lock().await;
                        if connected {
                            if let Err(err) = light_lock.set_power(false).await {
                                warn!(panel_id, ?err, "set_power(false) on shutdown failed");
                            }
                            if let Err(err) = light_lock.disconnect().await {
                                warn!(panel_id, ?err, "disconnect on shutdown failed");
                            }
                        }
                        emit_status(app.as_ref(), &panel_id, translate_status(InternalStatus::Disconnected), None);
                        break;
                    }
                }
            }

            _ = ticker.tick(), if running && connected => {
                let emit = {
                    let mut mode_lock = mode.lock().await;
                    match mode_lock.tick().await {
                        Ok(e) => e,
                        Err(err) => {
                            warn!(panel_id, ?err, "mode tick errored");
                            Emit::None
                        }
                    }
                };

                match emit {
                    Emit::Color(color) => {
                        // Always update the watch + UI swatch — that's cheap
                        // and the UI doesn't care about the BLE throttle.
                        let _ = color_tx.send(Some(color));
                        emit_color(app.as_ref(), &panel_id, color);

                        let now = tokio::time::Instant::now();
                        let throttle_ok = now.duration_since(last_write) >= WRITE_MIN_INTERVAL;
                        let heartbeat_due = now.duration_since(last_heartbeat) >= HEARTBEAT_INTERVAL;
                        let changed = match last_color_sent {
                            None => true,
                            Some(prev) => rgb_delta_sq(prev, color) > DELTA_SKIP_SQ,
                        };

                        if throttle_ok && (changed || heartbeat_due) {
                            let mut light_lock = light.lock().await;
                            match light_lock.set_rgb(color).await {
                                Ok(()) => {
                                    last_color_sent = Some(color);
                                    last_write = now;
                                    last_heartbeat = now;
                                }
                                Err(err) => {
                                    warn!(panel_id, ?err, "set_rgb failed");
                                }
                            }
                        }
                    }
                    Emit::Scene(preset) => {
                        let now = tokio::time::Instant::now();
                        if now.duration_since(last_write) >= WRITE_MIN_INTERVAL {
                            let mut light_lock = light.lock().await;
                            match light_lock.set_scene(preset).await {
                                Ok(()) => {
                                    last_write = now;
                                    last_heartbeat = now;
                                    // Scene emits no continuous color — clear
                                    // the swatch so the UI doesn't lie.
                                    let _ = color_tx.send(None);
                                }
                                Err(err) => {
                                    warn!(panel_id, ?err, "set_scene failed");
                                }
                            }
                        }
                    }
                    Emit::None => {
                        // Heartbeat: re-send the last color so a sleepy panel
                        // can't drift out of sync.
                        if let Some(color) = last_color_sent {
                            let now = tokio::time::Instant::now();
                            if now.duration_since(last_heartbeat) >= HEARTBEAT_INTERVAL
                                && now.duration_since(last_write) >= WRITE_MIN_INTERVAL
                            {
                                let mut light_lock = light.lock().await;
                                if let Err(err) = light_lock.set_rgb(color).await {
                                    warn!(panel_id, ?err, "heartbeat set_rgb failed");
                                } else {
                                    last_write = now;
                                    last_heartbeat = now;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

async fn keepalive_task(
    panel_id: String,
    light: Arc<Mutex<Box<dyn Light>>>,
    app: Option<AppHandle>,
) {
    let mut ticker = tokio::time::interval(KEEPALIVE_INTERVAL);
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // The first tick fires immediately; skip it so we don't ping before
    // the light has connected.
    ticker.tick().await;

    loop {
        ticker.tick().await;
        let mut light_lock = light.lock().await;
        match light_lock.ping().await {
            Ok(()) => debug!(panel_id, "keepalive ping ok"),
            Err(err) => {
                warn!(panel_id, ?err, "keepalive ping failed");
                emit_status(
                    app.as_ref(),
                    &panel_id,
                    PanelStatus::Error,
                    Some(format!("keepalive: {err:#}")),
                );
            }
        }
    }
}

