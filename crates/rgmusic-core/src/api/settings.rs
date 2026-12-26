//! 设置：播放音质 / 关闭行为 / 自动更新 / 缓存管理

use serde_json::json;

use crate::db;
use crate::models::SettingsPayload;
use crate::AppCore;
pub async fn set_play_quality(
    core: &std::sync::Arc<AppCore>,
    kind: String,
    quality: String,
) -> Result<(), String> {
    let key = match kind.as_str() {

        "qq" => {
            // QQ 音乐官方 App 完整档位：
            // standard(128k) / high(HQ 320k) / lossless(SQ 无损) / hires(Hi-Res 24bit)
            // atmos_2(臻品音质 2.0 SVIP) / atmos(臻品全景声 SVIP) / master(臻品母带 24bit/192kHz SVIP)
            if !matches!(
                quality.as_str(),
                "standard" | "high" | "lossless" | "hires" | "atmos_2" | "atmos" | "master"
            ) {
                return Err("无效的音质选项".into());
            }
            "quality_qq".to_string()
        }
        "netease" => {
            // 网易云官方 App 完整档位（weapi level）：
            // standard(128k) / higher(192k) / high(极高 320k) / lossless(无损) / hires(Hi-Res)
            // jyeffect(高清环绕声 VIP) / sky(沉浸环绕声 SVIP) / jymaster(超清母带 SVIP)
            if !matches!(
                quality.as_str(),
                "standard"
                    | "higher"
                    | "high"
                    | "lossless"
                    | "hires"
                    | "jyeffect"
                    | "sky"
                    | "jymaster"
            ) {
                return Err("无效的音质选项".into());
            }
            "quality_netease".to_string()
        }
        "kugou" => {
            // 酷狗音乐官方 App 完整档位：
            // standard(128k) / high(HQ 320k) / lossless(SQ 无损) / hires(Hi-Res)
            // viper_clear(蝰蛇超清 SVIP) / viper_atmos(蝰蛇全景声 SVIP) / viper_tape(蝰蛇母带 SVIP)
            if !matches!(
                quality.as_str(),
                "standard"
                    | "high"
                    | "lossless"
                    | "hires"
                    | "viper_clear"
                    | "viper_atmos"
                    | "viper_tape"
                    | "master"
            ) {
                return Err("无效的音质选项".into());
            }
            "quality_kugou".to_string()
        }
        _ => return Err("无效的音源".into()),
    };
    let conn = core.db.lock();
    db::set_setting(&conn, &key, &quality);
    Ok(())
}

/// 关闭主窗口行为：tray = 最小化到托盘（默认）；exit = 直接退出应用
pub async fn set_close_action(core: &std::sync::Arc<AppCore>, action: String) -> Result<(), String> {
    if !matches!(action.as_str(), "tray" | "exit") {
        return Err("无效的关闭行为".into());
    }
    core
        .close_to_tray
        .store(action != "exit", std::sync::atomic::Ordering::Relaxed);
    let conn = core.db.lock();
    db::set_setting(&conn, "close_action", &action);
    Ok(())
}
pub async fn get_settings(core: &std::sync::Arc<AppCore>) -> Result<SettingsPayload, String> {
    let conn = core.db.lock();
    let volume: f32 = db::get_setting(&conn, "volume")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.8);
    let speed: f32 = db::get_setting(&conn, "speed")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1.0);
    let eq_gains: Vec<f32> = db::get_setting(&conn, "eq_gains")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| vec![0.0; 10]);
    let eq_enabled = db::get_setting(&conn, "eq_enabled")
        .map(|s| s == "true")
        .unwrap_or(false);
    let eq_preamp: f32 = db::get_setting(&conn, "eq_preamp")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    let eq_anti_clip = db::get_setting(&conn, "eq_anti_clip")
        .map(|s| s != "false")
        .unwrap_or(true);
    let replay_gain = db::get_setting(&conn, "replay_gain")
        .map(|s| s == "true")
        .unwrap_or(false);
    let pitch_preserve = db::get_setting(&conn, "pitch_preserve")
        .map(|s| s != "false")
        .unwrap_or(true);
    let quality = db::get_setting(&conn, "quality").unwrap_or_else(|| "high".to_string());
    // 三源分别的音质（issue 跟进：各源权益/档位不同，分开设置）；
    // 未单独设置过时回落到旧的单一 quality，老用户设置无缝迁移
    let quality_netease = crate::api::source_quality(&conn, "netease");
    let quality_qq = crate::api::source_quality(&conn, "qq");
    let quality_kugou = crate::api::source_quality(&conn, "kugou");
    let cache_limit: u64 = db::get_setting(&conn, "cache_limit")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2 * 1024 * 1024 * 1024);
    let close_action = db::get_setting(&conn, "close_action").unwrap_or_else(|| "tray".to_string());
    let auto_update = db::get_setting(&conn, "auto_update")
        .map(|s| s != "false")
        .unwrap_or(true);
    let wasapi_exclusive = db::get_setting(&conn, "wasapi_exclusive")
        .map(|s| s == "true")
        .unwrap_or(false);
    // 多语言已废弃，统一中文；保留字段以兼容既有配置模型
    let language = "zh".to_string();
    Ok(SettingsPayload {
        volume,
        speed,
        eq_gains,
        eq_enabled,
        eq_preamp,
        eq_anti_clip,
        replay_gain,
        pitch_preserve,
        quality,
        quality_netease,
        quality_qq,
        quality_kugou,
        cache_limit,
        close_action,
        auto_update,
        wasapi_exclusive,
        language,
    })
}

