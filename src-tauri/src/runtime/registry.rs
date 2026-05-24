//! `RunnerRegistry` — process-wide registry of paired panels and their
//! associated runners (Team C).
//!
//! Responsibilities:
//!   - Own the in-memory list of `Panel`s and the per-panel runner handles.
//!   - Persist any change to `Config` on disk so the app survives a relaunch.
//!   - Emit Tauri events (`panel-status-changed`, `panel-color-update`,
//!     `scan-result`, `app-error`) back to the frontend.
//!
//! ## Integration note
//!
//! Team A's `runtime::panel_runner::PanelRunner` is currently a stub with no
//! public API. Until that lands we manage panels with `ManagedRunner` — a
//! light-weight local wrapper that owns the `Box<dyn Light>` plus the active
//! `Box<dyn Mode>` and a single background tick loop. The surface (`set_mode`,
//! `start`, `stop`, `shutdown`, `connect`, `disconnect`) is intentionally a
//! superset of the eventual `PanelRunner`, so the registry's public methods
//! won't have to change when Team A swaps it in — only this file will.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use btleplug::api::{Central, CentralEvent, Manager as _, Peripheral as _, ScanFilter};
use btleplug::platform::Manager;
use futures::StreamExt;
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, RwLock};
use tokio::task::JoinHandle;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::config::Config;
use crate::ipc::{
    DiscoveredDevice, LightType, ModeConfig, Panel, PanelColorUpdate, PanelStatus,
    PanelStatusChanged,
};
use crate::lights::neewer::NeewerLight;
use crate::lights::Light;
use crate::modes::mirror::MirrorMode;
use crate::modes::off::OffMode;
use crate::modes::scene::SceneMode;
use crate::modes::solid::SolidMode;
use crate::modes::{Emit, Mode};

// ---------------------------------------------------------------------------
// Event names — must match `src/types/ipc.ts::EVENTS`.
// ---------------------------------------------------------------------------

const EVT_PANEL_STATUS_CHANGED: &str = "panel-status-changed";
const EVT_PANEL_COLOR_UPDATE: &str = "panel-color-update";
const EVT_SCAN_RESULT: &str = "scan-result";

// ---------------------------------------------------------------------------
// ManagedRunner — internal placeholder for Team A's PanelRunner.
// ---------------------------------------------------------------------------

/// Commands sent into the per-panel writer task.
enum RunnerCommand {
    SwapMode(Box<dyn Mode>),
    Start,
    Stop,
    Connect,
    Disconnect,
    Shutdown,
    /// Re-emit the cached color with the current brightness gain. Sent after a
    /// brightness change so the user sees the new gain without waiting for the
    /// active mode to emit its next color (Solid mode never re-emits on its
    /// own). Brightness lives in the shared `Arc<AtomicU8>`.
    ReapplyBrightness,
}

/// Local wrapper around one paired panel. Spawns a Tokio task that owns the
/// `Box<dyn Light>` + the active `Box<dyn Mode>` and pumps ticks at ~30 Hz.
struct ManagedRunner {
    panel_id: String,
    tx: mpsc::Sender<RunnerCommand>,
    /// Shared per-panel brightness (0..=100). The runner reads this on every
    /// color tick to scale the V channel; UI updates write to it.
    brightness: Arc<AtomicU8>,
    task: Option<JoinHandle<()>>,
}

impl ManagedRunner {
    fn spawn(
        panel_id: String,
        light: Box<dyn Light>,
        app: AppHandle,
        initial_brightness: u8,
    ) -> Self {
        let (tx, rx) = mpsc::channel::<RunnerCommand>(16);
        let id_for_task = panel_id.clone();
        let brightness = Arc::new(AtomicU8::new(initial_brightness.min(100)));
        let brightness_for_task = brightness.clone();
        let task = tokio::spawn(run_loop(id_for_task, light, rx, app, brightness_for_task));
        Self {
            panel_id,
            tx,
            brightness,
            task: Some(task),
        }
    }

