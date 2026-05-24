//! PanelRunner — one instance per paired panel. Implemented by Team A.
//!
//! Owns the BLE connection + active Mode + the writer task that respects the
//! 67 ms throttle and 200 ms heartbeat. Mode and source can be hot-swapped
//! without dropping the connection.

// TODO(team-a): full implementation
//
// Sketch:
//
// pub struct PanelRunner {
//     pub panel_id: String,
//     light: Box<dyn crate::lights::Light>,
//     mode_handle: Arc<RwLock<Box<dyn crate::modes::Mode>>>,
//     command_tx: tokio::sync::mpsc::Sender<Command>,
//     writer_task: tokio::task::JoinHandle<()>,
//     // app_handle: AppHandle  for emitting events back to the frontend
// }
//
// enum Command {
//     SwapMode(Box<dyn crate::modes::Mode>),
//     Start,
//     Stop,
//     Shutdown,
// }
