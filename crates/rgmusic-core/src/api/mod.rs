//! Strongly typed core service API.
//!
//! Every domain operation is exposed here as a strongly typed function taking
//! the shared `AppCore` handle.  Window / tray / taskbar work is delegated
//! through `core.host`, events go through `core.events`.

pub mod bilibili;
pub mod cover;
pub mod desktop_lyrics;
pub mod download;
pub mod kugou;
pub mod library;
pub mod lyrics;
pub mod navidrome;
pub mod netease;
pub mod playback;
pub mod playlists;
pub mod qq;
pub mod quality;
pub mod recognize;
pub mod settings;
pub mod skin;
pub mod sources;
pub mod updater;
pub mod window;

pub use bilibili::*;
pub use cover::*;
pub use desktop_lyrics::*;
pub use download::*;
pub use kugou::*;
pub use library::*;
pub use lyrics::*;
pub use navidrome::*;
pub use netease::*;
pub use playback::*;
pub use playlists::*;
pub use qq::*;
pub use recognize::*;
pub use settings::*;
pub use skin::*;
pub use sources::*;
pub use updater::*;
pub use window::*;

pub(crate) use quality::{
    netease_level_label, netease_level_rank, notify_quality_fallback, quality_tag, resolve_quality,
    source_quality,
};

use std::sync::Arc;

use crate::db;
use crate::engine::TrackInfo;
use crate::AppCore;

/// Register a play request before running the blocking resolve task.
pub async fn resolve_play<F>(core: &Arc<AppCore>, request_id: u64, task: F) -> Result<(), String>
where
    F: FnOnce(&Arc<AppCore>) -> Result<(), String> + Send + 'static,
{
    let engine = core.engine.clone();
    engine.begin_request(request_id)?;
    let task_core = core.clone();
    let result = blocking(move || task(&task_core)).await;
    if result.is_err() {
        engine.finish_request(request_id)?;
    } else {
        engine.check_request(request_id)?;
    }
    result
}

/// Record an online play into the "recently played" table.
pub(crate) fn record_online_play(
    core: &Arc<AppCore>,
    info: &TrackInfo,
    media_mid: &str,
    vip: bool,
) {
    let rid = match info.kind.as_str() {
        "netease" => info.nid.map(|n| n.to_string()).unwrap_or_default(),
        "kugou" => info.kgid.clone().unwrap_or_default(),
        _ => info.qid.clone().unwrap_or_default(),
    };
    if rid.is_empty() {
        return;
    }
    let conn = core.db.lock();
    db::record_play_online(
        &conn,
        &info.kind,
        &rid,
        &info.title,
        &info.artist,
        &info.album,
        &info.cover,
        info.duration_ms as i64,
        media_mid,
        vip,
    );
    drop(conn);
    core.bump_recent_rev();
}

/// Run a synchronous blocking task on a dedicated thread.
pub async fn blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let (tx, rx) = async_channel::bounded(1);
    std::thread::spawn(move || {
        let _ = tx.send_blocking(f());
    });
    rx.recv().await.map_err(|e| {
        format!("后台任务失败：{e}")
    })?
}