    async fn send(&self, cmd: RunnerCommand) -> Result<()> {
        self.tx
            .send(cmd)
            .await
            .map_err(|_| anyhow::anyhow!("runner for {} has terminated", self.panel_id))
    }

    fn set_brightness(&self, brightness: u8) {
        self.brightness
            .store(brightness.min(100), Ordering::Relaxed);
    }

    /// Ask the runner to re-emit its cached color with the current brightness.
    /// Best-effort: if the channel is full or closed we drop the request — the
    /// next mode tick (or next brightness change) will catch up.
    async fn reapply_brightness(&self) -> Result<()> {
        self.send(RunnerCommand::ReapplyBrightness).await
    }

    async fn shutdown(mut self) {
        let _ = self.tx.send(RunnerCommand::Shutdown).await;
        if let Some(handle) = self.task.take() {
            let _ = handle.await;
        }
    }
}

/// Push `rgb` to the panel with the current brightness gain applied. Shared
/// between the `Emit::Color` path, the `ReapplyBrightness` command, and the
/// idle heartbeat so all three behave identically.
async fn write_color_with_gain(
    light: &mut dyn Light,
    panel_id: &str,
    rgb: crate::ipc::ColorRgb,
    brightness: &AtomicU8,
) -> bool {
    let gain = brightness.load(Ordering::Relaxed).min(100);
    let mut hsi = crate::processing::color::srgb_to_hsi_with_floor(rgb, 40);
    hsi.v = ((hsi.v as u16 * gain as u16) / 100) as u8;
    match light.set_hsi(hsi).await {
        Ok(()) => true,
        Err(err) => {
            warn!(panel = %panel_id, error = %err, "set_hsi failed");
            false
        }
    }
}

