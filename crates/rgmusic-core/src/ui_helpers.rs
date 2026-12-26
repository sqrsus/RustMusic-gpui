//! Pure UI calculation helpers shared across views.
//!
//! The GPUI views in P2/P3 will reuse these; keeping them in core makes them
//! testable without a window.

use std::collections::{HashMap, HashSet};

/// One element produced by the virtual list layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualChild {
    /// A real row index.
    Row(usize),
    /// Vertical spacer height in logical pixels.
    Gap(u32),
}

/// Compute the mounted rows + spacer heights for a fixed-row-height list.
pub fn virtual_rows(
    total: usize,
    start: usize,
    end: usize,
    pinned: Option<usize>,
    row_height: u32,
) -> Vec<VirtualChild> {
    let mut mounted: Vec<usize> = (start..end.min(total)).collect();
    if let Some(p) = pinned {
        if p < total && !mounted.contains(&p) {
            mounted.push(p);
            mounted.sort_unstable();
        }
    }
    let mut children = Vec::new();
    let mut cursor = 0usize;
    for row in mounted {
        if row > cursor {
            children.push(VirtualChild::Gap((row - cursor) as u32 * row_height));
        }
        children.push(VirtualChild::Row(row));
        cursor = row + 1;
    }
    if cursor < total {
        children.push(VirtualChild::Gap((total - cursor) as u32 * row_height));
    }
    children
}

#[derive(Debug, Clone)]
struct CoverEntry {
    url: String,
}

/// Small deterministic model of the remote-cover request cache.
///
/// Mirrors the invariants of `src/utils/coverCache.ts`: in-flight dedupe,
/// a hard concurrency window, `clear()` invalidating late results and failed
/// requests being retryable.
#[derive(Debug, Default)]
pub struct CoverCache {
    entries: HashMap<String, String>,
    inflight: HashMap<String, u64>,
    queue: Vec<String>,
    started: Vec<String>,
    generation: u64,
    started_generation: HashMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoverRequest {
    Hit(String),
    Started,
    Queued,
    AlreadyInflight,
}

impl CoverCache {
    pub const MAX_INFLIGHT: usize = 4;

    pub fn get(&self, url: &str) -> Option<&str> {
        self.entries.get(url).map(|s| s.as_str())
    }

    pub fn started_order(&self) -> &[String] {
        &self.started
    }

    /// Request a cover.  The caller must later call `complete`.
    pub fn request(&mut self, url: &str, priority: bool) -> CoverRequest {
        if let Some(hit) = self.entries.get(url) {
            return CoverRequest::Hit(hit.clone());
        }
        if self.inflight.contains_key(url) {
            return CoverRequest::AlreadyInflight;
        }
        if self.inflight.len() < Self::MAX_INFLIGHT {
            self.inflight.insert(url.to_string(), self.generation);
            self.started_generation
                .insert(url.to_string(), self.generation);
            self.started.push(url.to_string());
            CoverRequest::Started
        } else if priority {
            self.inflight.insert(url.to_string(), self.generation);
            self.started.push(url.to_string());
            self.started_generation
                .insert(url.to_string(), self.generation);
            CoverRequest::Started
        } else {
            self.queue.push(url.to_string());
            CoverRequest::Queued
        }
    }

    /// Finish an in-flight request.  Returns false when the result is stale
    /// (cache was cleared while the request was running).
    pub fn complete(&mut self, url: &str, result: Option<&str>) -> bool {
        let gen = match self.inflight.remove(url) {
            Some(g) => g,
            None => return false,
        };
        if gen != self.generation {
            return false;
        }
        if let Some(path) = result {
            self.entries.insert(url.to_string(), path.to_string());
        }
        // start next queued request
        if let Some(next) = self.queue.first().cloned() {
            self.queue.remove(0);
            if !self.inflight.contains_key(&next) {
                self.inflight.insert(next.clone(), self.generation);
                self.started_generation.insert(next.clone(), self.generation);
                self.started.push(next);
            }
        }
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.inflight.clear();
        self.queue.clear();
        self.started.clear();
        self.started_generation.clear();
        self.generation += 1;
    }

    pub fn is_inflight(&self, url: &str) -> bool {
        self.inflight.contains_key(url)
    }

    pub fn pending(&self) -> usize {
        self.inflight.len() + self.queue.len()
    }
}

/// Playlist entry cache with LRU-style trimming.
#[derive(Debug, Clone)]
pub struct PlaylistCacheEntry {
    pub id: i64,
    pub entries_len: usize,
    pub entries_loaded: bool,
    pub entry_count: Option<usize>,
    pub last_touch: u64,
}

impl PlaylistCacheEntry {
    pub fn new(id: i64, entries_len: usize, loaded: bool) -> Self {
        Self {
            id,
            entries_len,
            entries_loaded: loaded,
            entry_count: Some(entries_len),
            last_touch: 0,
        }
    }
}

pub struct PlaylistCache;

impl PlaylistCache {
    pub const MAX_INACTIVE: usize = 4;
    pub const MAX_ENTRIES: usize = 2000;

    /// Trim inactive playlists.  `active` is always touched and kept.
    pub fn trim(
        playlists: &mut Vec<PlaylistCacheEntry>,
        active: Option<i64>,
        clock: &mut u64,
    ) {
        let mut candidates: Vec<usize> = Vec::new();
        for (i, p) in playlists.iter_mut().enumerate() {
            if p.entries_len == 0 {
                continue;
            }
            if Some(p.id) == active {
                *clock += 1;
                p.last_touch = *clock;
            } else {
                candidates.push(i);
            }
        }
        candidates.sort_by(|&a, &b| {
            playlists[b]
                .last_touch
                .cmp(&playlists[a].last_touch)
        });
        let mut count = 0;
        let mut remaining = Self::MAX_ENTRIES;
        let mut evict: HashSet<i64> = HashSet::new();
        for idx in candidates {
            let p = &playlists[idx];
            if !p.entries_loaded || count >= Self::MAX_INACTIVE || p.entries_len > remaining {
                evict.insert(p.id);
            } else {
                remaining -= p.entries_len;
                count += 1;
            }
        }
        if evict.is_empty() {
            return;
        }
        for p in playlists.iter_mut() {
            if evict.contains(&p.id) {
                p.entries_len = 0;
                p.entries_loaded = false;
            }
        }
    }
}
