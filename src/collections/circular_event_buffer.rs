// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Circular event buffer retaining domain events with sequence tracking.

use super::ring_buffer::RingBuffer;

/// A sequenced domain event buffer providing sliding window event retention.
#[derive(Debug, Clone)]
pub struct CircularEventBuffer<T> {
    buffer: RingBuffer<T>,
    total_events_pushed: u64,
}

impl<T> CircularEventBuffer<T> {
    /// Creates a circular event buffer with the given capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: RingBuffer::new(capacity),
            total_events_pushed: 0,
        }
    }

    /// Appends an event, evicting the oldest if capacity is reached.
    pub fn push(&mut self, event: T) -> Option<T> {
        self.total_events_pushed += 1;
        self.buffer.push(event)
    }

    /// Total count of events ingested over lifetime.
    #[must_use]
    pub const fn total_events(&self) -> u64 {
        self.total_events_pushed
    }

    /// Current number of retained events in memory.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Whether buffer contains zero events.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Iterator over retained events from oldest to newest.
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.buffer.iter()
    }

    /// Clears the event buffer.
    pub fn clear(&mut self) {
        self.buffer.clear();
    }
}

/// An event carrying an epoch-millisecond timestamp (Swift `TimestampedItem`).
pub trait TimestampedItem {
    /// Event time in epoch milliseconds.
    fn timestamp_millis(&self) -> i64;
}

impl<T> CircularEventBuffer<T> {
    /// Maximum number of retained events.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.buffer.capacity()
    }

    /// Whether the buffer has wrapped (new events now evict the oldest).
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.buffer.is_full()
    }
}

impl<T: TimestampedItem + Clone> CircularEventBuffer<T> {
    /// Events strictly newer than `since_millis`, oldest first, optionally filtered (Swift `events(since:where:)`).
    /// Finds the start by binary search, so events must be appended in time order.
    pub fn events_since(&self, since_millis: i64, mut predicate: impl FnMut(&T) -> bool) -> Vec<T> {
        let n = self.buffer.len();
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self
                .buffer
                .get(mid)
                .is_some_and(|e| e.timestamp_millis() <= since_millis)
            {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        (lo..n)
            .filter_map(|i| self.buffer.get(i))
            .filter(|e| e.timestamp_millis() > since_millis && predicate(e))
            .cloned()
            .collect()
    }

    /// Every retained event, oldest first (Swift `allEvents`).
    #[must_use]
    pub fn all_events(&self) -> Vec<T> {
        self.buffer.iter().cloned().collect()
    }
}