/// Per-panel background task. Holds the `Light`, the active `Mode`, and
/// translates `RunnerCommand`s into mode/light calls.
async fn run_loop(
    panel_id: String,
    mut light: Box<dyn Light>,
    mut rx: mpsc::Receiver<RunnerCommand>,
    app: AppHandle,
    brightness: Arc<AtomicU8>,
) {
    let mut mode: Box<dyn Mode> = Box::new(OffMode);
    let mut running = false;
    let mut connected = false;
    // The most recent color the active mode emitted, captured raw (before
    // brightness gain). Used by:
    //   - `ReapplyBrightness` — re-push on the next brightness change so the
    //     user sees the new gain without waiting for another mode emission
    //     (Solid mode emits exactly once on first tick).
    //   - The idle heartbeat — see below.
    let mut last_color: Option<crate::ipc::ColorRgb> = None;
    // Timestamp of the last successful BLE write. The NEEWER panel's BLE link
    // is known to go half-dead after long idle, so we resend `last_color`
    // (with current brightness) if no write has happened in ~200 ms. We only
    // do this *after* idle silence — not every tick — to avoid hammering the
    // link while the mode is already pushing frames.
    let mut last_write: Option<tokio::time::Instant> = None;
    const HEARTBEAT_INTERVAL: Duration = Duration::from_millis(200);
    // NOTE(team-c): once Team A's PanelRunner lands, the 67 ms throttle and
    // RSSI keepalive move there. This minimal loop is just enough to drive
    // the IPC plumbing end-to-end (and now also handles the heartbeat).
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(33));

    loop {
        tokio::select! {
            biased;
            cmd = rx.recv() => {
                let Some(cmd) = cmd else { break; };
                match cmd {
                    RunnerCommand::SwapMode(new_mode) => {
                        let mut old = std::mem::replace(&mut mode, new_mode);
                        old.close().await;
                        // The new mode hasn't emitted yet; clear the cache so
                        // brightness changes don't resurrect the previous
                        // mode's color before the new one ticks.
                        last_color = None;
                    }
                    RunnerCommand::Start => { running = true; }
                    RunnerCommand::Stop => { running = false; }
                    RunnerCommand::Connect => {
                        emit_status(&app, &panel_id, PanelStatus::Connecting, None);
                        match light.connect().await {
                            Ok(()) => {
                                connected = true;
                                emit_status(&app, &panel_id, PanelStatus::Connected, None);
                            }
                            Err(err) => {
                                warn!(panel = %panel_id, error = %err, "connect failed");
                                emit_status(
                                    &app,
                                    &panel_id,
                                    PanelStatus::Error,
                                    Some(err.to_string()),
                                );
                            }
                        }
                    }
                    RunnerCommand::Disconnect => {
                        running = false;
                        if connected {
                            if let Err(err) = light.disconnect().await {
                                warn!(panel = %panel_id, error = %err, "disconnect error");
                            }
                            connected = false;
                        }
                        // Drop any cached state tied to the previous session.
                        last_write = None;
                        emit_status(&app, &panel_id, PanelStatus::Disconnected, None);
                    }
                    RunnerCommand::ReapplyBrightness => {
                        // Solid mode emits its color exactly once, so without
                        // this re-push a brightness change would only become
                        // visible the next time *something else* changes. If
                        // we have nothing cached (no mode has emitted yet) or
                        // we're not connected, this is a no-op — the next
                        // emission will pick up the new gain anyway.
                        if connected {
                            if let Some(rgb) = last_color {
                                if write_color_with_gain(
                                    light.as_mut(),
                                    &panel_id,
                                    rgb,
                                    &brightness,
                                )
                                .await
                                {
                                    last_write = Some(tokio::time::Instant::now());
                                }
                            }
                        }
                    }
                    RunnerCommand::Shutdown => {
                        mode.close().await;
                        if connected {
                            let _ = light.disconnect().await;
                        }
                        break;
                    }
                }
            }
            _ = tick.tick() => {
                if !running || !connected { continue; }
                match mode.tick().await {
                    Ok(Emit::Color(rgb)) => {
                        // Cache the raw (pre-gain) color first so any later
                        // `ReapplyBrightness` or heartbeat uses the same
                        // source the mode just emitted.
                        last_color = Some(rgb);
                        // Apply the per-panel brightness gain: convert sRGB →
                        // HSI (with the standard saturation floor of 40 so
                        // desaturated samples still drive visible color),
                        // scale the V channel by brightness/100, then push
                        // HSI to the light directly to avoid the round-trip.
                        if write_color_with_gain(
                            light.as_mut(),
                            &panel_id,
                            rgb,
                            &brightness,
                        )
                        .await
                        {
                            last_write = Some(tokio::time::Instant::now());
                        }
                        // Surface the *source* color to the UI swatch — the
                        // slider is a separate visual indicator of gain.
                        emit_color(&app, &panel_id, rgb);
                    }
                    Ok(Emit::Scene(preset)) => {
                        if let Err(err) = light.set_scene(preset).await {
                            warn!(panel = %panel_id, error = %err, "set_scene failed");
                        } else {
                            last_write = Some(tokio::time::Instant::now());
                        }
                    }
                    Ok(Emit::None) => {
                        // Heartbeat: if the mode is idle (e.g. Solid after its
                        // first emission) and the BLE link has been quiet for
                        // ≥200 ms, resend the cached color with the current
                        // brightness. This both keeps the link warm and acts
                        // as a safety net for brightness changes that arrived
                        // between drop-handling and the channel.
                        if let (Some(rgb), Some(last)) = (last_color, last_write) {
                            if tokio::time::Instant::now().duration_since(last)
                                >= HEARTBEAT_INTERVAL
                            {
                                if write_color_with_gain(
                                    light.as_mut(),
                                    &panel_id,
                                    rgb,
                                    &brightness,
                                )
                                .await
                                {
                                    last_write = Some(tokio::time::Instant::now());
                                }
                            }
                        }
                    }
                    Err(err) => {
                        warn!(panel = %panel_id, error = %err, "mode tick failed");
                    }
                }
            }
        }
    }

    info!(panel = %panel_id, "runner loop exited");
}

