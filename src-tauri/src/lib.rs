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

pub mod ipc;
pub mod lights;
pub mod sources;
pub mod modes;
pub mod processing;
pub mod runtime;
pub mod config;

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
            // TODO(team-c): initialize RunnerRegistry, load config, restore panels.
            Ok(())
        })
        // TODO(team-c): tauri::generate_handler![ ...all commands... ]
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
