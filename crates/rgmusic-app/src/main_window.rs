//! P3 main window: local library, playback, scanning and the P2 shell.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use gpui::prelude::*;
use gpui::{
    anchored, canvas, deferred, div, img, linear_color_stop, linear_gradient, px, relative, rgba, svg, uniform_list, Anchor, AnyElement, App, Bounds,
    Context, Entity, FocusHandle, Focusable, Image, ImageFormat, ImageSource, ObjectFit, IntoElement, MouseButton, SharedString, point, size,
    Stateful, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions,
};

use rgmusic_platform::hotkeys::HotkeyAction;
use rgmusic_platform::media::{MediaAction, MediaMsg};
use rgmusic_platform::tray::{TrayAction, TrayService};

fn window_hwnd(window: &Window) -> isize {
    #[cfg(windows)]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(handle) = HasWindowHandle::window_handle(window) {
            if let RawWindowHandle::Win32(win) = handle.as_raw() {
                return win.hwnd.get() as isize;
            }
        }
    }
    #[cfg(not(windows))]
    let _ = window;
    0
}

use crate::actions::*;
use crate::assets;
use crate::core_service::{CoreService, CoreSignal};
use crate::desktop_lyrics::{self, DesktopLyricsShared, DesktopLyricsView};
use crate::demo::{demo_data, from_tracks, LibraryData, UiTrack};
use crate::online::{OnlineCard, OnlineSection, OnlineSource, OnlineTrack};
use crate::play_session::{self, PlaySession};
use crate::texture_cache::TextureCache;
use crate::theme::{AppearancePrefs, Skin, Theme, ThemeKind, ThemeStyle};
use crate::ui;
use crate::ui::text_input::TextInput;
use crate::window_state::{self, WindowGeometry};

use serde::{Deserialize, Serialize};

use rgmusic_core::events::CoreEvent;
use rgmusic_core::models::{LyricLine, LyricsPayload, SettingsPayload};
use rgmusic_core::updater::UpdateInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Nav {
    Library,
    NowPlaying,
    Online,
    Sources,
    Recognize,
    Downloads,
    Favorites,
    Recent,
    Settings,
    Playlist(i64),
}

/// Floating preview rendered while dragging a queue row.
struct QueueDragGhost {
    title: SharedString,
}

impl Render for QueueDragGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(300.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .bg(rgba(0x1e293bee))
            .border_1()
            .border_color(rgba(0x94a3b8aa))
            .text_size(px(12.0))
            .text_color(rgba(0xffffffff))
            .child(self.title.clone())
    }
}

/// Move queue entry `from` to `to`, keeping `queue_pos` locked to the same track.
fn reorder_queue(queue: &mut Vec<i64>, queue_pos: &mut usize, from: usize, to: usize) {
    if from == to || from >= queue.len() || to >= queue.len() {
        return;
    }
    let id = queue.remove(from);
    queue.insert(to, id);
    if *queue_pos == from {
        *queue_pos = to;
    } else if from < *queue_pos && to >= *queue_pos {
        *queue_pos -= 1;
    } else if from > *queue_pos && to <= *queue_pos {
        *queue_pos += 1;
    }
}

pub struct PlatformHandles {
    pub tray: Option<Arc<TrayService>>,
    pub hotkeys: Option<Arc<rgmusic_platform::hotkeys::HotkeyService>>,
    pub tray_rx: Receiver<TrayAction>,
    pub hotkey_rx: Receiver<HotkeyAction>,
    pub media_rx: Receiver<MediaAction>,
    pub media_tx: Sender<MediaMsg>,
    pub hwnd_tx: Sender<isize>,
    pub core: Option<Arc<CoreService>>,
}

pub struct MainWindow {
    theme: Theme,
    nav: Nav,
    sidebar_open: bool,
    data: LibraryData,
    core: Option<Arc<CoreService>>,
    tray_text: String,
    core_signals: Option<Receiver<CoreSignal>>,
    #[cfg_attr(not(windows), allow(dead_code))]
    folder_tx: Sender<PathBuf>,
    folder_rx: Receiver<PathBuf>,
    scan: Option<ScanState>,
    current: Option<usize>,
    up_next: Option<i64>,
    queue: Vec<i64>,
    queue_pos: usize,
    fail_streak: u32,
    pending_resume: Option<(i64, u64)>,
    playing: bool,
    progress_ms: u64,
    volume: f32,
    last_volume: f32,
    fade_target: f32,
    fade_remaining: u8,
    speed: f32,
    shuffle: bool,
    shuffle_order: Vec<usize>,
    repeat: bool,
    repeat_one: bool,
    query: String,
    sort: SortMode,
    sort_open: bool,
    import_modal: bool,
    tag_modal: Option<TagEditState>,
    delete_confirm: Option<Vec<i64>>,
    selection_mode: bool,
    selected: HashSet<i64>,
    queue_open: bool,
    context_menu: Option<i64>,
    toast: Option<(SharedString, Instant)>,
    search: Entity<TextInput>,
    focus_handle: FocusHandle,
    geometry: WindowGeometry,
    #[cfg_attr(not(windows), allow(dead_code))]
    hwnd: isize,
    _search_sub: gpui::Subscription,
    _online_search_sub: gpui::Subscription,
    _bounds_sub: gpui::Subscription,
    _tray: Option<Arc<TrayService>>,
    _hotkeys: Option<Arc<rgmusic_platform::hotkeys::HotkeyService>>,
    media_tx: Sender<MediaMsg>,
    media_tick: u32,
    progress_bounds: Rc<Cell<Bounds<gpui::Pixels>>>,
    volume_bounds: Rc<Cell<Bounds<gpui::Pixels>>>,
    dragging_progress: bool,
    dragging_volume: bool,
    spectrum: Vec<f32>,
    sleep_deadline: Option<Instant>,
    sleep_menu_open: bool,
    mini_mode: bool,
    normal_geometry: Option<WindowGeometry>,
    eq_enabled: bool,
    lyrics: Option<LyricsPayload>,
    lyrics_for: Option<i64>,
    lyrics_loading: bool,
    lyrics_error: Option<String>,
    desktop_lyrics: Arc<DesktopLyricsShared>,
    desktop_handle: Option<WindowHandle<DesktopLyricsView>>,
    desktop_opening: bool,
    last_desktop_toggle: Instant,
    taskbar_enabled: bool,
    taskbar_color: String,
    taskbar_display: String,
    last_taskbar_line: String,
    update_info: Option<UpdateInfo>,
    update_checking: bool,
    update_downloading: bool,
    update_progress: f32,
    update_downloaded: Option<String>,
    update_error: Option<String>,
    online_search: Entity<TextInput>,
    online_query: String,
    online_source: OnlineSource,
    online_section: OnlineSection,
    online_tracks: Vec<OnlineTrack>,
    online_total: i64,
    online_loading: bool,
    online_error: Option<String>,
    online_cards: Vec<OnlineCard>,
    online_cards_title: String,
    online_qr: Option<QrState>,
    online_qr_polled_at: Instant,
    online_bootstrapped: bool,
    nav_server: Entity<TextInput>,
    nav_user: Entity<TextInput>,
    nav_pass: Entity<TextInput>,
    nav_query: Entity<TextInput>,
    bili_input: Entity<TextInput>,
    source_status: String,
    downloads_loaded: bool,
    online_liked: HashSet<String>,
    online_downloads: Vec<OnlineTrack>,
    download_label: String,
    download_pct: f32,
    recognize_running: bool,
    recognize_phase: String,
    recognize_level: f32,
    recognize_title: Option<(String, String)>,
    online_current: Option<OnlineTrack>,
    online_lyrics_key: Option<String>,
    settings: Option<SettingsPayload>,
    cache_bytes: u64,
    cache_files: u64,
    session_saved_at: Instant,
    textures: Arc<TextureCache>,
    skin_opacity: u8,
    fx_enabled: bool,
    custom_skin: Option<String>,
    _task: gpui::Task<()>,
}

#[derive(Debug, Clone)]
struct QrState {
    key: String,
    image_path: Option<PathBuf>,
    status: String,
}

#[derive(Debug, Clone, Copy)]
struct ScanState {
    done: usize,
    total: usize,
    active: bool,
}

struct TagEditState {
    id: i64,
    album_artist: String,
    track_no: i64,
    year: i64,
    title: Entity<TextInput>,
    artist: Entity<TextInput>,
    album: Entity<TextInput>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortMode {
    Default,
    Title,
    Artist,
    Duration,
}

impl SortMode {
    fn label(self) -> &'static str {
        match self {
            SortMode::Default => "默认排序",
            SortMode::Title => "按标题",
            SortMode::Artist => "按歌手",
            SortMode::Duration => "按时长",
        }
    }
}

impl Focusable for MainWindow {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl MainWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        theme: Theme,
            handles: PlatformHandles,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let search = cx.new(|cx| {
            TextInput::new(
                "搜索歌曲、歌手或专辑",
                "",
                cx,
                |_text, _window, _cx| {},
                |_text, _window, _cx| {},
            )
        });
        let search_sub = cx.observe(&search, |this: &mut Self, input, cx| {
            this.query = input.read(cx).text().to_string();
            cx.notify();
        });
        let online_search = cx.new(|cx| {
            TextInput::new(
                "搜索在线曲库（回车或点击搜索）",
                "",
                cx,
                |_text, _window, _cx| {},
                |_text, _window, _cx| {},
            )
        });
        let online_search_sub = cx.observe(&online_search, |this: &mut Self, input, cx| {
            this.online_query = input.read(cx).text().to_string();
            cx.notify();
        });
        let nav_server = cx.new(|cx| TextInput::new("Navidrome 服务器地址", "", cx, |_, _, _| {}, |_, _, _| {}));
        let nav_user = cx.new(|cx| TextInput::new("用户名", "", cx, |_, _, _| {}, |_, _, _| {}));
        let nav_pass = cx.new(|cx| TextInput::new("密码", "", cx, |_, _, _| {}, |_, _, _| {}));
        let nav_query = cx.new(|cx| TextInput::new("搜索 Navidrome 曲库", "", cx, |_, _, _| {}, |_, _, _| {}));
        let bili_input = cx.new(|cx| TextInput::new("B 站视频 / 收藏夹 / UP 主链接", "", cx, |_, _, _| {}, |_, _, _| {}));

