//! 主窗口控制、内存回收、唤醒事件排空、应用信息与外部链接。

use serde_json::json;

use crate::AppCore;
use std::sync::Arc;

pub async fn enter_mini_mode(core: &Arc<AppCore>) -> Result<(), String> {
    core.host.enter_mini_mode()
}

pub async fn exit_mini_mode(core: &Arc<AppCore>) -> Result<(), String> {
    core.host.exit_mini_mode()
}

pub async fn set_fullscreen(core: &Arc<AppCore>, fullscreen: bool) -> Result<(), String> {
    core.host.set_fullscreen(fullscreen)
}

pub fn trim_memory(core: &Arc<AppCore>) {
    core.host.trim_memory();
}

pub fn main_paint_ready(core: &Arc<AppCore>) {
    core.host.main_paint_ready();
}

pub fn drain_wake_events(core: &Arc<AppCore>) -> Vec<(String, serde_json::Value)> {
    core.host.drain_wake_events()
}

pub async fn get_app_info(core: &Arc<AppCore>) -> Result<serde_json::Value, String> {
    Ok(json!({
        "version": core.host.app_version(),
        "dataDir": core.app_data.to_string_lossy(),
        "platform": std::env::consts::OS,
    }))
}

pub async fn open_url(core: &Arc<AppCore>, url: String) -> Result<(), String> {
    core.host.open_url(&url)
}
