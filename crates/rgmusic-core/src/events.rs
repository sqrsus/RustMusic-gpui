//! Typed core event model.
//!
//! The core exposes a typed event enum plus a lightweight in-process bus.
//! High-frequency data (play
//! position, FFT bands) is additionally kept as a "latest snapshot" so UI
//! entities can poll it per animation frame instead of receiving a storm of
//! events.

use std::collections::HashMap;
use std::sync::Arc;

use async_channel::{Receiver, Sender};
use parking_lot::Mutex;
use serde_json::Value;

/// Target window for events that used to be window-specific (`emit_to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventTarget {
    Broadcast,
    Main,
    DesktopLyrics,
}

impl EventTarget {
    pub fn label(self) -> &'static str {
        match self {
            EventTarget::Broadcast => "",
            EventTarget::Main => "main",
            EventTarget::DesktopLyrics => "desktop-lyrics",
        }
    }
}

/// Typed core events.  `Raw` keeps forward compatibility for new topics while
/// all existing topics map onto named variants.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    PlayerState(Value),
    PlayerStop(Value),
    PlayerTrackEnded(Value),
    PlayerError(Value),
    ScanProgress { target: EventTarget, payload: Value },
    LibraryChanged { target: EventTarget, payload: Value },
    DownloadProgress(Value),
    FxSpectrum { target: EventTarget, payload: Value },
    QualityFallback(Value),
    RecognizeTick { target: EventTarget, payload: Value },
    QqSessionExpired,
    UpdateAvailable(Value),
    UpdateProgress(Value),
    UpdateDownloadProgress(Value),
    DlyricsState { target: EventTarget, payload: Value },
    DlyricsOpened(Value),
    DlyricsClosed(Value),
    DlyricsLock(Value),
    MediaControl(Value),
    LanguageChanged(Value),
    TrayChanged,
    Raw { topic: String, target: EventTarget, payload: Value },
}

impl CoreEvent {
    pub fn topic(&self) -> &str {
        match self {
            CoreEvent::PlayerState(_) => "player://state",
            CoreEvent::PlayerStop(_) => "player://stop",
            CoreEvent::PlayerTrackEnded(_) => "player://track-ended",
            CoreEvent::PlayerError(_) => "player://error",
            CoreEvent::ScanProgress { .. } => "scan://progress",
            CoreEvent::LibraryChanged { .. } => "library://changed",
            CoreEvent::DownloadProgress(_) => "download://progress",
            CoreEvent::FxSpectrum { .. } => "fx://spectrum",
            CoreEvent::QualityFallback(_) => "player://quality-fallback",
            CoreEvent::RecognizeTick { .. } => "recognize://tick",
            CoreEvent::QqSessionExpired => "qq://session-expired",
            CoreEvent::UpdateAvailable(_) => "update://available",
            CoreEvent::UpdateProgress(_) => "update://progress",
            CoreEvent::UpdateDownloadProgress(_) => "update://download-progress",
            CoreEvent::DlyricsState { .. } => "dlyrics://state",
            CoreEvent::DlyricsOpened(_) => "dlyrics://opened",
            CoreEvent::DlyricsClosed(_) => "dlyrics://closed",
            CoreEvent::DlyricsLock(_) => "dlyrics://lock",
            CoreEvent::MediaControl(_) => "media://control",
            CoreEvent::LanguageChanged(_) => "app://language-changed",
            CoreEvent::TrayChanged => "tray://changed",
            CoreEvent::Raw { topic, .. } => topic,
        }
    }

    pub fn target(&self) -> EventTarget {
        match self {
            CoreEvent::ScanProgress { target, .. }
            | CoreEvent::LibraryChanged { target, .. }
            | CoreEvent::FxSpectrum { target, .. }
            | CoreEvent::RecognizeTick { target, .. }
            | CoreEvent::DlyricsState { target, .. }
            | CoreEvent::Raw { target, .. } => *target,
            _ => EventTarget::Broadcast,
        }
    }

    pub fn payload(&self) -> Value {
        match self {
            CoreEvent::PlayerState(v)
            | CoreEvent::PlayerStop(v)
            | CoreEvent::PlayerTrackEnded(v)
            | CoreEvent::PlayerError(v)
            | CoreEvent::DownloadProgress(v)
            | CoreEvent::QualityFallback(v)
            | CoreEvent::UpdateAvailable(v)
            | CoreEvent::UpdateProgress(v)
            | CoreEvent::UpdateDownloadProgress(v)
            | CoreEvent::DlyricsOpened(v)
            | CoreEvent::DlyricsClosed(v)
            | CoreEvent::DlyricsLock(v)
            | CoreEvent::MediaControl(v)
            | CoreEvent::LanguageChanged(v) => v.clone(),
            CoreEvent::ScanProgress { payload, .. }
            | CoreEvent::LibraryChanged { payload, .. }
            | CoreEvent::FxSpectrum { payload, .. }
            | CoreEvent::RecognizeTick { payload, .. }
            | CoreEvent::DlyricsState { payload, .. }
            | CoreEvent::Raw { payload, .. } => payload.clone(),
            CoreEvent::QqSessionExpired | CoreEvent::TrayChanged => Value::Null,
        }
    }

