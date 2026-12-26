//! Lightweight cold-start playback session (track + position + mix state).

use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaySession {
    #[serde(default)]
    pub track_id: Option<i64>,
    #[serde(default)]
    pub pos_ms: u64,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub repeat: u8,
    #[serde(default)]
    pub was_playing: bool,
}

fn default_volume() -> f32 {
    0.8
}
fn default_speed() -> f32 {
    1.0
}

impl Default for PlaySession {
    fn default() -> Self {
        Self {
            track_id: None,
            pos_ms: 0,
            volume: default_volume(),
            speed: default_speed(),
            shuffle: false,
            repeat: 0,
            was_playing: false,
        }
    }
}

fn path(dir: &Path) -> std::path::PathBuf {
    dir.join("play_session.json")
}

pub fn load(dir: &Path) -> PlaySession {
    std::fs::read_to_string(path(dir))
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save(dir: &Path, session: &PlaySession) {
    let target = path(dir);
    if let Ok(raw) = serde_json::to_string_pretty(session) {
        let _ = std::fs::write(target, raw);
    }
}
