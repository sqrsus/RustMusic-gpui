//! Transparent always-on-top desktop lyrics window.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    div, px, rgba, Context, FocusHandle, Focusable, MouseButton, Render, Window,
};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::core_service::data_dir;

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LyricsGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

fn geometry_path() -> PathBuf {
    data_dir().join("lyrics_window.json")
}

pub fn load_geometry() -> Option<LyricsGeometry> {
    std::fs::read_to_string(geometry_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
}

fn save_geometry(geometry: LyricsGeometry) {
    if let Ok(raw) = serde_json::to_string_pretty(&geometry) {
        let _ = std::fs::write(geometry_path(), raw);
    }
}

#[derive(Default)]
pub struct DesktopLyricsShared {
    text: Mutex<String>,
    trans: Mutex<String>,
    next: Mutex<String>,
    title: Mutex<String>,
    locked: AtomicBool,
    visible: AtomicBool,
    hwnd: AtomicIsize,
    font_size: AtomicU32,
}

impl DesktopLyricsShared {
    pub fn new() -> Arc<Self> {
        let shared = Arc::new(Self {
            font_size: AtomicU32::new(30),
            ..Self::default()
        });
        let weak = Arc::downgrade(&shared);
        std::thread::Builder::new()
            .name("lyrics-style".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(40));
                    let Some(shared) = weak.upgrade() else {
                        break;
                    };
                    let hwnd = shared.hwnd();
                    if hwnd != 0 {
                        rgmusic_platform::win::set_lyrics_click_through(hwnd, shared.locked());
                    }
                }
            })
            .ok();
        shared
    }

    pub fn update(&self, text: &str, trans: &str, next: &str, title: &str) {
        *self.text.lock() = text.to_string();
        *self.trans.lock() = trans.to_string();
        *self.next.lock() = next.to_string();
        *self.title.lock() = title.to_string();
    }

    pub fn set_hwnd(&self, hwnd: isize) {
        self.hwnd.store(hwnd, Ordering::SeqCst);
    }
    pub fn hwnd(&self) -> isize {
        self.hwnd.load(Ordering::SeqCst)
    }
    pub fn set_visible(&self, visible: bool) {
        self.visible.store(visible, Ordering::SeqCst);
    }
    pub fn visible(&self) -> bool {
        self.visible.load(Ordering::SeqCst)
    }
    pub fn set_locked(&self, locked: bool) {
        self.locked.store(locked, Ordering::SeqCst);
    }
    pub fn locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }
    pub fn set_font_size(&self, size: u32) {
        self.font_size.store(size.clamp(18, 56), Ordering::SeqCst);
    }
    pub fn font_size(&self) -> u32 {
        self.font_size.load(Ordering::SeqCst)
    }
    fn snapshot(&self) -> (String, String, String, String) {
        (
            self.text.lock().clone(),
            self.trans.lock().clone(),
            self.next.lock().clone(),
            self.title.lock().clone(),
        )
    }
}

pub struct DesktopLyricsView {
    shared: Arc<DesktopLyricsShared>,
    text: String,
    trans: String,
    next: String,
    title: String,
    locked: bool,
    font_size: u32,
    focus_handle: FocusHandle,
    _task: gpui::Task<()>,
    _bounds_sub: gpui::Subscription,
}