/// 设置是否在启动时自动检查更新
pub async fn set_auto_update(core: &std::sync::Arc<AppCore>, enabled: bool) -> Result<(), String> {
    let conn = core.db.lock();
    db::set_setting(&conn, "auto_update", if enabled { "true" } else { "false" });
    Ok(())
}
/// 解析当前生效的缓存根目录：用户设置了 `cache_dir` 且非空则用之，否则回落默认 `app_data`
// 新目录可能尚不存在。沿最近的现有父目录解析符号链接和 Windows 长路径前缀。
fn comparable_path(path: &std::path::Path) -> std::path::PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    for ancestor in absolute.ancestors() {
        if let Ok(mut base) = ancestor.canonicalize() {
            for part in absolute
                .strip_prefix(ancestor)
                .unwrap_or(std::path::Path::new(""))
                .components()
            {
                match part {
                    std::path::Component::ParentDir => {
                        base.pop();
                    }
                    std::path::Component::Normal(name) => base.push(name),
                    _ => {}
                }
            }
            return base;
        }
    }
    absolute
}

/// 路径等值比较（Windows 不区分大小写且统一反斜杠；macOS/Linux 优先 canonicalize）
fn same_dir(a: &std::path::Path, b: &std::path::Path) -> bool {
    let ca = comparable_path(a);
    let cb = comparable_path(b);
    #[cfg(windows)]
    {
        ca.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .eq_ignore_ascii_case(cb.to_string_lossy().trim_end_matches(['\\', '/']))
    }
    #[cfg(not(windows))]
    {
        ca == cb
    }
}

/// 判断 child 是否位于 parent 内部（防止将缓存目录迁入旧缓存子目录造成递归嵌套）
fn is_subpath(child: &std::path::Path, parent: &std::path::Path) -> bool {
    let cc = comparable_path(child);
    let cp = comparable_path(parent);
    #[cfg(windows)]
    {
        let sc = cc.to_string_lossy().to_lowercase();
        let sp = cp.to_string_lossy().to_lowercase();
        let sp_norm = sp.trim_end_matches(['\\', '/']);
        sc == sp_norm || sc.starts_with(&format!("{sp_norm}\\"))
    }
    #[cfg(not(windows))]
    {
        cc.starts_with(&cp)
    }
}

/// 跨盘符/跨文件系统安全迁移单个文件：
/// 1. 优先 std::fs::rename（同盘符零拷贝原子移动）；
/// 2. 跨盘符回退 copy → 临时文件 → rename 原子落盘，再尽力删除源文件；
/// 3. Windows 下若源文件正被音频引擎占用无法删除，已安全拷贝到新目录，返回 `Ok(false)` 表示源文件留待后续清理。
fn move_file_safe(src: &std::path::Path, dst: &std::path::Path) -> Result<bool, String> {
    if dst.exists() {
        // 目标已有同名缓存文件：以目标为准，尽力移除旧文件
        let _ = std::fs::remove_file(src);
        return Ok(true);
    }
    if std::fs::rename(src, dst).is_ok() {
        return Ok(true);
    }
    let tmp = dst.with_extension("rm_migrating");
    std::fs::copy(src, &tmp).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(&tmp, dst) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    // 尽量保留原有修改时间（LRU 清理依据）
    if let Ok(meta) = std::fs::metadata(src) {
        if let Ok(mtime) = meta.modified() {
            let _ = filetime::set_file_mtime(dst, filetime::FileTime::from_system_time(mtime));
        }
    }
    let removed = std::fs::remove_file(src).is_ok();
    Ok(removed)
}

