//! RunnerRegistry — process-wide registry of PanelRunners. Implemented by Team C.

// TODO(team-c): full implementation
//
// Sketch:
//
// pub struct RunnerRegistry {
//     runners: Arc<RwLock<HashMap<String /* panel_id */, PanelRunner>>>,
//     config: Arc<RwLock<crate::config::Config>>,
//     app_handle: AppHandle,
// }
//
// impl RunnerRegistry {
//     pub fn new(app: AppHandle) -> Self { ... }
//     pub async fn list_panels(&self) -> Vec<Panel> { ... }
//     pub async fn pair(&self, mac: String, name: String, light_type: LightType) -> Result<Panel> { ... }
//     pub async fn unpair(&self, panel_id: &str) -> Result<()> { ... }
//     pub async fn connect(&self, panel_id: &str) -> Result<()> { ... }
//     pub async fn disconnect(&self, panel_id: &str) -> Result<()> { ... }
//     pub async fn set_mode(&self, panel_id: &str, mode: ModeConfig) -> Result<()> { ... }
//     pub async fn start(&self, panel_id: &str) -> Result<()> { ... }
//     pub async fn stop(&self, panel_id: &str) -> Result<()> { ... }
// }
