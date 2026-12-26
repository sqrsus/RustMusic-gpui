//! Play-session persistence.
//!
//! Port of `src/store/playSession.ts`.  The browser `localStorage` is replaced
//! by a simple string map so the same logic can be tested without a UI and be
//! backed by SQLite / a file in the app crate.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::player::{PlayerController, QueueItem, RepeatMode};

pub const PLAY_SESSION_STORAGE_KEY: &str = "rgmusic.playSession.v1";
pub const PLAY_PROGRESS_STORAGE_KEY: &str = "rgmusic.playProgress.v1";
pub const MAX_SAVED_QUEUE: usize = 1500;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Caches {
    #[serde(default)]
    pub netease: Value,
    #[serde(default)]
    pub qq: Value,
    #[serde(default)]
    pub kugou: Value,
    #[serde(default)]
    pub bili: Value,
    #[serde(default)]
    pub nd: Value,
}

impl Default for Caches {
    fn default() -> Self {
        Self {
            netease: Value::Object(Default::default()),
            qq: Value::Object(Default::default()),
            kugou: Value::Object(Default::default()),
            bili: Value::Object(Default::default()),
            nd: Value::Object(Default::default()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSession {
    pub v: u32,
    #[serde(default)]
    pub revision: String,
    #[serde(default)]
    pub repeat: RepeatMode,
    #[serde(default)]
    pub shuffle: bool,
    #[serde(default)]
    pub queue: Vec<QueueItem>,
    #[serde(default)]
    pub q_index: i32,
    #[serde(default)]
    pub up_next_count: i32,
    #[serde(default)]
    pub current: Option<crate::player::PlayState>,
    #[serde(default)]
    pub pos: u64,
    #[serde(default)]
    pub dur: u64,
    #[serde(default)]
    pub caches: Caches,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    revision: String,
    q_index: i32,
    up_next_count: i32,
    current: Option<crate::player::PlayState>,
    repeat: RepeatMode,
    shuffle: bool,
    pos: u64,
    dur: u64,
}

#[derive(Debug, Clone)]
struct Snapshot {
    revision: String,
    start: i32,
    queue_generation: u64,
}

/// Session writer.  Keep one instance per app process.
#[derive(Debug, Default)]
pub struct SessionStore {
    snapshot: Option<Snapshot>,
    revision: u64,
}

impl SessionStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn persist(
        &mut self,
        st: &PlayerController,
        caches: &Caches,
        storage: &mut HashMap<String, String>,
    ) {
        if let Some(prev) = &self.snapshot {
            if prev.queue_generation == st.queue_generation {
                let q_index = st.q_index - prev.start;
                let size = st.queue.len().min(MAX_SAVED_QUEUE) as i32;
                if q_index >= 0 && q_index < size {
                    let progress = Progress {
                        revision: prev.revision.clone(),
                        q_index,
                        up_next_count: st
                            .up_next_count
                            .min((size - 1 - q_index).max(0)),
                        current: st.current.clone(),
                        repeat: st.repeat,
                        shuffle: st.shuffle,
                        pos: st.pos,
                        dur: st.dur,
                    };
                    if let Ok(raw) = serde_json::to_string(&progress) {
                        storage.insert(PLAY_PROGRESS_STORAGE_KEY.to_string(), raw);
                    }
                    return;
                }
            }
        }

        let (queue_slice, saved_q_index, start) = if st.queue.len() > MAX_SAVED_QUEUE {
            let half = MAX_SAVED_QUEUE / 2;
            let start = (st.q_index - half as i32)
                .max(0)
                .min((st.queue.len() - MAX_SAVED_QUEUE) as i32);
            let slice = st.queue[start as usize..start as usize + MAX_SAVED_QUEUE].to_vec();
            (slice, (st.q_index - start).max(0), start)
        } else {
            (st.queue.clone(), st.q_index, 0)
        };
        self.revision += 1;
        let revision = format!("rust-{}", self.revision);
        let payload = SavedSession {
            v: 1,
            revision: revision.clone(),
            repeat: st.repeat,
            shuffle: st.shuffle,
            queue: queue_slice.clone(),
            q_index: saved_q_index,
            up_next_count: st
                .up_next_count
                .min((queue_slice.len() as i32 - 1 - saved_q_index).max(0)),
            current: st.current.clone(),
            pos: st.pos,
            dur: st.dur,
            caches: caches.clone(),
        };
        if let Ok(raw) = serde_json::to_string(&payload) {
            storage.insert(PLAY_SESSION_STORAGE_KEY.to_string(), raw);
        }
        self.snapshot = Some(Snapshot {
            revision,
            start,
            queue_generation: st.queue_generation,
        });
    }

    pub fn read(storage: &HashMap<String, String>) -> Option<SavedSession> {
        let raw = storage.get(PLAY_SESSION_STORAGE_KEY)?;
        let mut saved: SavedSession = serde_json::from_str(raw).ok()?;
        if saved.v == 1 && !saved.revision.is_empty() {
            if let Some(praw) = storage.get(PLAY_PROGRESS_STORAGE_KEY) {
                if let Ok(p) = serde_json::from_str::<Progress>(praw) {
                    if p.revision == saved.revision
                        && p.q_index >= 0
                        && (p.q_index as usize) < saved.queue.len()
                    {
                        saved.q_index = p.q_index;
                        saved.up_next_count = p.up_next_count;
                        saved.current = p.current;
                        saved.repeat = p.repeat;
                        saved.shuffle = p.shuffle;
                        saved.pos = p.pos;
                        saved.dur = p.dur;
                    }
                }
            }
        }
        Some(saved)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoreOutcome {
    pub substituted: bool,
    pub seek_ms: Option<u64>,
}

/// Cold-start restore.  `library` is `(item, duration_ms)` for currently
/// available local tracks.  A missing original track is substituted by the
/// first available one without inheriting stale progress/duration.
pub fn restore_cold(
    st: &mut PlayerController,
    saved: &SavedSession,
    library: &[(QueueItem, u64)],
) -> RestoreOutcome {
    st.queue = saved.queue.clone();
    st.q_index = saved.q_index;
    st.up_next_count = saved.up_next_count;
    st.repeat = saved.repeat;
    st.shuffle = saved.shuffle;
    st.queue_generation = st.queue_generation.wrapping_add(1);
    if st.shuffle {
        st.shuffle_order = (0..st.queue.len()).collect();
    }

    let saved_current = saved.current.clone();
    let matched = saved_current.as_ref().is_some_and(|cur| {
        if cur.kind != "track" {
            return true;
        }
        let Some(id) = cur.id else { return false };
        library.iter().any(|(item, _)| item.id == Some(id))
    });
    if matched {
        st.current = saved_current;
        st.pos = saved.pos;
        st.dur = saved.dur;
        st.mark_cold_restored(saved.pos);
        RestoreOutcome {
            substituted: false,
            seek_ms: st.pending_cold_seek_ms,
        }
    } else if let Some((item, dur)) = library.first() {
        st.current = Some(crate::player::PlayState {
            kind: item.kind.clone(),
            id: item.id,
            duration_ms: *dur,
            ..Default::default()
        });
        st.pos = 0;
        st.dur = *dur;
        st.cold_restored = true;
        st.pending_cold_seek_ms = None;
        RestoreOutcome {
            substituted: true,
            seek_ms: None,
        }
    } else {
        st.current = None;
        st.pos = 0;
        st.dur = 0;
        RestoreOutcome {
            substituted: false,
            seek_ms: None,
        }
    }
}
