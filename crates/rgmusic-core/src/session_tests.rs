//! Ported Node tests: cold session restore and explicit progress persistence.

use std::collections::HashMap;

use crate::player::{PlayState, PlayerController, QueueItem};
use crate::session::{
    restore_cold, Caches, SavedSession, SessionStore, PLAY_PROGRESS_STORAGE_KEY,
    PLAY_SESSION_STORAGE_KEY,
};

#[test]
fn cold_restore_missing_track_does_not_inherit_progress_or_duration() {
    let mut st = PlayerController::default();
    let saved = SavedSession {
        v: 1,
        revision: "r".into(),
        repeat: Default::default(),
        shuffle: false,
        queue: vec![
            QueueItem::track(1),
            QueueItem::track(2),
            QueueItem::track(3),
            QueueItem::track(4),
        ],
        q_index: 3,
        up_next_count: 0,
        current: Some(PlayState::track(4)),
        pos: 45_000,
        dur: 240_000,
        caches: Caches::default(),
    };
    let library = vec![(QueueItem::track(1), 60_000u64)];
    let outcome = restore_cold(&mut st, &saved, &library);
    assert!(outcome.substituted);
    assert_eq!(st.current.as_ref().unwrap().id, Some(1));
    assert_eq!(st.pos, 0);
    assert_eq!(st.dur, 60_000);
}

#[test]
fn explicit_progress_keeps_full_queue_compact() {
    let mut st = PlayerController::default();
    let queue: Vec<QueueItem> = (0..2000).map(QueueItem::track).collect();
    st.set_queue(queue, 0);
    st.current = Some(PlayState::track(0));
    st.pos = 100;
    st.dur = 120_000;
    let mut storage = HashMap::new();
    let mut store = SessionStore::new();
    store.persist(&st, &Caches::default(), &mut storage);
    let full_len = storage.get(PLAY_SESSION_STORAGE_KEY).unwrap().len();

    st.pos = 8100;
    store.persist(&st, &Caches::default(), &mut storage);
    let progress = storage.get(PLAY_PROGRESS_STORAGE_KEY).unwrap().clone();
    assert!(progress.len() < 512);
    assert_ne!(PLAY_SESSION_STORAGE_KEY, PLAY_PROGRESS_STORAGE_KEY);
    assert!(full_len > progress.len());
    assert_eq!(SessionStore::read(&storage).unwrap().pos, 8100);
}

#[test]
fn progress_survives_index_jump_to_last_item() {
    let mut st = PlayerController::default();
    let queue: Vec<QueueItem> = (0..2000).map(QueueItem::track).collect();
    st.set_queue(queue, 0);
    st.current = Some(PlayState::track(0));
    let mut storage = HashMap::new();
    let mut store = SessionStore::new();
    store.persist(&st, &Caches::default(), &mut storage);
    st.q_index = 1999;
    st.current = Some(PlayState::track(1999));
    store.persist(&st, &Caches::default(), &mut storage);
    let saved = SessionStore::read(&storage).unwrap();
    assert_eq!(saved.queue[saved.q_index as usize].id, Some(1999));
    assert_eq!(saved.current.unwrap().id, Some(1999));
}

#[test]
fn minimal_session_payload_is_accepted() {
    let mut storage = HashMap::new();
    storage.insert(
        PLAY_SESSION_STORAGE_KEY.to_string(),
        r#"{"v":1,"pos":42}"#.to_string(),
    );
    let saved = SessionStore::read(&storage).expect("minimal payload parses");
    assert_eq!(saved.pos, 42);
    assert!(saved.queue.is_empty());
}
