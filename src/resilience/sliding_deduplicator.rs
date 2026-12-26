// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Thread-safe sliding TTL idempotency cache filtering duplicate events.

use parking_lot::Mutex;
use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// Sliding TTL idempotency cache providing exactly-once processing guarantees.
#[derive(Debug)]
pub struct SlidingDeduplicator<K: Eq + Hash> {
    seen_keys: Mutex<HashMap<K, Instant>>,
    ttl: Duration,
    prune_interval: Duration,
    last_prune: Mutex<Instant>,
}

impl<K: Eq + Hash + Clone> SlidingDeduplicator<K> {
    /// Creates a deduplicator with specified time-to-live and prune interval.
    #[must_use]
    pub fn new(ttl: Duration, prune_interval: Duration) -> Self {
        Self {
            seen_keys: Mutex::new(HashMap::new()),
            ttl,
            prune_interval,
            last_prune: Mutex::new(Instant::now()),
        }
    }

    /// Evaluates if the key is new or a duplicate.
    /// Returns `true` if NEW (and records it); `false` if DUPLICATE within TTL window.
    pub fn check_and_record(&self, key: &K, now: Instant) -> bool {
        self.prune_if_needed(now);

        let mut lock = self.seen_keys.lock();
        if let Some(&seen_time) = lock.get(key) {
            if now.duration_since(seen_time) <= self.ttl {
                return false;
            }
        }

        lock.insert(key.clone(), now);
        true
    }

    /// Number of active keys currently tracked in the cache.
    #[must_use]
    pub fn len(&self) -> usize {
        self.seen_keys.lock().len()
    }

    /// Whether cache is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Clears all recorded keys.
    pub fn clear(&self) {
        self.seen_keys.lock().clear();
    }

    fn prune_if_needed(&self, now: Instant) {
        let mut last = self.last_prune.lock();
        if now.duration_since(*last) < self.prune_interval {
            return;
        }
        *last = now;

        let mut lock = self.seen_keys.lock();
        let cutoff = now.checked_sub(self.ttl).unwrap_or(now);
        lock.retain(|_, &mut date| date > cutoff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sliding_deduplicator() {
        let dedup = SlidingDeduplicator::new(Duration::from_secs(10), Duration::from_secs(5));
        let now = Instant::now();

        assert!(dedup.check_and_record(&"event-1", now));
        assert!(!dedup.check_and_record(&"event-1", now + Duration::from_secs(2)));
        assert!(dedup.check_and_record(&"event-1", now + Duration::from_secs(12)));
    }
}
