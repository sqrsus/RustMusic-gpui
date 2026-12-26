//! UI / OS host abstraction.
//!
//! Core services never touch windows, trays, taskbar painting or installers
//! directly.  Everything that needs an actual desktop is expressed through
//! [`Host`]; `rgmusic-platform` (and later the GPUI app) provides the real
//! implementation.  P1 ships a no-op implementation so the whole core can be
//! built and tested without any UI toolkit.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const GLOBAL_ACTIONS: [&str; 7] = [
    "playPause",
    "prevTrack",
    "nextTrack",
    "volumeUp",
    "volumeDown",
    "toggleDesktopLyrics",
    "likeCurrent",
];

pub fn default_bindings() -> HashMap<String, String> {
    HashMap::from([
        ("playPause".to_string(), "Mod+Alt+KeyP".to_string()),
        ("prevTrack".to_string(), "Mod+Alt+ArrowLeft".to_string()),
        ("nextTrack".to_string(), "Mod+Alt+ArrowRight".to_string()),
        ("volumeUp".to_string(), "Mod+Alt+ArrowUp".to_string()),
        ("volumeDown".to_string(), "Mod+Alt+ArrowDown".to_string()),
        (
            "toggleDesktopLyrics".to_string(),
            "Mod+Alt+KeyL".to_string(),
        ),
        ("likeCurrent".to_string(), "Mod+Alt+KeyH".to_string()),
    ])
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalHotkeysConfig {
    pub enabled: bool,
    pub bindings: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalHotkeysStatus {
    pub supported: bool,
    pub enabled: bool,
    pub bindings: HashMap<String, String>,
    pub failed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskbarLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub id: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Desktop capabilities required by core services.
///
/// All methods are synchronous; asynchronous window creation is a UI concern
/// and is queued by the implementation.  The P1 stub returns benign defaults.
pub trait Host: Send + Sync {
    fn app_version(&self) -> String;

    // main window
    fn enter_mini_mode(&self) -> Result<(), String>;
    fn exit_mini_mode(&self) -> Result<(), String>;
    fn set_fullscreen(&self, fullscreen: bool) -> Result<(), String>;
    fn trim_memory(&self);
    fn main_paint_ready(&self);
    fn is_main_hidden(&self) -> bool;
    fn drain_wake_events(&self) -> Vec<(String, Value)>;

    // tray / language
    fn refresh_tray_labels(&self);

    // global hotkeys
    fn global_hotkeys_get(&self) -> GlobalHotkeysStatus;
    fn global_hotkeys_set(&self, config: GlobalHotkeysConfig) -> Result<GlobalHotkeysStatus, String>;

    // desktop lyrics window
    fn desktop_lyrics_open(&self) -> Result<(), String>;
    fn desktop_lyrics_close(&self) -> Result<(), String>;
    fn desktop_lyrics_unlock(&self) -> Result<(), String>;
    fn desktop_lyrics_is_open(&self) -> bool;
    fn desktop_lyrics_media_control(&self, action: &str) -> Result<(), String>;
    fn menubar_lyrics_write(&self, line: &str, color: Option<&str>) -> Result<(), String>;
    fn menubar_extension_install(&self) -> Result<String, String>;

    // Windows taskbar lyrics
    fn taskbar_lyrics_push_line(&self, line: String, color: Option<String>);
    fn taskbar_lyrics_set_enabled(&self, on: bool) -> Result<(), String>;
    fn taskbar_lyrics_list_displays(&self) -> Result<Vec<DisplayInfo>, String>;
    fn taskbar_lyrics_set_display(&self, display: String) -> Result<(), String>;
    fn taskbar_lyrics_set_lines(&self, lines: Vec<TaskbarLine>);
    fn taskbar_lyrics_set_color(&self, color: Option<String>);

    // assets / installer / smtc cache
    fn asset_scope_allow(&self, path: &str) -> Result<(), String>;
    fn clear_cover_cache(&self);
    fn install_update(&self, path: &str) -> Result<(), String>;
    fn open_url(&self, url: &str) -> Result<(), String>;
}

/// No-op host used by tests and by the P1 headless binary.
#[derive(Default)]
pub struct NoopHost {
    pub version: String,
    pub wake_events: parking_lot::Mutex<Vec<(String, Value)>>,
}

impl NoopHost {
    pub fn new() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").to_string(),
            wake_events: parking_lot::Mutex::new(Vec::new()),
        }
    }
}

impl Host for NoopHost {
    fn app_version(&self) -> String {
        self.version.clone()
    }

    fn enter_mini_mode(&self) -> Result<(), String> {
        Ok(())
    }
    fn exit_mini_mode(&self) -> Result<(), String> {
        Ok(())
    }
    fn set_fullscreen(&self, _fullscreen: bool) -> Result<(), String> {
        Ok(())
    }
    fn trim_memory(&self) {}
    fn main_paint_ready(&self) {}
    fn is_main_hidden(&self) -> bool {
        false
    }
    fn drain_wake_events(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.wake_events.lock())
    }

    fn refresh_tray_labels(&self) {}

    fn global_hotkeys_get(&self) -> GlobalHotkeysStatus {
        GlobalHotkeysStatus {
            supported: false,
            enabled: false,
            bindings: default_bindings(),
            failed: Vec::new(),
        }
    }
    fn global_hotkeys_set(
        &self,
        config: GlobalHotkeysConfig,
    ) -> Result<GlobalHotkeysStatus, String> {
        Ok(GlobalHotkeysStatus {
            supported: false,
            enabled: config.enabled,
            bindings: config.bindings,
            failed: Vec::new(),
        })
    }

    fn desktop_lyrics_open(&self) -> Result<(), String> {
        Ok(())
    }
    fn desktop_lyrics_close(&self) -> Result<(), String> {
        Ok(())
    }
    fn desktop_lyrics_unlock(&self) -> Result<(), String> {
        Ok(())
    }
    fn desktop_lyrics_is_open(&self) -> bool {
        false
    }
    fn desktop_lyrics_media_control(&self, _action: &str) -> Result<(), String> {
        Ok(())
    }
    fn menubar_lyrics_write(&self, _line: &str, _color: Option<&str>) -> Result<(), String> {
        Ok(())
    }
    fn menubar_extension_install(&self) -> Result<String, String> {
        Err("菜单栏歌词仅支持 Linux（GNOME 顶栏）"
        .into())
    }

    fn taskbar_lyrics_push_line(&self, _line: String, _color: Option<String>) {}
    fn taskbar_lyrics_set_enabled(&self, _on: bool) -> Result<(), String> {
        Err("任务栏歌词仅支持 Windows"
        .into())
    }
    fn taskbar_lyrics_list_displays(&self) -> Result<Vec<DisplayInfo>, String> {
        Err("任务栏歌词仅支持 Windows"
        .into())
    }
    fn taskbar_lyrics_set_display(&self, _display: String) -> Result<(), String> {
        Err("任务栏歌词仅支持 Windows"
        .into())
    }
    fn taskbar_lyrics_set_lines(&self, _lines: Vec<TaskbarLine>) {}
    fn taskbar_lyrics_set_color(&self, _color: Option<String>) {}

    fn asset_scope_allow(&self, _path: &str) -> Result<(), String> {
        Ok(())
    }
    fn clear_cover_cache(&self) {}
    fn install_update(&self, _path: &str) -> Result<(), String> {
        Err("当前构建不支持应用内安装"
        .into())
    }
    fn open_url(&self, url: &str) -> Result<(), String> {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err("不支持的链接".into());
        }
        #[cfg(windows)]
        {
            use windows::core::PCWSTR;
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            let operation: Vec<u16> = "open\0".encode_utf16().collect();
            let target: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
            let result = unsafe {
                ShellExecuteW(
                    None,
                    PCWSTR(operation.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    PCWSTR::null(),
                    PCWSTR::null(),
                    SW_SHOWNORMAL,
                )
            };
            if (result.0 as isize) <= 32 {
                return Err(format!(
                    "打开链接失败：ShellExecuteW returned {}",
                    result.0 as isize
                ));
            }
            return Ok(());
        }
        #[cfg(not(windows))]
        {
            let mut cmd = if cfg!(target_os = "macos") {
                std::process::Command::new("open")
            } else {
                std::process::Command::new("xdg-open")
            };
            cmd.arg(url).spawn().map_err(|e| {
                format!(
                    "{}：{e}",
                    "打开链接失败"
                )
            })?;
            Ok(())
        }
    }
}
