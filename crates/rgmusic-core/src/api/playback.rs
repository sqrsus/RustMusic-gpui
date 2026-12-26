//! 播放控制：本地曲目播放 / 播放状态 / 音量、倍速、均衡器 / 输出设备

use serde_json::json;

use crate::db;
use crate::AppCore;
// ---------- 输出设备 ----------

/// 枚举输出设备 + 当前生效的设备名
pub async fn list_output_devices(core: &std::sync::Arc<AppCore>) -> Result<serde_json::Value, String> {
    let engine = core.engine.clone();
    crate::api::blocking(move || {
        let devices = engine.list_output_devices();
        Ok(json!({
            "devices": devices,
            "current": engine.current_device_name(),
            "preference": engine.device_preference(),
        }))
    })
    .await
}

/// 切换输出设备；name 为空 = 跟随系统默认（并持久化偏好）
pub async fn set_output_device(
    core: &std::sync::Arc<AppCore>,
    name: Option<String>,
) -> Result<(), String> {
    let engine = core.engine.clone();
    let pref = name.filter(|s| !s.is_empty());
    let pref_clone = pref.clone();
    crate::api::blocking(move || engine.switch_output_device(pref_clone.as_deref())).await?;
    let conn = core.db.lock();
    db::set_setting(&conn, "output_device", pref.as_deref().unwrap_or(""));
    Ok(())
}
// ---------- 播放控制 ----------

/// 曲库元数据 → 引擎播放信息（play_track 与预载共用）
fn track_info_from_meta(
    meta: crate::models::TrackMeta,
    local_quality: &str,
) -> crate::engine::TrackInfo {
    crate::engine::TrackInfo {
        preload_index: None,
        id: Some(meta.id),
        kind: "track".into(),
        path: meta.path,
        title: meta.title,
        artist: meta.artist,
        album: meta.album,
        cover: meta.cover,
        duration_ms: (meta.duration * 1000.0) as u64,
        nid: None,
        qid: None,
        kgid: None,
        quality: (!local_quality.is_empty()).then_some(local_quality.to_string()),
    }
}

/// 预载"自然播完后的下一曲"：
/// - 本地曲目（kind="track"）直接查库获取路径；
/// - 已完整落盘缓存的在线曲目（netease/qq/kugou/bilibili/navidrome）自动命中本地缓存文件，
///   主窗口在托盘 TrySuspend 挂起期间同样免唤醒、零网络开销无缝续播！
/// - 未缓存的在线曲目仍传 None（由引擎返回空预载），自然播完时走唤醒前端取链编排路径。
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreloadTrack {
    #[serde(default)]
    pub id: Option<i64>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub online_id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}
