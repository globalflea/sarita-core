// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Append-only asynchronous Write-Ahead Log writer with binary framing and CRC-64 verification.
//!
//! All mutable state lives behind one async mutex, so appends, flushes and truncation are serialized the way the
//! Swift `WALWriter` actor serializes them: sequence numbers, on-disk order and returned offsets always agree, even
//! when one writer is shared between tasks.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::frame::DEFAULT_WAL_BINARY_MAGIC;
use super::record::WALRecord;
use super::sync_policy::WALSyncPolicy;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;
use tokio::fs::{File, OpenOptions};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

/// Interval of the background flush for [`WALSyncPolicy::EverySecond`].
const EVERY_SECOND: Duration = Duration::from_secs(1);

struct WriterState {
    buffer: Vec<u8>,
    file: Option<File>,
    sequence_number: u64,
    file_offset: u64,
}

/// Append-only asynchronous Write-Ahead Log writer.
///
/// Dropping an open writer flushes its buffer synchronously (best effort, like Swift's `deinit`); call
/// [`WALWriter::close`] to flush, sync and observe errors.
pub struct WALWriter {
    path: PathBuf,
    format: WALFormat,
    sync_policy: WALSyncPolicy,
    magic: u32,
    buffer_capacity: usize,
    state: Arc<Mutex<WriterState>>,
    sequence_mirror: Arc<AtomicU64>,
    is_open: AtomicBool,
    sync_task: parking_lot::Mutex<Option<tokio::task::JoinHandle<()>>>,
}

impl WALWriter {
    /// Creates a new `WALWriter`. A `magic` of 0 selects [`DEFAULT_WAL_BINARY_MAGIC`].
    #[must_use]
    pub fn new(
        path: impl AsRef<Path>,
        format: WALFormat,
        sync_policy: WALSyncPolicy,
        magic: u32,
        buffer_capacity: usize,
        initial_sequence: u64,
    ) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            format,
            sync_policy,
            magic: if magic == 0 { DEFAULT_WAL_BINARY_MAGIC } else { magic },
            buffer_capacity: buffer_capacity.max(1024),
            state: Arc::new(Mutex::new(WriterState {
                buffer: Vec::with_capacity(buffer_capacity),
                file: None,
                sequence_number: initial_sequence,
                file_offset: 0,
            })),
            sequence_mirror: Arc::new(AtomicU64::new(initial_sequence)),
            is_open: AtomicBool::new(false),
            sync_task: parking_lot::Mutex::new(None),
        }
    }

    /// Whether the writer is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.is_open.load(Ordering::Acquire)
    }

    /// Highest assigned sequence number.
    #[must_use]
    pub fn current_sequence_number(&self) -> u64 {
        self.sequence_mirror.load(Ordering::Acquire)
    }

    /// Current file offset in bytes including uncommitted in-memory buffers.
    pub async fn current_offset(&self) -> u64 {
        let st = self.state.lock().await;
        st.file_offset + st.buffer.len() as u64
    }

    /// Opens the WAL file for sequential writing and, for [`WALSyncPolicy::EverySecond`], starts the background
    /// flush task.
    pub async fn open(&self) -> Result<(), WALError> {
        let mut st = self.state.lock().await;
        if self.is_open() {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| WALError::IoError(format!("Failed to create WAL dir: {e}")))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .await
            .map_err(|e| WALError::IoError(format!("Failed to open WAL file: {e}")))?;
        let metadata = file
            .metadata()
            .await
            .map_err(|e| WALError::IoError(format!("Failed to inspect WAL metadata: {e}")))?;
        st.file_offset = metadata.len();
        st.file = Some(file);
        self.is_open.store(true, Ordering::Release);
        drop(st);

        if self.sync_policy == WALSyncPolicy::EverySecond {
            let weak = Arc::downgrade(&self.state);
            *self.sync_task.lock() = Some(tokio::spawn(periodic_flush(weak)));
        }
        Ok(())
    }

    /// Appends a raw payload stamped with the current time, returning the framed `WALRecord`.
    pub async fn append(&self, payload: &[u8]) -> Result<WALRecord, WALError> {
        self.append_with_timestamp(payload, codec::now_millis()).await
    }

    /// Appends a raw payload with an explicit epoch-millisecond timestamp (Swift `append(payload:timestamp:)`).
    pub async fn append_with_timestamp(&self, payload: &[u8], timestamp_millis: i64) -> Result<WALRecord, WALError> {
        let payload_length = codec::payload_length(payload)?;
        let mut st = self.state.lock().await;
        if st.file.is_none() || !self.is_open() {
            return Err(WALError::WriterClosed);
        }

        st.sequence_number += 1;
        let seq = st.sequence_number;
        let offset = st.file_offset + st.buffer.len() as u64;
        let (crc, byte_size) = codec::encode_record(
            &mut st.buffer,
            self.format,
            self.magic,
            seq,
            timestamp_millis,
            payload,
            payload_length,
        );
        self.sequence_mirror.store(seq, Ordering::Release);

        if st.buffer.len() >= self.buffer_capacity || self.sync_policy == WALSyncPolicy::Always {
            flush_locked(&mut st, self.sync_policy).await?;
        }

        Ok(WALRecord {
            sequence_number: seq,
            timestamp_millis,
            payload: payload.to_vec(),
            offset,
            byte_size,
            crc64: crc,
            magic: self.magic,
        })
    }

    /// Flushes all pending in-memory bytes to disk (and syncs unless the policy is [`WALSyncPolicy::No`]).
    pub async fn flush(&self) -> Result<(), WALError> {
        let mut st = self.state.lock().await;
        if st.file.is_none() {
            return Err(WALError::WriterClosed);
        }
        flush_locked(&mut st, self.sync_policy).await
    }

    /// Truncates the WAL file to zero length and resets its sequence number (used during compaction).
    pub async fn truncate(&self, new_sequence: u64) -> Result<(), WALError> {
        let mut st = self.state.lock().await;
        st.buffer.clear();
        let file = st.file.as_mut().ok_or(WALError::WriterClosed)?;
        file.set_len(0)
            .await
            .map_err(|e| WALError::IoError(format!("Truncate failed: {e}")))?;
        file.sync_all()
            .await
            .map_err(|e| WALError::IoError(format!("Sync after truncate failed: {e}")))?;
        st.sequence_number = new_sequence;
        st.file_offset = 0;
        self.sequence_mirror.store(new_sequence, Ordering::Release);
        Ok(())
    }

    /// Closes the writer, stopping the background flush and draining buffered records.
    pub async fn close(&self) -> Result<(), WALError> {
        if let Some(task) = self.sync_task.lock().take() {
            task.abort();
        }
        let mut st = self.state.lock().await;
        if !self.is_open.swap(false, Ordering::AcqRel) {
            return Ok(());
        }
        let result = flush_locked(&mut st, self.sync_policy).await;
        st.file = None;
        result
    }
}

