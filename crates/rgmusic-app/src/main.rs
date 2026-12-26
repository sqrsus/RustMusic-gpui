//! RGmusic GPUI shell bootstrap (P2).

#![windows_subsystem = "windows"]

mod actions;
mod assets;
mod core_service;
mod demo;
mod desktop_lyrics;
mod online;
mod main_window;
mod play_session;
mod texture_cache;
mod theme;
mod ui;
mod window_state;

use std::sync::Arc;

use async_channel::unbounded;
use gpui::prelude::*;
use gpui::{
    point, px, size, App, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};
use gpui_platform::application;

use core_service::CoreService;
use main_window::{MainWindow, PlatformHandles};

fn window_hwnd(window: &gpui::Window) -> isize {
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
use rgmusic_platform::hotkeys::HotkeyService;
use rgmusic_platform::media;
use rgmusic_platform::tray::TrayService;
use theme::Theme;

const LOG_MAX_BYTES: u64 = 5 * 1024 * 1024;

fn log_dir() -> std::path::PathBuf {
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return std::path::PathBuf::from(local).join("RGmusic").join("logs");
    }
    if let Ok(home) = std::env::var("HOME") {
        return std::path::PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("rgmusic")
            .join("logs");
    }
    std::env::temp_dir().join("rgmusic-logs")
}

fn setup_logging() -> std::path::PathBuf {
    let dir = log_dir();
    let mut path = dir.join("rgmusic-gpui.log");
    let mut file = None;
    if std::fs::create_dir_all(&dir).is_ok() {
        if std::fs::metadata(&path).map(|m| m.len() > LOG_MAX_BYTES).unwrap_or(false) {
            let _ = std::fs::rename(&path, dir.join("rgmusic-gpui.log.old"));
        }
        file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();
    }
    if file.is_none() {
        path = std::env::temp_dir().join("rgmusic-gpui.log");
        file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();
    }
    let mut builder = env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info"),
    );
    if let Some(file) = file {
        builder.target(env_logger::Target::Pipe(Box::new(file)));
    }
    let _ = builder.try_init();
    let panic_path = path.clone();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&panic_path)
        {
            let _ = writeln!(f, "PANIC: {info}");
        }
    }));
    path
}

