//! Neewer Ambilight — Tauri backend entry.
//!
//! Module map:
//!   - `ipc`         — types and command surface for the JS bridge
//!   - `lights`      — Light trait + per-vendor implementations (NEEWER for v1)
//!   - `sources`     — Source trait + screen / image / video frame producers
//!   - `modes`       — Mode trait + Mirror / Solid / Scene / Off
//!   - `processing`  — color math (linearize, mean, IIR smoother, gamma)
//!   - `runtime`     — PanelRunner per panel + global RunnerRegistry
//!   - `config`      — persist panels + per-panel settings to disk
//!   - `commands`    — `#[tauri::command]` handlers wired into the JS bridge
//!   - `region_picker` — multi-display enumeration + transparent overlay
//!                       window driving the screen-region picker

use std::sync::Arc;

use tauri::Manager;

pub mod ipc;
pub mod lights;
pub mod sources;
pub mod modes;
pub mod processing;
pub mod runtime;
pub mod config;
pub mod commands;
pub mod region_picker;

use crate::runtime::registry::RunnerRegistry;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Spawn the registry, manage it as Tauri state, and kick off a
            // background restore from disk. Restore is async (it may spawn
            // BLE connect tasks for auto-start panels) so we hand it off to
            // the Tauri-managed Tokio runtime.
            let registry = Arc::new(RunnerRegistry::new(app.handle().clone()));
            app.manage(registry.clone());

            let restore = registry.clone();
            tauri::async_runtime::spawn(async move {
                restore.restore_from_config().await;
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_panels,
            commands::start_scan,
            commands::stop_scan,
            commands::pair_panel,
            commands::unpair_panel,
            commands::rename_panel,
            commands::connect_panel,
            commands::disconnect_panel,
            commands::set_panel_mode,
            commands::set_panel_brightness,
            commands::start_panel,
            commands::stop_panel,
            commands::start_all,
            commands::stop_all,
            commands::pick_screen_region,
            commands::report_region_pick,
            commands::list_displays,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
