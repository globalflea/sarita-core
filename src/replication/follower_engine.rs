// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Client-side replication follower state engine: deduplication, state machine and reconnect backoff.

use parking_lot::Mutex;
use std::fmt;
use std::time::{Duration, SystemTime};

/// Lifecycle state of a replication follower.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicationFollowerState {
    /// Not connected to the leader.
    Disconnected,
    /// Loading a full snapshot before streaming.
    SyncingSnapshot,
    /// Applying live records; carries the last applied sequence number.
    Streaming {
        /// Last applied sequence number.
        last_sequence: u64,
    },
    /// Waiting to reconnect after a failure.
    Recovering {
        /// Delay before the next attempt.
        backoff: Duration,
        /// Consecutive failed attempts.
        attempts: u32,
    },
}

impl ReplicationFollowerState {
    /// Whether the follower is streaming live records.
    #[must_use]
    pub fn is_streaming(&self) -> bool {
        matches!(self, Self::Streaming { .. })
    }
}

impl fmt::Display for ReplicationFollowerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Disconnected => write!(f, "disconnected"),
            Self::SyncingSnapshot => write!(f, "syncingSnapshot"),
            Self::Streaming { last_sequence } => write!(f, "streaming(seq: {last_sequence})"),
            Self::Recovering { backoff, attempts } => {
                write!(
                    f,
                    "recovering(backoff: {}s, attempt: {attempts})",
                    backoff.as_secs_f64()
                )
            }
        }
    }
}

/// Point-in-time telemetry of a follower engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplicationEngineStatus {
    /// Current state.
    pub state: ReplicationFollowerState,
    /// Highest applied sequence number.
    pub last_applied_sequence_number: u64,
    /// Records applied since creation.
    pub total_replicated_records: u64,
    /// Time of the last applied record or snapshot.
    pub last_sync_timestamp: Option<SystemTime>,
    /// Consecutive failed connection attempts.
    pub reconnect_attempts: u32,
}

/// Reconnect backoff settings (Swift defaults: 250 ms initial, 5 s cap, ×2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowerBackoff {
    /// First delay after a failure.
    pub initial: Duration,
    /// Upper bound on the delay.
    pub max: Duration,
    /// Growth factor per consecutive failure (values below 1 are treated as 1).
    pub multiplier: f64,
}

impl Default for FollowerBackoff {
    fn default() -> Self {
        Self {
            initial: Duration::from_millis(250),
            max: Duration::from_secs(5),
            multiplier: 2.0,
        }
    }
}

struct Inner {
    state: ReplicationFollowerState,
    last_applied: u64,
    total: u64,
    last_sync: Option<SystemTime>,
    attempts: u32,
    current_backoff: Duration,
}

/// Replication follower state engine.
pub struct ReplicationFollowerEngine {
    backoff: FollowerBackoff,
    inner: Mutex<Inner>,
}

impl ReplicationFollowerEngine {
    /// Creates a follower that has applied everything up to `initial_sequence`, with the default backoff.
    #[must_use]
    pub fn new(initial_sequence: u64) -> Self {
        Self::with_backoff(initial_sequence, FollowerBackoff::default())
    }

    /// Creates a follower with explicit backoff settings.
    #[must_use]
    pub fn with_backoff(initial_sequence: u64, backoff: FollowerBackoff) -> Self {
        let backoff = FollowerBackoff {
            multiplier: backoff.multiplier.max(1.0),
            ..backoff
        };
        Self {
            backoff,
            inner: Mutex::new(Inner {
                state: ReplicationFollowerState::Disconnected,
                last_applied: initial_sequence,
                total: 0,
                last_sync: None,
                attempts: 0,
                current_backoff: backoff.initial,
            }),
        }
    }

    /// Current state.
    #[must_use]
    pub fn state(&self) -> ReplicationFollowerState {
        self.inner.lock().state
    }

    /// Highest applied sequence number.
    #[must_use]
    pub fn last_applied_sequence_number(&self) -> u64 {
        self.inner.lock().last_applied
    }

    /// Total count of replicated records applied locally.
    #[must_use]
    pub fn total_replicated_records(&self) -> u64 {
        self.inner.lock().total
    }

    /// Whether a record should be applied: false for a duplicate (at or below the last applied, once one exists).
    #[must_use]
    pub fn should_apply(&self, sequence_number: u64) -> bool {
        let last = self.inner.lock().last_applied;
        !(sequence_number <= last && last > 0)
    }

    /// Records an applied record; the high-water mark never moves backwards.
    pub fn record_applied(&self, sequence_number: u64) {
        let mut st = self.inner.lock();
        st.last_applied = st.last_applied.max(sequence_number);
        st.total += 1;
        st.last_sync = Some(SystemTime::now());
        st.state = ReplicationFollowerState::Streaming {
            last_sequence: st.last_applied,
        };
        self.reset_locked(&mut st);
    }

    /// Records a fully applied snapshot at `sequence_number` and resumes streaming from there.
    pub fn snapshot_applied(&self, sequence_number: u64) {
        let mut st = self.inner.lock();
        st.last_applied = sequence_number;
        st.last_sync = Some(SystemTime::now());
        st.state = ReplicationFollowerState::Streaming {
            last_sequence: sequence_number,
        };
        self.reset_locked(&mut st);
    }

    /// Marks the start of a snapshot load.
    pub fn start_syncing_snapshot(&self) {
        self.inner.lock().state = ReplicationFollowerState::SyncingSnapshot;
    }

    /// Records a successful (re)connection and resets the backoff.
    pub fn record_connection_success(&self) {
        let mut st = self.inner.lock();
        st.state = ReplicationFollowerState::Streaming {
            last_sequence: st.last_applied,
        };
        self.reset_locked(&mut st);
    }

    /// Records a failed connection attempt and returns how long to wait before the next one.
    pub fn record_connection_failure(&self) -> Duration {
        let mut st = self.inner.lock();
        st.attempts = st.attempts.saturating_add(1);
        let delay = st.current_backoff;
        st.current_backoff = st
            .current_backoff
            .mul_f64(self.backoff.multiplier)
            .min(self.backoff.max);
        st.state = ReplicationFollowerState::Recovering {
            backoff: delay,
            attempts: st.attempts,
        };
        delay
    }

    /// Resets the backoff and the attempt counter.
    pub fn reset_backoff(&self) {
        let mut st = self.inner.lock();
        self.reset_locked(&mut st);
    }

    /// Marks the follower disconnected.
    pub fn disconnect(&self) {
        self.inner.lock().state = ReplicationFollowerState::Disconnected;
    }

    /// Point-in-time status.
    #[must_use]
    pub fn status(&self) -> ReplicationEngineStatus {
        let st = self.inner.lock();
        ReplicationEngineStatus {
            state: st.state,
            last_applied_sequence_number: st.last_applied,
            total_replicated_records: st.total,
            last_sync_timestamp: st.last_sync,
            reconnect_attempts: st.attempts,
        }
    }

    fn reset_locked(&self, st: &mut Inner) {
        st.current_backoff = self.backoff.initial;
        st.attempts = 0;
    }
}
