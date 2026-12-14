//! Bound retained data URLs as well as negative lookups. Small FIFO, so we
//! don't need a second copy of long paths or a new dependency.
use std::collections::VecDeque;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ENTRIES: usize = 256;

#[derive(Default)]
pub(crate) struct ArtCache {
    entries: VecDeque<(String, Option<String>)>,
    bytes: usize,
}

fn size(path: &String, image: &Option<String>) -> usize {
    path.capacity() + image.as_ref().map_or(0, String::capacity)
}

impl ArtCache {
    pub fn get(&self, path: &str) -> Option<&Option<String>> {
        self.entries
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, image)| image)
    }

    pub fn insert(&mut self, path: String, image: Option<String>) {
        let bytes = size(&path, &image);
        // Multiple cards can race to fetch the same file.
        if bytes > MAX_BYTES || self.get(&path).is_some() {
            return;
        }
        while self.bytes + bytes > MAX_BYTES || self.entries.len() >= MAX_ENTRIES {
            let (p, i) = self.entries.pop_front().unwrap();
            self.bytes -= size(&p, &i);
        }
        self.bytes += bytes;
        self.entries.push_back((path, image));
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_even_for_missing_and_concurrent_results() {
        let mut cache = ArtCache::default();
        for i in 0..=MAX_ENTRIES {
            cache.insert(i.to_string(), None);
        }
        assert!(cache.get("0").is_none());
        cache.insert("1".into(), Some("duplicate".into()));
        assert_eq!(cache.get("1"), Some(&None));
        assert_eq!(cache.entries.len(), MAX_ENTRIES);
        cache.clear();
        assert_eq!(cache.bytes, 0);
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn large_art_evicts_oldest_but_oversized_art_is_not_retained() {
        let mut cache = ArtCache::default();
        for key in ["a", "b"] {
            cache.insert(key.into(), Some("x".repeat(MAX_BYTES / 2)));
        }
        cache.insert("c".into(), Some("x".repeat(MAX_BYTES)));
        assert!(cache.get("a").is_none());
        assert!(cache.get("b").is_some());
        assert!(cache.get("c").is_none());
        assert!(cache.bytes <= MAX_BYTES);
    }
}
