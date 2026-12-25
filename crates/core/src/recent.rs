//! A cache that keeps only what the last reading used. A window stays open for days, and with
//! `--git` it reads a new picture each time the working tree changes: a plain map kept every diff
//! and every file it had ever read.

use std::collections::HashMap;
use std::hash::Hash;

pub struct Recent<K, V> {
    now: HashMap<K, V>,
    before: HashMap<K, V>,
}

impl<K, V> Default for Recent<K, V> {
    fn default() -> Self {
        Recent { now: HashMap::new(), before: HashMap::new() }
    }
}

impl<K: Eq + Hash, V: Clone> Recent<K, V> {
    /// A new reading starts. What the last one used is kept; what it did not is dropped now.
    pub fn turn(&mut self) {
        self.before = std::mem::take(&mut self.now);
    }

    pub fn get(&mut self, key: &K) -> Option<V> {
        if let Some(value) = self.now.get(key) {
            return Some(value.clone());
        }
        let (key, value) = self.before.remove_entry(key)?;
        self.now.insert(key, value.clone());
        Some(value)
    }

    pub fn insert(&mut self, key: K, value: V) {
        self.now.insert(key, value);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.now.len() + self.before.len()
    }
}

#[cfg(test)]
mod tests {
    use super::Recent;

    #[test]
    fn keeps_what_the_last_reading_used_and_drops_the_rest() {
        let mut cache = Recent::default();
        cache.insert("a", 1);
        cache.insert("b", 2);
        cache.turn();
        // The second reading uses only a.
        assert_eq!(cache.get(&"a"), Some(1));
        cache.turn();
        assert_eq!(cache.get(&"b"), None, "b went unused for a whole reading");
        assert_eq!(cache.get(&"a"), Some(1));
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn stays_small_however_many_readings_there_are() {
        let mut cache = Recent::default();
        for reading in 0..1000 {
            cache.turn();
            cache.insert(reading, reading);
            assert_eq!(cache.get(&reading), Some(reading));
        }
        assert!(cache.len() <= 2);
    }
}