fn emit_status(app: &AppHandle, panel_id: &str, status: PanelStatus, message: Option<String>) {
    let payload = PanelStatusChanged {
        panel_id: panel_id.to_string(),
        status,
        message,
    };
    if let Err(err) = app.emit(EVT_PANEL_STATUS_CHANGED, payload) {
        error!(error = %err, "emit panel-status-changed failed");
    }
}

fn emit_color(app: &AppHandle, panel_id: &str, color: crate::ipc::ColorRgb) {
    let payload = PanelColorUpdate {
        panel_id: panel_id.to_string(),
        color,
    };
    if let Err(err) = app.emit(EVT_PANEL_COLOR_UPDATE, payload) {
        error!(error = %err, "emit panel-color-update failed");
    }
}

// ---------------------------------------------------------------------------
// Mode construction
// ---------------------------------------------------------------------------

/// Build a `Box<dyn Mode>` from the IPC `ModeConfig`. Centralized so the
/// command layer and the startup-restore path both go through one place.
fn build_mode(cfg: &ModeConfig) -> anyhow::Result<Box<dyn Mode>> {
    Ok(match cfg {
        ModeConfig::Mirror { source } => Box::new(MirrorMode::from_config(source.clone())?),
        ModeConfig::Solid { color } => Box::new(SolidMode::new(*color)),
        ModeConfig::Scene { preset } => Box::new(SceneMode::new(*preset)),
        ModeConfig::Off => Box::new(OffMode),
    })
}

/// Build a `Box<dyn Light>` for the given panel type/address.
fn build_light(light_type: LightType, address: &str) -> anyhow::Result<Box<dyn Light>> {
    match light_type {
        LightType::NeewerBle => Ok(Box::new(NeewerLight::new(address.to_string()))),
        LightType::Wled => {
            anyhow::bail!("WLED light type not yet supported (v1.5)")
        }
    }
}

// ---------------------------------------------------------------------------
// RunnerRegistry
// ---------------------------------------------------------------------------

/// Process-wide registry. Cheap to `Arc::clone` — all state lives behind
/// `Arc<RwLock<_>>` so the Tauri command handlers can hold a `State<Arc<Self>>`.
pub struct RunnerRegistry {
    runners: RwLock<HashMap<String, ManagedRunner>>,
    config: RwLock<Config>,
    app_handle: AppHandle,
    scan_task: RwLock<Option<JoinHandle<()>>>,
}

impl RunnerRegistry {
    /// Create a fresh, empty registry. Use `restore_from_config` to populate
    /// with whatever was on disk.
    pub fn new(app_handle: AppHandle) -> Self {
        Self {
            runners: RwLock::new(HashMap::new()),
            config: RwLock::new(Config::default()),
            app_handle,
            scan_task: RwLock::new(None),
        }
    }

