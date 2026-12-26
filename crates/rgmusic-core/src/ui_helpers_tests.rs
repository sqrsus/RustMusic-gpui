//! Ported Node tests: virtual list, remote cover cache, playlist cache.

use crate::ui_helpers::{
    virtual_rows, CoverCache, CoverRequest, PlaylistCache, PlaylistCacheEntry, VirtualChild,
};

#[test]
fn virtual_window_only_mounts_visible_plus_pinned_row() {
    let total = 200usize;
    let row_height = 60u32;
    let (start, end) = (70usize, 100usize);
    for pinned in [-1i32, 0, 69, 70, 82, 99, 100, 199] {
        let p = if pinned < 0 { None } else { Some(pinned as usize) };
        let children = virtual_rows(total, start, end, p, row_height);
        let mut mounted = Vec::new();
        let mut height = 0u32;
        for child in &children {
            match child {
                VirtualChild::Gap(h) => {
                    assert_eq!(height % row_height, 0);
                    height += h;
                }
                VirtualChild::Row(i) => {
                    mounted.push(*i);
                    height += row_height;
                }
            }
        }
        assert_eq!(height, total as u32 * row_height);
        let mut expected: Vec<usize> = (start..end).collect();
        if let Some(p) = p {
            if !expected.contains(&p) {
                expected.push(p);
                expected.sort_unstable();
            }
        }
        assert_eq!(mounted, expected);
    }
}

#[test]
fn cover_cache_dedupes_and_prioritises_playing_track() {
    let mut cache = CoverCache::default();
    for i in 0..4 {
        assert_eq!(cache.request(&i.to_string(), false), CoverRequest::Started);
    }
    assert_eq!(cache.request("180", false), CoverRequest::Queued);
    assert_eq!(cache.request("199", true), CoverRequest::Started);
    assert_eq!(cache.started_order(), &["0", "1", "2", "3", "199"]);

    for i in 0..4 {
        cache.complete(&i.to_string(), Some(&format!("{i}.jpg")));
    }
    assert_eq!(cache.get("0"), Some("0.jpg"));
    assert!(cache.is_inflight("180"));
    cache.complete("199", Some("199.jpg"));
    assert_eq!(cache.get("199"), Some("199.jpg"));
}

#[test]
fn cover_cache_clear_invalidates_late_result_and_failure_is_retryable() {
    let mut cache = CoverCache::default();
    assert_eq!(cache.request("same", false), CoverRequest::Started);
    cache.clear();
    assert!(!cache.complete("same", Some("old.jpg")));
    assert_eq!(cache.get("same"), None);
    assert_eq!(cache.request("same", false), CoverRequest::Started);
    assert!(cache.complete("same", None));
    assert_eq!(cache.get("same"), None);
    assert_eq!(cache.request("same", false), CoverRequest::Started);
    assert!(cache.complete("same", Some("new.jpg")));
    assert_eq!(cache.get("same"), Some("new.jpg"));
}

#[test]
fn playlist_cache_trims_inactive_lists_but_keeps_recent_entries() {
    let sizes = [200usize, 200, 200, 200, 200, 2500, 5000];
    let mut lists: Vec<PlaylistCacheEntry> = sizes
        .iter()
        .enumerate()
        .map(|(id, n)| PlaylistCacheEntry::new(id as i64, *n, true))
        .collect();
    let mut clock = 0u64;
    for p in lists.iter_mut() {
        clock += 1;
        p.last_touch = clock;
    }
    clock += 1;
    lists[0].last_touch = clock;
    PlaylistCache::trim(&mut lists, Some(6), &mut clock);
    assert_eq!(
        lists.iter().map(|p| p.entries_len).collect::<Vec<_>>(),
        vec![200, 0, 200, 200, 200, 0, 5000]
    );
    assert!(!lists[1].entries_loaded);
    assert_eq!(lists[1].entry_count, Some(200));

    let mut many: Vec<PlaylistCacheEntry> = (0..3)
        .map(|id| PlaylistCacheEntry::new(id, 900, true))
        .collect();
    for p in many.iter_mut() {
        clock += 1;
        p.last_touch = clock;
    }
    PlaylistCache::trim(&mut many, None, &mut clock);
    assert_eq!(
        many.iter().map(|p| p.entries_len).collect::<Vec<_>>(),
        vec![0, 900, 900]
    );
}
