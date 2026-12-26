//! 自动更新（GitHub Release）：检查 / 下载 / 安装

use crate::db;
use crate::updater;
use crate::AppCore;

/// 手动检查更新：有新版本返回安装包信息，已是最新返回 null
pub async fn check_update(
    core: &std::sync::Arc<AppCore>,
) -> Result<Option<updater::UpdateInfo>, String> {
    let task_core = core.clone();
    crate::api::blocking(move || {
        let current = task_core.host.app_version();
        updater::fetch_latest(&current)
    })
    .await
}

/// 前端就绪后触发一次启动自动检查（后台线程执行，结果通过
/// `update://available` 事件推送；调试构建不检查，避免开发时误装到 target 目录）
pub async fn auto_check_update(core: &std::sync::Arc<AppCore>) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    let enabled = {
        let conn = core.db.lock();
        db::get_setting(&conn, "auto_update")
            .map(|s| s != "false")
            .unwrap_or(true)
    };
    if !enabled {
        return Ok(());
    }
    let task_core = core.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let current = task_core.host.app_version();
        match updater::fetch_latest(&current) {
            Ok(Some(info)) => {
                let _ = task_core.emit(
                    "update://available",
                    serde_json::to_value(info).unwrap_or(serde_json::Value::Null),
                );
            }
            Ok(None) => eprintln!("[updater] 已是最新版本 {current}"),
            Err(e) => eprintln!("[updater] 自动检查更新失败：{e}"),
        }
    });
    Ok(())
}

/// 下载安装包到临时目录，进度通过 `update://progress` 事件上报，返回文件路径
pub async fn download_update(
    core: &std::sync::Arc<AppCore>,
    url: String,
    name: String,
    size: u64,
    digest: Option<String>,
    sig_url: Option<String>,
) -> Result<String, String> {
    let events = core.events.clone();
    crate::api::blocking(move || {
        updater::download(&events, &url, &name, size, digest.as_deref(), sig_url.as_deref())
    })
    .await
    .map(|p| p.to_string_lossy().to_string())
}

/// 取消进行中的下载
pub async fn cancel_update_download() -> Result<(), String> {
    updater::cancel_download();
    Ok(())
}

/// 安装已下载的安装包并重启应用（分离助手接管后本进程自动退出）
pub async fn install_update(core: &std::sync::Arc<AppCore>, path: String) -> Result<(), String> {
    let host = core.host.clone();
    crate::api::blocking(move || host.install_update(&path)).await
}
