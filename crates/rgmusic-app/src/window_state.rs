//! Window geometry persistence.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            x: 120.0,
            y: 80.0,
            width: 1180.0,
            height: 760.0,
            maximized: false,
        }
    }
}

fn config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("RGmusic")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config").join("rgmusic")
    } else {
        std::env::temp_dir().join("rgmusic")
    }
}

fn path() -> PathBuf {
    config_dir().join("window.json")
}

pub fn load() -> WindowGeometry {
    let path = path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<WindowGeometry>(&raw).ok())
        .map(|mut g| {
            g.width = g.width.max(900.0);
            g.height = g.height.max(600.0);
            g
        })
        .unwrap_or_default()
}

pub fn save(geometry: WindowGeometry) {
    let path = path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(&geometry) {
        let _ = std::fs::write(path, raw);
    }
}
