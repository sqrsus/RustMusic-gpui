//! System-wide hotkeys.

use std::collections::HashMap;
use std::sync::Arc;

use async_channel::Sender;
use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    PlayPause,
    PrevTrack,
    NextTrack,
    VolumeUp,
    VolumeDown,
    ToggleDesktopLyrics,
    LikeCurrent,
}

pub struct HotkeyService {
    _manager: GlobalHotKeyManager,
    _hotkeys: Vec<HotKey>,
}

fn normalize(combo: &str) -> String {
    combo
        .split('+')
        .map(|part| match part.trim() {
            "Mod" | "Ctrl" | "Control" => "Ctrl".to_string(),
            "Alt" => "Alt".to_string(),
            "Shift" => "Shift".to_string(),
            "Win" | "Meta" | "Super" => "Super".to_string(),
            key if key.starts_with("Key") && key.len() == 4 => key[3..].to_string(),
            key if key.starts_with("Digit") => key[5..].to_string(),
            "ArrowLeft" => "Left".to_string(),
            "ArrowRight" => "Right".to_string(),
            "ArrowUp" => "Up".to_string(),
            "ArrowDown" => "Down".to_string(),
            "Space" => "Space".to_string(),
            other => other.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

impl HotkeyService {
    pub fn start(
        bindings: &[(&str, &str)],
        actions: Sender<HotkeyAction>,
    ) -> Result<Arc<Self>, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let mut hotkeys = Vec::new();
        let mut by_id: HashMap<u32, HotkeyAction> = HashMap::new();
        for (action, combo) in bindings {
            let normalized = normalize(combo);
            let hotkey = HotKey::try_from(normalized.as_str()).map_err(|e| e.to_string())?;
            by_id.insert(hotkey.id(), parse_action(action));
            manager.register(hotkey).map_err(|e| e.to_string())?;
            hotkeys.push(hotkey);
        }

        std::thread::Builder::new()
            .name("global-hotkeys".into())
            .spawn(move || {
                let rx = GlobalHotKeyEvent::receiver();
                while let Ok(event) = rx.recv() {
                    if event.state() == HotKeyState::Pressed {
                        if let Some(action) = by_id.get(&event.id()).copied() {
                            if actions.send_blocking(action).is_err() {
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        Ok(Arc::new(Self {
            _manager: manager,
            _hotkeys: hotkeys,
        }))
    }
}

fn parse_action(action: &str) -> HotkeyAction {
    match action {
        "prevTrack" => HotkeyAction::PrevTrack,
        "nextTrack" => HotkeyAction::NextTrack,
        "volumeUp" => HotkeyAction::VolumeUp,
        "volumeDown" => HotkeyAction::VolumeDown,
        "toggleDesktopLyrics" => HotkeyAction::ToggleDesktopLyrics,
        "likeCurrent" => HotkeyAction::LikeCurrent,
        _ => HotkeyAction::PlayPause,
    }
}
