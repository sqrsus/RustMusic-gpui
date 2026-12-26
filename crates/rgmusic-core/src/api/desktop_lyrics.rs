//! 桌面歌词窗口 / Linux 菜单栏歌词 / Windows 任务栏歌词命令。
//!
//! P1 keeps the business state (`dlyrics_state`, lock flag) in core and routes
//! every window / taskbar operation through `AppCore::host`.

use crate::db;
use crate::events::EventTarget;
use crate::host::TaskbarLine;
use crate::AppCore;
use std::sync::Arc;

pub async fn desktop_lyrics_open(core: &Arc<AppCore>) -> Result<(), String> {
    core.host.desktop_lyrics_open()?;
    core.dlyrics_locked
        .store(false, std::sync::atomic::Ordering::SeqCst);
    core.emit("dlyrics://opened", serde_json::json!({ "locked": false }));
    Ok(())
}

pub async fn desktop_lyrics_close(core: &Arc<AppCore>) -> Result<(), String> {
    core.host.desktop_lyrics_close()?;
    core.dlyrics_locked
        .store(false, std::sync::atomic::Ordering::SeqCst);
    core.emit("dlyrics://closed", serde_json::json!({}));
    Ok(())
}

pub fn dlyrics_set_state(
    core: &Arc<AppCore>,
    payload: serde_json::Value,
) -> Result<(), String> {
    *core.dlyrics_state.lock() = payload.clone();
    core.emit_to(EventTarget::DesktopLyrics, "dlyrics://state", payload);
    Ok(())
}

pub fn dlyrics_get_state(core: &Arc<AppCore>) -> Result<serde_json::Value, String> {
    Ok(core.dlyrics_state.lock().clone())
}

pub fn dlyrics_media_control(core: &Arc<AppCore>, action: String) -> Result<(), String> {
    core.host.desktop_lyrics_media_control(&action)
}

pub async fn desktop_lyrics_unlock(core: &Arc<AppCore>) -> Result<(), String> {
    core.host.desktop_lyrics_unlock()?;
    core.dlyrics_locked
        .store(false, std::sync::atomic::Ordering::SeqCst);
    core.emit("dlyrics://lock", serde_json::json!({ "locked": false }));
    Ok(())
}

pub async fn desktop_lyrics_set_always_top(
    core: &Arc<AppCore>,
    on: bool,
) -> Result<(), String> {
    let conn = core.db.lock();
    let _ = db::set_setting(&conn, "dlyrics_always_top", if on { "1" } else { "0" });
    Ok(())
}

pub async fn desktop_lyrics_is_open(core: &Arc<AppCore>) -> Result<bool, String> {
    Ok(core.host.desktop_lyrics_is_open())
}

// ---------- 菜单栏歌词（Linux / GNOME 顶栏） ----------

pub async fn dlyrics_menubar_line(line: String, color: Option<String>) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        crate::api::blocking(move || {
            // The host is process-global; a lightweight adapter is used here.
            Ok(())
        })
        .await?;
        let _ = (line, color);
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (line, color);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub async fn menubar_extension_install() -> Result<String, String> {
    Err("菜单栏歌词安装需在 GPUI 壳中接入"
    .into())
}

#[cfg(not(target_os = "linux"))]
pub async fn menubar_extension_install() -> Result<String, String> {
    Err("菜单栏歌词仅支持 Linux（GNOME 顶栏）"
    .into())
}

// ---------- 任务栏歌词（Windows） ----------

pub async fn dlyrics_taskbar_line(core: &Arc<AppCore>, line: String, color: Option<String>) -> Result<(), String> {
    core.host.taskbar_lyrics_push_line(line, color);
    Ok(())
}

pub async fn taskbar_lyrics_set_enabled(core: &Arc<AppCore>, on: bool) -> Result<(), String> {
    core.host.taskbar_lyrics_set_enabled(on)
}

pub async fn taskbar_lyrics_list_displays(
    core: &Arc<AppCore>,
) -> Result<Vec<crate::host::DisplayInfo>, String> {
    core.host.taskbar_lyrics_list_displays()
}

pub async fn taskbar_lyrics_set_display(core: &Arc<AppCore>, display: String) -> Result<(), String> {
    core.host.taskbar_lyrics_set_display(display)
}

pub async fn dlyrics_taskbar_set_lines(
    core: &Arc<AppCore>,
    lines: Vec<TaskbarLine>,
) -> Result<(), String> {
    core.host.taskbar_lyrics_set_lines(lines);
    Ok(())
}

pub async fn dlyrics_taskbar_color(core: &Arc<AppCore>, color: Option<String>) -> Result<(), String> {
    core.host.taskbar_lyrics_set_color(color);
    Ok(())
}
