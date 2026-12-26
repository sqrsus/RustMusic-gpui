//! Thin bridge between the UI-agnostic core and the GPUI shell.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use async_channel::{Receiver, Sender};
use parking_lot::Mutex;

use rgmusic_core::db;
use rgmusic_core::engine::{Engine, TrackInfo};
use rgmusic_core::eq::EqShared;
use rgmusic_core::events::{CoreEvent, EventBus};
use rgmusic_core::host::Host;
use rgmusic_core::models::TrackMeta;
use rgmusic_core::smtc::SmtcMsg;
use rgmusic_core::AppCore;

use rgmusic_platform::media::MediaMsg;

use crate::online::{OnlineCard, OnlineSource, OnlineTrack};

const TASK_WORKERS: usize = 8;

type BoxTask = Box<dyn FnOnce() + Send + 'static>;

fn task_pool() -> &'static Sender<BoxTask> {
    static POOL: std::sync::OnceLock<Sender<BoxTask>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let (tx, rx) = async_channel::unbounded::<BoxTask>();
        for worker in 0..TASK_WORKERS {
            let rx = rx.clone();
            let _ = std::thread::Builder::new()
                .name(format!("rgmusic-task-{worker}"))
                .spawn(move || {
                    while let Ok(task) = rx.recv_blocking() {
                        task();
                    }
                });
        }
        tx
    })
}

/// Run a short-lived background request on the shared pool instead of
/// spawning an OS thread per click/request.
fn spawn_task<F>(task: F)
where
    F: FnOnce() + Send + 'static,
{
    match task_pool().try_send(Box::new(task)) {
        Ok(()) => {}
        Err(async_channel::TrySendError::Full(original))
        | Err(async_channel::TrySendError::Closed(original)) => {
            let _ = std::thread::Builder::new()
                .name("rgmusic-task-fallback".into())
                .spawn(move || original());
        }
    }
}

#[derive(Debug, Clone)]
pub enum CoreSignal {
    LibraryReloaded,
    TagUpdated(TrackMeta),
    Lyrics {
        track_id: i64,
        payload: rgmusic_core::models::LyricsPayload,
    },
    LyricsError {
        track_id: i64,
        message: String,
    },
    UpdateChecked(Option<rgmusic_core::updater::UpdateInfo>),
    UpdateDownloaded(String),
    UpdateDownloadFailed(String),
    OnlineSearch {
        source: OnlineSource,
        tracks: Vec<OnlineTrack>,
        total: i64,
        error: Option<String>,
    },
    OnlineCards {
        title: String,
        cards: Vec<OnlineCard>,
    },
    OnlinePlayStarted(String),
    OnlineLiked {
        key: String,
        liked: bool,
    },
    OnlineQr {
        key: String,
        image: String,
    },
    OnlineQrStatus {
        status: String,
        nickname: String,
    },
    OnlineLyrics {
        key: String,
        payload: rgmusic_core::models::LyricsPayload,
    },
    OnlineDownloadStarted(String),
    DownloadList(Vec<OnlineTrack>),
    RecognizeDone {
        tracks: Vec<OnlineTrack>,
        title: String,
        artist: String,
    },
    SettingsLoaded(rgmusic_core::models::SettingsPayload),
    SettingsChanged,
    SourceStatus(String),
    CacheStats {
        bytes: u64,
        files: u64,
    },
    #[cfg_attr(not(windows), allow(dead_code))]
    SkinImagePrepared(String),
    Error(String),
}

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("RGMUSIC_APPDATA") {
        return PathBuf::from(dir);
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        return PathBuf::from(appdata).join("RGmusic");
    }
    if let Ok(home) = std::env::var("HOME") {
        return PathBuf::from(home).join(".local/share/rgmusic");
    }
    std::env::temp_dir().join("rgmusic")
}

pub struct CoreService {
    pub core: Arc<AppCore>,
    events: Mutex<Option<Receiver<Arc<CoreEvent>>>>,
    signal_tx: Sender<CoreSignal>,
    signal_rx: Receiver<CoreSignal>,
    request_id: AtomicU64,
    lyrics_seq: Arc<AtomicU64>,
    app_data: PathBuf,
}