        let PlatformHandles {
            tray,
            hotkeys,
            tray_rx,
            hotkey_rx,
            media_rx,
            media_tx,
            hwnd_tx: _,
            core,
        } = handles;
        let geometry = window_state::load();
        let hwnd = window_hwnd(window);
        let data = match &core {
            Some(service) => {
                let tracks = service.list_tracks();
                let playlists = service
                    .list_playlists()
                    .into_iter()
                    .map(|(id, name, count, track_ids)| crate::demo::UiPlaylist {
                        id,
                        name: name.into(),
                        count,
                        track_ids,
                    })
                    .collect();
                from_tracks(tracks, playlists)
            }
            None => demo_data(),
        };
        let session = core
            .as_ref()
            .map(|service| play_session::load(service.app_data()))
            .unwrap_or_default();
        let current = session
            .track_id
            .and_then(|id| data.tracks.iter().position(|t| t.id == id))
            .or_else(|| (!data.tracks.is_empty()).then_some(0));
        let volume = if core.is_some() { session.volume } else { 0.75 };
        let speed = if core.is_some() { session.speed } else { 1.0 };
        if let Some(service) = &core {
            service.set_volume_live(volume);
            let _ = service.set_speed(speed);
        }
        let progress_ms = current
            .and_then(|i| data.tracks.get(i))
            .filter(|t| session.track_id == Some(t.id))
            .map(|_| session.pos_ms)
            .unwrap_or(0);
        let pending_resume = current
            .and_then(|i| data.tracks.get(i))
            .filter(|t| session.track_id == Some(t.id) && session.pos_ms > 0)
            .map(|t| (t.id, session.pos_ms));
        let scan = core
            .as_ref()
            .and_then(|service| service.scan_state())
            .filter(|(_, total, active)| *total > 0 || *active)
            .map(|(done, total, active)| ScanState {
                done,
                total,
                active,
            });
        let (folder_tx, folder_rx) = async_channel::unbounded();
        let core_signals = core.as_ref().map(|service| service.signals());
        let queue: Vec<i64> = data.tracks.iter().map(|t| t.id).collect();
        let queue_pos = current
            .and_then(|i| data.tracks.get(i))
            .and_then(|t| queue.iter().position(|id| *id == t.id))
            .unwrap_or(0);
        let appearance = AppearancePrefs::load();
        if let Some(service) = &core {
            service.set_fx_enabled(appearance.fx_enabled);
        }
        let taskbar_prefs = load_taskbar_prefs();
        if let Some(service) = &core {
            let color = if taskbar_prefs.color.is_empty() {
                None
            } else {
                Some(taskbar_prefs.color.clone())
            };
            service.core.host.taskbar_lyrics_set_color(color);
            let _ = service
                .core
                .host
                .taskbar_lyrics_set_display(taskbar_prefs.display.clone());
            let _ = service
                .core
                .host
                .taskbar_lyrics_set_enabled(taskbar_prefs.enabled);
        }
        let shuffle_order = if session.shuffle {
            rgmusic_core::player::build_shuffle_order(queue.len(), queue_pos as i32)
        } else {
            Vec::new()
        };
        let mut this = Self {
            theme,
            nav: Nav::Library,
            sidebar_open: true,
            data,
            core,
            tray_text: String::new(),
            core_signals,
            folder_tx,
            folder_rx,
            scan,
            current,
            up_next: None,
            queue,
            queue_pos,
            fail_streak: 0,
            pending_resume,
            playing: false,
            progress_ms,
            volume,
            last_volume: volume.max(0.05),
            fade_target: volume,
            fade_remaining: 0,
            speed,
            shuffle: session.shuffle,
            shuffle_order,
            repeat: session.repeat == 1,
            repeat_one: session.repeat == 2,
            query: String::new(),
            sort: SortMode::Default,
            sort_open: false,
            import_modal: false,
            tag_modal: None,
            delete_confirm: None,
            selection_mode: false,
            selected: HashSet::new(),
            queue_open: false,
            context_menu: None,
            toast: None,
            search,
            focus_handle,
            geometry,
            hwnd,
            _search_sub: search_sub,
            _online_search_sub: online_search_sub,
            _bounds_sub: cx.observe_window_bounds(window, |this: &mut Self, window, cx| {
                let bounds = window.bounds();
                let display = window.display(cx).map(|d| d.bounds());
                let full_size = display
                    .map(|d| {
                        bounds.size.width.as_f32() >= d.size.width.as_f32() - 8.0
                            && bounds.size.height.as_f32() >= d.size.height.as_f32() - 8.0
                    })
                    .unwrap_or(false);
                let maximized = window.is_maximized() || full_size;
                this.geometry.maximized = maximized;
                if !maximized {
                    this.geometry.x = bounds.origin.x.as_f32();
                    this.geometry.y = bounds.origin.y.as_f32();
                    this.geometry.width = bounds.size.width.as_f32();
                    this.geometry.height = bounds.size.height.as_f32();
                }
                window_state::save(this.geometry);
                #[cfg(windows)]
                if this.hwnd != 0 {
                    rgmusic_platform::win::apply_rounded_corners(this.hwnd, !maximized);
                }
            }),
            _tray: tray,
            _hotkeys: hotkeys,
            media_tx: media_tx.clone(),
            media_tick: 0,
            progress_bounds: Rc::new(Cell::new(Bounds::default())),
            volume_bounds: Rc::new(Cell::new(Bounds::default())),
            dragging_progress: false,
            dragging_volume: false,
            spectrum: Vec::new(),
            sleep_deadline: None,
            sleep_menu_open: false,
            mini_mode: false,
            normal_geometry: None,
            eq_enabled: false,
            lyrics: None,
            lyrics_for: None,
            lyrics_loading: false,
            lyrics_error: None,
            desktop_lyrics: DesktopLyricsShared::new(),
            desktop_handle: None,
            desktop_opening: false,
            last_desktop_toggle: Instant::now(),
            taskbar_enabled: taskbar_prefs.enabled,
            taskbar_color: taskbar_prefs.color,
            taskbar_display: taskbar_prefs.display,
            last_taskbar_line: String::new(),
            update_info: None,
            update_checking: false,
            update_downloading: false,
            update_progress: 0.0,
            update_downloaded: None,
            update_error: None,
            online_search,
            online_query: String::new(),
            online_source: OnlineSource::Netease,
            online_section: OnlineSection::Search,
            online_tracks: Vec::new(),
            online_total: 0,
            online_loading: false,
            online_error: None,
            online_cards: Vec::new(),
            online_cards_title: String::new(),
            online_qr: None,
            online_qr_polled_at: Instant::now(),
            online_bootstrapped: false,
            nav_server,
            nav_user,
            nav_pass,
            nav_query,
            bili_input,
            source_status: String::new(),
            downloads_loaded: false,
            online_liked: HashSet::new(),
            online_downloads: Vec::new(),
            download_label: String::new(),
            download_pct: 0.0,
            recognize_running: false,
            recognize_phase: String::new(),
            recognize_level: 0.0,
            recognize_title: None,
            online_current: None,
            online_lyrics_key: None,
            settings: None,
            cache_bytes: 0,
            cache_files: 0,
            session_saved_at: Instant::now(),
            textures: Arc::new(TextureCache::default()),
            skin_opacity: appearance.skin_opacity,
            fx_enabled: appearance.fx_enabled,
            custom_skin: appearance.custom_skin.filter(|p| std::path::Path::new(p).is_file()),
            _task: cx.spawn(async move |this, cx| {
                MainWindow::poll_platform(this, cx, tray_rx, hotkey_rx, media_rx).await;
            }),
        };
        this.push_media_update();
        if let Some(track) = this.current_track() {
            if !track.is_demo {
                let id = track.id;
                this.request_lyrics(id);
            }
        }
        if let Some(core) = &this.core {
            core.load_settings();
        }
        this
    }

    async fn poll_platform(
        this: gpui::WeakEntity<Self>,
        cx: &mut gpui::AsyncApp,
        tray_rx: Receiver<TrayAction>,
        hotkey_rx: Receiver<HotkeyAction>,
        media_rx: Receiver<MediaAction>,
    ) {
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            let mut tray = Vec::new();
            while let Ok(action) = tray_rx.try_recv() {
                tray.push(action);
            }
            let mut hotkeys = Vec::new();
            while let Ok(action) = hotkey_rx.try_recv() {
                hotkeys.push(action);
            }
            let mut media = Vec::new();
            while let Ok(action) = media_rx.try_recv() {
                media.push(action);
            }
            let result = this.update(cx, |this, cx| {
                this.handle_tray(tray, cx);
                this.handle_hotkeys(hotkeys, cx);
                this.handle_media(media, cx);
                this.tick();
                cx.notify();
            });
            if result.is_err() {
                return;
            }
        }
    }

    fn tick(&mut self) {
        if self.fade_remaining > 0 {
            self.fade_remaining -= 1;
            let level = if self.fade_remaining == 0 {
                self.fade_target
            } else {
                self.fade_target * (5 - self.fade_remaining) as f32 / 6.0
            };
            if let Some(core) = &self.core {
                core.set_volume_live(level);
            }
        }
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_secs(3) {
                self.toast = None;
            }
        }
        if let Some(deadline) = self.sleep_deadline {
            if Instant::now() >= deadline {
                self.sleep_deadline = None;
                self.playing = false;
                if let Some(core) = &self.core {
                    core.pause();
                }
                self.show_toast("睡眠定时已停止播放".into());
            }
        }
        while let Ok(path) = self.folder_rx.try_recv() {
            if let Some(core) = &self.core {
                match core.add_folder(&path.to_string_lossy()) {
                    Ok(true) => {
                        self.scan = Some(ScanState {
                            done: 0,
                            total: 0,
                            active: true,
                        });
                        self.show_toast("已加入文件夹，正在扫描…".into());
                    }
                    Ok(false) => self.show_toast("该文件夹已在曲库中".into()),
                    Err(e) => self.show_toast(format!("导入失败：{e}").into()),
                }
            }
        }
        let events = self
            .core
            .as_ref()
            .map(|core| core.drain_events())
            .unwrap_or_default();
        self.process_core_events(events);
        if let Some(spectrum) = self.core.as_ref().and_then(|core| core.latest_spectrum()) {
            self.spectrum = spectrum;
        }
        let signals = self.core_signals.clone();
        if let Some(rx) = signals {
            while let Ok(signal) = rx.try_recv() {
                match signal {
                    CoreSignal::TagUpdated(meta) => {
                        if let Some(idx) = self.data.tracks.iter().position(|t| t.id == meta.id) {
                            self.data.tracks[idx].title = meta.title.clone().into();
                            self.data.tracks[idx].artist = meta.artist.clone().into();
                            self.data.tracks[idx].album = meta.album.clone().into();
                        }
                        self.show_toast("标签已更新".into());
                    }
                    CoreSignal::Lyrics { track_id, payload } => {
                        if self.current_track().map(|track| track.id) == Some(track_id) {
                            self.lyrics = Some(payload);
                            self.lyrics_loading = false;
                            self.lyrics_error = None;
                            self.last_taskbar_line.clear();
                            self.sync_taskbar_lines();
                        }
                    }
                    CoreSignal::LyricsError { track_id, message } => {
                        if self.current_track().map(|track| track.id) == Some(track_id) {
                            self.lyrics_loading = false;
                            self.lyrics_error = Some(message);
                        }
                    }
                    CoreSignal::LibraryReloaded => self.reload_library(),
                    CoreSignal::UpdateChecked(info) => {
                        self.update_checking = false;
                        if let Some(info) = info {
                            self.update_info = Some(info);
                            self.update_downloaded = None;
                            self.update_error = None;
                            self.update_progress = 0.0;
                        } else {
                            self.show_toast("当前已是最新版本".into());
                        }
                    }
                    CoreSignal::UpdateDownloaded(path) => {
                        self.update_downloading = false;
                        self.update_progress = 1.0;
                        self.update_downloaded = Some(path);
                        self.update_error = None;
                        self.show_toast("更新包下载并验签完成".into());
                    }
                    CoreSignal::UpdateDownloadFailed(message) => {
                        self.update_downloading = false;
                        self.update_error = Some(message);
                    }
                    CoreSignal::OnlineSearch { source, tracks, total, error } => {
                        if self.online_source == source {
                            self.online_loading = false;
                            self.online_error = error;
                            self.online_total = total;
                            self.online_tracks = tracks;
                        }
                    }
                    CoreSignal::OnlineCards { title, cards } => {
                        self.online_cards_title = title;
                        self.online_cards = cards;
                    }
                    CoreSignal::OnlinePlayStarted(key) => {
                        log::debug!("[online] play started {key}");
                        self.playing = true;
                        self.progress_ms = 0;
                        self.show_toast("在线播放已开始".into());
                    }
                    CoreSignal::OnlineDownloadStarted(key) => {
                        log::debug!("[online] download done {key}");
                        self.download_pct = 1.0;
                        if let Some(core) = &self.core {
                            core.online_download_list();
                        }
                        self.show_toast("下载完成".into());
                    }
                    CoreSignal::OnlineLiked { key, liked } => {
                        if liked {
                            self.online_liked.insert(key);
                        } else {
                            self.online_liked.remove(&key);
                        }
                    }
                    CoreSignal::OnlineQr { key, image } => {
                        self.clear_online_qr();
                        self.online_qr = Some(QrState {
                            key,
                            image_path: decode_qr_image(&image),
                            status: "waiting".into(),
                        });
                    }
                    CoreSignal::OnlineQrStatus { status, nickname } => {
                        if let Some(qr) = &mut self.online_qr {
                            qr.status = status.clone();
                        }
                        if status == "success" {
                            self.clear_online_qr();
                            self.show_toast(
                                if nickname.is_empty() {
                                    "登录成功".into()
                                } else {
                                    format!("登录成功：{nickname}").into()
                                },
                            );
                            if let Some(core) = &self.core {
                                core.load_settings();
                            }
                        } else if status == "expired" {
                            self.clear_online_qr();
                            self.show_toast("二维码已过期，请重新获取".into());
                        }
                    }
                    CoreSignal::OnlineLyrics { key, payload } => {
                        if self.online_lyrics_key.as_deref() == Some(key.as_str()) {
                            self.lyrics = Some(payload);
                            self.lyrics_loading = false;
                            self.lyrics_error = None;
                            self.last_taskbar_line.clear();
                            self.sync_taskbar_lines();
                        }
                    }
                    CoreSignal::DownloadList(tracks) => {
                        self.online_downloads = tracks;
                    }
                    CoreSignal::RecognizeDone { tracks, title, artist } => {
                        self.recognize_running = false;
                        self.recognize_phase = "done".into();
                        self.recognize_title = Some((title, artist));
                        self.online_tracks = tracks;
                    }
                    CoreSignal::SettingsLoaded(settings) => {
                        self.settings = Some(settings);
                    }
                    CoreSignal::SourceStatus(status) => {
                        self.source_status = status.clone();
                        self.show_toast(status.into());
                    }
                    CoreSignal::SettingsChanged => {
                        if let Some(core) = &self.core {
                            core.load_settings();
                        }
                        self.show_toast("设置已保存".into());
                    }
                    CoreSignal::CacheStats { bytes, files } => {
                        self.cache_bytes = bytes;
                        self.cache_files = files;
                    }
                    CoreSignal::SkinImagePrepared(path) => {
                        self.custom_skin = Some(path);
                        self.theme.skin = None;
                        self.theme.save();
                        AppearancePrefs::update(|prefs| {
                            prefs.custom_skin = self.custom_skin.clone();
                            prefs.skin = None;
                        });
                        self.show_toast("自定义皮肤已应用".into());
                    }
                    CoreSignal::Error(e) => {
                        self.online_loading = false;
                        self.recognize_running = false;
                        self.show_toast(e.into());
                    }
                }
            }
        }
        let mut real_playing = false;
        if let Some(core) = &self.core {
            if let Some(snapshot) = core.snapshot() {
                real_playing = snapshot.state.playing;
                if self.online_current.is_none() {
                    if let Some(id) = snapshot.state.info.id {
                        if let Some(idx) = self.data.tracks.iter().position(|t| t.id == id) {
                            self.current = Some(idx);
                        }
                    }
                }
                self.playing = snapshot.state.playing;
                self.progress_ms = snapshot.pos;
                if snapshot.state.playing && snapshot.pos > 1000 && self.fail_streak > 0 {
                    self.fail_streak = 0;
                }
            } else if self
                .current_track()
                .map(|t| !t.is_demo)
                .unwrap_or(false)
            {
                self.playing = false;
            }
        }
        let demo_mode = self
            .current_track()
            .map(|t| t.is_demo)
            .unwrap_or(self.data.demo);
        if demo_mode {
            if self.playing {
                let dur = self.current_duration();
                self.progress_ms = self.progress_ms.saturating_add(200);
                if self.progress_ms >= dur {
                    self.next_track(true);
                    return;
                }
                self.media_tick += 1;
                if self.media_tick >= 5 {
                    self.media_tick = 0;
                    let _ = self.media_tx.send_blocking(MediaMsg::Position {
                        playing: self.playing,
                        pos_ms: self.progress_ms,
                    });
                }
            }
        }
        if self.nav == Nav::Online && !self.online_bootstrapped {
            self.online_bootstrapped = true;
            self.load_online_charts();
        }
        if self.nav == Nav::Downloads && !self.downloads_loaded {
            self.downloads_loaded = true;
            if let Some(core) = &self.core {
                core.online_download_list();
            }
        }
        if self.online_qr.is_some() && self.online_qr_polled_at.elapsed() > Duration::from_secs(2) {
            self.online_qr_polled_at = Instant::now();
            self.poll_online_qr();
        }
        self.update_desktop_lyrics();
        self.update_taskbar_lyrics();
        let desktop_hwnd = self.desktop_lyrics.hwnd();
        if desktop_hwnd != 0 {
            rgmusic_platform::win::set_lyrics_click_through(
                desktop_hwnd,
                self.desktop_lyrics.locked(),
            );
        }
        let tray_text = if self.playing {
            let (line, _, _) = self.current_lyric();
            if line.is_empty() {
                self.current_track()
                    .map(|track| format!("{} - {}", track.title, track.artist))
                    .unwrap_or_else(|| "RGmusic".to_string())
            } else {
                line
            }
        } else {
            "RGmusic".to_string()
        };
        if tray_text != self.tray_text {
            if let Some(tray) = &self._tray {
                tray.set_tooltip(&tray_text);
            }
            self.tray_text = tray_text;
        }
        if !demo_mode && real_playing && self.session_saved_at.elapsed() > Duration::from_secs(2) {
            self.session_saved_at = Instant::now();
            self.save_session();
        }
    }

    fn process_core_events(&mut self, events: Vec<Arc<CoreEvent>>) {
        for event in events {
            match event.as_ref() {
                CoreEvent::ScanProgress { payload, .. } => {
                    let done = payload.get("done").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let total = payload.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let active = payload
                        .get("active")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    self.scan = if total == 0 && !active {
                        None
                    } else {
                        Some(ScanState { done, total, active })
                    };
                }
                CoreEvent::FxSpectrum { payload, .. } => {
                    if let Some(bands) = payload.get("bands").and_then(|v| v.as_array()) {
                        self.spectrum = bands
                            .iter()
                            .filter_map(|v| v.as_f64())
                            .map(|v| v as f32)
                            .collect();
                    }
                }
                CoreEvent::UpdateProgress(payload) => {
                    let received = payload.get("received").and_then(|v| v.as_u64()).unwrap_or(0);
                    let total = payload.get("total").and_then(|v| v.as_u64()).unwrap_or(0);
                    if total > 0 {
                        self.update_progress = (received as f32 / total as f32).clamp(0.0, 1.0);
                    }
                }
                CoreEvent::DownloadProgress(payload) => {
                    if let Some(title) = payload.get("url").and_then(|v| v.as_str()) {
                        self.download_label = title.to_string();
                    }
                    if let Some(pct) = payload.get("pct").and_then(|v| v.as_f64()) {
                        self.download_pct = (pct as f32 / 100.0).clamp(0.0, 1.0);
                    }
                    if payload.get("done").and_then(|v| v.as_bool()).unwrap_or(false) {
                        self.download_pct = 1.0;
                        if let Some(core) = &self.core {
                            core.online_download_list();
                        }
                        self.show_toast("下载完成".into());
                    }
                }
                CoreEvent::RecognizeTick { payload, .. } => {
                    if let Some(phase) = payload.get("phase").and_then(|v| v.as_str()) {
                        self.recognize_phase = phase.to_string();
                    }
                    if let Some(level) = payload.get("level").and_then(|v| v.as_f64()) {
                        self.recognize_level = level as f32;
                    }
                }
                CoreEvent::LibraryChanged { .. } => {
                    self.reload_library();
                }
                CoreEvent::PlayerTrackEnded(_) => {
                    if !self
                        .current_track()
                        .map(|t| t.is_demo)
                        .unwrap_or(true)
                    {
                        if self.repeat_one {
                            if let Some(i) = self.current {
                                self.play_index(i);
                            }
                        } else {
                            self.next_track(true);
                        }
                    }
                }
                CoreEvent::PlayerError(payload) => {
                    let message = payload
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("播放失败");
                    self.playing = false;
                    self.fail_streak += 1;
                    if self.fail_streak < 3 {
                        self.show_toast(format!("{message}，自动跳过").into());
                        self.next_track(false);
                    } else {
                        self.fail_streak = 0;
                        if let Some(core) = &self.core {
                            core.stop();
                        }
                        self.show_toast("连续播放失败，已停止".into());
                    }
                }
                CoreEvent::Raw { topic, payload, .. }
                    if topic == "player://exclusive-fallback" =>
                {
                    let reason = payload
                        .get("reason")
                        .and_then(|v| v.as_str())
                        .unwrap_or("独占模式不可用");
                    self.show_toast(format!("WASAPI 独占回退：{reason}").into());
                }
                _ => {}
            }
        }
    }

    fn reload_library(&mut self) {
        let Some(core) = &self.core else {
            return;
        };
        let current_id = self.current_track().map(|t| t.id).filter(|id| *id > 0);
        let tracks = core.list_tracks();
        let playlists = core
            .list_playlists()
            .into_iter()
            .map(|(id, name, count, track_ids)| crate::demo::UiPlaylist {
                id,
                name: name.into(),
                count,
                track_ids,
            })
            .collect();
        self.data = from_tracks(tracks, playlists);
        self.current = current_id
            .and_then(|id| self.data.tracks.iter().position(|t| t.id == id))
            .or_else(|| (!self.data.tracks.is_empty()).then_some(0));
        // Preserve the user's queue ordering across library reloads; only drop
        // deleted tracks and append newly discovered ones.
        let track_ids: HashSet<i64> = self.data.tracks.iter().map(|t| t.id).collect();
        let old_queue = std::mem::take(&mut self.queue);
        let mut new_queue: Vec<i64> = old_queue
            .into_iter()
            .filter(|id| track_ids.contains(id))
            .collect();
        let queued: HashSet<i64> = new_queue.iter().copied().collect();
        for track in &self.data.tracks {
            if !queued.contains(&track.id) {
                new_queue.push(track.id);
            }
        }
        self.queue = new_queue;
        self.queue_pos = current_id
            .and_then(|id| self.queue.iter().position(|qid| *qid == id))
            .unwrap_or(0);
        self.rebuild_shuffle_order();
        if let Some(scan) = &mut self.scan {
            scan.active = false;
        }
        self.show_toast(format!("曲库已更新：{} 首", self.data.tracks.len()).into());
    }

    fn should_close_to_tray(&self) -> bool {
        self.core
            .as_ref()
            .map(|service| service.core.close_to_tray.load(Ordering::Relaxed))
            .unwrap_or(true)
    }

    fn clear_online_qr(&mut self) {
        if let Some(qr) = self.online_qr.take() {
            if let Some(path) = qr.image_path {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Intercept the main-window close request. Returns `true` when the window
    /// should actually close (exit action), `false` when it was hidden to tray.
    pub fn on_window_close_requested(
        &mut self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> bool {
        if !self.should_close_to_tray() {
            self.save_session();
            self.clear_online_qr();
            return true;
        }
        self.save_session();
        let hidden = {
            #[cfg(windows)]
            {
                if self.hwnd != 0 {
                    rgmusic_platform::win::show_window(self.hwnd, false);
                    true
                } else {
                    false
                }
            }
            #[cfg(not(windows))]
            {
                _window.minimize_window();
                true
            }
        };
        if hidden {
            log::info!("[window] hidden to tray");
            false
        } else {
            true
        }
    }

    fn show_main_window(&mut self, cx: &mut Context<Self>) {
        #[cfg(windows)]
        if self.hwnd != 0 {
            rgmusic_platform::win::restore_window(self.hwnd);
        }
        cx.activate(true);
    }

    fn rebuild_shuffle_order(&mut self) {
        self.shuffle_order = if self.shuffle {
            rgmusic_core::player::build_shuffle_order(self.queue.len(), self.queue_pos as i32)
        } else {
            Vec::new()
        };
    }

    fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        self.shuffle = !self.shuffle;
        self.rebuild_shuffle_order();
        self.save_session();
        self.show_toast(if self.shuffle { "随机播放已开启" } else { "随机播放已关闭" }.into());
        cx.notify();
    }

    fn handle_tray(&mut self, actions: Vec<TrayAction>, cx: &mut Context<Self>) {
        for action in actions {
            match action {
                TrayAction::Show => self.show_main_window(cx),
                TrayAction::PlayPause => self.toggle_play(),
                TrayAction::Next => self.next_track(false),
                TrayAction::Prev => self.prev_track(),
                TrayAction::Quit => {
                    self.save_session();
                    self.clear_online_qr();
                    cx.quit();
                }
            }
        }
    }

    fn handle_hotkeys(&mut self, actions: Vec<HotkeyAction>, cx: &mut Context<Self>) {
        for action in actions {
            match action {
                HotkeyAction::PlayPause => self.toggle_play(),
                HotkeyAction::PrevTrack => self.prev_track(),
                HotkeyAction::NextTrack => self.next_track(false),
                HotkeyAction::VolumeUp => self.change_volume(self.volume + 0.05),
                HotkeyAction::VolumeDown => self.change_volume(self.volume - 0.05),
                HotkeyAction::ToggleDesktopLyrics => self.toggle_desktop_lyrics(cx),
                HotkeyAction::LikeCurrent => {
                    if let Some(i) = self.current {
                        self.toggle_like(i);
                    }
                }
            }
            cx.notify();
        }
    }

    fn handle_media(&mut self, actions: Vec<MediaAction>, cx: &mut Context<Self>) {
        let real = self.core.is_some()
            && self
                .current_track()
                .map(|t| !t.is_demo)
                .unwrap_or(false);
        for action in actions {
            if real {
                match action {
                    MediaAction::Play => {
                        if !self.playing {
                            self.toggle_play();
                        }
                    }
                    MediaAction::Pause => {
                        if self.playing {
                            if let Some(core) = &self.core {
                                core.pause();
                            }
                            self.playing = false;
                            self.save_session();
                        }
                    }
                    MediaAction::Toggle => self.toggle_play(),
                    MediaAction::Next => self.next_track(false),
                    MediaAction::Prev => self.prev_track(),
                    MediaAction::Stop => {
                        if let Some(core) = &self.core {
                            core.stop();
                        }
                        self.playing = false;
                        self.progress_ms = 0;
                    }
                    MediaAction::SeekForward => {
                        self.seek_to(self.progress_ms.saturating_add(10_000))
                    }
                    MediaAction::SeekBackward => {
                        self.seek_to(self.progress_ms.saturating_sub(10_000))
                    }
                    MediaAction::SetPosition(ms) => self.seek_to(ms),
                    MediaAction::Show => self.show_main_window(cx),
                }
            } else {
                match action {
                    MediaAction::Play => self.playing = true,
                    MediaAction::Pause => self.playing = false,
                    MediaAction::Toggle => self.playing = !self.playing,
                    MediaAction::Next => self.next_track(false),
                    MediaAction::Prev => self.prev_track(),
                    MediaAction::Stop => {
                        self.playing = false;
                        self.progress_ms = 0;
                    }
                    MediaAction::SeekForward => {
                        self.progress_ms =
                            (self.progress_ms + 10_000).min(self.current_duration())
                    }
                    MediaAction::SeekBackward => {
                        self.progress_ms = self.progress_ms.saturating_sub(10_000)
                    }
                    MediaAction::SetPosition(ms) => {
                        self.progress_ms = ms.min(self.current_duration())
                    }
                    MediaAction::Show => self.show_main_window(cx),
                }
                self.push_media_update();
            }
            cx.notify();
        }
    }

    fn run_online_search(&mut self) {
        let Some(core) = &self.core else {
            self.online_error = Some("演示模式不支持在线搜索".into());
            return;
        };
        self.online_section = OnlineSection::Search;
        self.online_loading = true;
        self.online_error = None;
        self.online_tracks.clear();
        core.online_search(self.online_source, self.online_query.clone(), 0);
    }

    fn select_online_source(&mut self, source: OnlineSource) {
        self.online_source = source;
        self.online_tracks.clear();
        self.online_cards.clear();
        self.online_error = None;
        match self.online_section {
            OnlineSection::Charts => {
                if let Some(core) = &self.core {
                    core.online_toplists(source);
                }
            }
            OnlineSection::Recommend => self.load_online_recommend(),
            OnlineSection::Search => {
                if !self.online_query.is_empty() {
                    self.run_online_search();
                }
            }
        }
    }

    fn load_online_charts(&mut self) {
        self.online_section = OnlineSection::Charts;
        self.online_loading = true;
        self.online_error = None;
        self.online_cards.clear();
        if let Some(core) = &self.core {
            core.online_toplists(self.online_source);
        }
    }

    fn load_online_recommend(&mut self) {
        self.online_section = OnlineSection::Recommend;
        self.online_loading = true;
        self.online_error = None;
        self.online_tracks.clear();
        if let Some(core) = &self.core {
            if self.online_source == OnlineSource::Netease {
                core.online_recommend();
            } else {
                self.online_loading = false;
                self.online_error = Some("个性推荐目前仅支持网易云（需登录）".into());
            }
        }
    }

    fn open_online_card(&mut self, card: OnlineCard) {
        self.online_loading = true;
        self.online_error = None;
        self.online_section = OnlineSection::Search;
        self.online_tracks.clear();
        if let Some(core) = &self.core {
            core.online_playlist(self.online_source, card.id, 1);
        }
    }

    fn play_online(&mut self, track: OnlineTrack) {
        let Some(core) = &self.core else {
            return;
        };
        let key = track.key();
        let title = track.title.clone();
        self.online_current = Some(track.clone());
        self.online_lyrics_key = Some(key);
        self.current = None;
        self.playing = true;
        self.progress_ms = 0;
        self.lyrics = None;
        self.lyrics_for = None;
        self.lyrics_loading = true;
        self.lyrics_error = None;
        self.push_media_update();
        core.online_play(track.clone());
        core.online_lyrics(track);
        self.show_toast(format!("正在解析：{title}").into());
    }

    fn download_online_track(&mut self, track: OnlineTrack) {
        if let Some(core) = &self.core {
            self.download_label = track.title.clone();
            self.download_pct = 0.0;
            core.online_download(track);
            self.show_toast("已加入下载队列".into());
        }
    }

    fn like_online_track(&mut self, track: OnlineTrack) {
        let key = track.key();
        let liked = !self.online_liked.contains(&key);
        if let Some(core) = &self.core {
            core.online_like(track, liked);
        }
    }

    fn create_online_qr(&mut self) {
        if let Some(core) = &self.core {
            core.online_qr_create(self.online_source);
        }
    }

    fn poll_online_qr(&mut self) {
        let Some(qr) = &self.online_qr else {
            return;
        };
        if qr.status == "success" || qr.status == "expired" {
            return;
        }
        if let Some(core) = &self.core {
            core.online_qr_check(self.online_source, qr.key.clone());
        }
    }

    fn start_recognize(&mut self) {
        self.recognize_running = true;
        self.recognize_phase = "listening".into();
        self.recognize_level = 0.0;
        self.recognize_title = None;
        self.online_tracks.clear();
        if let Some(core) = &self.core {
            core.recognize_start();
        } else {
            self.recognize_running = false;
        }
    }

    fn stop_recognize(&mut self) {
        rgmusic_core::api::recognize_stop();
        self.recognize_running = false;
        self.recognize_phase.clear();
    }

    fn show_toast(&mut self, message: SharedString) {
        self.toast = Some((message, Instant::now()));
    }

    fn current_track(&self) -> Option<&UiTrack> {
        self.current.and_then(|i| self.data.tracks.get(i))
    }

    fn current_duration(&self) -> u64 {
        if let Some(online) = &self.online_current {
            return online.duration_ms.max(1);
        }
        self.current_track().map(|t| t.duration_ms).unwrap_or(1)
    }

    fn is_demo(&self) -> bool {
        self.current_track()
            .map(|t| t.is_demo)
            .unwrap_or(self.data.demo)
    }

    fn toggle_play(&mut self) {
        if let Some(online) = self.online_current.clone() {
            if let Some(core) = &self.core {
                if core.is_active() {
                    if self.playing {
                        core.pause();
                        self.playing = false;
                    } else {
                        core.resume();
                        self.playing = true;
                    }
                } else {
                    self.play_online(online);
                }
            }
            return;
        }
        log::debug!(
            "[ui] toggle_play current={:?} playing={} demo={}",
            self.current,
            self.playing,
            self.is_demo()
        );
        if !self.is_demo() {
            let Some(core) = &self.core else {
                return;
            };
            if self.current.is_none() {
                if !self.data.tracks.is_empty() {
                    self.play_index(0);
                }
                return;
            }
            if core.is_active() {
                if self.playing {
                    core.pause();
                    self.playing = false;
                    self.save_session();
                } else {
                    core.resume();
                    self.playing = true;
                }
            } else if let Some(i) = self.current {
                self.play_index(i);
            }
            return;
        }
        self.playing = !self.playing;
        self.push_media_update();
    }

    fn play_id(&mut self, id: i64) {
        if let Some(index) = self.data.tracks.iter().position(|t| t.id == id) {
            self.play_index(index);
        }
    }

    fn play_queue_pos(&mut self, pos: usize) {
        if let Some(id) = self.queue.get(pos).copied() {
            self.queue_pos = pos;
            self.play_id(id);
        }
    }

    fn next_track(&mut self, auto: bool) {
        if self.online_current.is_some() {
            if let Some(core) = &self.core {
                core.stop();
            }
            self.playing = false;
            self.show_toast("在线单曲播放暂不支持自动切歌".into());
            return;
        }
        if !auto {
            if let Some(id) = self.up_next.take() {
                self.play_id(id);
                return;
            }
        }
        if auto && self.repeat_one {
            if let Some(i) = self.current {
                self.play_index(i);
            }
            return;
        }
        if self.queue.is_empty() {
            self.queue = self.data.tracks.iter().map(|t| t.id).collect();
            self.queue_pos = 0;
        }
        let len = self.queue.len();
        if len == 0 {
            return;
        }
        let pos = self.queue_pos.min(len - 1);
        let next = if self.shuffle {
            if self.shuffle_order.len() != len {
                self.shuffle_order =
                    rgmusic_core::player::build_shuffle_order(len, pos as i32);
            }
            let cur = self
                .shuffle_order
                .iter()
                .position(|&i| i == pos)
                .unwrap_or(0);
            let mut idx = cur + 1;
            if idx >= len {
                if self.repeat {
                    self.shuffle_order =
                        rgmusic_core::player::build_shuffle_order(len, pos as i32);
                    idx = if len > 1 { 1 } else { 0 };
                } else {
                    self.playing = false;
                    if let Some(core) = &self.core {
                        core.stop();
                    }
                    return;
                }
            }
            let candidate = self.shuffle_order[idx];
            if candidate == pos && len > 1 {
                self.shuffle_order =
                    rgmusic_core::player::build_shuffle_order(len, pos as i32);
                self.shuffle_order
                    .get(1)
                    .copied()
                    .unwrap_or((pos + 1) % len)
            } else {
                candidate
            }
        } else if pos + 1 < len {
            pos + 1
        } else if self.repeat {
            0
        } else {
            self.playing = false;
            if let Some(core) = &self.core {
                core.stop();
            }
            return;
        };
        self.play_queue_pos(next);
    }

    fn prev_track(&mut self) {
        if self.online_current.is_some() {
            self.show_toast("在线单曲播放暂不支持上一首".into());
            return;
        }
        let len = self.queue.len();
        if len == 0 {
            return;
        }
        let pos = self.queue_pos.min(len - 1);
        let prev = if pos > 0 {
            pos - 1
        } else if self.repeat {
            len - 1
        } else {
            0
        };
        self.play_queue_pos(prev);
    }

    fn play_index(&mut self, index: usize) {
        log::debug!("[ui] play_index {index}");
        if index >= self.data.tracks.len() {
            return;
        }
        let id = self.data.tracks[index].id;
        let demo = self.data.tracks[index].is_demo;
        let resume_pos = self
            .pending_resume
            .take()
            .filter(|(pid, _)| *pid == id)
            .map(|(_, pos)| pos);
        if let Some(pos) = self.queue.iter().position(|qid| *qid == id) {
            self.queue_pos = pos;
        } else {
            self.queue = self
                .filtered_indices()
                .iter()
                .filter_map(|i| self.data.tracks.get(*i).map(|t| t.id))
                .collect();
            self.queue_pos = self
                .queue
                .iter()
                .position(|qid| *qid == id)
                .unwrap_or(0);
        }
        if self.shuffle && self.shuffle_order.len() != self.queue.len() {
            self.shuffle_order =
                rgmusic_core::player::build_shuffle_order(self.queue.len(), self.queue_pos as i32);
        }
        self.current = Some(index);
        self.online_current = None;
        self.online_lyrics_key = None;
        self.up_next = None;
        self.progress_ms = 0;
        self.context_menu = None;
        self.data.tracks[index].last_played = now_secs();
        if demo {
            self.playing = true;
            self.push_media_update();
            return;
        }
        self.request_lyrics(id);
        let Some(core) = &self.core else {
            self.playing = false;
            return;
        };
        match core.play_track(id) {
            Ok(()) => {
                if let Some(pos) = resume_pos {
                    let _ = core.seek(pos);
                    self.progress_ms = pos;
                }
                self.playing = true;
                self.fade_target = self.volume;
                self.fade_remaining = 5;
                core.set_volume_live(0.0);
                self.save_session();
            }
            Err(e) => {
                self.playing = false;
                self.show_toast(format!("播放失败：{e}").into());
            }
        }
    }

    fn request_lyrics(&mut self, id: i64) {
        if self.lyrics_for == Some(id) {
            return;
        }
        self.lyrics_for = Some(id);
        self.lyrics = None;
        self.lyrics_error = None;
        self.lyrics_loading = true;
        if let Some(core) = &self.core {
            core.load_lyrics_async(id);
        }
    }

    fn lyric_line_index(&self) -> Option<usize> {
        let lines = &self.lyrics.as_ref()?.lines;
        if lines.is_empty() {
            return None;
        }
        let mut result = None;
        for (index, line) in lines.iter().enumerate() {
            match line.time_ms {
                Some(time) if time <= self.progress_ms => result = Some(index),
                Some(_) => break,
                None => {}
            }
        }
        result
    }

    fn current_lyric(&self) -> (String, String, String) {
        let Some(lines) = self.lyrics.as_ref().map(|payload| &payload.lines) else {
            return (String::new(), String::new(), String::new());
        };
        let Some(index) = self.lyric_line_index() else {
            return (String::new(), String::new(), String::new());
        };
        let text = lines
            .get(index)
            .map(|line| line.text.clone())
            .unwrap_or_default();
        let trans = lines
            .get(index)
            .and_then(|line| line.trans.clone())
            .unwrap_or_default();
        let next = lines
            .get(index + 1)
            .map(|line| line.text.clone())
            .unwrap_or_default();
        (text, trans, next)
    }

    fn update_desktop_lyrics(&self) {
        if self.desktop_lyrics.hwnd() == 0 {
            return;
        }
        let (text, trans, next) = self.current_lyric();
        let title = self
            .current_track()
            .map(|track| format!("{} - {}", track.title, track.artist))
            .or_else(|| {
                self.online_current
                    .as_ref()
                    .map(|track| format!("{} - {}", track.title, track.artist))
            })
            .unwrap_or_else(|| "RGmusic".to_string());
        self.desktop_lyrics.update(&text, &trans, &next, &title);
    }

    fn save_taskbar_prefs(&self) {
        save_taskbar_prefs(&TaskbarLyricPrefs {
            enabled: self.taskbar_enabled,
            color: self.taskbar_color.clone(),
            display: self.taskbar_display.clone(),
        });
    }

    fn set_taskbar_enabled(&mut self, enabled: bool) {
        self.taskbar_enabled = enabled;
        self.last_taskbar_line.clear();
        if let Some(core) = &self.core {
            let _ = core.core.host.taskbar_lyrics_set_enabled(enabled);
        }
        self.save_taskbar_prefs();
        if enabled {
            self.sync_taskbar_lines();
        }
    }

    fn set_taskbar_color(&mut self, color: String) {
        self.taskbar_color = color.clone();
        self.last_taskbar_line.clear();
        if let Some(core) = &self.core {
            let opt = if color.is_empty() { None } else { Some(color) };
            core.core.host.taskbar_lyrics_set_color(opt);
        }
        self.save_taskbar_prefs();
    }

    fn set_taskbar_display(&mut self, display: String) {
        self.taskbar_display = display.clone();
        if let Some(core) = &self.core {
            let _ = core.core.host.taskbar_lyrics_set_display(display);
        }
        self.save_taskbar_prefs();
    }

    fn sync_taskbar_lines(&self) {
        let Some(core) = &self.core else {
            return;
        };
        let lines = self
            .lyrics
            .as_ref()
            .filter(|p| p.synced)
            .map(|p| {
                p.lines
                    .iter()
                    .filter(|l| l.time_ms.is_some())
                    .map(|l| rgmusic_core::host::TaskbarLine {
                        time_ms: l.time_ms.unwrap_or(0),
                        text: l.text.trim().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        core.core.host.taskbar_lyrics_set_lines(lines);
    }

    fn update_taskbar_lyrics(&mut self) {
        if !self.taskbar_enabled {
            return;
        }
        let (text, _, _) = self.current_lyric();
        if text == self.last_taskbar_line {
            return;
        }
        self.last_taskbar_line = text.clone();
        let color = if self.taskbar_color.is_empty() {
            None
        } else {
            Some(self.taskbar_color.clone())
        };
        if let Some(core) = &self.core {
            core.core.host.taskbar_lyrics_push_line(text, color);
        }
    }

    fn seek_from_x(&mut self, x: f32) {
        let bounds = self.progress_bounds.get();
        let width = bounds.size.width.as_f32();
        if width <= 0.0 {
            return;
        }
        let fraction = ((x - bounds.origin.x.as_f32()) / width).clamp(0.0, 1.0);
        let target = (self.current_duration() as f32 * fraction) as u64;
        self.seek_to(target);
    }

    fn volume_from_x(&mut self, x: f32) {
        let bounds = self.volume_bounds.get();
        let width = bounds.size.width.as_f32();
        if width <= 0.0 {
            return;
        }
        let fraction = ((x - bounds.origin.x.as_f32()) / width).clamp(0.0, 1.0);
        self.change_volume(fraction);
    }

    fn seek_to(&mut self, ms: u64) {
        let ms = ms.min(self.current_duration());
        self.progress_ms = ms;
        if let Some(core) = &self.core {
            if !self.is_demo() {
                if let Err(e) = core.seek(ms) {
                    self.show_toast(format!("跳转失败：{e}").into());
                }
            }
        }
        self.save_session();
    }

    fn change_volume(&mut self, volume: f32) {
        let volume = volume.clamp(0.0, 1.0);
        self.volume = volume;
        self.fade_remaining = 0;
        if volume > 0.0 {
            self.last_volume = volume;
        }
        if let Some(core) = &self.core {
            core.set_volume(volume);
        }
    }

    fn set_sleep(&mut self, minutes: u64) {
        self.sleep_menu_open = false;
        if minutes == 0 {
            self.sleep_deadline = None;
            self.show_toast("睡眠定时已取消".into());
        } else {
            self.sleep_deadline = Some(Instant::now() + Duration::from_secs(minutes * 60));
            self.show_toast(format!("{} 分钟后停止播放", minutes).into());
        }
    }

    fn toggle_desktop_lyrics(&mut self, cx: &mut Context<Self>) {
        if self.desktop_opening {
            log::info!("[dlyrics] toggle ignored while opening");
            return;
        }
        if self.last_desktop_toggle.elapsed() < Duration::from_millis(700) {
            log::info!("[dlyrics] toggle debounced");
            return;
        }
        self.last_desktop_toggle = Instant::now();
        let hwnd = self.desktop_lyrics.hwnd();
        if hwnd != 0 {
            if self.desktop_lyrics.visible() && self.desktop_lyrics.locked() {
                self.desktop_lyrics.set_locked(false);
                rgmusic_platform::win::configure_lyrics_window(hwnd, false);
                self.show_toast("桌面歌词已解锁".into());
            } else if self.desktop_lyrics.visible() {
                self.desktop_lyrics.set_visible(false);
                rgmusic_platform::win::show_window(hwnd, false);
            } else {
                self.desktop_lyrics.set_locked(false);
                rgmusic_platform::win::configure_lyrics_window(hwnd, false);
                rgmusic_platform::win::show_window(hwnd, true);
                self.desktop_lyrics.set_visible(true);
                self.update_desktop_lyrics();
            }
            cx.notify();
            return;
        }
        let saved = desktop_lyrics::load_geometry();
        let geometry = saved.map(|mut geometry| {
            geometry.width = 1000.0;
            geometry.height = 130.0;
            geometry
        }).unwrap_or_else(|| {
            let display = cx.primary_display().map(|display| display.bounds());
            let (display_width, display_height, origin_x, origin_y) = display
                .map(|bounds| {
                    (
                        bounds.size.width.as_f32(),
                        bounds.size.height.as_f32(),
                        bounds.origin.x.as_f32(),
                        bounds.origin.y.as_f32(),
                    )
                })
                .unwrap_or((1920.0, 1080.0, 0.0, 0.0));
            let width = (display_width - 120.0).min(1000.0);
            let height = 130.0;
            desktop_lyrics::LyricsGeometry {
                x: origin_x + (display_width - width) / 2.0,
                y: origin_y + display_height - 240.0,
                width,
                height,
            }
        });
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: point(px(geometry.x), px(geometry.y)),
                size: size(px(geometry.width), px(geometry.height)),
            })),
            titlebar: Some(TitlebarOptions {
                title: Some("桌面歌词".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            focus: false,
            show: true,
            kind: WindowKind::Normal,
            is_movable: true,
            is_resizable: true,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let shared = self.desktop_lyrics.clone();
        self.desktop_opening = true;
        let task = cx.open_window(options, move |window, cx| {
            cx.new(|cx| DesktopLyricsView::new(shared, window, cx))
        });
        cx.spawn(async move |this, cx| {
            match task.await {
                Ok(handle) => {
                    let _ = this.update(cx, |this, cx| {
                        this.desktop_handle = Some(handle);
                        this.desktop_opening = false;
                        let hwnd = this.desktop_lyrics.hwnd();
                        if hwnd != 0 {
                            rgmusic_platform::win::configure_lyrics_window(
                                hwnd,
                                this.desktop_lyrics.locked(),
                            );
                        }
                        this.update_desktop_lyrics();
                        cx.notify();
                    });
                }
                Err(error) => {
                    log::error!("[dlyrics] open failed: {error}");
                    let _ = this.update(cx, |this, cx| {
                        this.desktop_opening = false;
                        this.show_toast(format!("桌面歌词打开失败：{error}").into());
                        cx.notify();
                    });
                }
            }
        })
        .detach();
    }

    fn toggle_mini(&mut self, window: &mut Window, _cx: &mut Context<Self>) {
        if self.mini_mode {
            self.mini_mode = false;
            if let Some(geometry) = self.normal_geometry.take() {
                window.resize(size(px(geometry.width), px(geometry.height)));
                #[cfg(windows)]
                rgmusic_platform::win::set_window_rect(
                    self.hwnd,
                    geometry.x,
                    geometry.y,
                    geometry.width,
                    geometry.height,
                );
            }
        } else {
            self.normal_geometry = Some(self.geometry);
            self.mini_mode = true;
            window.resize(size(px(460.0), px(148.0)));
        }
    }

    fn cycle_quality(&mut self, source: OnlineSource) {
        let current = self
            .settings
            .as_ref()
            .map(|settings| match source {
                OnlineSource::Netease => settings.quality_netease.as_str(),
                OnlineSource::Qq => settings.quality_qq.as_str(),
                OnlineSource::Kugou => settings.quality_kugou.as_str(),
                _ => settings.quality.as_str(),
            })
            .unwrap_or("standard");
        let options: &[&str] = match source {
            OnlineSource::Qq => &["standard", "high", "lossless", "hires"],
            OnlineSource::Bilibili | OnlineSource::Navidrome => &["standard"],
            _ => &["standard", "high", "lossless"],
        };
        let index = options.iter().position(|item| *item == current).unwrap_or(0);
        let next = options[(index + 1) % options.len()];
        if let Some(core) = &self.core {
            core.set_quality(source, next.to_string());
        }
        self.show_toast(format!("{} 音质：{}", source.short(), next).into());
    }

    fn set_theme_style(&mut self, style: ThemeStyle) {
        self.theme = self.theme.with_style(style);
        self.theme.save();
        self.show_toast(format!("{}{}", "主题风格：", style.label()).into());
    }

    fn set_skin(&mut self, skin: Option<Skin>) {
        if self.custom_skin.is_some() {
            self.custom_skin = None;
            AppearancePrefs::update(|prefs| prefs.custom_skin = None);
        }
        self.theme = self.theme.with_skin(skin);
        self.theme.save();
        let message = match skin {
            Some(skin) => format!("{}{}", "皮肤：", skin.label()),
            None => "已关闭皮肤".to_string(),
        };
        self.show_toast(message.into());
    }

    fn set_accent(&mut self, argb: Option<u32>) {
        self.theme = match argb {
            Some(argb) => self.theme.with_accent(argb),
            None => self.theme.reset_accent(),
        };
        self.theme.save();
        self.show_toast("强调色已更新".into());
    }

    fn set_skin_opacity(&mut self, opacity: u8) {
        self.skin_opacity = opacity.clamp(30, 100);
        AppearancePrefs::update(|prefs| prefs.skin_opacity = self.skin_opacity);
    }

    fn toggle_skin_fx(&mut self) {
        self.fx_enabled = !self.fx_enabled;
        AppearancePrefs::update(|prefs| prefs.fx_enabled = self.fx_enabled);
        if let Some(core) = &self.core {
            core.set_fx_enabled(self.fx_enabled);
        }
    }

    fn choose_custom_skin(&mut self) {
        #[cfg(windows)]
        {
            let picked = rfd::FileDialog::new()
                .add_filter("Image", &["png", "jpg", "jpeg", "webp", "bmp"])
                .pick_file();
            if let Some(path) = picked {
                if let Some(core) = &self.core {
                    core.prepare_skin_image_async(path.to_string_lossy().into_owned());
                } else {
                    self.custom_skin = Some(path.to_string_lossy().into_owned());
                    self.theme.skin = None;
                    self.theme.save();
                    AppearancePrefs::update(|prefs| {
                        prefs.custom_skin = self.custom_skin.clone();
                        prefs.skin = None;
                    });
                    self.show_toast("自定义皮肤已应用".into());
                }
            }
        }
    }

    fn clear_custom_skin(&mut self) {
        self.custom_skin = None;
        AppearancePrefs::update(|prefs| prefs.custom_skin = None);
        self.show_toast("已关闭皮肤".into());
    }

    /// Resolve an embedded or custom background texture through the bounded cache.
    fn cached_image(&self, key: &str, format: ImageFormat, bytes: &[u8]) -> Arc<Image> {
        if let Some(image) = self.textures.get(key) {
            return image;
        }
        let image = Arc::new(Image::from_bytes(format, bytes.to_vec()));
        self.textures.insert(key, image.clone());
        image
    }

    fn background_image(&self) -> Option<(Arc<Image>, f32)> {
        if let Some(path) = &self.custom_skin {
            if let Ok(bytes) = std::fs::read(path) {
                let format = match path.rsplit('.').next().map(|s| s.to_ascii_lowercase()).as_deref() {
                    Some("png") => ImageFormat::Png,
                    Some("jpg") | Some("jpeg") => ImageFormat::Jpeg,
                    Some("bmp") => ImageFormat::Bmp,
                    _ => ImageFormat::Webp,
                };
                let image = self.cached_image(&format!("custom:{path}"), format, &bytes);
                return Some((image, 1.0));
            }
        }
        let skin = self.theme.skin?;
        let (bytes, format) = assets::skin_art(skin);
        let image = self.cached_image(&assets::skin_thumb_key(skin), format, bytes);
        Some((image, self.skin_opacity as f32 / 100.0))
    }

    fn apply_eq_preset(&mut self, preset: usize) {
        let gains: [f32; 10] = match preset {
            0 => [0.0; 10],
            1 => [3.0, 2.0, 1.0, 0.0, -1.0, 0.0, 1.0, 2.0, 3.0, 3.0],
            2 => [5.0, 4.0, 2.0, 0.0, -1.0, -1.0, 1.0, 3.0, 4.0, 5.0],
            3 => [-2.0, -1.0, 0.0, 1.0, 3.0, 3.0, 2.0, 1.0, 0.0, -1.0],
            _ => [6.0, 5.0, 3.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0],
        };
        self.eq_enabled = true;
        if let Some(core) = &self.core {
            core.set_eq(gains, true);
        }
        self.show_toast("均衡器已应用".into());
    }

    fn cycle_speed(&mut self) {
        let next = match self.speed {
            s if s < 1.25 => 1.25,
            s if s < 1.5 => 1.5,
            s if s < 2.0 => 2.0,
            _ => 1.0,
        };
        self.speed = next;
        if let Some(core) = &self.core {
            let _ = core.set_speed(next);
        }
        self.show_toast(format!("播放速度 {next:.2}×").into());
    }

    fn open_tag_editor(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(track) = self.data.tracks.get(index) else {
            return;
        };
        if track.is_demo {
            self.show_toast("Demo 曲目没有可编辑的本地标签".into());
            return;
        }
        let (id, title, artist, album, album_artist, track_no, year, _theme) = (
            track.id,
            track.title.to_string(),
            track.artist.to_string(),
            track.album.to_string(),
            track.album_artist.clone(),
            track.track_no,
            track.year,
            self.theme,
        );
        let title_input = cx.new(|cx| {
            TextInput::new("标题", &title, cx, |_, _, _| {}, |_, _, _| {})
        });
        let artist_input = cx.new(|cx| {
            TextInput::new("歌手", &artist, cx, |_, _, _| {}, |_, _, _| {})
        });
        let album_input = cx.new(|cx| {
            TextInput::new("专辑", &album, cx, |_, _, _| {}, |_, _, _| {})
        });
        self.tag_modal = Some(TagEditState {
            id,
            album_artist,
            track_no,
            year,
            title: title_input,
            artist: artist_input,
            album: album_input,
        });
    }

        fn queue_reorder(&mut self, from: usize, to: usize) {
            reorder_queue(&mut self.queue, &mut self.queue_pos, from, to);
            self.rebuild_shuffle_order();
        }

        fn queue_move(&mut self, pos: usize, delta: isize) {
        if self.queue.len() < 2 {
            return;
        }
        let target = pos as isize + delta;
        if target < 0 || target >= self.queue.len() as isize {
            return;
        }
        let target = target as usize;
        self.queue.swap(pos, target);
        if self.queue_pos == pos {
            self.queue_pos = target;
        } else if self.queue_pos == target {
            self.queue_pos = pos;
        }
        self.rebuild_shuffle_order();
    }

    fn queue_remove(&mut self, pos: usize) {
        if pos >= self.queue.len() {
            return;
        }
        self.queue.remove(pos);
        if pos < self.queue_pos {
            self.queue_pos = self.queue_pos.saturating_sub(1);
        } else if pos == self.queue_pos {
            self.queue_pos = self.queue_pos.min(self.queue.len().saturating_sub(1));
        }
        self.rebuild_shuffle_order();
    }

    fn batch_like(&mut self, liked: bool) {
        if self.selected.is_empty() {
            self.show_toast("请先选择曲目".into());
            return;
        }
        let ids: Vec<i64> = self.selected.iter().copied().collect();
        if let Some(core) = &self.core {
            let library_ids: Vec<i64> = ids.iter().copied().filter(|id| *id > 0).collect();
            if !library_ids.is_empty() {
                core.like_tracks(&library_ids, liked);
            }
        }
        for track in &mut self.data.tracks {
            if self.selected.contains(&track.id) {
                track.liked = liked;
            }
        }
        self.show_toast(
            format!(
                "已{}喜欢 {} 首",
                if liked { "添加" } else { "取消" },
                ids.len()
            )
            .into(),
        );
    }

    fn toggle_like(&mut self, index: usize) {        if index >= self.data.tracks.len() {
            return;
        }
        let track = &mut self.data.tracks[index];
        track.liked = !track.liked;
        let (id, liked, demo) = (track.id, track.liked, track.is_demo);
        if !demo {
            if let Some(core) = &self.core {
                core.like_track(id, liked);
            }
        }
    }

    fn save_session(&self) {
        let Some(core) = &self.core else {
            return;
        };
        let track_id = self
            .current_track()
            .filter(|t| !t.is_demo && t.id > 0)
            .map(|t| t.id);
        play_session::save(
            core.app_data(),
            &PlaySession {
                track_id,
                pos_ms: self.progress_ms,
                volume: self.volume,
                speed: self.speed,
                shuffle: self.shuffle,
                repeat: if self.repeat_one { 2 } else if self.repeat { 1 } else { 0 },
                was_playing: self.playing,
            },
        );
    }

    fn open_folder_picker(&mut self) {
        #[cfg(windows)]
        {
            let tx = self.folder_tx.clone();
            std::thread::spawn(move || {
                if let Some(path) = rfd::FileDialog::new()
                    .set_title("选择音乐文件夹")
                    .pick_folder()
                {
                    let _ = tx.send_blocking(path);
                }
            });
        }
        #[cfg(not(windows))]
        {
            self.show_toast("当前平台暂不支持文件夹选择".into());
        }
    }

    fn push_media_update(&self) {
        if let Some(track) = self.current_track() {
            let _ = self.media_tx.send_blocking(MediaMsg::Update {
                title: track.title.to_string(),
                artist: track.artist.to_string(),
                album: track.album.to_string(),
                duration_ms: track.duration_ms,
                playing: self.playing,
                pos_ms: self.progress_ms,
                cover: None,
            });
        } else if let Some(track) = &self.online_current {
            let _ = self.media_tx.send_blocking(MediaMsg::Update {
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                duration_ms: track.duration_ms,
                playing: self.playing,
                pos_ms: self.progress_ms,
                cover: None,
            });
        }
    }

    fn filtered_indices(&self) -> Vec<usize> {
        let q = self.query.trim().to_lowercase();
        let playlist_ids = match self.nav {
            Nav::Playlist(id) => self
                .data
                .playlists
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.track_ids.clone()),
            _ => None,
        };
        let mut indices: Vec<usize> = self
            .data
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                let nav_ok = match self.nav {
                    Nav::Library | Nav::NowPlaying | Nav::Online | Nav::Sources
                    | Nav::Recognize | Nav::Downloads | Nav::Settings => !t.missing,
                    Nav::Favorites => t.liked,
                    Nav::Recent => t.last_played > 0,
                    Nav::Playlist(_) => playlist_ids
                        .as_ref()
                        .map(|ids| ids.is_empty() || ids.contains(&t.id))
                        .unwrap_or(true),
                };
                nav_ok
                    && (q.is_empty()
                        || t.title.to_lowercase().contains(&q)
                        || t.artist.to_lowercase().contains(&q)
                        || t.album.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        if self.nav == Nav::Recent && self.sort == SortMode::Default {
            indices.sort_by(|a, b| {
                self.data.tracks[*b]
                    .last_played
                    .cmp(&self.data.tracks[*a].last_played)
            });
        }
        match self.sort {
            SortMode::Default => {}
            SortMode::Title => indices.sort_by(|a, b| {
                self.data.tracks[*a]
                    .title
                    .to_lowercase()
                    .cmp(&self.data.tracks[*b].title.to_lowercase())
            }),
            SortMode::Artist => indices.sort_by(|a, b| {
                self.data.tracks[*a]
                    .artist
                    .to_lowercase()
                    .cmp(&self.data.tracks[*b].artist.to_lowercase())
            }),
            SortMode::Duration => indices.sort_by_key(|i| self.data.tracks[*i].duration_ms),
        }
        indices
    }

    fn on_play_pause(&mut self, _: &PlayPause, _window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_play();
        cx.notify();
    }
    fn on_next(&mut self, _: &NextTrack, _window: &mut Window, cx: &mut Context<Self>) {
        self.next_track(false);
        cx.notify();
    }
    fn on_prev(&mut self, _: &PrevTrack, _window: &mut Window, cx: &mut Context<Self>) {
        self.prev_track();
        cx.notify();
    }
    fn on_volume_up(&mut self, _: &VolumeUp, _window: &mut Window, cx: &mut Context<Self>) {
        self.change_volume(self.volume + 0.05);
        cx.notify();
    }
    fn on_volume_down(&mut self, _: &VolumeDown, _window: &mut Window, cx: &mut Context<Self>) {
        self.change_volume(self.volume - 0.05);
        cx.notify();
    }
    fn on_toggle_sidebar(&mut self, _: &ToggleSidebar, _window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar_open = !self.sidebar_open;
        cx.notify();
    }
    fn on_focus_search(&mut self, _: &FocusSearch, window: &mut Window, cx: &mut Context<Self>) {
        self.search.read(cx).handle().focus(window, cx);
        cx.notify();
    }
    fn on_settings(&mut self, _: &OpenSettings, _window: &mut Window, cx: &mut Context<Self>) {
        self.nav = Nav::Settings;
        if let Some(core) = &self.core {
            core.cache_stats();
            core.load_settings();
        }
        cx.notify();
    }
    fn on_toggle_theme(&mut self, _: &ToggleTheme, _window: &mut Window, cx: &mut Context<Self>) {
        self.theme = self.theme.toggle();
        self.theme.save();
        self.show_toast("主题已切换".into());
        cx.notify();
    }
    fn on_close_overlay(&mut self, _: &CloseOverlay, _window: &mut Window, cx: &mut Context<Self>) {
        self.sort_open = false;
        self.import_modal = false;
        self.tag_modal = None;
        self.delete_confirm = None;
        self.queue_open = false;
        self.context_menu = None;
        self.clear_online_qr();
        cx.notify();
    }
    fn on_quit(&mut self, _: &QuitApp, _window: &mut Window, cx: &mut Context<Self>) {
        self.save_session();
        self.clear_online_qr();
        cx.quit();
    }

    fn spectrum_at(&self, index: usize) -> f32 {
        let len = self.spectrum.len();
        if len == 0 {
            return 0.0;
        }
        self.spectrum[(index * 3) % len].clamp(0.0, 1.0)
    }

    fn spectrum_energy(&self) -> f32 {
        if self.spectrum.is_empty() {
            return 0.0;
        }
        let sum: f32 = self.spectrum.iter().take(24).sum();
        (sum / self.spectrum.len().min(24) as f32).clamp(0.0, 1.0)
    }

    fn render_background_art(&self) -> AnyElement {
        let Some((image, opacity)) = self.background_image() else {
            return div().into_any_element();
        };
        let t = self.theme;
        div()
            .absolute()
            .size_full()
            .child(
                div()
                    .size_full()
                    .opacity(opacity)
                    .child(img(ImageSource::Image(image)).size_full().object_fit(ObjectFit::Cover)),
            )
            .child(div().size_full().bg(t.skin_scrim()).opacity(0.32))
            .into_any_element()
    }

    /// Audio-reactive + style signature layer. `spectrum` is refreshed by the
    /// `fx://spectrum` snapshot at ~30fps, so this only reads cached floats.
    fn render_visual_fx(&self) -> AnyElement {
        if !self.fx_enabled {
            return div().into_any_element();
        }
        let t = self.theme;
        let energy = self.spectrum_energy();
        let skin = self.theme.skin;
        let active_style_fx = skin.is_none() && self.custom_skin.is_none();

        if active_style_fx {
            if t.is_liquid() {
                let glow = px(220.0 + energy * 140.0);
                return div()
                    .absolute()
                    .size_full()
                    .child(
                        div()
                            .absolute()
                            .top(px(-80.0))
                            .right(px(-60.0))
                            .size(glow)
                            .rounded_full()
                            .bg(rgba(0x22d3ee2e))
                            .opacity(0.55 + energy * 0.35),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(40.0))
                            .left(px(160.0))
                            .size(px(260.0 + energy * 90.0))
                            .rounded_full()
                            .bg(rgba(0x818cf81f))
                            .opacity(0.45 + energy * 0.3),
                    )
                    .into_any_element();
            }
            if t.is_sheep() {
                let image = self.cached_image("sheep:mountains", ImageFormat::Webp, assets::sheep_mountains(t.kind));
                return div()
                    .absolute()
                    .size_full()
                    .child(
                        div()
                            .absolute()
                            .bottom(px(80.0))
                            .right(px(-40.0))
                            .w(px(460.0))
                            .h(px(300.0))
                            .opacity(0.24 + energy * 0.16)
                            .child(img(ImageSource::Image(image)).size_full().object_fit(ObjectFit::Contain)),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(96.0))
                            .left(px(220.0))
                            .w(px(320.0))
                            .h(px(80.0))
                            .opacity(0.12 + energy * 0.14)
                            .child(svg().data(assets::sheep_waves()).size_full().text_color(t.accent)),
                    )
                    .into_any_element();
            }
            if t.is_skeuo() {
                let mut bars: Vec<AnyElement> = Vec::new();
                for i in 0..12 {
                    let value = self.spectrum_at(i);
                    bars.push(
                        div()
                            .w(px(6.0))
                            .h(px(6.0 + value * 34.0))
                            .rounded(px(2.0))
                            .bg(t.accent)
                            .into_any_element(),
                    );
                }
                return div()
                    .absolute()
                    .right(px(28.0))
                    .bottom(px(112.0))
                    .flex()
                    .items_end()
                    .gap(px(3.0))
                    .opacity(0.22)
                    .children(bars)
                    .into_any_element();
            }
            return div().into_any_element();
        }

        let count = if skin == Some(Skin::Vinyl) { 36 } else { 24 };
        let mut bars: Vec<AnyElement> = Vec::new();
        for i in 0..count {
            let value = self.spectrum_at(i);
            bars.push(
                div()
                    .w(if skin == Some(Skin::Vinyl) { px(8.0) } else { px(3.0) })
                    .h(px(6.0 + value * if skin == Some(Skin::Vinyl) { 96.0 } else { 42.0 }))
                    .rounded_full()
                    .bg(if skin == Some(Skin::Vinyl) {
                        rgba(0xffb066cc)
                    } else {
                        t.accent
                    })
                    .into_any_element(),
            );
        }
        let reactive = skin.map(Skin::supports_fx).unwrap_or(self.custom_skin.is_some());
        div()
            .absolute()
            .right(px(28.0))
            .bottom(px(110.0))
            .flex()
            .items_end()
            .gap(px(if skin == Some(Skin::Vinyl) { 4.0 } else { 3.0 }))
            .opacity(if reactive { 0.34 } else { 0.16 + energy * 0.18 })
            .children(bars)
            .into_any_element()
    }

    fn render_theme_crest(&self, size: f32) -> AnyElement {
        let t = self.theme;
        if t.is_sheep() {
            let image = self.cached_image("sheep:emblem", ImageFormat::Webp, assets::sheep_emblem(t.kind));
            return div()
                .size(px(size))
                .rounded(px(8.0))
                .overflow_hidden()
                .child(img(ImageSource::Image(image)).size_full().object_fit(ObjectFit::Cover))
                .into_any_element();
        }
        if t.is_skeuo() {
            return div()
                .size(px(size))
                .rounded_full()
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(rgba(0x6b5540), 0.0),
                    linear_color_stop(rgba(0x2a1f16), 1.0),
                ))
                .border_1()
                .border_color(rgba(0xd6a24a))
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgba(0xf3d493))
                .text_size(px(size * 0.5))
                .child("♪")
                .into_any_element();
        }
        div()
            .size(px(size))
            .rounded(if t.is_liquid() { px(12.0) } else { px(8.0) })
            .bg(if t.is_liquid() {
                linear_gradient(
                    135.0,
                    linear_color_stop(t.accent, 0.0),
                    linear_color_stop(rgba(0x818cf8), 1.0),
                )
            } else {
                t.accent.into()
            })
            .flex()
            .items_center()
            .justify_center()
            .text_color(t.accent_text)
            .text_size(px(size * 0.54))
            .child("♪")
            .into_any_element()
    }

    fn render_titlebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        div()
            .flex()
            .items_center()
            .h(t.title_h())
            .w_full()
            .px(px(12.0))
            .bg(if t.is_liquid() {
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0x9be7ff38), 0.0),
                    linear_color_stop(rgba(0x818cf81a), 1.0),
                )
            } else if t.is_skeuo() {
                linear_gradient(
                    90.0,
                    linear_color_stop(t.bg_elevated, 0.0),
                    linear_color_stop(t.bg_soft, 1.0),
                )
            } else {
                t.bg.into()
            })
            .border_b_1()
            .border_color(if t.is_liquid() { t.border_strong } else { t.border })
            .child(
                div()
                    .id("titlebar-drag")
                    .flex()
                    .items_center()
                    .gap_2()
                    .h_full()
                    .flex_1()
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.start_window_move();
                    })
                    .child(self.render_theme_crest(24.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(t.text)
                            .child("RGmusic"),
                    )
                    .child(ui::chip("GPUI · P6", t, true)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(
                        ui::icon_button("tb-theme", "◐", t, false, 30.0, 15.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.theme = this.theme.toggle();
                                this.theme.save();
                                this.show_toast("主题已切换".into());
                                cx.notify();
                            })),
                    )
                    .child(
                        ui::icon_button("tb-settings", "⚙", t, false, 30.0, 15.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = Nav::Settings;
                                cx.notify();
                            })),
                    )
                    .child(div().w(px(6.0)))
                    .child(
                        ui::icon_button("tb-min", "–", t, false, 34.0, 16.0)
                            .on_click(|_, window, _| window.minimize_window()),
                    )
                    .child(
                        ui::icon_button("tb-max", "□", t, false, 34.0, 13.0)
                            .on_click(|_, window, _| window.zoom_window()),
                    )
                    .child(
                        ui::icon_button("tb-close", "✕", t, false, 34.0, 13.0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.on_window_close_requested(window, cx) {
                                    cx.quit();
                                } else {
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .into_any_element()
    }

    fn nav_item(&self, id: &'static str, label: &str, glyph: &str, nav: Nav, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let t = self.theme;
        let active = self.nav == nav;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_3()
            .h(px(36.0))
            .px(px(10.0))
            .rounded(t.r_sm())
            .bg(if active { t.bg_active } else { t.bg_sidebar })
            .text_color(if active { t.accent } else { t.text_secondary })
            .text_size(px(13.0))
            .cursor_pointer()
            .hover(|s| s.bg(t.bg_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.nav = nav;
                this.context_menu = None;
                cx.notify();
            }))
            .child(div().w(px(18.0)).flex().justify_center().child(glyph.to_string()))
            .child(label.to_string())
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
                let mut navs: Vec<Stateful<gpui::Div>> = Vec::new();
        navs.push(self.nav_item("nav-lib", "本地曲库", "▤", Nav::Library, cx));
        navs.push(self.nav_item("nav-now", "正在播放", "▶", Nav::NowPlaying, cx));
        navs.push(self.nav_item("nav-online", "在线曲库", "◎", Nav::Online, cx));
        navs.push(self.nav_item("nav-sources", "音源", "⛁", Nav::Sources, cx));
        navs.push(self.nav_item("nav-recognize", "听歌识曲", "◉", Nav::Recognize, cx));
        navs.push(self.nav_item("nav-downloads", "下载管理", "↓", Nav::Downloads, cx));

        let mut playlists: Vec<Stateful<gpui::Div>> = Vec::new();
        for p in &self.data.playlists {
            let id = p.id;
            let label = p.name.to_string();
            let nav = Nav::Playlist(id);
            let active = self.nav == nav;
            playlists.push(
                div()
                    .id(SharedString::from(format!("pl-{id}")))
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(t.r_sm())
                    .bg(if active { t.bg_active } else { t.bg_sidebar })
                    .text_color(if active { t.accent } else { t.text_secondary })
                    .text_size(px(12.5))
                    .cursor_pointer()
                    .hover(|s| s.bg(t.bg_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.nav = nav;
                        cx.notify();
                    }))
                    .child(label)
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.text_muted)
                            .child(format!("{}", p.count)),
                    ),
            );
        }

        div()
            .flex()
            .flex_col()
            .w(t.sidebar_w())
            .h_full()
            .bg(if t.is_liquid() {
                linear_gradient(
                    180.0,
                    linear_color_stop(t.bg_sidebar, 0.0),
                    linear_color_stop(rgba(0x22d3ee12), 1.0),
                )
            } else {
                t.bg_sidebar.into()
            })
            .border_r_1()
            .border_color(if t.is_liquid() || t.is_skeuo() { t.border_strong } else { t.border })
            .px(px(10.0))
            .py(px(12.0))
            .gap_1()
            .when(t.is_sheep(), |s| {
                s.child(
                    div()
                        .flex()
                        .justify_center()
                        .pb(px(6.0))
                        .child(
                            div()
                                .w(px(92.0))
                                .h(px(46.0))
                                .overflow_hidden()
                                .child(
                                    img(ImageSource::Image(self.cached_image(
                                        "sheep:emblem",
                                        ImageFormat::Webp,
                                        assets::sheep_emblem(t.kind),
                                    )))
                                    .size_full()
                                    .object_fit(ObjectFit::Contain),
                                ),
                        ),
                )
            })
            .children(navs)
            .child(div().h(px(10.0)))
            .child(ui::divider(t))
            .child(
                div()
                    .px(px(10.0))
                    .pt(px(8.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child("我的音乐"),
            )
            .child(self.nav_item("nav-fav", "我喜欢", "♥", Nav::Favorites, cx))
            .child(self.nav_item("nav-recent", "最近播放", "◷", Nav::Recent, cx))
            .child(div().h(px(10.0)))
            .child(ui::divider(t))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .pt(px(8.0))
                    .pb(px(4.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.text_muted)
                            .child("歌单"),
                    )
                    .child(
                        div()
                            .text_size(px(15.0))
                            .text_color(t.text_muted)
                            .child("+"),
                    ),
            )
            .children(playlists)
            .child(div().flex_1())
            .child(self.nav_item("nav-settings", "设置", "⚙", Nav::Settings, cx))
            .into_any_element()
    }

    fn render_library_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
                let subtitle = format!(
            "{} 首曲目{}",
            self.filtered_indices().len(),
            if self.data.demo { " · Demo" } else { "" }
        );
        let title = match self.nav {
            Nav::Favorites => "我喜欢".to_string(),
            Nav::Recent => "最近播放".to_string(),
            Nav::Playlist(id) => self
                .data
                .playlists
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.name.to_string())
                .unwrap_or_else(|| "本地曲库".to_string()),
            _ => "本地曲库".to_string(),
        };
        let first_index = self.filtered_indices().first().copied();
        let scan = self.scan;
        let selection_mode = self.selection_mode;
        let selected_count = self.selected.len();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(26.0))
                                    .text_color(t.text)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(t.text_muted)
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button("lib-play", format!("▶  {}", "播放全部"), t, ui::ButtonKind::Primary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(index) = first_index {
                                            this.play_index(index);
                                        } else {
                                            this.show_toast("当前列表没有可播放曲目".into());
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button("lib-shuffle", format!("⇄  {}", "随机播放"), t, ui::ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_shuffle(cx);
                                    })),
                            )
                            .child(
                                ui::button("lib-import", "导入", t, ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.import_modal = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button("lib-select", if self.selection_mode { "完成" } else { "多选" }, t, ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.selection_mode = !this.selection_mode;
                                        if !this.selection_mode {
                                            this.selected.clear();
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(scan.is_some(), move |this| {
                let scan = scan.unwrap();
                let pct = if scan.total == 0 {
                    0.0
                } else {
                    (scan.done as f32 / scan.total as f32).clamp(0.0, 1.0)
                };
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(t.r_sm())
                        .bg(t.accent_soft)
                        .text_size(px(12.0))
                        .text_color(t.accent)
                        .child(if scan.active {
                            format!("正在扫描 {}/{}", scan.done, scan.total)
                        } else {
                            format!("扫描完成 · {} 首", scan.total)
                        })
                        .child(
                            div()
                                .flex_1()
                                .h(px(4.0))
                                .rounded_full()
                                .bg(t.bg_elevated)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(pct))
                                        .rounded_full()
                                        .bg(t.accent),
                                ),
                        ),
                )
            })
            .when(selection_mode, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px(px(12.0))
                        .py(px(8.0))
                        .rounded(t.r_sm())
                        .bg(t.bg_elevated)
                        .border_1()
                        .border_color(t.border)
                        .text_size(px(12.0))
                        .text_color(t.text_secondary)
                        .child(format!("已选 {selected_count} 首"))
                        .child(
                            ui::button("sel-all", "全选", t, ui::ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let ids: Vec<i64> = this
                                        .filtered_indices()
                                        .iter()
                                        .filter_map(|i| this.data.tracks.get(*i).map(|t| t.id))
                                        .collect();
                                    this.selected = ids.into_iter().collect();
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::button("sel-like", "喜欢", t, ui::ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.batch_like(true);
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::button("sel-unlike", "取消喜欢", t, ui::ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.batch_like(false);
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::button("sel-delete", "删除", t, ui::ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.selected.is_empty() {
                                        this.delete_confirm = Some(this.selected.iter().copied().collect());
                                    }
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::button("sel-clear", "清空", t, ui::ButtonKind::Ghost)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected.clear();
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_1()
                            .h(px(38.0))
                            .px(px(10.0))
                            .rounded(t.r_sm())
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border)
                            .child(div().text_color(t.text_muted).child("⌕"))
                            .child(
                                div()
                                    .flex_1()
                                    .ml(px(6.0))
                                    .child(self.search.clone()),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                ui::button("lib-sort", format!("{}  ▾", self.sort.label()), t, ui::ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sort_open = !this.sort_open;
                                        cx.notify();
                                    })),
                            )
                            .when(self.sort_open, |this| {
                                this.child(
                                    deferred(
                                        anchored()
                                            .anchor(Anchor::TopRight)
                                            .snap_to_window_with_margin(px(8.0))
                                            .child(
                                                ui::menu_panel(t, 150.0)
                                                    .child(
                                                        ui::menu_item("sort-def", "默认排序", t, false)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.sort = SortMode::Default;
                                                                this.sort_open = false;
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        ui::menu_item("sort-title", "按标题", t, false)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.sort = SortMode::Title;
                                                                this.sort_open = false;
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        ui::menu_item("sort-artist", "按歌手", t, false)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.sort = SortMode::Artist;
                                                                this.sort_open = false;
                                                                cx.notify();
                                                            })),
                                                    )
                                                    .child(
                                                        ui::menu_item("sort-dur", "按时长", t, false)
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.sort = SortMode::Duration;
                                                                this.sort_open = false;
                                                                cx.notify();
                                                            })),
                                                    ),
                                            ),
                                    )
                                    .priority(10),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }

    fn render_table_header(&self) -> AnyElement {
        let t = self.theme;
                div()
            .flex()
            .items_center()
            .h(px(32.0))
            .px(px(10.0))
            .border_b_1()
            .border_color(t.border)
            .text_size(px(11.5))
            .text_color(t.text_muted)
            .child(div().w(px(38.0)).child("#"))
            .child(div().flex_1().child("标题"))
            .child(div().w(px(150.0)).child("歌手"))
            .child(div().w(px(170.0)).child("专辑"))
            .child(div().w(px(64.0)).text_align(gpui::TextAlign::Right).child("时长"))
            .child(div().w(px(36.0)))
            .child(div().w(px(36.0)))
            .into_any_element()
    }

    fn render_track_row(
        &self,
        index: usize,
        track_index: usize,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let track = &self.data.tracks[track_index];
        let is_current = self.current == Some(track_index);
        let playing = is_current && self.playing;
        let row_id = format!("track-{track_index}");
        let track_id = track.id;
        let menu_open = self.context_menu == Some(track_id);
        let is_selected = self.selected.contains(&track_id);
        let title_color = if is_current { t.accent } else { t.text };
        let subtitle_color = if is_current { t.accent } else { t.text_muted };
        let cover_path = (!track.cover.is_empty() && std::path::Path::new(&track.cover).is_file())
            .then(|| PathBuf::from(&track.cover));
        div()
            .id(SharedString::from(row_id))
            .relative()
            .flex()
            .items_center()
            .h(px(48.0))
            .px(px(10.0))
            .border_b_1()
            .border_color(t.border)
            .bg(if is_selected {
                t.accent_soft
            } else if is_current {
                t.bg_active
            } else {
                t.bg_elevated
            })
            .text_size(px(13.0))
            .cursor_pointer()
            .hover(|s| s.bg(t.bg_hover))
            .on_click(cx.listener(move |this, _, _, cx| {
                if this.selection_mode {
                    if !this.selected.remove(&track_id) {
                        this.selected.insert(track_id);
                    }
                } else {
                    this.play_index(track_index);
                }
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, _, cx| {
                this.context_menu = Some(track_id);
                cx.notify();
            }))
            .child(
                div()
                    .w(px(38.0))
                    .flex()
                    .justify_center()
                    .text_color(if is_current { t.accent } else { t.text_muted })
                    .child(if self.selection_mode {
                        if is_selected { "✓".to_string() } else { "○".to_string() }
                    } else if playing {
                        "❚❚".to_string()
                    } else if is_current {
                        "▶".to_string()
                    } else {
                        format!("{}", index + 1)
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(if let Some(path) = cover_path.clone() {
                        div()
                            .size(px(32.0))
                            .rounded(t.r_sm())
                            .overflow_hidden()
                            .child(img(path).size(px(32.0)).object_fit(ObjectFit::Cover))
                            .into_any_element()
                    } else {
                        div()
                            .size(px(32.0))
                            .rounded(t.r_sm())
                            .bg(if is_current { t.accent } else { t.accent_soft })
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(if is_current { t.accent_text } else { t.accent })
                            .text_size(px(14.0))
                            .child("♪")
                            .into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .pr(px(12.0))
                            .overflow_hidden()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(title_color)
                                    .child(track.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(subtitle_color)
                                    .child(track.quality.clone()),
                            ),
                    ),
            )
            .child(
                div()
                    .w(px(150.0))
                    .text_color(t.text_secondary)
                    .child(track.artist.clone()),
            )
            .child(
                div()
                    .w(px(170.0))
                    .text_color(t.text_muted)
                    .child(track.album.clone()),
            )
            .child(
                div()
                    .w(px(64.0))
                    .text_align(gpui::TextAlign::Right)
                    .text_color(t.text_muted)
                    .child(track.duration_text()),
            )
            .child(
                div()
                    .w(px(36.0))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .id(SharedString::from(format!("like-{track_index}")))
                            .text_color(if track.liked { t.danger } else { t.text_muted })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_like(track_index);
                                cx.notify();
                            }))
                            .child(if track.liked { "♥" } else { "♡" }),
                    ),
            )
            .child(
                div()
                    .id(SharedString::from(format!("more-{track_index}")))
                    .w(px(36.0))
                    .flex()
                    .justify_center()
                    .text_color(t.text_muted)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.context_menu = if this.context_menu == Some(track_id) {
                            None
                        } else {
                            Some(track_id)
                        };
                        cx.notify();
                    }))
                    .child("⋯"),
            )
            .when(menu_open, |this| {
                this.child(
                    deferred(
                        anchored()
                            .anchor(Anchor::TopRight)
                            .snap_to_window_with_margin(px(8.0))
                            .child(
                                ui::menu_panel(t, 170.0)
                                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                        this.context_menu = None;
                                        cx.notify();
                                    }))
                                    .child(
                                        ui::menu_item("cm-play", "播放", t, false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.play_index(track_index);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        ui::menu_item("cm-next", "下一首播放", t, false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.up_next = Some(track_id);
                                                if !this.queue.contains(&track_id) {
                                                    let at = (this.queue_pos + 1).min(this.queue.len());
                                                    this.queue.insert(at, track_id);
                                                }
                                                this.show_toast("已设为下一首播放".into());
                                                this.context_menu = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        ui::menu_item("cm-queue", "加入队列", t, false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if !this.queue.contains(&track_id) {
                                                    this.queue.push(track_id);
                                                }
                                                this.show_toast("已加入播放队列".into());
                                                this.context_menu = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(ui::divider(t))
                                    .child(
                                        ui::menu_item("cm-like", "喜欢", t, false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_like(track_index);
                                                this.context_menu = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        ui::menu_item("cm-tags", "编辑标签", t, false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.open_tag_editor(track_index, cx);
                                                this.context_menu = None;
                                                cx.notify();
                                            })),
                                    )
                                    .child(ui::divider(t))
                                    .child(
                                        ui::menu_item("cm-delete", "删除曲目（含文件）", t, false)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.delete_confirm = Some(vec![track_id]);
                                                this.context_menu = None;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .priority(20),
                )
            })
            .into_any_element()
    }

    fn render_library(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let indices = self.filtered_indices();
        let count = indices.len();
        if count == 0 {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .gap_3()
                .child(self.render_library_header(cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(div().text_size(px(30.0)).text_color(t.text_muted).child("⌕"))
                        .child(div().text_size(px(14.0)).text_color(t.text_secondary).child("这里还没有内容")),
                )
                .into_any_element();
        }
        let processor_indices = indices.clone();
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .child(self.render_library_header(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .bg(t.bg_elevated)
                    .border_1()
                    .border_color(t.border)
                    .rounded(t.r_md())
                    .overflow_hidden()
                    .child(self.render_table_header())
                    .child(
                        uniform_list(
                            "track-list",
                            count,
                            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                                range
                                    .map(|i| {
                                        let track_index = processor_indices[i];
                                        this.render_track_row(i, track_index, cx)
                                    })
                                    .collect::<Vec<_>>()
                            }),
                        )
                        .flex_1(),
                    ),
            )
            .into_any_element()
    }

    fn render_now_playing(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let online = self.online_current.clone();
        let local = self.current_track();
        if online.is_none() && local.is_none() {
            return div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(t.text_muted)
                .child("没有正在播放的曲目")
                .into_any_element();
        }
        let cover = online.as_ref().is_none().then(|| {
            local.and_then(|track| {
                (!track.cover.is_empty() && std::path::Path::new(&track.cover).is_file())
                    .then(|| PathBuf::from(&track.cover))
            })
        }).flatten();
        let title = online
            .as_ref()
            .map(|track| track.title.clone())
            .or_else(|| local.map(|track| track.title.to_string()))
            .unwrap_or_default();
        let artist = online
            .as_ref()
            .map(|track| track.artist.clone())
            .or_else(|| local.map(|track| track.artist.to_string()))
            .unwrap_or_default();
        let album = online
            .as_ref()
            .map(|track| track.album.clone())
            .or_else(|| local.map(|track| track.album.to_string()))
            .unwrap_or_default();
        let quality = online
            .as_ref()
            .map(|track| {
                if track.vip {
                    format!("在线 · {} · VIP", track.source.label())
                } else {
                    format!("在线 · {}", track.source.label())
                }
            })
            .or_else(|| local.map(|track| track.quality.to_string()))
            .unwrap_or_default();
        let liked = online
            .as_ref()
            .map(|track| self.online_liked.contains(&track.key()))
            .or_else(|| local.map(|track| track.liked))
            .unwrap_or(false);
        let current_line = self.lyric_line_index();
        let progress = self.progress_ms;
        let mut lyric_rows: Vec<AnyElement> = Vec::new();
        if let Some(payload) = &self.lyrics {
            let lines = &payload.lines;
            let start = current_line.map(|index| index.saturating_sub(4)).unwrap_or(0);
            let end = (start + 14).min(lines.len());
            for index in start..end {
                let line: &LyricLine = &lines[index];
                let is_current = current_line == Some(index);
                let row_id = format!("lyric-{index}");
                let text_el: AnyElement = if let Some(words) = &line.words {
                    let spans: Vec<AnyElement> = words
                        .iter()
                        .map(|word| {
                            let active = word.start_ms <= progress;
                            div()
                                .text_color(if active { t.accent } else { t.text_muted })
                                .child(word.text.clone())
                                .into_any_element()
                        })
                        .collect();
                    div()
                        .flex()
                        .flex_wrap()
                        .text_size(px(if is_current { 18.0 } else { 14.0 }))
                        .children(spans)
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(if is_current { 18.0 } else { 14.0 }))
                        .text_color(if is_current { t.accent } else { t.text_muted })
                        .child(line.text.clone())
                        .into_any_element()
                };
                lyric_rows.push(
                    div()
                        .id(SharedString::from(row_id))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .py(px(3.0))
                        .child(text_el)
                        .when_some(line.trans.clone(), |this, trans| {
                            this.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(if is_current { t.text_secondary } else { t.text_muted })
                                    .child(trans),
                            )
                        })
                        .into_any_element(),
                );
            }
        }
        let lyric_body: AnyElement = if !lyric_rows.is_empty() {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children(lyric_rows)
                .into_any_element()
        } else if self.lyrics_loading {
            div()
                .text_size(px(14.0))
                .text_color(t.text_muted)
                .child("正在加载歌词…")
                .into_any_element()
        } else if let Some(error) = &self.lyrics_error {
            div()
                .text_size(px(13.0))
                .text_color(t.text_muted)
                .child(format!("歌词加载失败：{error}"))
                .into_any_element()
        } else {
            div()
                .text_size(px(14.0))
                .text_color(t.text_muted)
                .child("暂无歌词（可在曲目右键菜单中手动匹配）")
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(26.0)).text_color(t.text).child("正在播放"))
                    .child(
                        ui::button("np-back", "返回曲库", t, ui::ButtonKind::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = Nav::Library;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_8()
                    .flex_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w(px(300.0))
                            .gap_3()
                            .child(
                                div()
                                    .relative()
                                    .size(px(240.0))
                                    .when(t.is_skeuo(), |s| {
                                        s.child(
                                            div()
                                                .absolute()
                                                .left(px(22.0))
                                                .top(px(10.0))
                                                .size(px(240.0))
                                                .rounded_full()
                                                .bg(linear_gradient(
                                                    135.0,
                                                    linear_color_stop(rgba(0x3d2d23), 0.0),
                                                    linear_color_stop(rgba(0x0c0908), 1.0),
                                                ))
                                                .border_1()
                                                .border_color(rgba(0x8a6f55)),
                                        )
                                    })
                                    .when(t.is_liquid(), |s| {
                                        s.child(
                                            div()
                                                .absolute()
                                                .left(px(-18.0))
                                                .top(px(-18.0))
                                                .size(px(276.0))
                                                .rounded_full()
                                                .bg(rgba(0x22d3ee33)),
                                        )
                                    })
                                    .when(t.is_sheep(), |s| {
                                        s.child(
                                            div()
                                                .absolute()
                                                .left(px(-28.0))
                                                .top(px(-28.0))
                                                .size(px(296.0))
                                                .opacity(0.32)
                                                .child(
                                                    img(ImageSource::Image(self.cached_image(
                                                        "sheep:hero",
                                                        ImageFormat::Webp,
                                                        assets::sheep_hero(t.kind),
                                                    )))
                                                    .size_full()
                                                    .object_fit(ObjectFit::Contain),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .absolute()
                                                .left(px(20.0))
                                                .top(px(20.0))
                                                .size(px(200.0))
                                                .opacity(0.18)
                                                .child(svg().data(assets::sheep_brocade()).size_full().text_color(t.accent)),
                                        )
                                    })
                                    .child(if let Some(path) = cover {
                                        div()
                                            .size(px(240.0))
                                            .rounded(t.r_md())
                                            .overflow_hidden()
                                            .border_1()
                                            .border_color(if t.is_skeuo() { t.border_strong } else { t.border })
                                            .shadow_lg()
                                            .child(img(path).size(px(240.0)).object_fit(ObjectFit::Cover))
                                            .into_any_element()
                                    } else {
                                        let fallback: AnyElement = if t.is_sheep() {
                                            div()
                                                .size(px(240.0))
                                                .rounded(t.r_md())
                                                .overflow_hidden()
                                                .child(
                                                    img(ImageSource::Image(self.cached_image(
                                                        "sheep:album",
                                                        ImageFormat::Webp,
                                                        assets::sheep_album_art(),
                                                    )))
                                                    .size_full()
                                                    .object_fit(ObjectFit::Cover),
                                                )
                                                .into_any_element()
                                        } else {
                                            div()
                                                .size(px(240.0))
                                                .rounded(t.r_md())
                                                .bg(t.accent_soft)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_size(px(64.0))
                                                .text_color(t.accent)
                                                .child("♪")
                                                .into_any_element()
                                        };
                                        fallback
                                    }),
                            )
                            .child(div().text_size(px(21.0)).text_color(t.text).child(title))
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child(artist))
                            .child(div().text_size(px(12.0)).text_color(t.text_muted).child(album))
                            .child(div().text_size(px(11.5)).text_color(t.text_muted).child(quality))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        ui::icon_button("np-like", if liked { "♥" } else { "♡" }, t, liked, 32.0, 15.0)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                if let Some(online) = this.online_current.clone() {
                                                    this.like_online_track(online);
                                                } else if let Some(index) = this.current {
                                                    this.toggle_like(index);
                                                }
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        ui::button("np-dlyrics", "桌面歌词", t, ui::ButtonKind::Secondary)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_desktop_lyrics(cx);
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        ui::button("np-reload", "刷新歌词", t, ui::ButtonKind::Ghost)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.lyrics_for = None;
                                                if let Some(track) = this.current_track() {
                                                    let id = track.id;
                                                    if id > 0 {
                                                        this.request_lyrics(id);
                                                    }
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_2()
                            .overflow_hidden()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(15.0)).text_color(t.text).child("歌词"))
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(t.text_muted)
                                            .child(self.lyrics.as_ref().and_then(|payload| payload.source.clone()).unwrap_or_default()),
                                    ),
                            )
                            .child(lyric_body),
                    ),
            )
            .into_any_element()
    }

    fn render_online_track_row(
        &self,
        index: usize,
        track: OnlineTrack,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t = self.theme;
        let key = track.key();
        let liked = self.online_liked.contains(&key);
        let play_track = track.clone();
        let like_track = track.clone();
        let download_track = track.clone();
        let source = track.source.short();
        let vip = track.vip;
        div()
            .id(SharedString::from(format!("online-row-{index}-{key}")))
            .flex()
            .items_center()
            .gap_3()
            .h(px(56.0))
            .px(px(10.0))
            .border_b_1()
            .border_color(t.border)
            .hover(|this| this.bg(t.bg_hover))
            .child(
                div()
                    .w(px(30.0))
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child(format!("{}", index + 1)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .flex_1()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_size(px(13.0)).text_color(t.text).child(track.title.clone()))
                            .when(vip, |this| {
                                this.child(
                                    div()
                                        .px(px(4.0))
                                        .rounded(t.r_sm())
                                        .bg(t.accent_soft)
                                        .text_size(px(9.5))
                                        .text_color(t.accent)
                                        .child("VIP"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(t.text_muted)
                            .child(format!("{} · {}", track.artist, track.album)),
                    ),
            )
            .child(
                div()
                    .w(px(46.0))
                    .text_size(px(10.5))
                    .text_color(t.text_muted)
                    .child(source),
            )
            .child(
                div()
                    .w(px(48.0))
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child(track.duration_text()),
            )
            .child(
                ui::icon_button(
                    SharedString::from(format!("online-like-{index}-{key}")),
                    if liked { "♥" } else { "♡" },
                    t,
                    liked,
                    28.0,
                    13.0,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.like_online_track(like_track.clone());
                    cx.notify();
                })),
            )
            .child(
                ui::icon_button(
                    SharedString::from(format!("online-dl-{index}-{key}")),
                    "↓",
                    t,
                    false,
                    28.0,
                    13.0,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.download_online_track(download_track.clone());
                    cx.notify();
                })),
            )
            .child(
                ui::button(
                    SharedString::from(format!("online-play-{index}-{key}")),
                    "播放",
                    t,
                    ui::ButtonKind::Primary,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.play_online(play_track.clone());
                    cx.notify();
                })),
            )
            .into_any_element()
    }

    fn render_online(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let sources = [
            OnlineSource::Netease,
            OnlineSource::Qq,
            OnlineSource::Kugou,
            OnlineSource::Bilibili,
        ];
        let mut results: Vec<AnyElement> = Vec::new();
        for (index, track) in self.online_tracks.iter().cloned().enumerate() {
            results.push(self.render_online_track_row(index, track, cx));
        }
        let mut cards: Vec<AnyElement> = Vec::new();
        for (index, card) in self.online_cards.iter().cloned().enumerate() {
            let card_id = card.id.clone();
            let card_for_click = card.clone();
            let cover_text = card.title.chars().next().unwrap_or('♫');
            cards.push(
                div()
                    .id(SharedString::from(format!("online-card-{index}-{card_id}")))
                    .w(px(168.0))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p(px(8.0))
                    .rounded(t.r_md())
                    .bg(t.bg_elevated)
                    .border_1()
                    .border_color(t.border)
                    .cursor_pointer()
                    .hover(|this| this.bg(t.bg_hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_online_card(card_for_click.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .h(px(96.0))
                            .w_full()
                            .rounded(t.r_sm())
                            .bg(t.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(30.0))
                            .text_color(t.accent)
                            .child(cover_text.to_string()),
                    )
                    .child(div().text_size(px(12.5)).text_color(t.text).child(card.title))
                    .child(div().text_size(px(10.5)).text_color(t.text_muted).child(card.subtitle))
                    .into_any_element(),
            );
        }
        let body: AnyElement = if self.online_section == OnlineSection::Charts
            && !self.online_cards.is_empty()
        {
            div()
                .flex()
                .flex_wrap()
                .gap_3()
                .children(cards)
                .into_any_element()
        } else if self.online_loading {
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .text_size(px(14.0))
                .text_color(t.text_muted)
                .child("正在请求在线曲库…")
                .into_any_element()
        } else if let Some(error) = &self.online_error {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .child(div().text_size(px(28.0)).text_color(t.text_muted).child("☁"))
                .child(div().text_size(px(13.0)).text_color(t.text_secondary).child(error.clone()))
                .into_any_element()
        } else if results.is_empty() {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .child(div().text_size(px(30.0)).text_color(t.text_muted).child("⌕"))
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(t.text_secondary)
                        .child("输入关键词搜索，或切换到榜单 / 推荐"),
                )
                .into_any_element()
        } else {
            div()
                .id("online-results-scroll")
                .flex()
                .flex_col()
                .flex_1()
                .overflow_y_scroll()
                .children(results)
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(div().text_size(px(26.0)).text_color(t.text).child("在线曲库"))
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(t.text_muted)
                                    .child(if self.online_total > 0 {
                                        format!("{} 条结果", self.online_total)
                                    } else {
                                        String::new()
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button("online-qr", "扫码登录网易云", t, ui::ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.create_online_qr();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button("online-refresh", "刷新", t, ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_online_charts();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(sources.iter().map(|source| {
                        let source = *source;
                        div()
                            .id(SharedString::from(format!("online-src-{}", source.key())))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_online_source(source);
                                cx.notify();
                            }))
                            .child(ui::chip(
                                source.label(),
                                t,
                                self.online_source == source,
                            ))
                    }))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("online-sec-search")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.online_section = OnlineSection::Search;
                                cx.notify();
                            }))
                            .child(ui::chip("搜索", t, self.online_section == OnlineSection::Search)),
                    )
                    .child(
                        div()
                            .id("online-sec-charts")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_online_charts();
                                cx.notify();
                            }))
                            .child(ui::chip("榜单", t, self.online_section == OnlineSection::Charts)),
                    )
                    .child(
                        div()
                            .id("online-sec-rec")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.load_online_recommend();
                                cx.notify();
                            }))
                            .child(ui::chip("推荐", t, self.online_section == OnlineSection::Recommend)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_1()
                            .h(px(38.0))
                            .px(px(10.0))
                            .rounded(t.r_sm())
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border)
                            .child(div().text_color(t.text_muted).child("⌕"))
                            .child(div().flex_1().ml(px(6.0)).child(self.online_search.clone())),
                    )
                    .child(
                        ui::button("online-search-btn", "搜索", t, ui::ButtonKind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_online_search();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(t.text)
                    .child(if self.online_cards_title.is_empty() {
                        "搜索结果".to_string()
                    } else {
                        self.online_cards_title.clone()
                    }),
            )
            .child(body)
            .into_any_element()
    }

    fn render_downloads(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, track) in self.online_downloads.iter().cloned().enumerate() {
            rows.push(self.render_online_track_row(index, track, cx));
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(26.0)).text_color(t.text).child("下载管理"))
                    .child(
                        ui::button("dl-refresh", "刷新列表", t, ui::ButtonKind::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(core) = &this.core {
                                    core.online_download_list();
                                }
                                cx.notify();
                            })),
                    ),
            )
            .when(!self.download_label.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p(px(12.0))
                        .rounded(t.r_sm())
                        .bg(t.bg_elevated)
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .child(format!(
                                    "正在下载：{}  {:.0}%",
                                    self.download_label,
                                    self.download_pct * 100.0
                                )),
                        )
                        .child(
                            div()
                                .h(px(5.0))
                                .w_full()
                                .rounded_full()
                                .bg(t.bg_soft)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(self.download_pct.clamp(0.0, 1.0)))
                                        .rounded_full()
                                        .bg(t.accent),
                                ),
                        ),
                )
            })
            .child(if rows.is_empty() {
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .text_color(t.text_muted)
                    .child("暂无已下载的在线曲目")
                    .into_any_element()
            } else {
                div()
                    .id("downloads-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            })
            .into_any_element()
    }

    fn render_recognize(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let mut results: Vec<AnyElement> = Vec::new();
        for (index, track) in self.online_tracks.iter().cloned().enumerate() {
            results.push(self.render_online_track_row(index, track, cx));
        }
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .child(div().text_size(px(26.0)).text_color(t.text).child("听歌识曲"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_3()
                    .p(px(18.0))
                    .rounded(t.r_md())
                    .bg(t.bg_elevated)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .size(px(64.0))
                            .rounded_full()
                            .bg(t.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(26.0))
                            .text_color(t.accent)
                            .child("◉"),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(t.text_secondary)
                            .child(if self.recognize_running {
                                "正在聆听本机播放音频，最长 12 秒…"
                            } else if self.recognize_title.is_some() {
                                "识别完成"
                            } else {
                                "播放任意歌曲后点击开始，或使用麦克风"
                            }),
                    )
                    .when(self.recognize_running, |this| {
                        this.child(
                            div()
                                .w(px(320.0))
                                .h(px(5.0))
                                .rounded_full()
                                .bg(t.bg_soft)
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(self.recognize_level.clamp(0.0, 1.0)))
                                        .rounded_full()
                                        .bg(t.accent),
                                ),
                        )
                    })
                    .when_some(self.recognize_title.clone(), |this, (title, artist)| {
                        this.child(
                            div()
                                .text_size(px(15.0))
                                .text_color(t.text)
                                .child(format!("{title} — {artist}")),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button(
                                    "rec-start",
                                    if self.recognize_running { "聆听中…" } else { "开始识别" },
                                    t,
                                    ui::ButtonKind::Primary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if !this.recognize_running {
                                        this.start_recognize();
                                    }
                                    cx.notify();
                                })),
                            )
                            .child(
                                ui::button("rec-stop", "停止", t, ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.stop_recognize();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .id("recognize-results-scroll")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .overflow_y_scroll()
                    .children(results),
            )
            .into_any_element()
    }

    fn render_sources(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let input_box = |child: AnyElement| {
            div()
                .flex()
                .items_center()
                .h(px(34.0))
                .px(px(8.0))
                .rounded(t.r_sm())
                .bg(t.bg_elevated)
                .border_1()
                .border_color(t.border)
                .child(child)
                .into_any_element()
        };
        div()
            .id("sources-scroll")
            .flex()
            .flex_col()
            .size_full()
            .gap_3()
            .overflow_y_scroll()
            .child(div().text_size(px(26.0)).text_color(t.text).child("音源与账号"))
            .child(
                ui::card(t)
                    .p(px(18.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("Navidrome（Subsonic）"))
                    .child(input_box(self.nav_server.clone().into_any_element()))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().child(input_box(self.nav_user.clone().into_any_element())))
                            .child(div().flex_1().child(input_box(self.nav_pass.clone().into_any_element()))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button("nd-connect", "连接并保存", t, ui::ButtonKind::Primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let server = this.nav_server.read(cx).text().to_string();
                                        let username = this.nav_user.read(cx).text().to_string();
                                        let password = this.nav_pass.read(cx).text().to_string();
                                        if let Some(core) = &this.core {
                                            core.navidrome_connect(server, username, password);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button("nd-search", "搜索 Navidrome", t, ui::ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.online_source = OnlineSource::Navidrome;
                                        this.online_query = this.nav_query.read(cx).text().to_string();
                                        this.run_online_search();
                                        this.nav = Nav::Online;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(input_box(self.nav_query.clone().into_any_element()))
                    .when(!self.source_status.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_secondary)
                                .child(self.source_status.clone()),
                        )
                    }),
            )
            .child(
                ui::card(t)
                    .p(px(18.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("B 站链接导入"))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("支持视频链接、收藏夹链接、UP 主空间链接；导入后进入在线曲库与播放列表。"),
                    )
                    .child(input_box(self.bili_input.clone().into_any_element()))
                    .child(
                        ui::button("bili-add", "导入 B 站内容", t, ui::ButtonKind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let input = this.bili_input.read(cx).text().to_string();
                                if let Some(core) = &this.core {
                                    core.bilibili_add(input);
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(18.0))
                    .gap_2()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("账号状态"))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("网易云扫码登录入口位于在线曲库右上角；QQ / 酷狗 / B 站登录能力由核心凭据管理器提供，后续可在本页扩展。"),
                    ),
            )
            .into_any_element()
    }

    fn render_online_qr_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let qr = self.online_qr.as_ref()?;
        let t = self.theme;
        let status = match qr.status.as_str() {
            "scanned" => "已扫码，请在手机上确认",
            "success" => "登录成功",
            "expired" => "二维码已过期",
            _ => "请使用网易云音乐 App 扫码",
        };
        Some(
            deferred(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(rgba(0x00000066))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        ui::modal_card(t, 340.0, "网易云扫码登录".into())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_2()
                                    .child(if let Some(path) = qr.image_path.as_ref() {
                                        div()
                                            .size(px(240.0))
                                            .bg(t.bg_elevated)
                                            .child(img(path.clone()).size(px(240.0)))
                                            .into_any_element()
                                    } else {
                                        div()
                                            .size(px(240.0))
                                            .bg(t.bg_elevated)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_color(t.text_muted)
                                            .child("二维码解码失败")
                                            .into_any_element()
                                    })
                                    .child(div().text_size(px(12.0)).text_color(t.text_secondary).child(status)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_end()
                                    .child(
                                        ui::button("qr-close", "关闭", t, ui::ButtonKind::Ghost)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.clear_online_qr();
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    ),
            )
            .priority(85)
            .into_any_element(),
        )
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
                div()
            .id("settings-scroll")
            .flex()
            .flex_col()
            .gap_4()
            .h_full()
            .max_w(px(720.0))
            .overflow_y_scroll()
            .child(div().text_size(px(26.0)).text_color(t.text).child("设置"))
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_4()
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(t.text)
                            .child("外观"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(t.text_secondary)
                                    .child("深色模式"),
                            )
                            .child(
                                ui::button(
                                    "set-theme",
                                    if self.theme.kind == ThemeKind::Dark { "深色" } else { "浅色" },
                                    t,
                                    ui::ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.theme = this.theme.toggle();
                                    this.theme.save();
                                    this.show_toast("主题已切换".into());
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(ui::divider(t))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("界面风格"))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .children(ThemeStyle::ALL.iter().map(|style| {
                                        let style = *style;
                                        div()
                                            .id(SharedString::from(format!("style-{}", style.label())))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_theme_style(style);
                                                cx.notify();
                                            }))
                                            .child(ui::chip(style.label(), t, self.theme.style == style))
                                    })),
                            ),
                    )
                    .child(ui::divider(t))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("强调色"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .children(
                                        [
                                            0x3b82f6ffu32,
                                            0x22d3eeff,
                                            0xd77f95ff,
                                            0xd6a24aff,
                                            0x34d399ff,
                                            0xf97316ff,
                                            0xa78bfaff,
                                            0xf43f5eff,
                                        ]
                                        .iter()
                                        .map(|color| {
                                            let color = *color;
                                            div()
                                                .id(SharedString::from(format!("accent-{color:08x}")))
                                                .size(px(18.0))
                                                .rounded_full()
                                                .bg(rgba(color))
                                                .cursor_pointer()
                                                .border_2()
                                                .border_color(if self.theme.accent_custom == Some(color) {
                                                    t.text
                                                } else {
                                                    t.border
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_accent(Some(color));
                                                    cx.notify();
                                                }))
                                        }),
                                    )
                                    .child(
                                        div()
                                            .id("accent-reset")
                                            .px(px(6.0))
                                            .text_size(px(11.0))
                                            .text_color(t.text_muted)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_accent(None);
                                                cx.notify();
                                            }))
                                            .child("跟随主题"),
                                    ),
                            ),
                    )
                    .child(ui::divider(t))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("皮肤"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .id("skin-none")
                                            .px(px(6.0))
                                            .text_size(px(11.0))
                                            .text_color(t.text_muted)
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_skin(None);
                                                cx.notify();
                                            }))
                                            .child("无皮肤"),
                                    )
                                    .child(
                                        ui::button("skin-fx", if self.fx_enabled { "开启" } else { "关闭" }, t, if self.fx_enabled { ui::ButtonKind::Secondary } else { ui::ButtonKind::Ghost })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_skin_fx();
                                                cx.notify();
                                            }))
                                            .child(div().ml_1().text_size(px(11.0)).text_color(t.text_muted).child("音频律动")),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_size(px(12.0)).text_color(t.text_muted).child("皮肤透明度"))
                                    .children([40u8, 60, 70, 85, 100].iter().map(|opacity| {
                                        let value = *opacity;
                                        div()
                                            .id(SharedString::from(format!("skin-opacity-{value}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_skin_opacity(value);
                                                cx.notify();
                                            }))
                                            .child(ui::chip(format!("{value}%"), t, self.skin_opacity == value))
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        ui::button("skin-custom", "选择图片", t, ui::ButtonKind::Ghost)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.choose_custom_skin();
                                                cx.notify();
                                            })),
                                    )
                                    .when(self.custom_skin.is_some(), |s| {
                                        s.child(
                                            ui::button("skin-custom-clear", "清除图片", t, ui::ButtonKind::Ghost)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.clear_custom_skin();
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .children(Skin::ALL.iter().map(|skin| {
                                let skin = *skin;
                                let (from, to) = skin.colors();
                                let active = self.theme.skin == Some(skin);
                                let (bytes, format) = assets::skin_art(skin);
                                let image = self.cached_image(&assets::skin_thumb_key(skin), format, bytes);
                                div()
                                    .id(SharedString::from(format!("skin-{}", skin.key())))
                                    .w(px(126.0))
                                    .h(px(58.0))
                                    .rounded(t.r_sm())
                                    .overflow_hidden()
                                    .border_2()
                                    .border_color(if active { t.accent } else { t.border })
                                    .bg(linear_gradient(
                                        135.0,
                                        linear_color_stop(rgba(from), 0.0),
                                        linear_color_stop(rgba(to), 1.0),
                                    ))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_skin(Some(skin));
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .absolute()
                                            .size_full()
                                            .child(img(ImageSource::Image(image)).size_full().object_fit(ObjectFit::Cover)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .size_full()
                                            .px(px(7.0))
                                            .py(px(5.0))
                                            .flex()
                                            .flex_col()
                                            .justify_end()
                                            .bg(rgba(0x00000055))
                                            .child(
                                                div()
                                                    .text_size(px(11.5))
                                                    .text_color(rgba(0xffffffee))
                                                    .child(skin.label()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(9.0))
                                                    .text_color(rgba(0xffffffbb))
                                                    .child(skin.description()),
                                            ),
                                    )
                            })),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("均衡器与播放"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .child(ui::button("eq-flat", "平坦", t, if self.eq_enabled { ui::ButtonKind::Secondary } else { ui::ButtonKind::Ghost }).on_click(cx.listener(|this, _, _, cx| { this.apply_eq_preset(0); cx.notify(); })))
                            .child(ui::button("eq-pop", "流行", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.apply_eq_preset(1); cx.notify(); })))
                            .child(ui::button("eq-rock", "摇滚", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.apply_eq_preset(2); cx.notify(); })))
                            .child(ui::button("eq-vocal", "人声", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.apply_eq_preset(3); cx.notify(); })))
                            .child(ui::button("eq-bass", "低音", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.apply_eq_preset(4); cx.notify(); })))
                            .child(ui::button("eq-off", "关闭 EQ", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.eq_enabled = false; if let Some(core) = &this.core { core.set_eq([0.0; 10], false); } this.show_toast("均衡器已关闭".into()); cx.notify(); }))),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child(if self.sleep_deadline.is_some() { "睡眠定时运行中" } else { "桌面歌词快捷键 Ctrl+Alt+L · 睡眠定时在播放条 ☾" }),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                ui::button("set-dlyrics", "显示/隐藏桌面歌词", t, ui::ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_desktop_lyrics(cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button(
                                    "set-dlyrics-lock",
                                    if self.desktop_lyrics.locked() { "取消锁定" } else { "锁定穿透" },
                                    t,
                                    ui::ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let locked = !this.desktop_lyrics.locked();
                                    this.desktop_lyrics.set_locked(locked);
                                    let hwnd = this.desktop_lyrics.hwnd();
                                    if hwnd != 0 {
                                        rgmusic_platform::win::configure_lyrics_window(hwnd, locked);
                                    }
                                    this.show_toast(if locked { "桌面歌词已锁定".into() } else { "桌面歌词已解锁".into() });
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(ui::divider(t))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("任务栏歌词"))
                            .child(
                                ui::button(
                                    "set-taskbar-lyrics",
                                    if self.taskbar_enabled { "已开启" } else { "已关闭" },
                                    t,
                                    if self.taskbar_enabled { ui::ButtonKind::Primary } else { ui::ButtonKind::Ghost },
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_taskbar_enabled(!this.taskbar_enabled);
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_size(px(12.0)).text_color(t.text_muted).child("文字颜色"))
                            .children(
                                [
                                    ("默认", ""),
                                    ("白色", "#ffffff"),
                                    ("暖黄", "#facc15"),
                                    ("青蓝", "#38bdf8"),
                                    ("樱粉", "#f472b6"),
                                ]
                                .into_iter()
                                .map(|(label, color)| {
                                    let color = color.to_string();
                                    let active = self.taskbar_color == color;
                                    div()
                                        .id(SharedString::from(format!("tb-lyric-color-{label}")))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_taskbar_color(color.clone());
                                            cx.notify();
                                        }))
                                        .child(ui::chip(label, t, active))
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_size(px(12.0)).text_color(t.text_muted).child("显示显示器"))
                            .child(
                                div()
                                    .id("tb-lyric-disp-all")
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.set_taskbar_display("all".into());
                                        cx.notify();
                                    }))
                                    .child(ui::chip("全部", t, self.taskbar_display == "all")),
                            )
                            .children(
                                self.core
                                    .as_ref()
                                    .and_then(|core| core.core.host.taskbar_lyrics_list_displays().ok())
                                    .unwrap_or_default()
                                    .into_iter()
                                    .map(|d| {
                                        let id = d.id.clone();
                                        let name = d.name.clone();
                                        let active = self.taskbar_display == id;
                                        div()
                                            .id(SharedString::from(format!("tb-lyric-disp-{id}")))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.set_taskbar_display(id.clone());
                                                cx.notify();
                                            }))
                                            .child(ui::chip(name, t, active))
                                    }),
                            ),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("音源音质"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("网易云"))
                            .child(
                                ui::button(
                                    "q-netease",
                                    self.settings.as_ref().map(|s| s.quality_netease.clone()).unwrap_or_else(|| "standard".into()),
                                    t,
                                    ui::ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cycle_quality(OnlineSource::Netease);
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("QQ 音乐"))
                            .child(
                                ui::button(
                                    "q-qq",
                                    self.settings.as_ref().map(|s| s.quality_qq.clone()).unwrap_or_else(|| "standard".into()),
                                    t,
                                    ui::ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cycle_quality(OnlineSource::Qq);
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("酷狗"))
                            .child(
                                ui::button(
                                    "q-kugou",
                                    self.settings.as_ref().map(|s| s.quality_kugou.clone()).unwrap_or_else(|| "standard".into()),
                                    t,
                                    ui::ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cycle_quality(OnlineSource::Kugou);
                                    cx.notify();
                                })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("WASAPI 独占（下一首生效）"))
                            .child(
                                ui::button(
                                    "set-wasapi",
                                    if self.settings.as_ref().map(|s| s.wasapi_exclusive).unwrap_or(false) { "已开启" } else { "已关闭" },
                                    t,
                                    ui::ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let enabled = !this.settings.as_ref().map(|s| s.wasapi_exclusive).unwrap_or(false);
                                    if let Some(core) = &this.core {
                                        core.set_wasapi_exclusive(enabled);
                                    }
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("窗口与更新"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("关闭主窗口时"))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        ui::button(
                                            "set-close-tray",
                                            "隐藏到托盘",
                                            t,
                                            if self.settings.as_ref().map(|s| s.close_action == "tray").unwrap_or(true) { ui::ButtonKind::Secondary } else { ui::ButtonKind::Ghost },
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(core) = &this.core {
                                                core.set_close_action("tray".into());
                                            }
                                            cx.notify();
                                        })),
                                    )
                                    .child(
                                        ui::button(
                                            "set-close-exit",
                                            "退出应用",
                                            t,
                                            if self.settings.as_ref().map(|s| s.close_action == "exit").unwrap_or(false) { ui::ButtonKind::Secondary } else { ui::ButtonKind::Ghost },
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if let Some(core) = &this.core {
                                                core.set_close_action("exit".into());
                                            }
                                            cx.notify();
                                        })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_size(px(13.0)).text_color(t.text_secondary).child("启动时检查更新"))
                            .child(
                                ui::button(
                                    "set-auto-update",
                                    if self.settings.as_ref().map(|s| s.auto_update).unwrap_or(true) { "已开启" } else { "已关闭" },
                                    t,
                                    ui::ButtonKind::Secondary,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let enabled = !this.settings.as_ref().map(|s| s.auto_update).unwrap_or(true);
                                    if let Some(core) = &this.core {
                                        core.set_auto_update(enabled);
                                    }
                                    cx.notify();
                                })),
                            ),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("存储与缓存"))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_secondary)
                            .child(format!(
                                "音频/封面缓存：{:.1} MB · {} 个文件",
                                self.cache_bytes as f64 / 1_048_576.0,
                                self.cache_files
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                ui::button("cache-stats", "刷新统计", t, ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(core) = &this.core {
                                            core.cache_stats();
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button("cache-clear", "清理缓存", t, ui::ButtonKind::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(core) = &this.core {
                                            core.clear_cache();
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("全局快捷键"))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("Ctrl+Alt+P 播放/暂停 · Ctrl+Alt+←/→ 切歌 · Ctrl+Alt+↑/↓ 音量 · Ctrl+Alt+H 喜欢 · Ctrl+Alt+L 桌面歌词"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("应用内：Space 播放/暂停 · Ctrl+←/→ 切歌 · Ctrl+↑/↓ 音量 · Ctrl+F 搜索 · Ctrl+T 主题 · Ctrl+, 设置 · Ctrl+Q 退出"),
                    ),
            )
            .child(
                ui::card(t)
                    .p(px(20.0))
                    .gap_3()
                    .child(div().text_size(px(14.0)).text_color(t.text).child("关于"))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(t.text_muted)
                            .child(format!(
                                "RGmusic GPUI · {} · core {}",
                                env!("CARGO_PKG_VERSION"),
                                "zh"
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_muted)
                            .child("快捷键：Space 播放/暂停 · Ctrl+←/→ 切歌 · Ctrl+↑/↓ 音量 · Ctrl+F 搜索 · Ctrl+T 主题 · Ctrl+, 设置"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button("check-update", if self.update_checking { "检查中…" } else { "检查更新" }, t, ui::ButtonKind::Ghost)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.update_checking {
                                            return;
                                        }
                                        this.update_checking = true;
                                        if let Some(core) = &this.core {
                                            core.check_update_async();
                                            this.show_toast("正在检查更新…".into());
                                        } else {
                                            this.update_checking = false;
                                            this.show_toast("演示模式不支持更新检查".into());
                                        }
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_content(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let body = match self.nav {
            Nav::Library | Nav::Favorites | Nav::Recent | Nav::Playlist(_) => self.render_library(window, cx),
            Nav::NowPlaying => self.render_now_playing(cx),
            Nav::Settings => self.render_settings(cx),
            Nav::Online => self.render_online(cx),
            Nav::Sources => self.render_sources(cx),
            Nav::Recognize => self.render_recognize(cx),
            Nav::Downloads => self.render_downloads(cx),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .px(px(22.0))
            .py(px(18.0))
            .gap_3()
            .bg(if self.theme.is_liquid() {
                rgba(0xffffff0a)
            } else if self.theme.is_sheep() {
                ui::sheep_tint(self.theme)
            } else if self.theme.is_skeuo() {
                rgba(0x00000000)
            } else {
                self.theme.bg
            })
            .child(body)
            .into_any_element()
    }

    fn render_player(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
                let track = self.current_track();
        let online = self.online_current.clone();
        let cover_path = if online.is_some() {
            None
        } else {
            track.and_then(|tr| {
                (!tr.cover.is_empty() && std::path::Path::new(&tr.cover).is_file())
                    .then(|| PathBuf::from(&tr.cover))
            })
        };
        let (title, artist, liked, dur): (SharedString, SharedString, bool, u64) =
            if let Some(online) = &online {
                (
                    online.title.clone().into(),
                    online.artist.clone().into(),
                    self.online_liked.contains(&online.key()),
                    online.duration_ms.max(1),
                )
            } else {
                match track {
                    Some(tr) => (tr.title.clone(), tr.artist.clone(), tr.liked, tr.duration_ms),
                    None => (
                        SharedString::from("未在播放"),
                        SharedString::from(""),
                        false,
                        1,
                    ),
                }
            };
        let progress = (self.progress_ms.min(dur) as f32 / dur as f32).clamp(0.0, 1.0);
        let progress_bounds = self.progress_bounds.clone();
        let volume_bounds = self.volume_bounds.clone();
        div()
            .flex()
            .items_center()
            .h(t.player_h())
            .w_full()
            .px(px(16.0))
            .gap_4()
            .bg(if t.is_liquid() {
                linear_gradient(
                    135.0,
                    linear_color_stop(t.bg_player, 0.0),
                    linear_color_stop(rgba(0x22d3ee1f), 1.0),
                )
            } else if t.is_skeuo() {
                linear_gradient(
                    90.0,
                    linear_color_stop(t.bg_player, 0.0),
                    linear_color_stop(t.bg_soft, 1.0),
                )
            } else if t.is_sheep() {
                ui::sheep_tint(t).into()
            } else {
                t.bg_player.into()
            })
            .border_t_1()
            .border_color(if t.is_liquid() || t.is_skeuo() { t.border_strong } else { t.border })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .w(px(300.0))
                    .child(if let Some(path) = cover_path {
                        div()
                            .id("player-cover")
                            .size(px(52.0))
                            .rounded(t.r_md())
                            .overflow_hidden()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.nav = Nav::NowPlaying;
                                cx.notify();
                            }))
                            .child(img(path).size(px(52.0)).object_fit(ObjectFit::Cover))
                            .into_any_element()
                    } else {
                        div()
                            .size(px(52.0))
                            .rounded(t.r_md())
                            .bg(t.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(22.0))
                            .text_color(t.accent)
                            .child("♪")
                            .into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_size(px(13.5)).text_color(t.text).child(title))
                            .child(div().text_size(px(11.5)).text_color(t.text_muted).child(artist)),
                    )
                    .child(
                        ui::icon_button("pl-like", if liked { "♥" } else { "♡" }, t, false, 30.0, 15.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(online) = this.online_current.clone() {
                                    this.like_online_track(online);
                                } else if let Some(i) = this.current {
                                    this.toggle_like(i);
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::icon_button("pl-shuffle", "⇄", t, self.shuffle, 32.0, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_shuffle(cx);
                                    })),
                            )
                            .child(
                                ui::icon_button("pl-prev", "◀", t, false, 34.0, 15.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.prev_track();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::icon_button("pl-back10", "«", t, false, 30.0, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.seek_to(this.progress_ms.saturating_sub(10_000));
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("pl-play")
                                    .size(px(42.0))
                                    .rounded_full()
                                    .bg(t.accent)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(t.accent_text)
                                    .text_size(px(16.0))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.9))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_play();
                                        cx.notify();
                                    }))
                                    .child(if self.playing { "❚❚" } else { "▶" }),
                            )
                            .child(
                                ui::icon_button("pl-next", "▶", t, false, 34.0, 15.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.next_track(false);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::icon_button("pl-fwd10", "»", t, false, 30.0, 13.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.seek_to(this.progress_ms.saturating_add(10_000));
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::icon_button("pl-repeat", if self.repeat_one { "↻¹" } else { "↻" }, t, self.repeat || self.repeat_one, 32.0, 14.0)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.repeat_one {
                                            this.repeat_one = false;
                                            this.repeat = false;
                                            this.show_toast("循环关闭".into());
                                        } else if this.repeat {
                                            this.repeat = false;
                                            this.repeat_one = true;
                                            this.show_toast("单曲循环".into());
                                        } else {
                                            this.repeat = true;
                                            this.show_toast("列表循环".into());
                                        }
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .w_full()
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(t.text_muted)
                                    .child(format_time(self.progress_ms)),
                            )
                            .child(
                                div()
                                    .relative()
                                    .flex_1()
                                    .h(px(12.0))
                                    .flex()
                                    .items_center()
                                    .child(
                                        canvas(
                                            move |bounds, _, _| progress_bounds.set(bounds),
                                            |_, _, _, _| {},
                                        )
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .size_full(),
                                    )
                                    .child(
                                        div()
                                            .h(px(4.0))
                                            .w_full()
                                            .rounded_full()
                                            .bg(t.bg_soft)
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(progress))
                                                    .rounded_full()
                                                    .bg(t.accent),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("seek-hit")
                                            .absolute()
                                            .top_0()
                                            .left_0()
                                            .size_full()
                                            .bg(rgba(0x00000001))
                                            .occlude()
                                            .cursor_pointer()
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                                    this.dragging_progress = true;
                                                    this.seek_from_x(event.position.x.as_f32());
                                                    cx.notify();
                                                }),
                                            )
                                            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                                                if this.dragging_progress {
                                                    this.seek_from_x(event.position.x.as_f32());
                                                    cx.notify();
                                                }
                                            }))
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.dragging_progress = false;
                                                    cx.notify();
                                                }),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(t.text_muted)
                                    .child(format_time(dur)),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .w(px(370.0))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(1.0))
                            .h(px(18.0))
                            .children((0..12).map(|i| {
                                let value = self.spectrum.get(i * 3).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                                div()
                                    .w(px(2.5))
                                    .h(px(3.0 + value * 15.0))
                                    .rounded_full()
                                    .bg(t.accent)
                            }))
                            .into_any_element()
                    )
                    .child(
                        ui::button("pl-speed", format!("{:.2}×", self.speed), t, ui::ButtonKind::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_speed();
                                cx.notify();
                            })),
                    )
                    .child(
                        ui::icon_button("pl-vol", if self.volume <= 0.001 { "🔇" } else { "🔊" }, t, false, 30.0, 13.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.volume > 0.001 {
                                    this.last_volume = this.volume;
                                    this.change_volume(0.0);
                                } else {
                                    this.change_volume(this.last_volume.max(0.05));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .relative()
                            .w(px(80.0))
                            .h(px(14.0))
                            .flex()
                            .items_center()
                            .child(
                                canvas(
                                    move |bounds, _, _| volume_bounds.set(bounds),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full(),
                            )
                            .child(
                                div()
                                    .h(px(4.0))
                                    .w_full()
                                    .rounded_full()
                                    .bg(t.bg_soft)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(self.volume))
                                            .rounded_full()
                                            .bg(t.text_secondary),
                                    ),
                            )
                            .child(
                                div()
                                    .id("volume-hit")
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .size_full()
                                    .bg(rgba(0x00000001))
                                    .occlude()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                                            this.dragging_volume = true;
                                            this.volume_from_x(event.position.x.as_f32());
                                            cx.notify();
                                        }),
                                    )
                                    .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                                        if this.dragging_volume {
                                            this.volume_from_x(event.position.x.as_f32());
                                            cx.notify();
                                        }
                                    }))
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.dragging_volume = false;
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    )
                    .child(
                        ui::icon_button("pl-mini", "◱", t, self.mini_mode, 30.0, 13.0)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_mini(window, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        ui::icon_button("pl-sleep", "☾", t, self.sleep_deadline.is_some(), 30.0, 14.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.sleep_menu_open = !this.sleep_menu_open;
                                cx.notify();
                            })),
                    )
                    .child(
                        ui::icon_button("pl-queue", "☰", t, self.queue_open, 30.0, 14.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.queue_open = !this.queue_open;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_overlays(&self, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let modal_open = self.import_modal || self.tag_modal.is_some() || self.online_qr.is_some();
        let mut root = if modal_open {
            div().absolute().top_0().left_0().size_full()
        } else {
            div().relative()
        };
        if let Some(qr) = self.render_online_qr_modal(cx) {
            root = root.child(qr);
        }
        if let Some((message, _)) = &self.toast {
            root = root.child(
                deferred(
                    anchored()
                        .anchor(Anchor::BottomCenter)
                        .snap_to_window_with_margin(px(120.0))
                        .child(ui::toast(t, message.clone())),
                )
                .priority(50),
            );
        }
        if self.sleep_menu_open {
            root = root.child(
                deferred(
                    anchored()
                        .anchor(Anchor::BottomRight)
                        .snap_to_window_with_margin(px(24.0))
                        .child(
                            ui::card(t)
                                .w(px(200.0))
                                .p(px(12.0))
                                .gap_2()
                                .child(div().text_size(px(13.0)).text_color(t.text).child("睡眠定时"))
                                .child(ui::button("sleep-15", "15 分钟", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.set_sleep(15); cx.notify(); })))
                                .child(ui::button("sleep-30", "30 分钟", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.set_sleep(30); cx.notify(); })))
                                .child(ui::button("sleep-60", "60 分钟", t, ui::ButtonKind::Ghost).on_click(cx.listener(|this, _, _, cx| { this.set_sleep(60); cx.notify(); })))
                                .child(ui::button("sleep-off", "取消定时", t, ui::ButtonKind::Secondary).on_click(cx.listener(|this, _, _, cx| { this.set_sleep(0); cx.notify(); }))),
                        ),
                )
                .priority(61),
            );
        }
        if self.queue_open {
            let mut queue_rows: Vec<AnyElement> = Vec::new();
            let current_id = self.current_track().map(|track| track.id);
            for (pos, id) in self.queue.iter().copied().enumerate().take(60) {
                let Some(track) = self.data.tracks.iter().find(|track| track.id == id) else {
                    continue;
                };
                let title = track.title.clone();
                let drag_title = title.clone();
                let duration = track.duration_text();
                let row_id = format!("q-row-{pos}");
                queue_rows.push(
                    div()
                        .id(SharedString::from(row_id))
                        .on_drag(pos, move |_, _, _, cx| {
                            cx.new(|_| QueueDragGhost {
                                title: drag_title.clone(),
                            })
                        })
                        .on_drop(cx.listener(move |this, from: &usize, _, cx| {
                            this.queue_reorder(*from, pos);
                            cx.notify();
                        }))
                        .flex()
                        .items_center()
                        .gap_1()
                        .h(px(30.0))
                        .px(px(4.0))
                        .rounded(t.r_sm())
                        .text_size(px(12.0))
                        .text_color(if current_id == Some(id) { t.accent } else { t.text_secondary })
                        .child(
                            div()
                                .id(SharedString::from(format!("q-play-{pos}")))
                                .flex_1()
                                .overflow_hidden()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.play_id(id);
                                    cx.notify();
                                }))
                                .child(title),
                        )
                        .child(
                            ui::icon_button(SharedString::from(format!("q-up-{pos}")), "↑", t, false, 20.0, 10.0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.queue_move(pos, -1);
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::icon_button(SharedString::from(format!("q-down-{pos}")), "↓", t, false, 20.0, 10.0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.queue_move(pos, 1);
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::icon_button(SharedString::from(format!("q-del-{pos}")), "✕", t, false, 20.0, 10.0)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.queue_remove(pos);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .w(px(38.0))
                                .text_align(gpui::TextAlign::Right)
                                .child(duration),
                        )
                        .into_any_element(),
                );
            }
            root = root.child(
                deferred(
                    anchored()
                        .anchor(Anchor::BottomRight)
                        .snap_to_window_with_margin(px(24.0))
                        .child(
                            ui::card(t)
                                .w(px(340.0))
                                .max_h(px(420.0))
                                .p(px(12.0))
                                .gap_2()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(14.0))
                                                .text_color(t.text)
                                                .child(format!("{} · {} 首", "队列", self.queue.len())),
                                        )
                                        .child(
                                            div()
                                                .id("queue-close")
                                                .text_size(px(14.0))
                                                .text_color(t.text_muted)
                                                .cursor_pointer()
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.queue_open = false;
                                                    cx.notify();
                                                }))
                                                .child("✕"),
                                        ),
                                )
                                .children(queue_rows),
                        ),
                )
                .priority(60),
            );
        }
        if let Some(ids) = self.delete_confirm.clone() {
            let count = ids.len();
            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(rgba(0x00000066))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            ui::modal_card(t, 420.0, "删除曲目".into())
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(t.text_secondary)
                                        .child(format!("将删除 {count} 首曲目及其本地文件，且不可恢复。")),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(t.text_muted)
                                        .child("如果其中一首正在播放，会先停止播放再删除。"),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            ui::button("del-cancel", "取消", t, ui::ButtonKind::Ghost)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.delete_confirm = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            ui::button("del-confirm", "删除", t, ui::ButtonKind::Secondary)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.delete_confirm = None;
                                                    if let Some(core) = &this.core {
                                                        core.delete_tracks_async(ids.clone());
                                                    } else {
                                                        this.show_toast("演示模式不会删除文件".into());
                                                    }
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        ),
                )
                .priority(80),
            );
        }
        if let Some(info) = self.update_info.clone() {
            let url = info.asset_url.clone().unwrap_or_default();
            let can_install = info.can_install;
            let mut card = ui::modal_card(t, 520.0, format!("发现新版本 {}", info.version).into())
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(t.text_muted)
                        .child(format!("发布时间：{}", info.published_at)),
                )
                .child(
                    div()
                        .max_h(px(220.0))
                        .overflow_hidden()
                        .text_size(px(12.5))
                        .text_color(t.text_secondary)
                        .child(info.notes.clone()),
                );
            if self.update_downloading || self.update_downloaded.is_some() {
                let label = if self.update_downloaded.is_some() {
                    "下载完成，验签通过".to_string()
                } else {
                    format!("正在下载更新… {}%", (self.update_progress * 100.0).round() as u32)
                };
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.text_muted)
                                .child(label),
                        )
                        .child(
                            div()
                                .w(px(460.0))
                                .h(px(6.0))
                                .rounded_full()
                                .bg(t.border)
                                .child(
                                    div()
                                        .w(px(460.0 * self.update_progress))
                                        .h_full()
                                        .rounded_full()
                                        .bg(t.accent),
                                ),
                        ),
                );
            }
            if let Some(err) = self.update_error.clone() {
                card = card.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgba(0xf87171ff))
                        .child(err),
                );
            }
            let mut actions = div()
                .flex()
                .justify_end()
                .gap_2()
                .child(
                    ui::button("upd-later", "稍后", t, ui::ButtonKind::Ghost).on_click(
                        cx.listener(|this, _, _, cx| {
                            if this.update_downloading {
                                if let Some(core) = &this.core {
                                    core.cancel_update_download();
                                }
                                this.update_downloading = false;
                            }
                            this.update_info = None;
                            this.update_error = None;
                            cx.notify();
                        }),
                    ),
                );
            if can_install {
                if let Some(path) = self.update_downloaded.clone() {
                    actions = actions.child(
                        ui::button("upd-install", "安装并重启", t, ui::ButtonKind::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(core) = &this.core {
                                    core.install_update_async(path.clone());
                                    this.show_toast("正在准备安装更新…".into());
                                }
                                cx.notify();
                            })),
                    );
                } else if self.update_downloading {
                    actions = actions.child(
                        ui::button("upd-cancel", "取消下载", t, ui::ButtonKind::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Some(core) = &this.core {
                                    core.cancel_update_download();
                                }
                                this.update_downloading = false;
                                this.show_toast("已取消更新下载".into());
                                cx.notify();
                            })),
                    );
                } else {
                    actions = actions.child(
                        ui::button("upd-download", "下载更新", t, ui::ButtonKind::Primary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(core) = &this.core {
                                    this.update_downloading = true;
                                    this.update_progress = 0.0;
                                    this.update_error = None;
                                    core.download_update_async(info.clone());
                                }
                                cx.notify();
                            })),
                    );
                }
            } else {
                actions = actions.child(
                    ui::button("upd-open", "打开下载页", t, ui::ButtonKind::Secondary).on_click(
                        cx.listener(move |this, _, _, cx| {
                            if !url.is_empty() {
                                let _ = rgmusic_platform::opener::open_url(&url);
                            }
                            this.update_info = None;
                            cx.notify();
                        }),
                    ),
                );
            }
            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(rgba(0x00000066))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(card.child(actions)),
                )
                .priority(82),
            );
        }
        if self.import_modal {
            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(rgba(0x00000066))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            ui::modal_card(t, 420.0, "导入".into())
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(t.text_secondary)
                                        .child("选择音乐文件夹后会自动扫描并加入曲库（支持 mp3 / flac / m4a / wav / ogg 等）。"),
                                )
                                .when(self.data.demo, |this| {
                                    this.child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(t.text_muted)
                                            .child("当前为 Demo 模式，重新以普通模式启动后导入会写入本地曲库。"),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            ui::button("modal-close", "关闭", t, ui::ButtonKind::Ghost)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.import_modal = false;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            ui::button("modal-rescan", "重新扫描", t, ui::ButtonKind::Secondary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    if let Some(core) = &this.core {
                                                        core.rescan();
                                                        this.scan = Some(ScanState { done: 0, total: 0, active: true });
                                                        this.show_toast("已开始重新扫描".into());
                                                    }
                                                    this.import_modal = false;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            ui::button("modal-pick", "选择文件夹", t, ui::ButtonKind::Primary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.open_folder_picker();
                                                    this.import_modal = false;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        ),
                )
                .priority(80),
            );
        }
        if let Some(tag) = &self.tag_modal {
            root = root.child(
                deferred(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(rgba(0x00000066))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            ui::modal_card(t, 420.0, "编辑标签".into())
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(div().text_size(px(11.5)).text_color(t.text_muted).child("标题"))
                                        .child(tag.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(div().text_size(px(11.5)).text_color(t.text_muted).child("歌手"))
                                        .child(tag.artist.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(div().text_size(px(11.5)).text_color(t.text_muted).child("专辑"))
                                        .child(tag.album.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            ui::button("tag-cancel", "关闭", t, ui::ButtonKind::Ghost)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.tag_modal = None;
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            ui::button("tag-save", "保存标签", t, ui::ButtonKind::Primary)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    let Some(tag) = &this.tag_modal else {
                                                        return;
                                                    };
                                                    let title = tag.title.read(cx).text().trim().to_string();
                                                    let artist = tag.artist.read(cx).text().trim().to_string();
                                                    let album = tag.album.read(cx).text().trim().to_string();
                                                    if title.is_empty() {
                                                        this.show_toast("标题不能为空".into());
                                                        cx.notify();
                                                        return;
                                                    }
                                                    let req = rgmusic_core::api::UpdateTrackTagsReq {
                                                        id: tag.id,
                                                        title,
                                                        artist,
                                                        album,
                                                        album_artist: tag.album_artist.clone(),
                                                        track_no: tag.track_no,
                                                        year: tag.year,
                                                    };
                                                    if let Some(core) = &this.core {
                                                        core.update_tags_async(req);
                                                    }
                                                    this.tag_modal = None;
                                                    this.show_toast("正在写入标签…".into());
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        ),
                )
                .priority(85),
            );
        }
        root.into_any_element()
    }
}

