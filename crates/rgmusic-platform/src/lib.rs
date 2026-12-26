//! Platform adapters.
//!
//! P2 ships the Windows-facing services used by the GPUI shell: single
//! instance guard, tray icon + menu, global hotkeys, media session (SMTC) and
//! shell open.  Window-specific pieces (taskbar lyrics, WASAPI exclusive,
//! desktop lyrics window) are wired in P4.

pub mod hotkeys;
pub mod media;
pub mod opener;
pub mod single_instance;
pub mod tray;
pub mod win;

#[cfg(windows)]
pub mod taskbar_lyric;

use rgmusic_core::host::{Host, NoopHost};

pub struct DesktopHost {
    inner: NoopHost,
}

impl Default for DesktopHost {
    fn default() -> Self {
        Self {
            inner: NoopHost::new(),
        }
    }
}

impl DesktopHost {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Host for DesktopHost {
    fn app_version(&self) -> String {
        self.inner.app_version()
    }

    fn enter_mini_mode(&self) -> Result<(), String> {
        self.inner.enter_mini_mode()
    }
    fn exit_mini_mode(&self) -> Result<(), String> {
        self.inner.exit_mini_mode()
    }
    fn set_fullscreen(&self, fullscreen: bool) -> Result<(), String> {
        self.inner.set_fullscreen(fullscreen)
    }
    fn trim_memory(&self) {
        self.inner.trim_memory()
    }
    fn main_paint_ready(&self) {
        self.inner.main_paint_ready()
    }
    fn is_main_hidden(&self) -> bool {
        self.inner.is_main_hidden()
    }
    fn drain_wake_events(&self) -> Vec<(String, serde_json::Value)> {
        self.inner.drain_wake_events()
    }
    fn refresh_tray_labels(&self) {
        self.inner.refresh_tray_labels()
    }

    fn global_hotkeys_get(&self) -> rgmusic_core::host::GlobalHotkeysStatus {
        self.inner.global_hotkeys_get()
    }
    fn global_hotkeys_set(
        &self,
        config: rgmusic_core::host::GlobalHotkeysConfig,
    ) -> Result<rgmusic_core::host::GlobalHotkeysStatus, String> {
        self.inner.global_hotkeys_set(config)
    }

    fn desktop_lyrics_open(&self) -> Result<(), String> {
        self.inner.desktop_lyrics_open()
    }
    fn desktop_lyrics_close(&self) -> Result<(), String> {
        self.inner.desktop_lyrics_close()
    }
    fn desktop_lyrics_unlock(&self) -> Result<(), String> {
        self.inner.desktop_lyrics_unlock()
    }
    fn desktop_lyrics_is_open(&self) -> bool {
        self.inner.desktop_lyrics_is_open()
    }
    fn desktop_lyrics_media_control(&self, action: &str) -> Result<(), String> {
        self.inner.desktop_lyrics_media_control(action)
    }
    fn menubar_lyrics_write(&self, line: &str, color: Option<&str>) -> Result<(), String> {
        self.inner.menubar_lyrics_write(line, color)
    }
    fn menubar_extension_install(&self) -> Result<String, String> {
        self.inner.menubar_extension_install()
    }

    fn taskbar_lyrics_push_line(&self, line: String, color: Option<String>) {
        #[cfg(windows)]
        taskbar_lyric::push_line(line, color);
        #[cfg(not(windows))]
        self.inner.taskbar_lyrics_push_line(line, color)
    }
    fn taskbar_lyrics_set_enabled(&self, on: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            taskbar_lyric::set_enabled(on);
            Ok(())
        }
        #[cfg(not(windows))]
        self.inner.taskbar_lyrics_set_enabled(on)
    }
    fn taskbar_lyrics_list_displays(
        &self,
    ) -> Result<Vec<rgmusic_core::host::DisplayInfo>, String> {
        #[cfg(windows)]
        {
            Ok(taskbar_lyric::list_displays()
                .into_iter()
                .map(|d| rgmusic_core::host::DisplayInfo {
                    id: d.id,
                    name: d.name,
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                })
                .collect())
        }
        #[cfg(not(windows))]
        self.inner.taskbar_lyrics_list_displays()
    }
    fn taskbar_lyrics_set_display(&self, display: String) -> Result<(), String> {
        #[cfg(windows)]
        {
            taskbar_lyric::set_display(display);
            Ok(())
        }
        #[cfg(not(windows))]
        self.inner.taskbar_lyrics_set_display(display)
    }
    fn taskbar_lyrics_set_lines(&self, lines: Vec<rgmusic_core::host::TaskbarLine>) {
        #[cfg(windows)]
        taskbar_lyric::set_lines(lines.into_iter().map(|l| (l.time_ms, l.text)).collect());
        #[cfg(not(windows))]
        self.inner.taskbar_lyrics_set_lines(lines)
    }
    fn taskbar_lyrics_set_color(&self, color: Option<String>) {
        #[cfg(windows)]
        taskbar_lyric::set_color(color);
        #[cfg(not(windows))]
        self.inner.taskbar_lyrics_set_color(color)
    }

    fn asset_scope_allow(&self, path: &str) -> Result<(), String> {
        self.inner.asset_scope_allow(path)
    }
    fn clear_cover_cache(&self) {
        self.inner.clear_cover_cache()
    }
    fn install_update(&self, path: &str) -> Result<(), String> {
        rgmusic_core::updater::install_and_restart(std::path::Path::new(path))
    }
    fn open_url(&self, url: &str) -> Result<(), String> {
        opener::open_url(url)
    }
}