fn cover_url(cover: &str) -> Option<String> {
    if cover.is_empty() {
        return None;
    }
    if cover.starts_with("http://") || cover.starts_with("https://") {
        return Some(cover.to_string());
    }
    let path = cover.replace('\\', "/");
    Some(format!("file:///{}", path.trim_start_matches('/')))
}

fn bridge_smtc(rx: std::sync::mpsc::Receiver<SmtcMsg>, media_tx: Sender<MediaMsg>) {
    while let Ok(msg) = rx.recv() {
        match msg {
            SmtcMsg::Update {
                info,
                playing,
                pos_ms,
            } => match info {
                Some(info) => {
                    let _ = media_tx.send_blocking(MediaMsg::Update {
                        title: info.title,
                        artist: info.artist,
                        album: info.album,
                        duration_ms: info.duration_ms,
                        playing,
                        pos_ms,
                        cover: cover_url(&info.cover),
                    });
                }
                None => {
                    let _ = media_tx.send_blocking(MediaMsg::Clear);
                }
            },
            SmtcMsg::Position { playing, pos_ms } => {
                let _ = media_tx.send_blocking(MediaMsg::Position { playing, pos_ms });
            }
            SmtcMsg::RefreshCover => {}
        }
    }
}

fn track_info(meta: TrackMeta) -> TrackInfo {
    let quality = if meta.bit_depth >= 16 && meta.sample_rate >= 44100 {
        format!(
            "{}kHz/{}bit",
            meta.sample_rate / 1000,
            meta.bit_depth.max(16)
        )
    } else if meta.bitrate > 0 {
        format!("{}kbps", meta.bitrate / 1000)
    } else if !meta.format.is_empty() {
        meta.format.to_uppercase()
    } else {
        String::new()
    };
    TrackInfo {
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
        quality: (!quality.is_empty()).then_some(quality),
    }
}

impl CoreService {
    pub fn init(media_tx: Sender<MediaMsg>) -> Result<Arc<Self>, String> {
        let app_data = data_dir();
        std::fs::create_dir_all(&app_data).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(app_data.join("covers")).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(app_data.join("downloads")).map_err(|e| e.to_string())?;

        let conn = db::init(&app_data.join("library.db"))?;
        let volume: f32 = db::get_setting(&conn, "volume")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.8);
        let speed: f32 = db::get_setting(&conn, "speed")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        let mut gains = [0f32; 10];
        if let Some(values) = db::get_setting(&conn, "eq_gains")
            .and_then(|s| serde_json::from_str::<Vec<f32>>(&s).ok())
        {
            for (slot, value) in gains.iter_mut().zip(values.into_iter().take(10)) {
                *slot = value;
            }
        }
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
        let cache_limit: u64 = db::get_setting(&conn, "cache_limit")
            .and_then(|v| v.parse().ok())
            .unwrap_or(2 * 1024 * 1024 * 1024);
        let output_device = db::get_setting(&conn, "output_device").filter(|s| !s.is_empty());
        // Migrate legacy plaintext credentials into the OS keyring before any
        // platform login state is read. No-op when the settings table has none.
        rgmusic_core::credentials::migrate_legacy(&conn);

        let events = EventBus::new();
        let (smtc_tx, smtc_rx) = std::sync::mpsc::channel::<SmtcMsg>();
        std::thread::Builder::new()
            .name("smtc-bridge".into())
            .spawn(move || bridge_smtc(smtc_rx, media_tx))
            .map_err(|e| e.to_string())?;

        let eq = Arc::new(EqShared::new(gains, eq_enabled));
        eq.set_preamp(eq_preamp);
        eq.set_anti_clip(eq_anti_clip);
        eq.set_replay_gain_enabled(replay_gain);