static QR_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn decode_qr_image(data_url: &str) -> Option<PathBuf> {
    use base64::Engine;
    let raw = data_url
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(data_url);
    let bytes = base64::engine::general_purpose::STANDARD.decode(raw).ok()?;
    let seq = QR_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "rgmusic-qr-{}-{seq}.png",
        std::process::id()
    ));
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

fn format_time(ms: u64) -> String {
    let total = ms / 1000;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

impl MainWindow {
    fn render_mini(&self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.theme;
        let track = self.current_track();
        let title = track.map(|track| track.title.clone()).unwrap_or_else(|| "RGmusic".into());
        let artist = track.map(|track| track.artist.clone()).unwrap_or_default();
        let cover = track.and_then(|track| {
            (!track.cover.is_empty() && std::path::Path::new(&track.cover).is_file())
                .then(|| PathBuf::from(&track.cover))
        });
        let progress = if self.current_duration() == 0 {
            0.0
        } else {
            (self.progress_ms as f32 / self.current_duration() as f32).clamp(0.0, 1.0)
        };
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .rounded(t.r_md())
            .overflow_hidden()
            .bg(t.bg_player)
            .border_1()
            .border_color(t.border)
            .text_color(t.text)
            .child(
                div()
                    .h(px(18.0))
                    .w_full()
                    .bg(t.bg_elevated)
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(8.0))
                    .text_size(px(10.5))
                    .text_color(t.text_muted)
                    .on_mouse_down(MouseButton::Left, cx.listener(|_, _, window, _| {
                        window.start_window_move();
                    }))
                    .child("RGmusic · Mini")
                    .child(
                        div()
                            .id("mini-close")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_mini(window, cx);
                                cx.notify();
                            }))
                            .child("▣"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap_3()
                    .px(px(12.0))
                    .child(if let Some(path) = cover {
                        div()
                            .size(px(72.0))
                            .rounded(t.r_sm())
                            .overflow_hidden()
                            .child(img(path).size(px(72.0)).object_fit(ObjectFit::Cover))
                            .into_any_element()
                    } else {
                        div()
                            .size(px(72.0))
                            .rounded(t.r_sm())
                            .bg(t.accent_soft)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(26.0))
                            .text_color(t.accent)
                            .child("♪")
                            .into_any_element()
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .flex_1()
                            .overflow_hidden()
                            .child(div().text_size(px(14.0)).text_color(t.text).child(title))
                            .child(div().text_size(px(11.0)).text_color(t.text_muted).child(artist))
                            .child(
                                div()
                                    .h(px(4.0))
                                    .w_full()
                                    .rounded_full()
                                    .bg(t.bg_soft)
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(progress))
                                            .rounded_full()
                                            .bg(t.accent),
                                    ),
                            ),
                    )
                    .child(
                        ui::icon_button("mini-prev", "◀", t, false, 30.0, 13.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.prev_track();
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("mini-play")
                            .size(px(38.0))
                            .rounded_full()
                            .bg(t.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(t.accent_text)
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_play();
                                cx.notify();
                            }))
                            .child(if self.playing { "❚❚" } else { "▶" }),
                    )
                    .child(
                        ui::icon_button("mini-next", "▶", t, false, 30.0, 13.0)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.next_track(false);
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.mini_mode {
            return self.render_mini(window, cx);
        }
        let t = self.theme;
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.background())
            .text_color(t.text)
            .key_context("RGmusic")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::on_play_pause))
            .on_action(cx.listener(Self::on_next))
            .on_action(cx.listener(Self::on_prev))
            .on_action(cx.listener(Self::on_volume_up))
            .on_action(cx.listener(Self::on_volume_down))
            .on_action(cx.listener(Self::on_toggle_sidebar))
            .on_action(cx.listener(Self::on_focus_search))
            .on_action(cx.listener(Self::on_settings))
            .on_action(cx.listener(Self::on_toggle_theme))
            .on_action(cx.listener(Self::on_close_overlay))
            .on_action(cx.listener(Self::on_quit))
            .child(self.render_background_art())
            .child(self.render_visual_fx())
            .child(self.render_titlebar(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .overflow_hidden()
                    .when(self.sidebar_open, |this| this.child(self.render_sidebar(cx)))
                    .child(self.render_content(window, cx)),
            )
            .child(self.render_player(cx))
            .child(self.render_overlays(cx))
            .into_any_element()
    }
}

