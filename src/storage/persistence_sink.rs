// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Pluggable storage persistence sink trait and in-memory test implementation.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::error::WALError;
use super::record::WALRecord;

/// Pluggable asynchronous storage sink for Write-Ahead Log records.
pub trait WALPersistenceSink: Send + Sync + 'static {
    /// Persists a batch of sequenced log records atomically or idempotently.
    fn persist(&self, records: &[WALRecord]) -> impl std::future::Future<Output = Result<(), WALError>> + Send;

    /// Retrieves the highest sequence number successfully committed and acknowledged by the sink.
    fn last_committed_sequence(&self) -> impl std::future::Future<Output = Result<Option<u64>, WALError>> + Send;
}

struct SinkState {
    records: Vec<WALRecord>,
    committed_seq: Option<u64>,
    simulated_error: Option<String>,
    simulated_latency: Option<Duration>,
}

/// In-memory implementation of `WALPersistenceSink` for testing, benchmarking, and local simulations.
pub struct InMemoryWALSink {
    state: Mutex<SinkState>,
    persist_call_count: AtomicUsize,
}

impl Default for InMemoryWALSink {
    fn default() -> Self {
        Self::new()
    }
}

impl InMemoryWALSink {
    /// Initializes an empty `InMemoryWALSink`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Mutex::new(SinkState {
                records: Vec::new(),
                committed_seq: None,
                simulated_error: None,
                simulated_latency: None,
            }),
            persist_call_count: AtomicUsize::new(0),
        }
    }

    /// Initializes a sink pre-populated with historical records.
    #[must_use]
    pub fn with_initial_records(records: Vec<WALRecord>) -> Self {
        let last_seq = records.last().map(|r| r.sequence_number);
        Self {
            state: Mutex::new(SinkState {
                records,
                committed_seq: last_seq,
                simulated_error: None,
                simulated_latency: None,
            }),
            persist_call_count: AtomicUsize::new(0),
        }
    }

    /// Returns a copy of all records committed to the in-memory sink.
    #[must_use]
    pub fn persisted_records(&self) -> Vec<WALRecord> {
        self.state.lock().records.clone()
    }

    /// Returns the total number of times `persist` has been invoked.
    #[must_use]
    pub fn persist_call_count(&self) -> usize {
        self.persist_call_count.load(Ordering::Acquire)
    }

    /// Injects or clears a simulated error returned on subsequent `persist` calls.
    pub fn set_simulated_error(&self, error: Option<String>) {
        self.state.lock().simulated_error = error;
    }

    /// Injects or clears simulated persistence latency.
    pub fn set_simulated_latency(&self, latency: Option<Duration>) {
        self.state.lock().simulated_latency = latency;
    }

    /// Clears all stored records and resets committed sequence tracking.
    pub fn clear(&self) {
        let mut state = self.state.lock();
        state.records.clear();
        state.committed_seq = None;
        state.simulated_error = None;
        state.simulated_latency = None;
        self.persist_call_count.store(0, Ordering::Release);
    }
}

impl WALPersistenceSink for InMemoryWALSink {
    async fn persist(&self, records: &[WALRecord]) -> Result<(), WALError> {
        self.persist_call_count.fetch_add(1, Ordering::Release);

        let (latency, error) = {
            let state = self.state.lock();
            (state.simulated_latency, state.simulated_error.clone())
        };

        if let Some(delay) = latency {
            tokio::time::sleep(delay).await;
        }

        if let Some(err_msg) = error {
            return Err(WALError::IoError(err_msg));
        }

        if records.is_empty() {
            return Ok(());
        }

        let mut state = self.state.lock();
        state.records.extend_from_slice(records);
        if let Some(last) = records.last() {
            state.committed_seq = Some(match state.committed_seq {
                Some(prev) => prev.max(last.sequence_number),
                None => last.sequence_number,
            });
        }

        Ok(())
    }

    fn last_committed_sequence(&self) -> impl std::future::Future<Output = Result<Option<u64>, WALError>> + Send {
        std::future::ready(Ok(self.state.lock().committed_seq))
    }
}