    /// Map a legacy topic string onto a typed event.
    pub fn from_topic(topic: &str, target: EventTarget, payload: Value) -> Self {
        match topic {
            "player://state" => CoreEvent::PlayerState(payload),
            "player://stop" => CoreEvent::PlayerStop(payload),
            "player://track-ended" => CoreEvent::PlayerTrackEnded(payload),
            "player://error" => CoreEvent::PlayerError(payload),
            "scan://progress" => CoreEvent::ScanProgress { target, payload },
            "library://changed" => CoreEvent::LibraryChanged { target, payload },
            "download://progress" => CoreEvent::DownloadProgress(payload),
            "fx://spectrum" => CoreEvent::FxSpectrum { target, payload },
            "player://quality-fallback" => CoreEvent::QualityFallback(payload),
            "recognize://tick" => CoreEvent::RecognizeTick { target, payload },
            "qq://session-expired" => CoreEvent::QqSessionExpired,
            "update://available" => CoreEvent::UpdateAvailable(payload),
            "update://progress" => CoreEvent::UpdateProgress(payload),
            "update://download-progress" => CoreEvent::UpdateDownloadProgress(payload),
            "dlyrics://state" => CoreEvent::DlyricsState { target, payload },
            "dlyrics://opened" => CoreEvent::DlyricsOpened(payload),
            "dlyrics://closed" => CoreEvent::DlyricsClosed(payload),
            "dlyrics://lock" => CoreEvent::DlyricsLock(payload),
            "media://control" => CoreEvent::MediaControl(payload),
            "app://language-changed" => CoreEvent::LanguageChanged(payload),
            "tray://changed" => CoreEvent::TrayChanged,
            other => CoreEvent::Raw {
                topic: other.to_string(),
                target,
                payload,
            },
        }
    }
}

/// In-process fan-out event bus with latest-snapshot storage.
#[derive(Default)]
pub struct EventBus {
    subscribers: Mutex<Vec<Sender<Arc<CoreEvent>>>>,
    latest: Mutex<HashMap<String, Value>>,
}

impl EventBus {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn subscribe(&self) -> Receiver<Arc<CoreEvent>> {
        // Bounded fan-out so a stalled subscriber cannot grow memory without
        // bound; real-time state (player://state, fx://spectrum, ...) is
        // available through `latest()` for frame-based polling.
        let (tx, rx) = async_channel::bounded(2048);
        self.subscribers.lock().push(tx);
        rx
    }

    pub fn emit(&self, event: CoreEvent) {
        let event = Arc::new(event);
        self.latest
            .lock()
            .insert(event.topic().to_string(), event.payload());
        let mut subs = self.subscribers.lock();
        subs.retain(|tx| tx.try_send(event.clone()).is_ok());
    }

    pub fn emit_json(&self, topic: &str, payload: Value) {
        self.emit(CoreEvent::from_topic(topic, EventTarget::Broadcast, payload));
    }

    pub fn emit_to_json(&self, target: EventTarget, topic: &str, payload: Value) {
        self.emit(CoreEvent::from_topic(topic, target, payload));
    }

    /// Latest payload for a topic (used for frame-based polling of high
    /// frequency snapshots such as position and FFT).
    pub fn latest(&self, topic: &str) -> Option<Value> {
        self.latest.lock().get(topic).cloned()
    }

    /// Update a latest-value snapshot without fanning it out to subscribers.
    /// Used for high-frequency visual data (e.g. `fx://spectrum` at ~30Hz)
    /// where the UI polls `latest()` instead of processing one event per frame.
    pub fn publish_latest(&self, topic: &str, payload: Value) {
        self.latest.lock().insert(topic.to_string(), payload);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn typed_mapping_and_latest_snapshot() {
        let bus = EventBus::new();
        let rx = bus.subscribe();
        bus.emit_json("player://state", json!({ "playing": true }));
        let ev = rx.try_recv().expect("event delivered");
        assert!(matches!(*ev, CoreEvent::PlayerState(_)));
        assert_eq!(ev.target(), EventTarget::Broadcast);
        assert_eq!(bus.latest("player://state").unwrap()["playing"], true);
    }

    #[test]
    fn window_target_is_preserved() {
        let bus = EventBus::new();
        let rx = bus.subscribe();
        bus.emit_to_json(EventTarget::DesktopLyrics, "dlyrics://state", json!({}));
        let ev = rx.try_recv().unwrap();
        assert_eq!(ev.target(), EventTarget::DesktopLyrics);
        assert_eq!(ev.topic(), "dlyrics://state");
    }

    #[test]
    fn latest_only_snapshot_does_not_fan_out() {
        let bus = EventBus::new();
        let rx = bus.subscribe();
        bus.publish_latest("fx://spectrum", json!({ "bands": [0.5] }));
        assert!(rx.try_recv().is_err());
        assert_eq!(bus.latest("fx://spectrum").unwrap()["bands"][0], 0.5);
    }
}
