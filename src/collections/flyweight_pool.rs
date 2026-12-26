// Copyright (c) 2026 the Sarita project authors

//! Flyweight interning pool for deduplicating repeated objects.
//!
//! Maps distinct values to compact, contiguous 16-bit integer IDs,
//! reducing memory footprint and providing fast $O(1)$ bidirectional lookup.

use std::collections::HashMap;
use std::hash::Hash;

/// Error indicating that the flyweight pool has exceeded its maximum ID capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolCapacityExceededError;

impl std::fmt::Display for PoolCapacityExceededError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Flyweight pool capacity exceeded (maximum 65535 unique items)")
    }
}

impl std::error::Error for PoolCapacityExceededError {}

/// Deduplicating interning pool mapping unique values to compact 16-bit IDs.
#[derive(Debug, Clone)]
pub struct FlyweightPool<V> {
    value_to_id: HashMap<V, u16>,
    id_to_value: Vec<V>,
}

impl<V: Clone + Eq + Hash> Default for FlyweightPool<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Clone + Eq + Hash> FlyweightPool<V> {
    /// Creates an empty flyweight pool.
    #[must_use]
    pub fn new() -> Self {
        Self {
            value_to_id: HashMap::new(),
            id_to_value: Vec::new(),
        }
    }

    /// Number of unique interned values currently in the pool.
    #[must_use]
    pub fn count(&self) -> usize {
        self.id_to_value.len()
    }

    /// Returns `true` if no items have been interned.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.id_to_value.is_empty()
    }

    /// Interns a value, returning its compact ID.
    ///
    /// # Errors
    /// Returns [`PoolCapacityExceededError`] if pool exceeds 65,535 items.
    pub fn intern(&mut self, value: V) -> Result<u16, PoolCapacityExceededError> {
        if let Some(&existing) = self.value_to_id.get(&value) {
            return Ok(existing);
        }
        if self.id_to_value.len() >= u16::MAX as usize {
            return Err(PoolCapacityExceededError);
        }
        let id = self.id_to_value.len() as u16;
        self.id_to_value.push(value.clone());
        self.value_to_id.insert(value, id);
        Ok(id)
    }

    /// Resolves an interned value by its compact ID.
    #[must_use]
    pub fn resolve(&self, id: u16) -> Option<&V> {
        self.id_to_value.get(id as usize)
    }

    /// Clears all entries from the pool.
    pub fn clear(&mut self) {
        self.value_to_id.clear();
        self.id_to_value.clear();
    }
}

impl<V> FlyweightPool<V> {
    /// Largest number of distinct values a pool can hold (ids are `u16`).
    pub const MAX_CAPACITY: usize = u16::MAX as usize;
}
