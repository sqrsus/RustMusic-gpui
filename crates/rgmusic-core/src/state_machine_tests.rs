//! Ported Node tests: lyric helpers, update dialog and search races.

use crate::lyric_util::{find_active_lyric_index, lyric_line_progress, LyricLine, Word};
use crate::online_search::SourceSearchState;
use crate::update_state::{UpdateAction, UpdateDialog, UpdateOffer, UpdatePhase};

#[test]
fn untimed_credits_do_not_steal_last_line_and_words_reach_end() {
    let lines = vec![
        LyricLine {
            time_ms: Some(0),
            text: "A".into(),
            words: vec![],
        },
        LyricLine {
            time_ms: Some(3000),
            text: "B".into(),
            words: vec![],
        },
        LyricLine {
            time_ms: None,
            text: "Credits".into(),
            words: vec![],
        },
    ];
    let idx = find_active_lyric_index(&lines, 3500).unwrap();
    assert_eq!(lines[idx].text, "B");
    let line = LyricLine {
        time_ms: Some(0),
        text: "A".into(),
        words: vec![Word {
            text: "A".into(),
            start_ms: 0,
            end_ms: 10000,
        }],
    };
    assert_eq!(lyric_line_progress(&line, 10000, 5000), 1.0);
}

#[test]
fn cancelled_update_cannot_hand_over_stale_download() {
    for action in ["cancel", "close"] {
        let mut dialog = UpdateDialog::new();
        let offer = UpdateOffer {
            can_install: true,
            asset_name: "test".into(),
            asset_url: "mock".into(),
        };
        dialog.show(offer.clone());
        let generation = dialog.confirm();
        if action == "cancel" {
            dialog.cancel();
        } else {
            dialog.close();
        }
        dialog.show(offer);
        assert_eq!(
            dialog.complete_download(generation),
            UpdateAction::None
        );
        assert_eq!(dialog.actions, vec![UpdateAction::Cancel]);
        assert_eq!(dialog.phase, UpdatePhase::Available);
    }
}

#[test]
fn new_search_resets_count_before_request_and_ignores_stale_response() {
    let mut st = SourceSearchState::default();
    st.req_count = 60;
    st.results = vec![1];
    st.total = 60;
    let gen = st.begin_new_search();
    assert_eq!(st.req_count, 0);
    assert!(st.apply(gen, vec![2], 1));
    assert_eq!(st.results, vec![2]);
    let old = st.begin_new_search();
    let newest = st.begin_new_search();
    assert!(!st.apply(old, vec![9], 9));
    assert!(st.apply(newest, vec![3], 1));
    assert!(!st.fail(old));
}
