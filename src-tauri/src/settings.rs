use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub pack: String,
    /// The second gremlin: empty for nobody, "same", or the name of a pack.
    pub second: String,
    pub size: String,
    /// The hat he wears, or empty. One of `pack::HATS`.
    pub hat: String,
    pub steal_mouse: bool,
    /// He may push and pull windows around.
    pub drag_windows: bool,
    pub react: bool,
    pub watch_ai: bool,
    pub bouncy: bool,
    /// Notice Discord calls. Nothing until the user has answered his question.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discord: Option<bool>,
    pub hide_in_fullscreen: bool,
    /// He may bring pictures. Off until the user turns it on.
    pub pictures: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { pack: "migood".into(), second: String::new(), size: "normal".into(), hat: String::new(), steal_mouse: true, drag_windows: true, react: true, watch_ai: true, bouncy: false, discord: None, hide_in_fullscreen: true, pictures: false }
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
