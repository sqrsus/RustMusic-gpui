//! Tray icon + dynamic menu (tray-icon + muda).

use std::sync::Arc;

use async_channel::Sender;
use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    PlayPause,
    Next,
    Prev,
    Quit,
}

pub struct TrayService {
    _tray: TrayIcon,
    _menu: Menu,
    _quit: MenuItem,
    _show: MenuItem,
    _toggle: MenuItem,
    _next: MenuItem,
    _prev: MenuItem,
    _sep: PredefinedMenuItem,
}

fn load_icon() -> Option<Icon> {
    let bytes = include_bytes!("../assets/tray_icon.png");
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).ok()
}

impl TrayService {
    pub fn start(actions: Sender<TrayAction>) -> Result<Arc<Self>, String> {
        let menu = Menu::new();
        let show = MenuItem::new("显示 RGmusic", true, None);
        let toggle = MenuItem::new("播放 / 暂停", true, None);
        let next = MenuItem::new("下一首", true, None);
        let prev = MenuItem::new("上一首", true, None);
        let sep = PredefinedMenuItem::separator();
        let quit = MenuItem::new("退出", true, None);
        for item in [
            &show as &dyn muda::IsMenuItem,
            &toggle,
            &next,
            &prev,
            &sep,
            &quit,
        ] {
            menu.append(item).map_err(|e| e.to_string())?;
        }

        let mut builder = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip("RGmusic");
        if let Some(icon) = load_icon() {
            builder = builder.with_icon(icon);
        }
        let tray = builder.build().map_err(|e| e.to_string())?;
        log::info!("[tray] icon created");

        let ids = (
            show.id().clone(),
            toggle.id().clone(),
            next.id().clone(),
            prev.id().clone(),
            quit.id().clone(),
        );
        std::thread::Builder::new()
            .name("tray-events".into())
            .spawn(move || {
                let rx = MenuEvent::receiver();
                while let Ok(event) = rx.recv() {
                    let action = if event.id == ids.0 {
                        Some(TrayAction::Show)
                    } else if event.id == ids.1 {
                        Some(TrayAction::PlayPause)
                    } else if event.id == ids.2 {
                        Some(TrayAction::Next)
                    } else if event.id == ids.3 {
                        Some(TrayAction::Prev)
                    } else if event.id == ids.4 {
                        Some(TrayAction::Quit)
                    } else {
                        None
                    };
                    if let Some(a) = action {
                        if actions.send_blocking(a).is_err() {
                            break;
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;

        Ok(Arc::new(Self {
            _tray: tray,
            _menu: menu,
            _quit: quit,
            _show: show,
            _toggle: toggle,
            _next: next,
            _prev: prev,
            _sep: sep,
        }))
    }

    pub fn set_playing_label(&self, playing: bool) {
        self._toggle
            .set_text(if playing { "暂停" } else { "播放 / 暂停" });
    }

    pub fn set_tooltip(&self, text: &str) {
        let _ = self._tray.set_tooltip(Some(text));
    }
}
