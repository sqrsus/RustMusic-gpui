//! `AppCore` owns all authoritative business state.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Arc;

use parking_lot::Mutex;
use rusqlite::Connection;
use serde_json::Value;

use crate::db;
use crate::engine::Engine;
use crate::events::EventBus;
use crate::host::Host;
use crate::player::PlayerController;

pub struct AppCore {
    pub db: Mutex<Connection>,
    pub engine: Arc<Engine>,
    pub app_data: PathBuf,
    pub events: Arc<EventBus>,
    pub host: Arc<dyn Host>,
    pub scan_last: Mutex<Value>,
    pub dlyrics_locked: AtomicBool,
    pub close_to_tray: AtomicBool,
    pub sleep_deadline_ms: AtomicU64,
    pub dlyrics_state: Mutex<Value>,
    pub library_rev: AtomicU64,
    pub recent_rev: AtomicU64,
    pub pending_wake_events: Mutex<Vec<(String, Value)>>,
    pub player: Mutex<PlayerController>,
}

impl AppCore {
    pub fn new(
        db: Connection,
        engine: Arc<Engine>,
        app_data: PathBuf,
        events: Arc<EventBus>,
        host: Arc<dyn Host>,
    ) -> Arc<Self> {
        let close_to_tray = db::get_setting(&db, "close_action")
            .map(|action| action != "exit")
            .unwrap_or(true);
        Arc::new(Self {
            db: Mutex::new(db),
            engine,
            app_data,
            events,
            host,
            scan_last: Mutex::new(serde_json::json!({ "active": false, "done": 0, "total": 0 })),
            dlyrics_locked: AtomicBool::new(false),
            close_to_tray: AtomicBool::new(close_to_tray),
            sleep_deadline_ms: AtomicU64::new(0),
            dlyrics_state: Mutex::new(serde_json::json!({})),
            library_rev: AtomicU64::new(0),
            recent_rev: AtomicU64::new(0),
            pending_wake_events: Mutex::new(Vec::new()),
            player: Mutex::new(PlayerController::default()),
        })
    }

    /// Authoritative queue/player state machine.
    pub fn player(&self) -> parking_lot::MutexGuard<'_, PlayerController> {
        self.player.lock()
    }

    /// Resolve the effective cache root (`cache_dir` setting, else app data).
    pub fn cache_root(&self) -> PathBuf {
        let custom = {
            let conn = self.db.lock();
            db::get_setting(&conn, "cache_dir").filter(|s| !s.trim().is_empty())
        };
        match custom {
            Some(dir) => PathBuf::from(dir),
            None => self.app_data.clone(),
        }
    }

    pub fn emit(&self, topic: &str, payload: Value) {
        self.events.emit_json(topic, payload);
    }

    pub fn emit_to(&self, target: crate::events::EventTarget, topic: &str, payload: Value) {
        self.events.emit_to_json(target, topic, payload);
    }

    pub fn bump_library_rev(&self) {
        self.library_rev
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn bump_recent_rev(&self) {
        self.recent_rev
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
