// Copyright (c) 2026 the Sarita project authors

//! Synchronized thread-safe concurrent map and set primitives using Reader-Writer locks.
//!
//! Delivers high read-concurrency without lock contention on read-heavy workloads.

use parking_lot::RwLock;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// A thread-safe, reader-writer synchronized concurrent map.
#[derive(Debug, Default)]
pub struct ConcurrentMap<K, V> {
    storage: RwLock<HashMap<K, V>>,
}

impl<K: Eq + Hash, V> ConcurrentMap<K, V> {
    /// Creates an empty concurrent map.
    #[must_use]
    pub fn new() -> Self {
        Self {
            storage: RwLock::new(HashMap::new()),
        }
    }

    /// Retrieves a cloned copy of the value for `key`.
    #[must_use]
    pub fn get(&self, key: &K) -> Option<V>
    where
        V: Clone,
    {
        self.storage.read().get(key).cloned()
    }

    /// Inserts or replaces a key-value pair, returning previous value if present.
    pub fn insert(&self, key: K, value: V) -> Option<V> {
        self.storage.write().insert(key, value)
    }

    /// Removes a key from the map, returning its previous value if present.
    pub fn remove(&self, key: &K) -> Option<V> {
        self.storage.write().remove(key)
    }

    /// Checks if a key exists in the map.
    #[must_use]
    pub fn contains(&self, key: &K) -> bool {
        self.storage.read().contains_key(key)
    }

    /// Number of items stored in the map.
    #[must_use]
    pub fn len(&self) -> usize {
        self.storage.read().len()
    }

    /// Returns `true` if map contains zero items.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.storage.read().is_empty()
    }

    /// Clears all entries from the map.
    pub fn clear(&self) {
        self.storage.write().clear();
    }

    /// Returns a snapshot of all keys.
    #[must_use]
    pub fn keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        self.storage.read().keys().cloned().collect()
    }

    /// Returns a snapshot of all values.
    #[must_use]
    pub fn values(&self) -> Vec<V>
    where
        V: Clone,
    {
        self.storage.read().values().cloned().collect()
    }
}

/// A thread-safe, reader-writer synchronized concurrent set.
#[derive(Debug, Default)]
pub struct ConcurrentSet<T> {
    storage: RwLock<HashSet<T>>,
}

impl<T: Eq + Hash> ConcurrentSet<T> {
    /// Creates an empty concurrent set.
    #[must_use]
    pub fn new() -> Self {
        Self {
            storage: RwLock::new(HashSet::new()),
        }
    }

    /// Inserts an item into the set, returning `true` if newly added.
    pub fn insert(&self, item: T) -> bool {
        self.storage.write().insert(item)
    }

    /// Checks if an item exists in the set.
    #[must_use]
    pub fn contains(&self, item: &T) -> bool {
        self.storage.read().contains(item)
    }

    /// Removes an item from the set, returning `true` if present.
    pub fn remove(&self, item: &T) -> bool {
        self.storage.write().remove(item)
    }

    /// Number of elements stored in the set.
    #[must_use]
    pub fn len(&self) -> usize {
        self.storage.read().len()
    }

    /// Returns `true` if set contains zero elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.storage.read().is_empty()
    }

    /// Clears all elements from the set.
    pub fn clear(&self) {
        self.storage.write().clear();
    }

    /// Returns a snapshot of all elements.
    #[must_use]
    pub fn elements(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.storage.read().iter().cloned().collect()
    }
}

impl<K: Eq + std::hash::Hash + Clone, V: Clone> ConcurrentMap<K, V> {
    /// Copy of the whole map (Swift `dictionary`).
    #[must_use]
    pub fn snapshot(&self) -> HashMap<K, V> {
        self.storage.read().clone()
    }
}
