//! Ported Node tests: playback queue / session state machine.

use crate::player::{FailureAction, PlayState, PlayerController, QueueItem, RepeatMode};

fn fixture() -> PlayerController {
    let mut p = PlayerController::default();
    p.set_queue(
        vec![
            QueueItem::track(1),
            QueueItem::track(2),
            QueueItem::track(1),
            QueueItem::track(3),
        ],
        1,
    );
    p.history = vec![0];
    p.play_seq = 5;
    p.playing = true;
    p.up_next_count = 1;
    p
}

#[test]
fn preload_second_a_advances_to_c_and_ignores_stale_snapshot() {
    let mut p = fixture();
    p.shuffle = true;
    p.shuffle_order = vec![0, 1, 2, 3];
    let mut ev = PlayState::track(1);
    ev.seq = Some(6);
    ev.playing = true;
    ev.preload_index = Some(2);
    assert!(p.apply_play_state(&ev));
    assert_eq!(p.q_index, 2);
    assert_eq!(p.history, vec![0, 1]);
    assert_eq!(p.up_next_count, 0);
    assert_eq!(p.peek_next_idx(true, false), Some(3));

    let mut stale = ev.clone();
    stale.seq = Some(5);
    stale.id = Some(2);
    assert!(!p.apply_play_state(&stale));
    assert_eq!(p.current.as_ref().unwrap().id, Some(1));
    assert_eq!(p.play_seq, 6);
}

#[test]
fn repeated_snapshot_does_not_duplicate_history() {
    let mut p = PlayerController::default();
    p.set_queue(vec![QueueItem::track(1); 3], 1);
    p.history = vec![0];
    let mut ev = PlayState::track(1);
    ev.seq = Some(6);
    ev.playing = true;
    ev.preload_index = Some(2);
    p.apply_play_state(&ev);
    p.apply_play_state(&ev);
    assert_eq!(p.q_index, 2);
    assert_eq!(p.history, vec![0, 1]);
}

#[test]
fn removing_current_switches_to_successor_without_autoplay_when_paused() {
    for playing in [true, false] {
        let mut p = fixture();
        p.playing = playing;
        let res = p.remove_queue_item(1);
        assert_eq!(p.q_index, 1);
        assert_eq!(res.start, if playing { Some(1) } else { None });
        assert_eq!(p.up_next_count, 0);
        if !playing {
            assert!(p.current.is_none());
            assert!(res.stop);
        }
    }
}

#[test]
fn dedupe_and_reorder_keep_queue_priority() {
    let mut p = fixture();
    p.up_next_count = 2;
    p.advance_queue(1);
    assert_eq!(p.history, vec![0]);
    assert_eq!(p.up_next_count, 2);

    let mut q = Vec::new();
    q.push(QueueItem::track(1));
    q.push(QueueItem::track(1));
    q.push(QueueItem::track(2));
    q.push(QueueItem::track(1));
    q.push(QueueItem::track(3));
    p.set_queue(q, 2);
    p.history = vec![1, 4];
    p.up_next_count = 2;
    let removed = p.dedupe_queue();
    assert_eq!(removed, 2);
    assert_eq!(
        p.queue,
        vec![
            QueueItem::track(1),
            QueueItem::track(2),
            QueueItem::track(3)
        ]
    );
    assert_eq!(p.q_index, 1);
    assert_eq!(p.history, vec![0, 2]);

    p.reorder_queue(2, 0);
    assert_eq!(p.up_next_count, 1);
}

#[test]
fn shuffle_sleep_stops_after_remaining_round() {
    let mut p = PlayerController::default();
    p.set_queue(
        vec![
            QueueItem::track(1),
            QueueItem::track(2),
            QueueItem::track(3),
            QueueItem::track(4),
        ],
        3,
    );
    p.shuffle = true;
    p.shuffle_order = vec![3, 0, 1, 2];
    p.set_sleep_mode("queue");
    for i in 1..=4 {
        p.bump_sleep_queue_count();
        assert_eq!(p.sleep_queue_reached(), i == 4);
    }
    p.set_sleep_mode("off");
}

