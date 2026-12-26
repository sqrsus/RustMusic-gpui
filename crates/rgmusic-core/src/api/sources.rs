//! 在线音源（URL 直链 / B 站视频）管理与播放


use crate::db;
use crate::engine::TrackInfo;
use crate::models::SourceItem;
use crate::AppCore;
// ---------- 在线音源 ----------
pub async fn list_sources(core: &std::sync::Arc<AppCore>) -> Result<Vec<SourceItem>, String> {
    let conn = core.db.lock();
    Ok(db::list_sources(&conn))
}
pub async fn add_source(
    core: &std::sync::Arc<AppCore>,
    url: String,
    title: Option<String>,
) -> Result<i64, String> {
    let url = url.trim().to_string();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("音源地址必须以 http:// 或 https:// 开头"
        .into());
    }
    if url.contains(".m3u8") {
        return Err("暂不支持 m3u8/HLS，请使用音频文件直链"
        .into());
    }
    let conn = core.db.lock();
    if let Some(item) = db::get_source_by_url(&conn, &url) {
        return Ok(item.id);
    }
    db::add_source(&conn, &url, title.as_deref().unwrap_or(""))
}
pub async fn delete_source(core: &std::sync::Arc<AppCore>, id: i64) -> Result<(), String> {
    let conn = core.db.lock();
    db::delete_source(&conn, id);
    Ok(())
}
pub async fn play_source(core: &std::sync::Arc<AppCore>, request_id: u64, id: i64) -> Result<(), String> {
    crate::api::resolve_play(core, request_id, move |core| {
        play_source_task(core, request_id, id)
    }).await
}

/// 同步任务体：B 站源解析音频直链是阻塞网络调用
fn play_source_task(core: &std::sync::Arc<AppCore>, request_id: u64, id: i64) -> Result<(), String> {
    // B 站视频源（bili:// 存储链接 / 原始视频链接）：解析音频直链后走在线缓存播放
    let bili_input = {
        let conn = core.db.lock();
        db::get_source(&conn, id)
            .map(|item| item.url)
            .filter(|u| crate::bilibili::looks_like_bili(u))
    };
    if let Some(url) = bili_input {
        let cookies = crate::provider_auth::bili_cookies_opt();
        if let Some((audio_url, info)) =
            crate::bilibili::resolve_with_cookies(&url, cookies.as_ref())?
        {
            // 字幕与音频并行预取：开播时歌词缓存已就绪
            if let Some(rid) = info.qid.clone() {
                crate::bilibili::spawn_lyric_warmup(rid);
            }
            // 记录最近播放（rid 与我喜欢/播放列表条目一致：BVxxx-cid）
            {
                let conn = core.db.lock();
                db::record_play_online(
                    &conn,
                    "bilibili",
                    info.qid.as_deref().unwrap_or(url.as_str()),
                    &info.title,
                    &info.artist,
                    &info.album,
                    &info.cover,
                    info.duration_ms as i64,
                    "",
                    false,
                );
            }
            core
                .recent_rev
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return core.engine.clone().play_url(request_id, audio_url, info);
        }
    }
    let item = {
        let conn = core.db.lock();
        db::get_source(&conn, id).ok_or_else(|| "音源不存在")?
    };
    let info = TrackInfo {
        preload_index: None,
        id: None,
        kind: "url".into(),
        path: String::new(),
        title: if item.title.is_empty() {
            item.url
                .split('/')
                .next_back()
                .unwrap_or_else(|| "在线音源")
                .to_string()
        } else {
            item.title.clone()
        },
        artist: "在线音源".into(),
        album: String::new(),
        cover: String::new(),
        duration_ms: 0,
        nid: None,
        qid: None,
        kgid: None,
        quality: None,
    };
    core.engine.clone().play_url(request_id, item.url, info)
}