impl Focusable for DesktopLyricsView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DesktopLyricsView {
    pub fn new(
        shared: Arc<DesktopLyricsShared>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let hwnd = window_hwnd(window);
        #[cfg(windows)]
        {
            if hwnd != 0 {
                rgmusic_platform::win::configure_lyrics_window(hwnd, shared.locked());
            }
        }
        shared.set_hwnd(hwnd);
        shared.set_visible(true);
        let initial = window.bounds();
        save_geometry(LyricsGeometry {
            x: initial.origin.x.as_f32(),
            y: initial.origin.y.as_f32(),
            width: initial.size.width.as_f32(),
            height: initial.size.height.as_f32(),
        });
        let (text, trans, next, title) = shared.snapshot();
        let task = {
            let shared = shared.clone();
            cx.spawn(async move |this, cx| {
                let mut last = (String::new(), String::new(), String::new(), String::new(), 0u32, false);
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(100))
                        .await;
                    let snapshot = shared.snapshot();
                    let font_size = shared.font_size();
                    let locked = shared.locked();
                    if last.0 != snapshot.0
                        || last.1 != snapshot.1
                        || last.2 != snapshot.2
                        || last.3 != snapshot.3
                        || last.4 != font_size
                        || last.5 != locked
                    {
                        last = (
                            snapshot.0.clone(),
                            snapshot.1.clone(),
                            snapshot.2.clone(),
                            snapshot.3.clone(),
                            font_size,
                            locked,
                        );
                        let update = this.update(cx, |this, cx| {
                            this.text = snapshot.0;
                            this.trans = snapshot.1;
                            this.next = snapshot.2;
                            this.title = snapshot.3;
                            this.font_size = font_size;
                            this.locked = locked;
                            cx.notify();
                        });
                        if update.is_err() {
                            break;
                        }
                    }
                }
            })
        };
        let bounds_sub = cx.observe_window_bounds(window, |_this, window, _cx| {
            let bounds = window.bounds();
            save_geometry(LyricsGeometry {
                x: bounds.origin.x.as_f32(),
                y: bounds.origin.y.as_f32(),
                width: bounds.size.width.as_f32(),
                height: bounds.size.height.as_f32(),
            });
        });
        Self {
            shared,
            text,
            trans,
            next,
            title,
            locked: false,
            font_size: 30,
            focus_handle,
            _task: task,
            _bounds_sub: bounds_sub,
        }
    }
}

impl Render for DesktopLyricsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = self.locked;
        let font = self.font_size as f32;
        #[cfg(windows)]
        let hwnd = self.shared.hwnd();
        let controls = div()
            .flex()
            .items_center()
            .gap_2()
            .px(px(8.0))
            .py(px(2.0))
            .rounded_full()
            .bg(rgba(0x000000AA))
            .text_size(px(12.0))
            .text_color(rgba(0xFFFFFFEE))
            .child(
                div()
                    .id("dlyrics-smaller")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shared.set_font_size(this.font_size.saturating_sub(2));
                        cx.notify();
                    }))
                    .child("A-"),
            )
            .child(
                div()
                    .id("dlyrics-larger")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shared.set_font_size(this.font_size + 2);
                        cx.notify();
                    }))
                    .child("A+"),
            )
            .child(
                div()
                    .id("dlyrics-lock")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        log::info!("[dlyrics] lock button clicked");
                        this.shared.set_locked(true);
                        #[cfg(windows)]
                        rgmusic_platform::win::configure_lyrics_window(hwnd, true);
                        this.locked = true;
                        cx.notify();
                    }))
                    .child("锁定"),
            )
            .child(
                div()
                    .id("dlyrics-close")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        log::info!("[dlyrics] close button clicked");
                        this.shared.set_visible(false);
                        #[cfg(windows)]
                        rgmusic_platform::win::show_window(hwnd, false);
                        cx.notify();
                    }))
                    .child("✕"),
            );
        div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgba(0x00000000))
            .text_color(rgba(0xFFFFFFF2))
            .child(
                div()
                    .h(px(24.0))
                    .w_full()
                    .flex()
                    .justify_end()
                    .items_center()
                    .px(px(6.0))
                    .when(!locked, |this| this.child(controls)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .w_full()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .child(
                        div()
                            .px(px(18.0))
                            .py(px(6.0))
                            .rounded_full()
                            .bg(rgba(0x00000066))
                            .text_size(px(font))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |_, _: &gpui::MouseDownEvent, window, _| {
                                    if !locked {
                                        window.start_window_move();
                                    }
                                }),
                            )
                            .child(if self.text.is_empty() {
                                self.title.clone()
                            } else {
                                self.text.clone()
                            }),
                    )
                    .when(!self.trans.is_empty(), |this| {
                        this.child(
                            div()
                                .px(px(12.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(rgba(0x00000044))
                                .text_size(px((font * 0.6).max(12.0)))
                                .text_color(rgba(0xFFFFFFCC))
                                .child(self.trans.clone()),
                        )
                    })
                    .when(!self.next.is_empty(), |this| {
                        this.child(
                            div()
                                .text_size(px((font * 0.55).max(11.0)))
                                .text_color(rgba(0xFFFFFF88))
                                .child(self.next.clone()),
                        )
                    }),
            )
            .into_any_element()
    }
}
