//! Bounded LRU cache for decoded skin/background textures.
//!
//! GPUI caches decoded `RenderImage` per `Image` id; keeping only a bounded set
//! of live `Arc<Image>` handles prevents long sessions with repeated skin
//! switching (or custom wallpaper selection) from growing textures without a
//! ceiling.

use std::collections::VecDeque;
use std::sync::Arc;

use gpui::Image;
use parking_lot::Mutex;

const DEFAULT_BUDGET: u64 = 48 * 1024 * 1024;

/// Rough decoded RGBA footprint for a compressed WebP/JPEG image.
/// 1280x800 WebP (~10-40 KB) decodes to ~4 MB, so a x96 factor is a safe
/// upper-bound estimate for budgeting.
pub fn estimate_decoded_bytes(encoded_len: usize) -> u64 {
    (encoded_len as u64).saturating_mul(96).max(64 * 1024)
}

#[derive(Debug)]
struct State {
    entries: std::collections::HashMap<String, Arc<Image>>,
    lru: VecDeque<String>,
    bytes: u64,
    budget: u64,
}

#[derive(Debug)]
pub struct TextureCache(Mutex<State>);

impl TextureCache {
    pub fn new(budget: u64) -> Self {
        Self(Mutex::new(State {
            entries: std::collections::HashMap::new(),
            lru: VecDeque::new(),
            bytes: 0,
            budget: budget.max(1),
        }))
    }

    pub fn get(&self, key: &str) -> Option<Arc<Image>> {
        let mut state = self.0.lock();
        let image = state.entries.get(key)?.clone();
        state.touch(key);
        Some(image)
    }

    pub fn insert(&self, key: impl Into<String>, image: Arc<Image>) {
        let key = key.into();
        let cost = estimate_decoded_bytes(image.bytes.len());
        let mut state = self.0.lock();
        if state.entries.contains_key(&key) {
            state.remove(&key);
        }
        state.entries.insert(key.clone(), image);
        state.lru.push_back(key);
        state.bytes = state.bytes.saturating_add(cost);
        while state.bytes > state.budget && !state.lru.is_empty() {
            let oldest = state.lru.pop_front().unwrap();
            state.remove(&oldest);
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn clear(&self) {
        let mut state = self.0.lock();
        state.entries.clear();
        state.lru.clear();
        state.bytes = 0;
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn len(&self) -> usize {
        self.0.lock().entries.len()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn bytes(&self) -> u64 {
        self.0.lock().bytes
    }

}

impl State {
    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.lru.iter().position(|k| k == key) {
            if let Some(item) = self.lru.remove(pos) {
                self.lru.push_back(item);
            }
        }
    }

    fn remove(&mut self, key: &str) {
        if let Some(image) = self.entries.remove(key) {
            self.bytes = self
                .bytes
                .saturating_sub(estimate_decoded_bytes(image.bytes.len()));
        }
    }
}

impl Default for TextureCache {
    fn default() -> Self {
        Self::new(DEFAULT_BUDGET)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::ImageFormat;

    fn image(id: u8) -> Arc<Image> {
        Arc::new(Image::from_bytes(ImageFormat::Webp, vec![id; 100]))
    }

    #[test]
    fn lru_evicts_least_recently_used() {
        let unit = estimate_decoded_bytes(100);
        let cache = TextureCache::new(unit * 2);
        cache.insert("a", image(1));
        cache.insert("b", image(2));
        assert!(cache.get("a").is_some());
        cache.insert("c", image(3));
        assert!(cache.get("b").is_none(), "b should be evicted");
        assert!(cache.get("a").is_some());
        assert!(cache.get("c").is_some());
        assert_eq!(cache.len(), 2);
    }

    #[test]
    fn replacing_key_does_not_double_count() {
        let unit = estimate_decoded_bytes(100);
        let cache = TextureCache::new(unit * 2);
        cache.insert("a", image(1));
        cache.insert("a", image(2));
        assert_eq!(cache.len(), 1);
        assert_eq!(cache.bytes(), unit);
    }

    #[test]
    fn clear_resets_budget() {
        let cache = TextureCache::new(1000);
        cache.insert("a", image(1));
        cache.clear();
        assert!(cache.is_empty());
        assert_eq!(cache.bytes(), 0);
    }

    #[test]
    fn oversized_entry_evicts_itself() {
        let cache = TextureCache::new(100);
        cache.insert("big", image(1));
        assert!(cache.is_empty());
    }
}