/// 任务栏歌词设置（独立持久化，与外观偏好解耦）。
#[derive(Debug, Clone, Serialize, Deserialize)]
struct TaskbarLyricPrefs {
    enabled: bool,
    color: String,
    display: String,
}

impl Default for TaskbarLyricPrefs {
    fn default() -> Self {
        Self {
            enabled: false,
            color: String::new(),
            display: "all".to_string(),
        }
    }
}

fn taskbar_prefs_path() -> PathBuf {
    crate::core_service::data_dir().join("taskbar_lyric.json")
}

fn load_taskbar_prefs() -> TaskbarLyricPrefs {
    std::fs::read_to_string(taskbar_prefs_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_taskbar_prefs(prefs: &TaskbarLyricPrefs) {
    if let Ok(raw) = serde_json::to_string_pretty(prefs) {
        let _ = std::fs::write(taskbar_prefs_path(), raw);
    }
}

#[cfg(test)]
mod tests {
    use super::reorder_queue;

    #[test]
    fn reorder_moves_current_track_and_updates_position() {
        let mut queue = vec![1, 2, 3, 4, 5];
        let mut pos = 2; // track 3
        reorder_queue(&mut queue, &mut pos, 2, 4);
        assert_eq!(queue, vec![1, 2, 4, 5, 3]);
        assert_eq!(pos, 4);
    }

    #[test]
    fn reorder_from_before_current_to_after_current() {
        let mut queue = vec![1, 2, 3, 4, 5];
        let mut pos = 3; // track 4
        reorder_queue(&mut queue, &mut pos, 0, 3);
        assert_eq!(queue, vec![2, 3, 4, 1, 5]);
        assert_eq!(pos, 2);
    }

    #[test]
    fn reorder_from_after_current_to_before_current() {
        let mut queue = vec![1, 2, 3, 4, 5];
        let mut pos = 1; // track 2
        reorder_queue(&mut queue, &mut pos, 4, 0);
        assert_eq!(queue, vec![5, 1, 2, 3, 4]);
        assert_eq!(pos, 2);
    }

    #[test]
    fn reorder_ignores_same_or_out_of_range_indices() {
        let mut queue = vec![1, 2, 3];
        let mut pos = 1;
        reorder_queue(&mut queue, &mut pos, 1, 1);
        reorder_queue(&mut queue, &mut pos, 0, 9);
        reorder_queue(&mut queue, &mut pos, 9, 0);
        assert_eq!(queue, vec![1, 2, 3]);
        assert_eq!(pos, 1);
    }
}
