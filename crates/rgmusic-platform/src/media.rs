//! System media session (Windows SMTC / Linux MPRIS).

use async_channel::{Receiver, Sender};
use std::time::Duration;

use async_channel::Sender as AsyncSender;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaAction {
    Play,
    Pause,
    Toggle,
    Next,
    Prev,
    Stop,
    SeekForward,
    SeekBackward,
    SetPosition(u64),
    Show,
}

#[derive(Debug, Clone)]
pub enum MediaMsg {
    Update {
        title: String,
        artist: String,
        album: String,
        duration_ms: u64,
        playing: bool,
        pos_ms: u64,
        cover: Option<String>,
    },
    Position {
        playing: bool,
        pos_ms: u64,
    },
    Clear,
}

pub fn spawn(
    actions: AsyncSender<MediaAction>,
    hwnd_rx: Receiver<isize>,
) -> Sender<MediaMsg> {
    let (tx, rx) = async_channel::unbounded::<MediaMsg>();
    std::thread::Builder::new()
        .name("media-session".into())
        .spawn(move || {
            let hwnd = hwnd_rx.recv_blocking().ok().filter(|h| *h != 0);
            let hwnd = hwnd.map(|h| h as *mut std::ffi::c_void);
            let handler = move |event: MediaControlEvent| {
                let action = match event {
                    MediaControlEvent::Play => Some(MediaAction::Play),
                    MediaControlEvent::Pause => Some(MediaAction::Pause),
                    MediaControlEvent::Toggle => Some(MediaAction::Toggle),
                    MediaControlEvent::Next => Some(MediaAction::Next),
                    MediaControlEvent::Previous => Some(MediaAction::Prev),
                    MediaControlEvent::Stop => Some(MediaAction::Stop),
                    MediaControlEvent::Seek(dir) | MediaControlEvent::SeekBy(dir, _) => {
                        Some(match dir {
                            SeekDirection::Forward => MediaAction::SeekForward,
                            SeekDirection::Backward => MediaAction::SeekBackward,
                        })
                    }
                    MediaControlEvent::SetPosition(pos) => {
                        Some(MediaAction::SetPosition(pos.0.as_millis() as u64))
                    }
                    MediaControlEvent::Raise => Some(MediaAction::Show),
                    _ => None,
                };
                if let Some(action) = action {
                    let _ = actions.send_blocking(action);
                }
            };

            let config = PlatformConfig {
                dbus_name: "rgmusic",
                display_name: "RGmusic",
                hwnd,
            };
            let mut controls = match MediaControls::new(config) {
                Ok(c) => c,
                Err(e) => {
                    log::warn!("[media] init failed: {e:?}");
                    return;
                }
            };
            if let Err(e) = controls.attach(handler) {
                log::warn!("[media] attach failed: {e:?}");
                return;
            }
            let _ = controls.set_playback(MediaPlayback::Stopped);
            log::info!("[media] session attached");

            while let Ok(msg) = rx.recv_blocking() {
                match msg {
                    MediaMsg::Update {
                        title,
                        artist,
                        album,
                        duration_ms,
                        playing,
                        pos_ms,
                        cover,
                    } => {
                        let _ = controls.set_metadata(MediaMetadata {
                            title: Some(&title),
                            artist: Some(&artist),
                            album: Some(&album),
                            cover_url: cover.as_deref(),
                            duration: Some(Duration::from_millis(duration_ms)),
                        });
                        let _ = controls.set_playback(if playing {
                            MediaPlayback::Playing {
                                progress: Some(MediaPosition(Duration::from_millis(pos_ms))),
                            }
                        } else {
                            MediaPlayback::Paused {
                                progress: Some(MediaPosition(Duration::from_millis(pos_ms))),
                            }
                        });
                    }
                    MediaMsg::Position { playing, pos_ms } => {
                        let progress = Some(MediaPosition(Duration::from_millis(pos_ms)));
                        let _ = controls.set_playback(if playing {
                            MediaPlayback::Playing { progress }
                        } else {
                            MediaPlayback::Paused { progress }
                        });
                    }
                    MediaMsg::Clear => {
                        let _ = controls.set_playback(MediaPlayback::Stopped);
            log::info!("[media] session attached");
                    }
                }
            }
        })
        .ok();
    tx
}
