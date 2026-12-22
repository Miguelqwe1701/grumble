use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub pack: String,
    pub size: String,
    pub steal_mouse: bool,
    pub react: bool,
    pub watch_ai: bool,
    pub bouncy: bool,
    pub hide_in_fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { pack: "migood".into(), size: "normal".into(), steal_mouse: true, react: true, watch_ai: true, bouncy: false, hide_in_fullscreen: true }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("settings.toml")).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(t) = toml::to_string(self) {
            let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join("settings.toml"), t));
        }
    }

    pub fn zoom(&self) -> f64 {
        match self.size.as_str() {
            "small" => 0.7,
            "big" => 1.5,
            _ => 1.0,
        }
    }
}
