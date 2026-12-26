// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Leader-side replication broadcaster: ring-buffered catch-up plus live fan-out to followers.
//!
//! A slow follower does not lose records silently: each follower's channel holds
//! `ring_buffer_capacity` records, and a follower that fills it is **disconnected** (its receiver yields `None`), so it
//! can never miss records silently. It resubscribes with its last applied sequence number and catches up from the ring
//! buffer or, if it fell too far behind, is told it needs a snapshot.

use crate::collections::RingBuffer;
use crate::storage::SequencedRecord;
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use tokio::sync::mpsc;

/// Telemetry about one connected follower.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicationSubscriberInfo {
    /// Follower identifier.
    pub id: String,
    /// Last sequence number delivered to (or caught up by) the follower.
    pub last_sequence_number: u64,
    /// When the follower subscribed.
    pub registered_at: SystemTime,
}

struct SubscriberChannel<R> {
    sender: mpsc::Sender<R>,
    last_sequence_number: u64,
    registered_at: SystemTime,
}

struct State<R> {
    ring: RingBuffer<R>,
    subscribers: HashMap<String, SubscriberChannel<R>>,
}

/// High-throughput replication broadcaster with ring-buffered catch-up.
pub struct ReplicationBroadcaster<R: SequencedRecord + Clone> {
    // Ring buffer and subscriber table share one lock so a subscriber's catch-up and its registration are atomic
    // with respect to `broadcast`: no record can fall between the two.
    state: Mutex<State<R>>,
    ring_buffer_capacity: usize,
    last_sequence_number: AtomicU64,
    total_broadcasted_records: AtomicU64,
    lagged_disconnects: AtomicU64,
}

impl<R: SequencedRecord + Clone> ReplicationBroadcaster<R> {
    /// Creates a broadcaster retaining the last `ring_buffer_capacity` records (at least 1) for catch-up.
    #[must_use]
    pub fn new(ring_buffer_capacity: usize) -> Self {
        let capacity = ring_buffer_capacity.max(1);
        Self {
            state: Mutex::new(State {
                ring: RingBuffer::new(capacity),
                subscribers: HashMap::new(),
            }),
            ring_buffer_capacity: capacity,
            last_sequence_number: AtomicU64::new(0),
            total_broadcasted_records: AtomicU64::new(0),
            lagged_disconnects: AtomicU64::new(0),
        }
    }

    /// Highest sequence number broadcast so far.
    #[must_use]
    pub fn last_sequence_number(&self) -> u64 {
        self.last_sequence_number.load(Ordering::Acquire)
    }

    /// Total records broadcast.
    #[must_use]
    pub fn total_broadcasted_records(&self) -> u64 {
        self.total_broadcasted_records.load(Ordering::Acquire)
    }

    /// Followers disconnected because their channel was full.
    #[must_use]
    pub fn lagged_disconnects(&self) -> u64 {
        self.lagged_disconnects.load(Ordering::Acquire)
    }

    /// Ring buffer (and per-follower channel) capacity.
    #[must_use]
    pub fn ring_buffer_capacity(&self) -> usize {
        self.ring_buffer_capacity
    }

    /// Subscribes a follower that has applied everything up to `from_sequence_number` (0 = nothing).
    ///
    /// Returns the receiver and whether the follower needs a full snapshot first: a fresh follower joining a
    /// non-empty leader, or one whose gap is older than the ring buffer. Otherwise the missed records are queued on
    /// the receiver before any live record. Subscribing again with the same id replaces (and closes) the old stream.
    pub fn subscribe(&self, subscriber_id: &str, from_sequence_number: u64) -> (mpsc::Receiver<R>, bool) {
        let (tx, rx) = mpsc::channel(self.ring_buffer_capacity);
        let mut st = self.state.lock();
        let highest = self.last_sequence_number();
        let mut needs_snapshot = false;
        let mut last_delivered = from_sequence_number;

        if from_sequence_number == 0 && highest > 0 {
            needs_snapshot = true;
        } else if from_sequence_number > 0 && from_sequence_number < highest {
            match st.ring.front().map(SequencedRecord::sequence_number) {
                Some(oldest) if from_sequence_number >= oldest.saturating_sub(1) => {
                    // Fits: the channel is empty and has room for the whole ring buffer.
                    for rec in st.ring.iter().filter(|r| r.sequence_number() > from_sequence_number) {
                        last_delivered = rec.sequence_number();
                        let _ = tx.try_send(rec.clone());
                    }
                }
                _ => needs_snapshot = true,
            }
        }

        st.subscribers.insert(
            subscriber_id.to_string(),
            SubscriberChannel {
                sender: tx,
                last_sequence_number: last_delivered,
                registered_at: SystemTime::now(),
            },
        );
        (rx, needs_snapshot)
    }

    /// Removes a follower and closes its stream.
    pub fn unsubscribe(&self, subscriber_id: &str) {
        self.state.lock().subscribers.remove(subscriber_id);
    }

    /// Appends a record to the ring buffer and sends it to every follower.
    pub fn broadcast(&self, record: R) {
        let seq = record.sequence_number();
        let mut st = self.state.lock();
        self.last_sequence_number.fetch_max(seq, Ordering::AcqRel);
        self.total_broadcasted_records.fetch_add(1, Ordering::AcqRel);
        st.ring.push(record.clone());

        st.subscribers
            .retain(|id, sub| match sub.sender.try_send(record.clone()) {
                Ok(()) => {
                    sub.last_sequence_number = seq;
                    true
                }
                Err(mpsc::error::TrySendError::Closed(_)) => false,
                Err(mpsc::error::TrySendError::Full(_)) => {
                    tracing::warn!(
                        "Replication follower {id} fell {} records behind; disconnecting",
                        self.ring_buffer_capacity
                    );
                    self.lagged_disconnects.fetch_add(1, Ordering::AcqRel);
                    false
                }
            });
    }

    /// Closes every follower stream and clears the ring buffer (Swift `closeAll`).
    pub fn close_all(&self) {
        let mut st = self.state.lock();
        st.subscribers.clear();
        st.ring.clear();
    }

    /// Number of connected followers.
    #[must_use]
    pub fn connected_followers_count(&self) -> usize {
        self.state.lock().subscribers.len()
    }

    /// Connected followers, sorted by id (Swift `activeSubscribers`).
    #[must_use]
    pub fn active_subscribers(&self) -> Vec<ReplicationSubscriberInfo> {
        let st = self.state.lock();
        let mut out: Vec<_> = st
            .subscribers
            .iter()
            .map(|(id, s)| ReplicationSubscriberInfo {
                id: id.clone(),
                last_sequence_number: s.last_sequence_number,
                registered_at: s.registered_at,
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// Sequence number of the oldest record still available for catch-up.
    #[must_use]
    pub fn oldest_buffered_sequence_number(&self) -> Option<u64> {
        self.state.lock().ring.front().map(SequencedRecord::sequence_number)
    }
}