impl Drop for WALWriter {
    fn drop(&mut self) {
        if let Some(task) = self.sync_task.get_mut().take() {
            task.abort();
        }
        // Best-effort synchronous flush, mirroring Swift's `deinit`. `try_lock` only fails while another task is
        // inside a writer call, which cannot happen once the last owner is dropping it.
        if let Ok(mut st) = self.state.try_lock() {
            if st.buffer.is_empty() {
                return;
            }
            let bytes = std::mem::take(&mut st.buffer);
            if let Some(file) = st.file.take() {
                if let Ok(mut std_file) = file.try_into_std() {
                    let _ = std_file.write_all(&bytes);
                    let _ = std_file.flush();
                } else {
                    tracing::warn!(
                        "WALWriter dropped during an in-flight write; {} bytes not flushed",
                        bytes.len()
                    );
                }
            }
        }
    }
}

async fn flush_locked(st: &mut WriterState, policy: WALSyncPolicy) -> Result<(), WALError> {
    let bytes = std::mem::take(&mut st.buffer);
    let file = st.file.as_mut().ok_or(WALError::WriterClosed)?;
    if !bytes.is_empty() {
        file.write_all(&bytes)
            .await
            .map_err(|e| WALError::IoError(format!("Write failed: {e}")))?;
        st.file_offset += bytes.len() as u64;
    }
    file.flush()
        .await
        .map_err(|e| WALError::IoError(format!("Flush failed: {e}")))?;
    if policy != WALSyncPolicy::No {
        file.sync_data()
            .await
            .map_err(|e| WALError::IoError(format!("Fsync failed: {e}")))?;
    }
    Ok(())
}

async fn periodic_flush(state: Weak<Mutex<WriterState>>) {
    let mut ticker = tokio::time::interval(EVERY_SECOND);
    ticker.tick().await; // the first tick completes immediately
    loop {
        ticker.tick().await;
        let Some(state) = state.upgrade() else { break };
        let mut st = state.lock().await;
        if st.file.is_none() {
            break;
        }
        if let Err(e) = flush_locked(&mut st, WALSyncPolicy::EverySecond).await {
            tracing::warn!("Periodic WAL flush failed: {e}");
        }
    }
}