pub async fn engine_preload_next(
    core: &std::sync::Arc<AppCore>,
    item: Option<PreloadTrack>,
    revision: u64,
    seq: u64,
    queue_index: Option<usize>,
) -> Result<(), String> {
    let eng = core.engine.clone();
    let info = match item {
        Some(q) => {
            let kind = q.kind.as_deref().unwrap_or("track");
            if kind == "track" {
                if let Some(tid) = q.id {
                    let conn = core.db.lock();
                    db::get_track(&conn, tid).map(|meta| {
                        let local_quality = if meta.bit_depth >= 16 && meta.sample_rate >= 44100 {
                            format!(
                                "{}kHz/{}bit",
                                meta.sample_rate / 1000,
                                meta.bit_depth.max(16)
                            )
                        } else if meta.bitrate > 0 {
                            format!("{}kbps", meta.bitrate / 1000)
                        } else {
                            String::new()
                        };
                        track_info_from_meta(meta, &local_quality)
                    })
                } else {
                    None
                }
            } else if let Some(oid) = q.online_id.as_deref().filter(|s| !s.is_empty()) {
                eng.find_cached_online_file(kind, oid).map(|cached_path| {
                    let nid = if kind == "netease" {
                        oid.parse::<i64>().ok()
                    } else {
                        None
                    };
                    let kgid = if kind == "kugou" {
                        Some(oid.to_string())
                    } else {
                        None
                    };
                    let qid = if matches!(kind, "qq" | "bilibili" | "navidrome") {
                        Some(oid.to_string())
                    } else {
                        None
                    };
                    crate::engine::TrackInfo {
                        preload_index: None,
                        id: None,
                        kind: kind.to_string(),
                        path: cached_path.to_string_lossy().into_owned(),
                        title: q.title.unwrap_or_default(),
                        artist: q.artist.unwrap_or_default(),
                        album: q.album.unwrap_or_default(),
                        cover: q.cover.unwrap_or_default(),
                        duration_ms: q.duration_ms.unwrap_or(0),
                        nid,
                        qid,
                        kgid,
                        quality: None,
                    }
                })
            } else {
                None
            }
        }
        None => None,
    };
    eng.set_preload(revision, seq, info.map(|mut track| {
        track.preload_index = queue_index;
        track
    }));
    Ok(())
}
pub async fn play_track(core: &std::sync::Arc<AppCore>, id: i64, request_id: u64) -> Result<(), String> {
    let eng = core.engine.clone();
    eng.begin_request(request_id)?;
    let meta = {
        let conn = core.db.lock();
        db::get_track(&conn, id).ok_or_else(|| {
            let _ = eng.finish_request(request_id);
            "曲目不存在"
        })?
    };
    let local_quality = if meta.bit_depth >= 16 && meta.sample_rate >= 44100 {
        format!(
            "{}kHz/{}bit",
            meta.sample_rate / 1000,
            meta.bit_depth.max(16)
        )
    } else if meta.bitrate > 0 {
        format!("{}kbps", meta.bitrate / 1000)
    } else {
        String::new()
    };
    let info = track_info_from_meta(meta, &local_quality);
    let r = crate::api::blocking(move || eng.play_requested(request_id, info)).await;
    // 开播成功才计入播放次数/最近播放：文件损坏等播放失败不计
    if r.is_ok() {
        let conn = core.db.lock();
        db::record_play(&conn, id);
    }
    r
}
/// WASAPI 独占模式开关（切换后下一首生效）
pub async fn set_wasapi_exclusive(core: &std::sync::Arc<AppCore>, enabled: bool) -> Result<(), String> {
    let eng = core.engine.clone();
    eng.set_exclusive_enabled(enabled);
    // 关闭独占时立即停止会话、把设备还给系统混音器，并从当前进度切回共享续播
    if !enabled {
        let _ = crate::api::blocking(move || {
            if let Err(e) = eng.stop_exclusive_resume_shared() {
                eprintln!("[engine] 关闭独占切回共享失败: {e}");
            }
            Ok(())
        })
        .await;
    }
    let conn = core.db.lock();
    db::set_setting(
        &conn,
        "wasapi_exclusive",
        if enabled { "true" } else { "false" },
    );
    Ok(())
}
pub async fn play_pause(core: &std::sync::Arc<AppCore>) -> Result<(), String> {
    let eng = core.engine.clone();
    crate::api::blocking(move || {
        eng.toggle();
        Ok(())
    })
    .await
}

/// 当前播放状态快照（含进度）。WebView 挂起恢复窗口期的事件推送可能丢失，
/// 前端恢复后主动拉取本命令做权威同步，不依赖任何固定延迟的补发。
pub async fn get_play_state(
    core: &std::sync::Arc<AppCore>,
) -> Result<Option<crate::engine::PlayStateSnapshot>, String> {
    Ok(core.engine.clone().snapshot())
}
pub async fn pause(core: &std::sync::Arc<AppCore>) -> Result<(), String> {
    core.engine.clone().pause();
    Ok(())
}
pub async fn resume(core: &std::sync::Arc<AppCore>) -> Result<(), String> {
    let eng = core.engine.clone();
    crate::api::blocking(move || {
        eng.resume();
        Ok(())
    })
    .await
}
pub async fn stop(core: &std::sync::Arc<AppCore>) -> Result<(), String> {
    let eng = core.engine.clone();
    crate::api::blocking(move || {
        eng.stop();
        Ok(())
    })
    .await
}

/// 连续拖动进度条时仅执行最后一次 seek，丢弃已过期的解码跳过请求，防止堆积卡顿
pub async fn seek(core: &std::sync::Arc<AppCore>, ms: u64) -> Result<(), String> {
    let eng = core.engine.clone();
    let ticket = eng.reserve_seek();
    crate::api::blocking(move || eng.seek(ms, ticket)).await
}

