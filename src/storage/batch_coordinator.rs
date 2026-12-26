// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Group-commit coordinator: buffers WAL records and persists them in batches.
//!
//! A batch is flushed when it reaches `max_batch_size`, on a background timer every `flush_interval` (started by the
//! first submit or [`WALBatchCoordinator::start`]), on [`WALBatchCoordinator::flush`] and on close. A failed persist
//! is retried with exponential backoff; when retries run out the batch goes back to the front of the buffer and the
//! error is returned. Flushes are serialized, so batches reach the sink in submission order.

use super::error::WALError;
use super::persistence_sink::WALPersistenceSink;
use super::record::WALRecord;
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::sync::{Mutex, mpsc};

/// Batching and retry settings (Swift defaults: 500 records, 100 ms, 3 retries from 50 ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchCoordinatorConfig {
    /// Records that trigger an immediate flush (≥ 1).
    pub max_batch_size: usize,
    /// Background flush interval (≥ 5 ms).
    pub flush_interval: Duration,
    /// Retries after the first failed persist.
    pub max_retry_attempts: u32,
    /// Delay before the first retry; doubles per retry (≥ 1 ms).
    pub base_retry_delay: Duration,
}

impl Default for BatchCoordinatorConfig {
    fn default() -> Self {
        Self {
            max_batch_size: 500,
            flush_interval: Duration::from_millis(100),
            max_retry_attempts: 3,
            base_retry_delay: Duration::from_millis(50),
        }
    }
}

#[derive(Default)]
struct State {
    buffer: Vec<WALRecord>,
    is_open: bool,
    last_committed_seq: Option<u64>,
    total_batches: usize,
    total_records: usize,
    timer: Option<tokio::task::JoinHandle<()>>,
    stream: Option<tokio::task::JoinHandle<()>>,
}

struct Inner<S> {
    sink: Arc<S>,
    config: BatchCoordinatorConfig,
    state: Mutex<State>,
    flush_lock: Mutex<()>,
}

/// Batching coordinator in front of a [`WALPersistenceSink`].
pub struct WALBatchCoordinator<S: WALPersistenceSink> {
    inner: Arc<Inner<S>>,
}

impl<S: WALPersistenceSink> Clone for WALBatchCoordinator<S> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<S: WALPersistenceSink> WALBatchCoordinator<S> {
    /// Coordinator with Swift's default timing and the given batch size.
    #[must_use]
    pub fn new(sink: Arc<S>, max_batch_size: usize) -> Self {
        Self::with_config(
            sink,
            BatchCoordinatorConfig {
                max_batch_size,
                ..BatchCoordinatorConfig::default()
            },
        )
    }

    /// Coordinator with explicit settings (clamped to the minimums above).
    #[must_use]
    pub fn with_config(sink: Arc<S>, config: BatchCoordinatorConfig) -> Self {
        let config = BatchCoordinatorConfig {
            max_batch_size: config.max_batch_size.max(1),
            flush_interval: config.flush_interval.max(Duration::from_millis(5)),
            max_retry_attempts: config.max_retry_attempts,
            base_retry_delay: config.base_retry_delay.max(Duration::from_millis(1)),
        };
        let state = State {
            is_open: true,
            ..State::default()
        };
        Self {
            inner: Arc::new(Inner {
                sink,
                config,
                state: Mutex::new(state),
                flush_lock: Mutex::new(()),
            }),
        }
    }

    /// Effective settings.
    #[must_use]
    pub fn config(&self) -> BatchCoordinatorConfig {
        self.inner.config
    }

    /// Starts the background flush timer (idempotent; also started by the first submit).
    pub async fn start(&self) {
        let mut st = self.inner.state.lock().await;
        if !st.is_open || st.timer.is_some() {
            return;
        }
        let weak = Arc::downgrade(&self.inner);
        let interval = self.inner.config.flush_interval;
        st.timer = Some(tokio::spawn(timer_loop(weak, interval)));
    }

    /// Queues one record; flushes when the batch is full.
    pub async fn submit(&self, record: WALRecord) -> Result<(), WALError> {
        self.submit_many(vec![record]).await
    }

