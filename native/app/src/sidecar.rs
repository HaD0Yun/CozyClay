//! The Studio's launcher and agent as a child of this app: started when the app starts, stopped when it ends.

use std::path::Path;

/// The running launcher of this app.
pub struct Sidecar;

impl Sidecar {
    /// Starts the launcher from `resources` (the folder that holds what the package ships: bin, dist, src).
    pub fn start(_resources: &Path) -> Result<Sidecar, String> {
        Err("the sidecar is not built yet".to_string())
    }

    /// Where the window loads the Studio's page from.
    pub fn url(&self) -> String {
        String::new()
    }

    /// Script evaluated in the page before its own scripts run (what the page must know about this launch).
    pub fn init_script(&self) -> String {
        String::new()
    }

    /// Stops the launcher and every process it started.
    pub fn stop(&mut self) {}
}