/// 实时调节引擎输出音量（纯原子写 + sink 增益更新，不锁 SQLite，供拖动滑块/长按快捷键高频节流调用）
pub fn set_volume_live(core: &std::sync::Arc<AppCore>, v: f32) {
    core.engine.clone().set_volume(v);
}
pub async fn set_volume(core: &std::sync::Arc<AppCore>, v: f32) -> Result<(), String> {
    core.engine.clone().set_volume(v);
    let conn = core.db.lock();
    db::set_setting(&conn, "volume", &format!("{}", v));
    Ok(())
}
pub async fn set_speed(core: &std::sync::Arc<AppCore>, v: f32) -> Result<(), String> {
    let eng = core.engine.clone();
    crate::api::blocking(move || {
        eng.set_speed(v);
        Ok(())
    })
    .await?;
    let conn = core.db.lock();
    db::set_setting(&conn, "speed", &format!("{}", v));
    Ok(())
}
pub async fn set_eq(
    core: &std::sync::Arc<AppCore>,
    gains: Vec<f32>,
    enabled: bool,
    preamp: Option<f32>,
    anti_clip: Option<bool>,
) -> Result<(), String> {
    if gains.len() != 10 {
        return Err("均衡器需要 10 个频段的增益"
        .into());
    }
    let mut arr = [0f32; 10];
    arr.copy_from_slice(&gains);
    let eng = core.engine.clone();
    eng.eq.set(arr, enabled);
    if let Some(p) = preamp {
        eng.eq.set_preamp(p);
    }
    if let Some(ac) = anti_clip {
        eng.eq.set_anti_clip(ac);
    }
    let conn = core.db.lock();
    db::set_setting(&conn, "eq_gains", &serde_json::to_string(&gains).unwrap());
    db::set_setting(&conn, "eq_enabled", &enabled.to_string());
    if let Some(p) = preamp {
        db::set_setting(&conn, "eq_preamp", &format!("{}", p.clamp(-12.0, 12.0)));
    }
    if let Some(ac) = anti_clip {
        db::set_setting(&conn, "eq_anti_clip", if ac { "true" } else { "false" });
    }
    Ok(())
}

/// 音频 DSP 高级开关：响度均衡（B 站实时分析 / ReplayGain）与倍速保持原调（WSOLA）
pub async fn set_audio_dsp(
    core: &std::sync::Arc<AppCore>,
    replay_gain: Option<bool>,
    pitch_preserve: Option<bool>,
) -> Result<(), String> {
    let eng = core.engine.clone();
    if let Some(rg) = replay_gain {
        eng.eq.set_replay_gain_enabled(rg);
    }
    if let Some(pp) = pitch_preserve {
        eng.set_pitch_preserve(pp);
    }
    let conn = core.db.lock();
    if let Some(rg) = replay_gain {
        db::set_setting(&conn, "replay_gain", if rg { "true" } else { "false" });
    }
    if let Some(pp) = pitch_preserve {
        db::set_setting(&conn, "pitch_preserve", if pp { "true" } else { "false" });
    }
    Ok(())
}

/// 皮肤音频律动开关：前端在律动层挂载/卸载与窗口可见性变化时调用，
/// 关闭时分析线程空转（每 tick 一次原子读），不空发事件
pub fn fx_set_enabled(core: &std::sync::Arc<AppCore>, enabled: bool) {
    core.engine.clone().fx.set_enabled(enabled);
    #[cfg(debug_assertions)]
    eprintln!(
        "[fx] spectrum {}",
        if enabled { "enabled" } else { "disabled" }
    );
}

/// 同步睡眠定时截止时间戳（UTC 毫秒，0 = 取消）：
/// 交由后端 monitor 线程直接触发停播，确保主窗口隐藏挂起期间睡眠定时依然准时生效
pub fn sleep_timer_set(core: &std::sync::Arc<AppCore>, deadline_ms: u64) {
    core
        .sleep_deadline_ms
        .store(deadline_ms, std::sync::atomic::Ordering::SeqCst);
}