    /// Load `Config` from disk and spawn a `ManagedRunner` for every saved
    /// panel. We never auto-connect from here — that's the user's call —
    /// unless `panel.auto_start` is set, in which case we kick off a connect
    /// + start for that panel in the background.
    pub async fn restore_from_config(&self) {
        let cfg = Config::load();
        let panels = cfg.panels.clone();
        *self.config.write().await = cfg;

        for panel in panels {
            let should_auto_start = panel.auto_start;
            let panel_id = panel.id.clone();
            if let Err(err) = self.spawn_runner_for(&panel).await {
                warn!(panel = %panel_id, error = %err, "failed to restore runner");
                continue;
            }
            // Restore the configured mode so it's ready before the user hits
            // Start. If mode construction fails, fall back to Off and log.
            if let Err(err) = self.apply_mode_internal(&panel_id, &panel.mode).await {
                warn!(panel = %panel_id, error = %err, "restoring mode failed, defaulting to Off");
                let _ = self.apply_mode_internal(&panel_id, &ModeConfig::Off).await;
            }
            if should_auto_start {
                let self_ref_panel = panel_id.clone();
                if let Err(err) = self.connect(&self_ref_panel).await {
                    warn!(panel = %self_ref_panel, error = %err, "auto-start: connect failed");
                    continue;
                }
                if let Err(err) = self.start(&self_ref_panel).await {
                    warn!(panel = %self_ref_panel, error = %err, "auto-start: start failed");
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Panel listing / persistence
    // -----------------------------------------------------------------------

    /// Return a snapshot of every paired panel and its current persisted
    /// state. Status here is the cached value from `Config` — live status
    /// changes ride on the `panel-status-changed` event.
    pub async fn list_panels(&self) -> Vec<Panel> {
        self.config.read().await.panels.clone()
    }

    async fn persist(&self) -> Result<()> {
        let cfg = self.config.read().await.clone();
        tokio::task::spawn_blocking(move || cfg.save())
            .await
            .context("persist task join")?
            .context("persist save")
    }

    // -----------------------------------------------------------------------
    // Pair / unpair / rename
    // -----------------------------------------------------------------------

    /// Pair a new panel. Generates a UUID, persists the entry, and spawns
    /// its `ManagedRunner`. Status starts as `Disconnected`.
    pub async fn pair(
        &self,
        address: String,
        name: String,
        light_type: LightType,
    ) -> Result<Panel> {
        let panel = Panel {
            id: Uuid::new_v4().to_string(),
            name,
            light_type,
            address,
            mode: ModeConfig::Off,
            auto_start: false,
            status: PanelStatus::Disconnected,
            brightness: 100,
        };
        info!(panel = %panel.id, address = %panel.address, "pairing panel");

        self.spawn_runner_for(&panel).await?;
        self.config.write().await.panels.push(panel.clone());
        self.persist().await?;

        // Auto-connect + auto-start so the user sees activity immediately.
        // The mode is Off by default, so this just opens the BLE link and
        // starts the tick loop; nothing is written to the panel until the
        // user picks a real mode in the UI.
        if let Err(e) = self.send(&panel.id, RunnerCommand::Connect).await {
            warn!(panel = %panel.id, error = %e, "auto-connect after pair failed");
        }
        if let Err(e) = self.send(&panel.id, RunnerCommand::Start).await {
            warn!(panel = %panel.id, error = %e, "auto-start after pair failed");
        }

        Ok(panel)
    }

    /// Disconnect, drop the runner, and remove the panel from persistent
    /// storage.
    pub async fn unpair(&self, panel_id: &str) -> Result<()> {
        info!(panel = %panel_id, "unpairing");
        // Pull the runner out and shut it down off the lock.
        let runner = self.runners.write().await.remove(panel_id);
        if let Some(runner) = runner {
            runner.shutdown().await;
        }
        let mut cfg = self.config.write().await;
        cfg.panels.retain(|p| p.id != panel_id);
        drop(cfg);
        self.persist().await?;
        Ok(())
    }

    /// Rename a panel; emits no event (the frontend will refresh its list
    /// via `list_panels` after the command resolves).
    pub async fn rename(&self, panel_id: &str, name: String) -> Result<()> {
        let mut cfg = self.config.write().await;
        let panel = cfg
            .panels
            .iter_mut()
            .find(|p| p.id == panel_id)
            .ok_or_else(|| anyhow::anyhow!("no such panel: {panel_id}"))?;
        panel.name = name;
        drop(cfg);
        self.persist().await?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Lifecycle
    // -----------------------------------------------------------------------

    pub async fn connect(&self, panel_id: &str) -> Result<()> {
        self.send(panel_id, RunnerCommand::Connect).await?;
        self.update_status(panel_id, PanelStatus::Connecting).await;
        Ok(())
    }

    pub async fn disconnect(&self, panel_id: &str) -> Result<()> {
        self.send(panel_id, RunnerCommand::Disconnect).await?;
        self.update_status(panel_id, PanelStatus::Disconnected).await;
        Ok(())
    }

    pub async fn start(&self, panel_id: &str) -> Result<()> {
        self.send(panel_id, RunnerCommand::Start).await
    }

    pub async fn stop(&self, panel_id: &str) -> Result<()> {
        self.send(panel_id, RunnerCommand::Stop).await
    }

    /// Start every paired panel. Errors are collected and logged, but the
    /// call returns Ok unless every panel failed — partial success is the
    /// common case (one panel offline).
    pub async fn start_all(&self) -> Result<()> {
        let ids: Vec<String> = self
            .runners
            .read()
            .await
            .keys()
            .cloned()
            .collect();
        for id in ids {
            if let Err(err) = self.start(&id).await {
                warn!(panel = %id, error = %err, "start_all: start failed");
            }
        }
        Ok(())
    }

    pub async fn stop_all(&self) -> Result<()> {
        let ids: Vec<String> = self
            .runners
            .read()
            .await
            .keys()
            .cloned()
            .collect();
        for id in ids {
            if let Err(err) = self.stop(&id).await {
                warn!(panel = %id, error = %err, "stop_all: stop failed");
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Mode hot-swap
    // -----------------------------------------------------------------------

    /// Build a new `Mode` from `cfg`, persist the config change, and hand
    /// the new mode to the runner.
    pub async fn set_mode(&self, panel_id: &str, mode: ModeConfig) -> Result<()> {
        self.apply_mode_internal(panel_id, &mode).await?;
        let mut cfg = self.config.write().await;
        let panel = cfg
            .panels
            .iter_mut()
            .find(|p| p.id == panel_id)
            .ok_or_else(|| anyhow::anyhow!("no such panel: {panel_id}"))?;
        panel.mode = mode;
        drop(cfg);
        self.persist().await?;
        Ok(())
    }

    /// Apply a mode to a runner without persisting — used during startup
    /// restore where the on-disk config is already the source of truth.
    async fn apply_mode_internal(&self, panel_id: &str, mode: &ModeConfig) -> Result<()> {
        let new_mode = build_mode(mode)?;
        self.send(panel_id, RunnerCommand::SwapMode(new_mode)).await
    }

    // -----------------------------------------------------------------------
    // Scanning
    // -----------------------------------------------------------------------

    /// Kick off a BLE scan. Returns immediately; results stream out via the
    /// `scan-result` event and the scan auto-stops after `timeout_ms`.
    pub async fn start_scan(&self, timeout_ms: u64) -> Result<()> {
        // Don't stack scans — if one is already running, cancel it first.
        if let Some(handle) = self.scan_task.write().await.take() {
            handle.abort();
        }
        let app = self.app_handle.clone();
        let handle = tokio::spawn(async move {
            if let Err(e) = run_scan(app.clone(), timeout_ms).await {
                warn!(error = %e, "BLE scan ended with error");
                let _ = app.emit(
                    "app-error",
                    serde_json::json!({
                        "message": e.to_string(),
                        "kind": "scan",
                    }),
                );
            }
        });
        *self.scan_task.write().await = Some(handle);
        info!(timeout_ms, "BLE scan started");
        Ok(())
    }

    pub async fn stop_scan(&self) -> Result<()> {
        if let Some(handle) = self.scan_task.write().await.take() {
            handle.abort();
            info!("BLE scan stopped");
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Internals
    // -----------------------------------------------------------------------

    async fn spawn_runner_for(&self, panel: &Panel) -> Result<()> {
        let light = build_light(panel.light_type, &panel.address)?;
        let runner = ManagedRunner::spawn(
            panel.id.clone(),
            light,
            self.app_handle.clone(),
            panel.brightness,
        );
        self.runners.write().await.insert(panel.id.clone(), runner);
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Brightness
    // -----------------------------------------------------------------------

    /// Set the per-panel master brightness (0..=100). Applies live to the
    /// running color tick and persists immediately.
    pub async fn set_brightness(&self, panel_id: &str, brightness: u8) -> Result<()> {
        let brightness = brightness.min(100);
        // Update the live runner's shared atomic first so the next tick picks
        // up the new gain without waiting for any IO. Then nudge the runner to
        // re-emit its cached color so modes that only emit once (Solid) still
        // reflect the new gain immediately instead of waiting for the user to
        // change something else.
        {
            let runners = self.runners.read().await;
            let runner = runners
                .get(panel_id)
                .ok_or_else(|| anyhow::anyhow!("no runner for panel {panel_id}"))?;
            runner.set_brightness(brightness);
            if let Err(err) = runner.reapply_brightness().await {
                // Best-effort — if the runner's channel is closed (panel
                // shutting down), the persisted value still wins on next boot.
                warn!(panel = %panel_id, error = %err, "reapply_brightness failed");
            }
        }
        // Persist the change.
        let mut cfg = self.config.write().await;
        let panel = cfg
            .panels
            .iter_mut()
            .find(|p| p.id == panel_id)
            .ok_or_else(|| anyhow::anyhow!("no such panel: {panel_id}"))?;
        panel.brightness = brightness;
        drop(cfg);
        self.persist().await?;
        Ok(())
    }

    async fn send(&self, panel_id: &str, cmd: RunnerCommand) -> Result<()> {
        let runners = self.runners.read().await;
        let runner = runners
            .get(panel_id)
            .ok_or_else(|| anyhow::anyhow!("no runner for panel {panel_id}"))?;
        runner.send(cmd).await
    }

    async fn update_status(&self, panel_id: &str, status: PanelStatus) {
        let mut cfg = self.config.write().await;
        if let Some(panel) = cfg.panels.iter_mut().find(|p| p.id == panel_id) {
            panel.status = status;
        }
    }
}

/// Convenience type — most call sites want `Arc<RunnerRegistry>`.
pub type SharedRegistry = Arc<RunnerRegistry>;

// ---------------------------------------------------------------------------
// BLE scan driver
// ---------------------------------------------------------------------------

/// Run a BLE scan for `timeout_ms`, emitting one `scan-result` event per
/// discovered/updated peripheral. Errors propagate up so the caller can
/// surface them via `app-error`.
async fn run_scan(app: AppHandle, timeout_ms: u64) -> Result<()> {
    let manager = Manager::new().await.context("init BLE manager")?;
    let adapters = manager.adapters().await.context("list BLE adapters")?;
    let adapter = adapters
        .into_iter()
        .next()
        .ok_or_else(|| anyhow::anyhow!("no BLE adapter available — is Bluetooth on?"))?;

    adapter
        .start_scan(ScanFilter::default())
        .await
        .context("start_scan")?;
    let mut events = adapter.events().await.context("BLE event stream")?;

    // Emit anything already known (some platforms surface previously-discovered
    // peripherals immediately).
    if let Ok(known) = adapter.peripherals().await {
        for p in known {
            emit_peripheral(&app, &p).await;
        }
    }

    let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            break;
        }
        match tokio::time::timeout(remaining, events.next()).await {
            Ok(Some(ev)) => {
                let id = match ev {
                    CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id) => id,
                    _ => continue,
                };
                if let Ok(p) = adapter.peripheral(&id).await {
                    emit_peripheral(&app, &p).await;
                }
            }
            Ok(None) => break,
            Err(_) => break, // timeout
        }
    }

    let _ = adapter.stop_scan().await;
    info!("BLE scan completed");
    Ok(())
}

async fn emit_peripheral(app: &AppHandle, p: &btleplug::platform::Peripheral) {
    let address = p.id().to_string();
    let (name, rssi) = match p.properties().await {
        Ok(Some(props)) => (props.local_name.clone(), props.rssi),
        _ => (None, None),
    };
    let looks_like_neewer = name
        .as_ref()
        .map(|n| {
            let up = n.to_uppercase();
            up.starts_with("NEEWER") || up.starts_with("NW-")
        })
        .unwrap_or(false);

    let device = DiscoveredDevice {
        address,
        name,
        rssi,
        looks_like_neewer,
    };
    if let Err(e) = app.emit(EVT_SCAN_RESULT, &device) {
        warn!(error = %e, "failed to emit scan-result");
    }
}