/// 迁移缓存子目录（downloads / cover-cache）内的全部完整缓存文件，跳过正在写入的 .part 临时文件
fn migrate_cache_subdir(
    old_dir: &std::path::Path,
    new_dir: &std::path::Path,
) -> Result<(u32, u32), String> {
    std::fs::create_dir_all(new_dir).map_err(|e| {
        format!("无法创建目标缓存目录: {e}")
    })?;
    if !old_dir.exists() || same_dir(old_dir, new_dir) {
        return Ok((0, 0));
    }
    let mut moved = 0u32;
    let mut skipped = 0u32;
    let rd = match std::fs::read_dir(old_dir) {
        Ok(r) => r,
        Err(_) => return Ok((0, 0)),
    };
    for entry in rd.flatten() {
        let src = entry.path();
        if !src.is_file() {
            continue;
        }
        let ext = src.extension().and_then(|x| x.to_str()).unwrap_or("");
        if ext == "part" || ext == "rm_migrating" {
            skipped += 1;
            continue;
        }
        let dst = new_dir.join(entry.file_name());
        match move_file_safe(&src, &dst) {
            Ok(true) => moved += 1,
            Ok(false) => {
                // 已安全复制到新目录，仅旧文件被系统占用未删掉
                moved += 1;
                skipped += 1;
            }
            Err(_) => skipped += 1,
        }
    }
    Ok((moved, skipped))
}
pub async fn get_cache_dir(core: &std::sync::Arc<AppCore>) -> Result<serde_json::Value, String> {
    let default_dir = core.app_data.clone();
    let custom = {
        let conn = core.db.lock();
        db::get_setting(&conn, "cache_dir").filter(|s| !s.trim().is_empty())
    };
    let is_custom = custom.is_some();
    let current = custom
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| default_dir.clone());
    Ok(json!({
        "dir": current.to_string_lossy(),
        "defaultDir": default_dir.to_string_lossy(),
        "isCustom": is_custom,
    }))
}

/// 修改缓存目录并自动迁移旧缓存内容（downloads + cover-cache）；
/// `dir` 为 None 或空串时恢复默认应用数据目录。
pub async fn set_cache_dir(
    core: &std::sync::Arc<AppCore>,
    dir: Option<String>,
) -> Result<serde_json::Value, String> {
    let default_root = core.app_data.clone();
    let old_root = core.cache_root();
    let trimmed = dir.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let (new_root, is_custom) = match trimmed {
        Some(ref s) => {
            let p = std::path::PathBuf::from(s);
            if same_dir(&p, &default_root) {
                (default_root.clone(), false)
            } else {
                (p, true)
            }
        }
        None => (default_root.clone(), false),
    };

    if same_dir(&old_root, &new_root) {
        return Ok(json!({
            "dir": new_root.to_string_lossy(),
            "defaultDir": default_root.to_string_lossy(),
            "isCustom": is_custom,
            "moved": 0,
            "skipped": 0,
        }));
    }

    // 禁止迁移进旧的 downloads / cover-cache 内部（防递归嵌套）
    let old_dl = old_root.join("downloads");
    let old_cv = old_root.join("cover-cache");
    if is_subpath(&new_root, &old_dl) || is_subpath(&new_root, &old_cv) {
        return Err("不能将缓存目录设置到当前缓存子目录内部"
        .into());
    }

    let new_root_task = new_root.clone();
    let (moved, skipped) = crate::api::blocking(move || -> Result<(u32, u32), String> {
        // 1. 创建目标目录并探测写权限（Windows/macOS/Linux 统一防只读/系统保护目录）
        std::fs::create_dir_all(&new_root_task).map_err(|e| {
            format!("无法创建目标目录: {e}")
        })?;
        if is_subpath(&new_root_task, &old_dl) || is_subpath(&new_root_task, &old_cv) {
            return Err("不能嵌套缓存目录".into());
        }
        static PROBE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let probe_seq = PROBE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let probe = new_root_task.join(format!(
            ".rgmusic_write_probe.{}.{probe_seq}",
            std::process::id()
        ));
        std::fs::File::create_new(&probe).map_err(|e| {
            format!("目标目录不可写，请检查权限: {e}")
        })?;
        let _ = std::fs::remove_file(&probe);

        // 2. 安全迁移音频缓存（downloads）与封面缓存（cover-cache）
        let (m1, s1) = migrate_cache_subdir(&old_dl, &new_root_task.join("downloads"))?;
        let (m2, s2) = migrate_cache_subdir(&old_cv, &new_root_task.join("cover-cache"))?;

        // 3. 若旧的自定义子目录已空则顺手清理空文件夹（保留默认 app_data 根目录结构）
        let _ = std::fs::remove_dir(&old_dl);
        let _ = std::fs::remove_dir(&old_cv);

        Ok((m1 + m2, s1 + s2))
    })
    .await?;

    // 4. GPUI 直接读取文件系统路径，无需 asset:// 协议放行

    // 5. 热切换引擎下载缓存目录 + 持久化设置
    core.engine.clone().set_downloads_dir(new_root.join("downloads"));
    {
        let conn = core.db.lock();
        let val = if is_custom {
            new_root.to_string_lossy().into_owned()
        } else {
            String::new()
        };
        db::set_setting(&conn, "cache_dir", &val);
    }

    Ok(json!({
        "dir": new_root.to_string_lossy(),
        "defaultDir": default_root.to_string_lossy(),
        "isCustom": is_custom,
        "moved": moved,
        "skipped": skipped,
    }))
}
pub async fn clear_cache(core: &std::sync::Arc<AppCore>) -> Result<u32, String> {
    let eng = core.engine.clone();
    let cover_dir = core.cache_root().join("cover-cache");
    let smtc_dir = core.app_data.join("covers").join("smtc");
    let file_n = crate::api::blocking(move || {
        let mut n = eng.clear_cache();
        // 同步清理远程封面磁盘缓存（cover-cache）与 SMTC 封面缓存
        for dir in [&cover_dir, &smtc_dir] {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    if e.path().is_file() && std::fs::remove_file(e.path()).is_ok() {
                        n += 1;
                    }
                }
            }
        }
        Ok(n)
    })
    .await?;
    // 同步清理在线歌词与本地自动匹配缓存（保留用户手动匹配的 local_manual），
    // 让「清理全部缓存」真正能刷新过期/缺失翻译的歌词缓存
    let lyrics_n = {
        let conn = core.db.lock();
        db::clear_auto_lyrics_cache(&conn)
    };
    super::lyrics::clear_unmatched_local_cache();
    let bili_n = crate::bilibili::clear_lyric_cache();
    Ok(file_n.saturating_add(lyrics_n).saturating_add(bili_n))
}