fn show_fatal_error(message: &str) {
    log::error!("{message}");
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let title: Vec<u16> = "RGmusic".encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = MessageBoxW(
                None,
                PCWSTR(text.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    eprintln!("{message}");
}

fn main() {
    let log_path = setup_logging();
    log::info!("[boot] start");
    let _instance =
        match rgmusic_platform::single_instance::acquire() {
            rgmusic_platform::single_instance::AcquireOutcome::Acquired(guard) => Some(guard),
            rgmusic_platform::single_instance::AcquireOutcome::AlreadyRunning => {
                log::info!("[boot] another instance is running; activating existing window");
                rgmusic_platform::single_instance::activate_existing();
                return;
            }
            rgmusic_platform::single_instance::AcquireOutcome::Failed(err) => {
                log::warn!("[single-instance] {err}; continuing without instance guard");
                None
            }
        };

    log::info!("[boot] instance ok");
    let (tray_tx, tray_rx) = unbounded();
    let tray = match TrayService::start(tray_tx) {
        Ok(tray) => Some(tray),
        Err(err) => {
            log::warn!("[tray] {err}");
            None
        }
    };

    log::info!("[boot] tray ok");
    let (hotkey_tx, hotkey_rx) = unbounded();
    let defaults = rgmusic_core::host::default_bindings();
    let binding_refs: Vec<(&str, &str)> = defaults
        .iter()
        .map(|(action, combo)| (action.as_str(), combo.as_str()))
        .collect();
    let hotkeys = match HotkeyService::start(&binding_refs, hotkey_tx) {
        Ok(service) => Some(service),
        Err(err) => {
            log::warn!("[hotkeys] {err}");
            None
        }
    };

    log::info!("[boot] hotkeys ok");
    let (media_tx_action, media_rx) = unbounded();
    let (hwnd_tx, hwnd_rx) = unbounded();
    let media_tx = media::spawn(media_tx_action, hwnd_rx);

    #[cfg(windows)]
    rgmusic_platform::taskbar_lyric::spawn();

    let args: Vec<String> = std::env::args().collect();
    let demo_mode = args.iter().any(|a| a == "--demo");
    let scan_path = args
        .iter()
        .position(|a| a == "--scan")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let core = if demo_mode {
        None
    } else {
        match CoreService::init(media_tx.clone()) {
            Ok(service) => {
                if let Some(path) = scan_path.as_deref() {
                    match service.add_folder(path) {
                        Ok(true) => log::info!("[core] scan queued for {path}"),
                        Ok(false) => log::info!("[core] folder already in library: {path}"),
                        Err(err) => log::warn!("[core] add folder {path} failed: {err}"),
                    }
                }
                Some(service)
            }
            Err(err) => {
                log::error!("[core] init failed: {err}");
                show_fatal_error(&format!(
                    "RGmusic 初始化失败：\n{err}\n\n日志：{}",
                    log_path.display()
                ));
                return;
            }
        }
    };

    let handles = PlatformHandles {
        tray,
        hotkeys,
        tray_rx,
        hotkey_rx,
        media_rx,
        media_tx,
        hwnd_tx,
        core,
    };

    log::info!("[boot] media ok");
    application().run(move |cx: &mut App| {
        log::info!("[boot] app launched");
        cx.bind_keys(actions::bindings());
        log::info!("[boot] keys bound");
        let theme = Theme::load();
        let geometry = window_state::load();
        log::info!("[boot] geometry {:?}", geometry);
        let bounds = Bounds {
            origin: point(px(geometry.x), px(geometry.y)),
            size: size(px(geometry.width), px(geometry.height)),
        };
        let handles = Arc::new(HandlesSlot::new(handles));
        log::info!("[boot] opening window");
        let task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("RGmusic".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                is_movable: true,
                is_resizable: true,
                ..Default::default()
            },
            move |window, cx| {
                log::info!("[boot] building window");
                #[cfg(windows)]
                {
                    use raw_window_handle::RawWindowHandle;
                    if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window) {
                        if let RawWindowHandle::Win32(win) = handle.as_raw() {
                            rgmusic_platform::win::apply_rounded_corners(
                                win.hwnd.get() as isize,
                                !window.is_maximized(),
                            );
                        }
                    }
                }
                let h = handles.take();
                let hwnd = window_hwnd(window);
                let _ = h.hwnd_tx.send_blocking(hwnd);
                let view = cx.new(|cx| MainWindow::new(window, cx, theme, h));
                let close_view = view.clone();
                window.on_window_should_close(cx, move |window, cx| {
                    let allow = close_view
                        .update(cx, |this, cx| this.on_window_close_requested(window, cx));
                    if allow {
                        cx.quit();
                    }
                    allow
                });
                if geometry.maximized {
                    window.zoom_window();
                }
                log::info!("[boot] window view created");
                view
            },
        );
        log::info!("[boot] open_window called");
        task.detach_and_log_err(cx);
        log::info!("[boot] detach done");
        cx.activate(true);
        log::info!("[boot] activate done");
    });
}

/// `PlatformHandles` is not `Clone`; the window builder is `FnOnce`, so a small
/// option slot lets us move it into the closure exactly once.
struct HandlesSlot(parking_lot::Mutex<Option<PlatformHandles>>);

impl HandlesSlot {
    fn new(handles: PlatformHandles) -> Self {
        Self(parking_lot::Mutex::new(Some(handles)))
    }
    fn take(&self) -> PlatformHandles {
        self.0.lock().take().expect("platform handles moved twice")
    }
}