        let engine = Engine::new(
            events.clone(),
            &app_data,
            volume,
            speed,
            eq,
            cache_limit,
            smtc_tx,
            output_device,
        )?;
        engine.set_pitch_preserve(pitch_preserve);
        let engine = Arc::new(engine);
        let host: Arc<dyn Host> = Arc::new(rgmusic_platform::DesktopHost::new());
        let core = AppCore::new(
            conn,
            engine,
            app_data.clone(),
            events.clone(),
            host,
        );
        let event_rx = events.subscribe();
        let (signal_tx, signal_rx) = async_channel::unbounded();
        Ok(Arc::new(Self {
            core,
            events: Mutex::new(Some(event_rx)),
            signal_tx,
            signal_rx,
            request_id: AtomicU64::new(1),
            lyrics_seq: Arc::new(AtomicU64::new(0)),
            app_data,
        }))
    }

    pub fn app_data(&self) -> &PathBuf {
        &self.app_data
    }

    pub fn signals(&self) -> Receiver<CoreSignal> {
        self.signal_rx.clone()
    }

    pub fn drain_events(&self) -> Vec<Arc<CoreEvent>> {
        let guard = self.events.lock();
        let mut result = Vec::new();
        if let Some(rx) = guard.as_ref() {
            while let Ok(event) = rx.try_recv() {
                result.push(event);
            }
        }
        result
    }

    pub fn list_tracks(&self) -> Vec<TrackMeta> {
        let conn = self.core.db.lock();
        db::list_tracks(&conn)
    }

    /// `(id, name, entry_count, local_track_ids)` for the sidebar.
    pub fn list_playlists(&self) -> Vec<(i64, String, usize, Vec<i64>)> {
        let conn = self.core.db.lock();
        db::list_playlists(&conn)
            .into_iter()
            .map(|p| {
                let entries = db::get_playlist_entries_meta(&conn, p.id);
                let ids: Vec<i64> = entries
                    .iter()
                    .filter(|e| e.kind == "local")
                    .filter_map(|e| e.track_id)
                    .collect();
                (p.id, p.name, p.entry_count.max(ids.len()), ids)
            })
            .collect()
    }

    pub fn add_folder(&self, path: &str) -> Result<bool, String> {
        let p = PathBuf::from(path);
        if !p.is_dir() {
            return Err("不是有效的文件夹".into());
        }
        let norm = rgmusic_core::library::norm_path(&p);
        let added = {
            let conn = self.core.db.lock();
            db::add_folder(&conn, &norm).map(|(_, added)| added)?
        };
        if added {
            rgmusic_core::library::spawn_scan(&self.core);
        }
        Ok(added)
    }

    pub fn rescan(&self) {
        rgmusic_core::library::spawn_scan(&self.core);
    }

    pub fn scan_state(&self) -> Option<(usize, usize, bool)> {
        let value = self.core.scan_last.lock().clone();
        let done = value.get("done")?.as_u64()? as usize;
        let total = value.get("total")?.as_u64()? as usize;
        let active = value.get("active")?.as_bool()?;
        Some((done, total, active))
    }

    pub fn next_request(&self) -> u64 {
        self.request_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn play_track(&self, id: i64) -> Result<(), String> {
        let req = self.next_request();
        self.core.engine.begin_request(req)?;
        let meta = {
            let conn = self.core.db.lock();
            match db::get_track(&conn, id) {
                Some(meta) => meta,
                None => {
                    let _ = self.core.engine.finish_request(req);
                    return Err("曲目不存在".into());
                }
            }
        };
        let result = self
            .core
            .engine
            .play_requested(req, track_info(meta))
            .map_err(|e| {
                let _ = self.core.engine.finish_request(req);
                e
            });
        if result.is_ok() {
            let conn = self.core.db.lock();
            db::record_play(&conn, id);
            self.core.bump_recent_rev();
        }
        result
    }

    pub fn pause(&self) {
        self.core.engine.pause();
    }
    pub fn resume(&self) {
        self.core.engine.resume();
    }
    pub fn stop(&self) {
        self.core.engine.stop();
    }
    pub fn is_active(&self) -> bool {
        self.core.engine.is_active()
    }
    pub fn snapshot(&self) -> Option<rgmusic_core::engine::PlayStateSnapshot> {
        self.core.engine.snapshot()
    }
    /// Latest FFT band snapshot for frame-based polling (no event fan-out).
    pub fn latest_spectrum(&self) -> Option<Vec<f32>> {
        let value = self.core.events.latest("fx://spectrum")?;
        let bands = value.get("bands")?.as_array()?;
        Some(
            bands
                .iter()
                .filter_map(|v| v.as_f64())
                .map(|v| v as f32)
                .collect(),
        )
    }
    pub fn set_fx_enabled(&self, enabled: bool) {
        self.core.engine.fx.set_enabled(enabled);
    }
    pub fn seek(&self, ms: u64) -> Result<(), String> {
        let ticket = self.core.engine.reserve_seek();
        self.core.engine.seek(ms, ticket)
    }
    pub fn online_search(&self, source: OnlineSource, keyword: String, offset: i64) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let page = (offset / 30) + 1;
            let result: Result<(Vec<OnlineTrack>, i64), String> = pollster::block_on(async {
                match source {
                    OnlineSource::Netease => {
                        let result = rgmusic_core::api::netease_search(
                            &core,
                            keyword.clone(),
                            Some(offset),
                        )
                        .await?;
                        let total = result.total;
                        let value = serde_json::to_value(result.songs)
                            .map_err(|e| e.to_string())?;
                        Ok((crate::online::parse_songs(source, &value), total))
                    }
                    OnlineSource::Qq => {
                        let value = rgmusic_core::api::qq_search(keyword.clone(), Some(page)).await?;
                        Ok((crate::online::parse_songs(source, &value), 0))
                    }
                    OnlineSource::Kugou => {
                        let value = rgmusic_core::api::kugou_search(keyword.clone(), Some(page)).await?;
                        Ok((crate::online::parse_songs(source, &value), 0))
                    }
                    OnlineSource::Bilibili => {
                        let value = rgmusic_core::api::bilibili_search(
                            keyword.clone(),
                            None,
                            Some(page),
                        )
                        .await?;
                        let total = value.get("total").and_then(|v| v.as_i64()).unwrap_or(0);
                        Ok((crate::online::parse_songs(source, &value), total))
                    }
                    OnlineSource::Navidrome => {
                        let songs = rgmusic_core::api::navidrome_search(
                            &core,
                            String::new(),
                            String::new(),
                            keyword.clone(),
                        )
                        .await?;
                        let value = serde_json::to_value(songs).map_err(|e| e.to_string())?;
                        Ok((crate::online::parse_songs(source, &value), 0))
                    }
                }
            });
            match result {
                Ok((tracks, total)) => {
                    let _ = tx.send_blocking(CoreSignal::OnlineSearch {
                        source,
                        tracks,
                        total,
                        error: None,
                    });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::OnlineSearch {
                        source,
                        tracks: Vec::new(),
                        total: 0,
                        error: Some(error),
                    });
                }
            }
        });
    }

    pub fn online_toplists(&self, source: OnlineSource) {
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let value: Result<serde_json::Value, String> = pollster::block_on(async {
                match source {
                    OnlineSource::Netease => rgmusic_core::api::netease_toplists().await,
                    OnlineSource::Qq => rgmusic_core::api::qq_toplists().await,
                    OnlineSource::Kugou => rgmusic_core::api::kugou_toplists().await,
                    _ => Err("该音源暂不支持榜单".to_string()),
                }
            });
            match value {
                Ok(value) => {
                    let cards = crate::online::parse_cards(&value, &["id", "dissid"]);
                    let _ = tx.send_blocking(CoreSignal::OnlineCards {
                        title: format!("{} · 榜单", source.label()),
                        cards,
                    });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_playlist(&self, source: OnlineSource, id: String, page: i64) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let result: Result<serde_json::Value, String> = pollster::block_on(async {
                let parsed = id.parse::<i64>().unwrap_or(0);
                match source {
                    OnlineSource::Netease => {
                        rgmusic_core::api::netease_toplist_tracks(&core, parsed, Some(page)).await
                    }
                    OnlineSource::Qq => {
                        rgmusic_core::api::qq_toplist_tracks(parsed, Some(page)).await
                    }
                    OnlineSource::Kugou => {
                        rgmusic_core::api::kugou_toplist_tracks(&core, parsed, Some(page)).await
                    }
                    _ => Err("该音源暂不支持榜单曲目".to_string()),
                }
            });
            match result {
                Ok(value) => {
                    let tracks = crate::online::parse_songs(source, &value);
                    let total = value.get("total").and_then(|v| v.as_i64()).unwrap_or(0);
                    let _ = tx.send_blocking(CoreSignal::OnlineSearch {
                        source,
                        tracks,
                        total,
                        error: None,
                    });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_recommend(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let result = pollster::block_on(rgmusic_core::api::netease_daily_recommend(&core));
            match result {
                Ok(value) => {
                    let tracks = crate::online::parse_songs(OnlineSource::Netease, &value);
                    let _ = tx.send_blocking(CoreSignal::OnlineSearch {
                        source: OnlineSource::Netease,
                        tracks,
                        total: 0,
                        error: None,
                    });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_play(&self, track: OnlineTrack) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        let request_id = self.request_id.fetch_add(1, Ordering::SeqCst);
        let key = track.key();
        spawn_task(move || {
            let result = pollster::block_on(async {
                match track.source {
                    OnlineSource::Netease => {
                        rgmusic_core::api::netease_play(
                            &core,
                            request_id,
                            rgmusic_core::api::netease::NeteasePlayReq {
                                id: track.id.parse().unwrap_or(0),
                                title: track.title.clone(),
                                artist: track.artist.clone(),
                                album: track.album.clone(),
                                cover: track.cover.clone(),
                                duration_ms: track.duration_ms,
                            },
                        )
                        .await
                    }
                    OnlineSource::Qq => {
                        rgmusic_core::api::qq_play(
                            &core,
                            request_id,
                            rgmusic_core::api::qq::QqPlayReq {
                                songmid: track.id.clone(),
                                title: track.title.clone(),
                                artist: track.artist.clone(),
                                album: track.album.clone(),
                                album_mid: track.album_mid.clone(),
                                media_mid: track.media_mid.clone(),
                                duration_ms: track.duration_ms,
                                vip: track.vip,
                            },
                        )
                        .await
                    }
                    OnlineSource::Kugou => {
                        rgmusic_core::api::kugou_play(
                            &core,
                            request_id,
                            rgmusic_core::api::kugou::KgPlayReq {
                                hash: track.id.clone(),
                                title: track.title.clone(),
                                artist: track.artist.clone(),
                                album: track.album.clone(),
                                cover: track.cover.clone(),
                                duration_ms: track.duration_ms,
                                vip: track.vip,
                                album_audio_id: track.album_audio_id,
                                album_id: 0,
                                hq_hash: track.hq_hash.clone(),
                                sq_hash: track.sq_hash.clone(),
                                super_hash: track.super_hash.clone(),
                            },
                        )
                        .await
                    }
                    OnlineSource::Bilibili => {
                        rgmusic_core::api::bilibili_play(
                            &core,
                            request_id,
                            rgmusic_core::api::bilibili::BiliPlayReq {
                                rid: track.id.clone(),
                                title: track.title.clone(),
                                artist: track.artist.clone(),
                                album: track.album.clone(),
                                cover: track.cover.clone(),
                                duration_ms: track.duration_ms,
                            },
                        )
                        .await
                    }
                    OnlineSource::Navidrome => {
                        rgmusic_core::api::navidrome_play(
                            &core,
                            request_id,
                            String::new(),
                            String::new(),
                            rgmusic_core::api::navidrome::NdPlayReq {
                                id: track.id.clone(),
                                title: track.title.clone(),
                                artist: track.artist.clone(),
                                album: track.album.clone(),
                                cover: track.cover.clone(),
                                duration_ms: track.duration_ms,
                            },
                        )
                        .await
                    }
                }
            });
            match result {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::OnlinePlayStarted(key));
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_like(&self, track: OnlineTrack, liked: bool) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        let key = track.key();
        spawn_task(move || {
            let result = pollster::block_on(rgmusic_core::api::like_online(
                &core,
                track.source.key().to_string(),
                track.id.clone(),
                track.title.clone(),
                Some(track.artist.clone()),
                Some(track.album.clone()),
                Some(track.cover.clone()),
                Some(track.duration_ms as i64),
                Some(track.media_mid.clone()),
                Some(track.vip),
                Some(liked),
            ));
            match result {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::OnlineLiked { key, liked });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_download(&self, track: OnlineTrack) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        let key = track.key();
        spawn_task(move || {
            if matches!(track.source, OnlineSource::Bilibili | OnlineSource::Navidrome) {
                let _ = tx.send_blocking(CoreSignal::Error(
                    "该音源暂不支持下载".to_string(),
                ));
                return;
            }
            let req = rgmusic_core::api::download::OnlineSaveReq {
                kind: track.source.key().to_string(),
                id: track.id.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                cover_url: track.cover.clone(),
                duration_ms: track.duration_ms,
                media_mid: track.media_mid.clone(),
                album_audio_id: track.album_audio_id,
                hq_hash: track.hq_hash.clone(),
                sq_hash: track.sq_hash.clone(),
                super_hash: track.super_hash.clone(),
                sub_dir: None,
            };
            match pollster::block_on(rgmusic_core::api::download::download_online(&core, req)) {
                Ok(_) => {
                    let _ = tx.send_blocking(CoreSignal::OnlineDownloadStarted(key));
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn navidrome_connect(&self, server: String, username: String, password: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let req = rgmusic_core::api::navidrome::NdSaveReq {
                server,
                username,
                password,
            };
            match pollster::block_on(rgmusic_core::api::navidrome_save(&core, req)) {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::SourceStatus(
                        "Navidrome 连接成功".to_string(),
                    ));
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn bilibili_add(&self, input: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::bilibili_add(&core, input)) {
                Ok(count) => {
                    let _ = tx.send_blocking(CoreSignal::SourceStatus(format!(
                        "B 站链接已导入 {count} 首"
                    )));
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_qr_create(&self, source: OnlineSource) {
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let result: Result<(String, String), String> = pollster::block_on(async {
                match source {
                    OnlineSource::Netease => {
                        let value = rgmusic_core::api::netease_qr_create().await?;
                        Ok((
                            value.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                            value.get("qr").and_then(|v| v.as_str()).unwrap_or("").to_string(),
                        ))
                    }
                    _ => Err("当前仅支持网易云扫码登录".to_string()),
                }
            });
            match result {
                Ok((key, image)) => {
                    let _ = tx.send_blocking(CoreSignal::OnlineQr { key, image });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_qr_check(&self, source: OnlineSource, key: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let result = pollster::block_on(async {
                match source {
                    OnlineSource::Netease => {
                        rgmusic_core::api::netease_qr_check(&core, key).await
                    }
                    _ => Err("当前仅支持网易云扫码登录".to_string()),
                }
            });
            match result {
                Ok(value) => {
                    let status = value.get("status").and_then(|v| v.as_str()).unwrap_or("waiting");
                    let nickname = value
                        .get("nickname")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let _ = tx.send_blocking(CoreSignal::OnlineQrStatus {
                        status: status.to_string(),
                        nickname,
                    });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_lyrics(&self, track: OnlineTrack) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        let key = track.key();
        spawn_task(move || {
            let result = pollster::block_on(async {
                match track.source {
                    OnlineSource::Netease => {
                        rgmusic_core::api::netease_lyric(
                            &core,
                            track.id.parse().unwrap_or(0),
                        )
                        .await
                    }
                    OnlineSource::Qq => {
                        rgmusic_core::api::qq_lyric(&core, track.id.clone()).await
                    }
                    OnlineSource::Kugou => {
                        rgmusic_core::api::kugou_lyric(&core, track.id.clone()).await
                    }
                    OnlineSource::Bilibili => {
                        rgmusic_core::api::bilibili_lyric(track.id.clone()).await
                    }
                    OnlineSource::Navidrome => {
                        rgmusic_core::api::navidrome_lyric(
                            &core,
                            track.id.clone(),
                        )
                        .await
                    }
                }
            });
            match result {
                Ok(payload) => {
                    let _ = tx.send_blocking(CoreSignal::OnlineLyrics { key, payload });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn recognize_start(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::recognize::recognize_start(
                &core,
                Some("loopback".to_string()),
                None,
            )) {
                Ok(result) => {
                    let mut tracks = Vec::new();
                    if let Ok(value) = serde_json::to_value(&result.netease) {
                        tracks.extend(crate::online::parse_songs(OnlineSource::Netease, &value));
                    }
                    if let Ok(value) = serde_json::to_value(&result.qq) {
                        tracks.extend(crate::online::parse_songs(OnlineSource::Qq, &value));
                    }
                    if let Ok(value) = serde_json::to_value(&result.kugou) {
                        tracks.extend(crate::online::parse_songs(OnlineSource::Kugou, &value));
                    }
                    let _ = tx.send_blocking(CoreSignal::RecognizeDone {
                        tracks,
                        title: result.recognized.title,
                        artist: result.recognized.artist,
                    });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn online_download_list(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::download::downloaded_online_list(&core)) {
                Ok(entries) => {
                    let tracks = entries
                        .into_iter()
                        .filter_map(|entry| {
                            Some(OnlineTrack {
                                source: OnlineSource::from_key(&entry.kind),
                                id: entry.online_id?,
                                title: entry.title,
                                artist: entry.artist,
                                album: entry.album,
                                cover: entry.cover,
                                duration_ms: (entry.duration * 1000.0) as u64,
                                vip: entry.vip,
                                media_mid: entry.media_mid,
                                album_mid: String::new(),
                                album_audio_id: 0,
                                hq_hash: String::new(),
                                sq_hash: String::new(),
                                super_hash: String::new(),
                            })
                        })
                        .collect();
                    let _ = tx.send_blocking(CoreSignal::DownloadList(tracks));
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn load_settings(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::get_settings(&core)) {
                Ok(settings) => {
                    let _ = tx.send_blocking(CoreSignal::SettingsLoaded(settings));
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn set_quality(&self, source: OnlineSource, quality: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let result = pollster::block_on(rgmusic_core::api::set_play_quality(
                &core,
                source.key().to_string(),
                quality,
            ));
            match result {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::SettingsChanged);
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn set_close_action(&self, action: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::set_close_action(&core, action)) {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::SettingsChanged);
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn set_auto_update(&self, enabled: bool) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::set_auto_update(&core, enabled)) {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::SettingsChanged);
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn set_wasapi_exclusive(&self, enabled: bool) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::set_wasapi_exclusive(&core, enabled)) {
                Ok(()) => {
                    let _ = tx.send_blocking(CoreSignal::SettingsChanged);
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn cache_stats(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::cache_stats(&core)) {
                Ok(value) => {
                    let bytes = value.get("bytes").and_then(|v| v.as_u64()).unwrap_or(0);
                    let files = value.get("files").and_then(|v| v.as_u64()).unwrap_or(0);
                    let _ = tx.send_blocking(CoreSignal::CacheStats { bytes, files });
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn clear_cache(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::clear_cache(&core)) {
                Ok(_) => {
                    let _ = tx.send_blocking(CoreSignal::SettingsChanged);
                }
                Err(error) => {
                    let _ = tx.send_blocking(CoreSignal::Error(error));
                }
            }
        });
    }

    pub fn set_eq(&self, gains: [f32; 10], enabled: bool) {
        self.core.engine.eq.set(gains, enabled);
        let conn = self.core.db.lock();
        db::set_setting(&conn, "eq_gains", &serde_json::to_string(&gains).unwrap());
        db::set_setting(&conn, "eq_enabled", if enabled { "true" } else { "false" });
    }

    pub fn set_volume(&self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.core.engine.set_volume(v);
        let conn = self.core.db.lock();
        db::set_setting(&conn, "volume", &format!("{v}"));
    }
    pub fn set_volume_live(&self, v: f32) {
        self.core.engine.set_volume(v.clamp(0.0, 1.0));
    }
    pub fn set_speed(&self, v: f32) -> Result<(), String> {
        self.core.engine.set_speed(v);
        let conn = self.core.db.lock();
        db::set_setting(&conn, "speed", &format!("{v}"));
        Ok(())
    }
    pub fn like_track(&self, id: i64, liked: bool) {
        let conn = self.core.db.lock();
        db::like_track(&conn, id, liked);
    }

    pub fn like_tracks(&self, ids: &[i64], liked: bool) {
        if ids.is_empty() {
            return;
        }
        let conn = self.core.db.lock();
        for id in ids {
            db::like_track(&conn, *id, liked);
        }
    }

    pub fn delete_tracks_async(&self, ids: Vec<i64>) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::delete_tracks(&core, ids)) {
                Ok(_) => {
                    let _ = tx.send_blocking(CoreSignal::LibraryReloaded);
                }
                Err(message) => {
                    let _ = tx.send_blocking(CoreSignal::Error(message));
                }
            }
        });
    }

    pub fn check_update_async(&self) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::check_update(&core)) {
                Ok(info) => {
                    let _ = tx.send_blocking(CoreSignal::UpdateChecked(info));
                }
                Err(message) => {
                    let _ = tx.send_blocking(CoreSignal::Error(message));
                }
            }
        });
    }

    pub fn download_update_async(&self, info: rgmusic_core::updater::UpdateInfo) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            let Some(url) = info.asset_url.clone() else {
                let _ = tx.send_blocking(CoreSignal::UpdateDownloadFailed("更新包地址无效".into()));
                return;
            };
            let Some(name) = info.asset_name.clone() else {
                let _ = tx.send_blocking(CoreSignal::UpdateDownloadFailed("更新包名称无效".into()));
                return;
            };
            match pollster::block_on(rgmusic_core::api::download_update(
                &core,
                url,
                name,
                info.asset_size,
                info.asset_digest.clone(),
                info.asset_sig_url.clone(),
            )) {
                Ok(path) => {
                    let _ = tx.send_blocking(CoreSignal::UpdateDownloaded(path));
                }
                Err(message) => {
                    let _ = tx.send_blocking(CoreSignal::UpdateDownloadFailed(message));
                }
            }
        });
    }

    pub fn cancel_update_download(&self) {
        rgmusic_core::updater::cancel_download();
    }

    pub fn install_update_async(&self, path: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            if let Err(message) =
                pollster::block_on(rgmusic_core::api::install_update(&core, path))
            {
                let _ = tx.send_blocking(CoreSignal::Error(message));
            }
        });
    }

    pub fn load_lyrics_async(&self, track_id: i64) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        // Invalidate any older in-flight lyric fetch so stale responses are
        // dropped instead of overwriting the newly selected track's lyrics.
        let seq = self.lyrics_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let token = self.lyrics_seq.clone();
        spawn_task(move || {
            let result = pollster::block_on(rgmusic_core::api::get_lyrics(&core, track_id));
            if token.load(Ordering::SeqCst) != seq {
                return;
            }
            match result {
                Ok(payload) => {
                    let _ = tx.send_blocking(CoreSignal::Lyrics { track_id, payload });
                }
                Err(message) => {
                    let _ = tx.send_blocking(CoreSignal::LyricsError { track_id, message });
                }
            }
        });
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn prepare_skin_image_async(&self, path: String) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(move || {
            match pollster::block_on(rgmusic_core::api::skin::prepare_skin_image(
                &core, path,
            )) {
                Ok(dest) => {
                    let _ = tx.send_blocking(CoreSignal::SkinImagePrepared(dest));
                }
                Err(message) => {
                    let _ = tx.send_blocking(CoreSignal::Error(message));
                }
            }
        });
    }

    pub fn update_tags_async(&self, req: rgmusic_core::api::UpdateTrackTagsReq) {
        let core = self.core.clone();
        let tx = self.signal_tx.clone();
        spawn_task(
            move || match pollster::block_on(rgmusic_core::api::update_track_tags(&core, req)) {
                Ok(meta) => {
                    let _ = tx.send_blocking(CoreSignal::TagUpdated(meta));
                }
                Err(e) => {
                    let _ = tx.send_blocking(CoreSignal::Error(e));
                }
            },
        );
    }
}