#[test]
fn consecutive_failures_skip_then_stop_after_full_round() {
    let mut p = PlayerController::default();
    p.set_queue(
        vec![
            QueueItem::netease(1),
            QueueItem::netease(2),
            QueueItem::netease(3),
            QueueItem::netease(4),
        ],
        0,
    );
    p.repeat = RepeatMode::All;
    let mut actions = Vec::new();
    for _ in 0..4 {
        actions.push(p.report_playback_failure("network timeout"));
    }
    assert_eq!(p.fail_streak, 4);
    assert_eq!(actions[0], FailureAction::Skip(Some(1)));
    assert_eq!(actions[1], FailureAction::Skip(Some(2)));
    assert_eq!(actions[2], FailureAction::Skip(Some(3)));
    assert_eq!(actions[3], FailureAction::Stop);
    assert_eq!(p.q_index, 3);
}

#[test]
fn url_state_and_paused_removal_clear_lyrics() {
    let mut p = PlayerController::default();
    p.set_queue(vec![QueueItem::url(2)], 0);
    p.lyrics_for = Some("track-1".into());
    p.has_lyrics = true;
    let mut ev = PlayState::default();
    ev.kind = "url".into();
    ev.seq = Some(1);
    ev.playing = true;
    p.apply_play_state(&ev);
    assert!(p.lyrics_for.is_none());
    assert!(!p.has_lyrics);

    p.playing = false;
    p.lyrics_for = Some("track-2".into());
    p.has_lyrics = true;
    p.remove_queue_item(0);
    assert!(p.current.is_none());
    assert!(p.lyrics_for.is_none());
}

#[test]
fn batch_delete_remaps_queue_history_and_shuffle() {
    let mut p = PlayerController::default();
    p.set_queue(
        vec![
            QueueItem::track(1),
            QueueItem::track(2),
            QueueItem::track(3),
            QueueItem::track(4),
        ],
        1,
    );
    p.current = Some(PlayState::track(2));
    p.history = vec![0, 3];
    p.up_next_count = 2;
    p.shuffle = true;
    p.shuffle_order = vec![1, 2, 3, 0];
    p.sync_after_delete(&[1, 3]);
    assert_eq!(
        p.queue,
        vec![QueueItem::track(2), QueueItem::track(4)]
    );
    assert_eq!(p.q_index, 0);
    assert_eq!(p.up_next_count, 1);
    assert_eq!(p.history, vec![1]);
    assert_eq!(p.shuffle_order, vec![0, 1]);
}

#[test]
fn cold_restore_seek_is_cancelled_by_manual_seek() {
    let mut p = PlayerController::default();
    p.set_queue(
        vec![QueueItem::netease(1), QueueItem::netease(2)],
        1,
    );
    p.mark_cold_restored(45_000);
    // user manually seeks while the track is still loading
    p.pending_cold_seek_ms = None;
    p.cold_restored = false;
    let mut ev = PlayState::netease(2);
    ev.seq = Some(1);
    ev.playing = true;
    ev.duration_ms = 240_000;
    p.apply_play_state(&ev);
    assert_eq!(p.consume_pending_cold_seek(), None);
}

#[test]
fn queue_extender_only_runs_once_and_ignores_replaced_queue() {
    let mut p = PlayerController::default();
    p.set_queue(
        vec![
            QueueItem::track(1),
            QueueItem::track(2),
            QueueItem::track(3),
            QueueItem::track(4),
        ],
        3,
    );
    assert!(p.needs_extend());
    p.extend_in_flight = true;
    assert!(!p.needs_extend());
    let tail = p.queue.last().cloned().unwrap();
    p.set_queue(vec![QueueItem::track(1)], 0);
    assert!(!p.finish_extend(&tail, vec![QueueItem::track(5)]));
    assert_eq!(p.queue.len(), 1);
}

#[test]
fn failed_play_after_empty_queue_advances_and_reports() {
    let mut p = PlayerController::default();
    p.set_queue(vec![QueueItem::netease(1), QueueItem::netease(2)], -1);
    p.current = None;
    let a = p.report_playback_failure("vip required");
    assert_eq!(a, FailureAction::Skip(Some(0)));
    assert_eq!(p.q_index, 0);
    assert_eq!(p.fail_streak, 1);
}