/// 当前缓存占用（bytes）与文件数（含音频缓存与 cover-cache 远程封面缓存）
pub async fn cache_stats(core: &std::sync::Arc<AppCore>) -> Result<serde_json::Value, String> {
    let eng = core.engine.clone();
    let cover_dir = core.cache_root().join("cover-cache");
    crate::api::blocking(move || {
        let (mut bytes, mut files) = eng.cache_usage();
        if let Ok(rd) = std::fs::read_dir(&cover_dir) {
            for e in rd.flatten() {
                if let Ok(meta) = e.metadata() {
                    if meta.is_file() {
                        bytes += meta.len();
                        files += 1;
                    }
                }
            }
        }
        Ok(json!({ "bytes": bytes, "files": files }))
    })
    .await
}

/// 设置缓存上限（bytes，0 = 不限制）；超限立即 LRU 清理
pub async fn set_cache_limit(core: &std::sync::Arc<AppCore>, bytes: u64) -> Result<(), String> {
    {
        let conn = core.db.lock();
        db::set_setting(&conn, "cache_limit", &bytes.to_string());
    }
    let eng = core.engine.clone();
    crate::api::blocking(move || {
        eng.set_cache_limit(bytes);
        Ok(())
    })
    .await
}

/// 获取系统级全局快捷键当前配置与注册状态（含冲突键列表）
pub async fn global_hotkeys_get(
    core: &std::sync::Arc<AppCore>,
) -> Result<crate::host::GlobalHotkeysStatus, String> {
    let mut status = core.host.global_hotkeys_get();
    let conn = core.db.lock();
    status.enabled = db::get_setting(&conn, "global_hotkeys_enabled").as_deref() == Some("true");
    if let Some(raw) = db::get_setting(&conn, "global_hotkeys_map") {
        if let Ok(parsed) =
            serde_json::from_str::<std::collections::HashMap<String, String>>(&raw)
        {
            for action in crate::host::GLOBAL_ACTIONS {
                if let Some(v) = parsed.get(action) {
                    status.bindings.insert(action.to_string(), v.trim().to_string());
                }
            }
        }
    }
    Ok(status)
}

/// 更新并立即重注册系统级全局快捷键（持久化至 settings 表）
pub async fn global_hotkeys_set(
    core: &std::sync::Arc<AppCore>,
    config: crate::host::GlobalHotkeysConfig,
) -> Result<crate::host::GlobalHotkeysStatus, String> {
    {
        let conn = core.db.lock();
        db::set_setting(
            &conn,
            "global_hotkeys_enabled",
            if config.enabled { "true" } else { "false" },
        );
        if let Ok(raw) = serde_json::to_string(&config.bindings) {
            db::set_setting(&conn, "global_hotkeys_map", &raw);
        }
    }
    core.host.global_hotkeys_set(config)
}
#[cfg(test)]
mod cache_path_tests {
    use super::*;
    #[test]
    fn detects_missing_descendant_and_parent_components() {
        let root = std::env::current_dir().unwrap();
        assert!(is_subpath(&root.join("not-created/cache"), &root));
        assert!(same_dir(&root.join("not-created/.."), &root));
        assert!(!is_subpath(&root.join("cache-other"), &root.join("cache")));
    }
}