    /// Queues several records; flushes when the batch is full.
    pub async fn submit_many(&self, records: Vec<WALRecord>) -> Result<(), WALError> {
        let full = {
            let mut st = self.inner.state.lock().await;
            if !st.is_open {
                return Err(WALError::WriterClosed);
            }
            st.buffer.extend(records);
            st.buffer.len() >= self.inner.config.max_batch_size
        };
        self.start().await;
        if full { self.flush().await } else { Ok(()) }
    }

    /// Feeds every record received on `stream` into the coordinator until the stream ends or the coordinator
    /// closes (Swift `attach(to:)`). Replaces a previously attached stream.
    pub async fn attach(&self, mut stream: mpsc::Receiver<WALRecord>) {
        self.start().await;
        let weak = Arc::downgrade(&self.inner);
        let task = tokio::spawn(async move {
            while let Some(record) = stream.recv().await {
                let Some(inner) = weak.upgrade() else { break };
                if (Self { inner }).submit(record).await.is_err() {
                    break;
                }
            }
        });
        if let Some(old) = self.inner.state.lock().await.stream.replace(task) {
            old.abort();
        }
    }

    /// Persists everything buffered, batch by batch, retrying each failed batch.
    pub async fn flush(&self) -> Result<(), WALError> {
        flush_inner(&self.inner).await
    }

    /// Records waiting to be persisted.
    pub async fn pending_count(&self) -> usize {
        self.inner.state.lock().await.buffer.len()
    }

    /// Batches persisted so far.
    pub async fn total_batches_flushed(&self) -> usize {
        self.inner.state.lock().await.total_batches
    }

    /// Records persisted so far.
    pub async fn total_records_flushed(&self) -> usize {
        self.inner.state.lock().await.total_records
    }

    /// Highest committed sequence number: the local value, otherwise asked from the sink once and cached.
    pub async fn last_committed_sequence_number(&self) -> Result<Option<u64>, WALError> {
        if let Some(seq) = self.inner.state.lock().await.last_committed_seq {
            return Ok(Some(seq));
        }
        let remote = self.inner.sink.last_committed_sequence().await?;
        self.inner.state.lock().await.last_committed_seq = remote;
        Ok(remote)
    }

    /// Stops the timer and any attached stream, flushes, and rejects further submits.
    pub async fn close(&self) -> Result<(), WALError> {
        {
            let mut st = self.inner.state.lock().await;
            if !st.is_open {
                return Ok(());
            }
            for task in [st.timer.take(), st.stream.take()].into_iter().flatten() {
                task.abort();
            }
        }
        self.flush().await?;
        self.inner.state.lock().await.is_open = false;
        Ok(())
    }
}

async fn flush_inner<S: WALPersistenceSink>(inner: &Inner<S>) -> Result<(), WALError> {
    let _serial = inner.flush_lock.lock().await;
    loop {
        let batch = std::mem::take(&mut inner.state.lock().await.buffer);
        if batch.is_empty() {
            return Ok(());
        }
        let mut attempt = 0;
        let result = loop {
            match inner.sink.persist(&batch).await {
                Ok(()) => break Ok(()),
                Err(e) if attempt >= inner.config.max_retry_attempts => break Err(e),
                Err(_) => {
                    tokio::time::sleep(inner.config.base_retry_delay * 2u32.saturating_pow(attempt)).await;
                    attempt += 1;
                }
            }
        };
        let mut st = inner.state.lock().await;
        match result {
            Ok(()) => {
                st.total_batches += 1;
                st.total_records += batch.len();
                if let Some(last) = batch.last() {
                    st.last_committed_seq = Some(st.last_committed_seq.unwrap_or(0).max(last.sequence_number));
                }
            }
            Err(e) => {
                let newer = std::mem::replace(&mut st.buffer, batch);
                st.buffer.extend(newer);
                return Err(e);
            }
        }
    }
}

async fn timer_loop<S: WALPersistenceSink>(weak: Weak<Inner<S>>, interval: Duration) {
    loop {
        tokio::time::sleep(interval).await;
        let Some(inner) = weak.upgrade() else { break };
        let pending = {
            let st = inner.state.lock().await;
            st.is_open && !st.buffer.is_empty()
        };
        if pending {
            if let Err(e) = flush_inner(&inner).await {
                tracing::warn!("Background WAL batch flush failed: {e}");
            }
        }
    }
}
