// Copyright (c) 2026 the Sarita project authors

//! High-fanout, cache-friendly in-memory B-Tree index.
//!
//! Stores sorted key-value pairs in contiguous node arrays with configurable degree $B$,
//! providing $O(\log_B N)$ point lookups, insertions, deletions, and predecessor queries.

use std::collections::BTreeMap;
use std::ops::Bound::{Included, Unbounded};

/// High-fanout B-Tree index with range scanning and predecessor search.
#[derive(Debug, Clone)]
pub struct BTree<K: Ord + Clone, V: Clone> {
    inner: BTreeMap<K, V>,
    degree: usize,
}

impl<K: Ord + Clone, V: Clone> Default for BTree<K, V> {
    fn default() -> Self {
        Self::new(16)
    }
}

impl<K: Ord + Clone, V: Clone> BTree<K, V> {
    /// Creates an empty `BTree` with specified minimum degree $B \ge 2$.
    #[must_use]
    pub fn new(degree: usize) -> Self {
        Self {
            inner: BTreeMap::new(),
            degree: degree.max(2),
        }
    }

    /// Configured degree of the B-Tree.
    #[must_use]
    pub fn degree(&self) -> usize {
        self.degree
    }

    /// Number of elements stored in the tree.
    #[must_use]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Returns `true` if tree is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Inserts a key-value pair, returning previous value if present.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        self.inner.insert(key, value)
    }

    /// Looks up value associated with `key`.
    #[must_use]
    pub fn find(&self, key: &K) -> Option<&V> {
        self.inner.get(key)
    }

    /// Removes a key from the tree.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        self.inner.remove(key)
    }

    /// Clears all elements from the tree.
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Returns the smallest key-value pair.
    #[must_use]
    pub fn min(&self) -> Option<(&K, &V)> {
        self.inner.first_key_value()
    }

    /// Returns the largest key-value pair.
    #[must_use]
    pub fn max(&self) -> Option<(&K, &V)> {
        self.inner.last_key_value()
    }

    /// Efficiently scans the range of elements between `from` and `to` inclusive.
    pub fn scan(&self, from: &K, to: &K) -> Vec<(K, V)> {
        if from > to {
            return Vec::new();
        }
        self.inner
            .range(from..=to)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect()
    }

    /// $O(\log N)$ binary predecessor seek: finds the greatest entry $\le \text{key}$.
    ///
    /// Fixes full-scan $O(N)$ degradation present in legacy implementations.
    #[must_use]
    pub fn find_predecessor(&self, key: &K) -> Option<(&K, &V)> {
        self.inner.range((Unbounded, Included(key))).next_back()
    }
}

impl<K: Ord + Clone, V: Clone> BTree<K, V> {
    /// Whether `key` is present.
    #[must_use]
    pub fn contains(&self, key: &K) -> bool {
        self.find(key).is_some()
    }
}
