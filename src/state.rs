//! Per-app window state: `<config dir>/spa-wrap/state/<app>.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

impl WindowState {
    fn path(app: &str) -> PathBuf {
        let safe: String = app
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        crate::config::Config::dir().join("state").join(format!("{safe}.json"))
    }

    pub fn load(app: &str) -> Option<Self> {
        let text = std::fs::read_to_string(Self::path(app)).ok()?;
        let s: Self = serde_json::from_str(&text).ok()?;
        // Ignore nonsense sizes from a broken file.
        (s.width >= 200. && s.height >= 150.).then_some(s)
    }

    pub fn save(&self, app: &str) {
        let path = Self::path(app);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string(self) {
            let _ = std::fs::write(path, text);
        }
    }
}
