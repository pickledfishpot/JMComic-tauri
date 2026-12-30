use std::{
    collections::{HashMap, VecDeque},
    sync::{Mutex, PoisonError},
};

use crate::ImagePayload;

pub struct ReaderImageCache {
    max_entries: usize,
    max_bytes: usize,
    state: Mutex<CacheState>,
}

#[derive(Default)]
struct CacheState {
    entries: HashMap<String, ImagePayload>,
    lru: VecDeque<String>,
    total_bytes: usize,
}

impl ReaderImageCache {
    pub fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            max_entries,
            max_bytes,
            state: Mutex::new(CacheState::default()),
        }
    }

    pub fn get(&self, image_id: &str) -> Option<ImagePayload> {
        let mut state = self.lock();
        let image = state.entries.get(image_id)?.clone();
        touch(&mut state, image_id);
        Some(image)
    }

    pub fn contains(&self, image_id: &str) -> bool {
        self.lock().entries.contains_key(image_id)
    }

    pub fn clear(&self) {
        let mut state = self.lock();
        state.entries.clear();
        state.lru.clear();
        state.total_bytes = 0;
    }

    pub fn insert(&self, image_id: &str, image: ImagePayload) {
        if image.bytes.len() > self.max_bytes || self.max_entries == 0 {
            return;
        }

        let mut state = self.lock();
        remove(&mut state, image_id);
        while (!state.entries.is_empty() && state.entries.len() >= self.max_entries)
            || state.total_bytes + image.bytes.len() > self.max_bytes
        {
            let Some(oldest) = state.lru.pop_front() else {
                break;
            };
            remove(&mut state, &oldest);
        }
        state.total_bytes += image.bytes.len();
        state.entries.insert(image_id.to_owned(), image);
        state.lru.push_back(image_id.to_owned());
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CacheState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Default for ReaderImageCache {
    fn default() -> Self {
        Self::new(32, 32 * 1024 * 1024)
    }
}

fn touch(state: &mut CacheState, image_id: &str) {
    if let Some(index) = state.lru.iter().position(|id| id == image_id) {
        state.lru.remove(index);
    }
    state.lru.push_back(image_id.to_owned());
}

fn remove(state: &mut CacheState, image_id: &str) {
    if let Some(image) = state.entries.remove(image_id) {
        state.total_bytes -= image.bytes.len();
    }
    if let Some(index) = state.lru.iter().position(|id| id == image_id) {
        state.lru.remove(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(size: usize) -> ImagePayload {
        ImagePayload {
            bytes: vec![1; size],
            content_type: "image/svg+xml".into(),
        }
    }

    #[test]
    fn cache_evicts_least_recently_used_and_respects_byte_limit() {
        let cache = ReaderImageCache::new(2, 6);
        cache.insert("a", image(3));
        cache.insert("b", image(3));
        assert_eq!(cache.get("a"), Some(image(3)));

        cache.insert("c", image(3));

        assert!(cache.contains("a"));
        assert!(!cache.contains("b"));
        assert!(cache.contains("c"));
        cache.insert("oversized", image(7));
        assert!(cache.contains("a"));
        assert!(cache.contains("c"));
        assert!(!cache.contains("oversized"));
    }

    #[test]
    fn replacing_an_entry_reconciles_byte_usage_and_recency() {
        let cache = ReaderImageCache::new(2, 5);
        cache.insert("a", image(3));
        cache.insert("b", image(2));
        cache.insert("a", image(1));
        cache.insert("c", image(2));

        assert!(cache.contains("a"));
        assert!(!cache.contains("b"));
        assert!(cache.contains("c"));
        assert_eq!(cache.get("a"), Some(image(1)));
    }
}
