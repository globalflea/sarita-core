// Copyright (c) 2026 the Sarita project authors

//! Append-only synchronous Write-Ahead Log writer over `std::fs` (no Tokio, no threads).
//!
//! Writes the same bytes as the async `WALWriter` for the same appends: both call the shared
//! encoder in `storage::codec`. Durability per [`WALSyncPolicy`]:
//!
//! - [`WALSyncPolicy::Always`]: every append is written and `sync_data`-ed before it returns. After a crash (process
//!   or OS) the file holds every record whose append returned `Ok`, possibly followed by a torn frame of the append
//!   that was in flight, which the readers drop by default.
//! - [`WALSyncPolicy::EverySecond`]: appends are buffered; the buffer is written and `sync_data`-ed when it is full,
//!   on [`SyncWALWriter::flush`] / [`SyncWALWriter::close`], and by the first append that comes at least one second
//!   after the last sync. There is no background thread: an idle writer does not sync until its next call. After an
//!   OS crash the file holds a prefix of the appended records (all records up to the last sync, at least), possibly
//!   with a torn tail; after a process crash, everything written before the crash survives and the unflushed buffer
//!   (at most `buffer_capacity` bytes or one second of appends) is lost.
//! - [`WALSyncPolicy::No`]: appends are buffered and written when the buffer fills or on flush/close; the writer never
//!   calls `sync_data` (it leaves write-back to the OS). After a process crash, everything written to the OS survives;
//!   after an OS crash the content is whatever the OS wrote back, normally a prefix, with no guarantee.
//!
//! When the file is created and the policy is not `No`, the parent directory is synced (Unix) so the new file's name
//! survives an OS crash too.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::frame::DEFAULT_WAL_BINARY_MAGIC;
use super::record::WALRecord;
use super::sync_policy::WALSyncPolicy;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Interval after which [`WALSyncPolicy::EverySecond`] syncs on the next append.
const EVERY_SECOND: Duration = Duration::from_secs(1);

/// Append-only synchronous Write-Ahead Log writer (single file).
///
/// Dropping an open writer writes its buffer (best effort, no sync); call [`SyncWALWriter::close`] to flush, sync and
/// observe errors.
#[derive(Debug)]
pub struct SyncWALWriter {
    path: PathBuf,
    format: WALFormat,
    sync_policy: WALSyncPolicy,
    magic: u32,
    buffer_capacity: usize,
    buffer: Vec<u8>,
    file: Option<File>,
    sequence_number: u64,
    file_offset: u64,
    last_sync: Instant,
}

impl SyncWALWriter {
    /// Creates an unopened writer. A `magic` of 0 selects [`DEFAULT_WAL_BINARY_MAGIC`]; `buffer_capacity` is at least
    /// 1024 bytes; the first append gets sequence number `initial_sequence + 1` (as the async writer).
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
            buffer: Vec::with_capacity(buffer_capacity.min(1 << 20)),
            file: None,
            sequence_number: initial_sequence,
            file_offset: 0,
            last_sync: Instant::now(),
        }
    }

    /// Path of the log file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Whether the writer is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }

    /// Highest assigned sequence number.
    #[must_use]
    pub fn current_sequence_number(&self) -> u64 {
        self.sequence_number
    }

    /// Current file offset in bytes including the unwritten buffer.
    #[must_use]
    pub fn current_offset(&self) -> u64 {
        self.file_offset + self.buffer.len() as u64
    }

    /// Opens (creating if needed) the log file for appending. Opening an open writer does nothing.
    pub fn open(&mut self) -> Result<(), WALError> {
        if self.file.is_some() {
            return Ok(());
        }
        let parent = self.path.parent().filter(|p| !p.as_os_str().is_empty());
        if let Some(parent) = parent {
            std::fs::create_dir_all(parent).map_err(|e| WALError::IoError(format!("Failed to create WAL dir: {e}")))?;
        }
        let existed = self.path.exists();
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| WALError::IoError(format!("Failed to open WAL file: {e}")))?;
        let metadata = file
            .metadata()
            .map_err(|e| WALError::IoError(format!("Failed to inspect WAL metadata: {e}")))?;
        if !existed && self.sync_policy != WALSyncPolicy::No {
            sync_directory(parent.unwrap_or_else(|| Path::new(".")))?;
        }
        self.file_offset = metadata.len();
        self.file = Some(file);
        self.last_sync = Instant::now();
        Ok(())
    }

    /// Appends a payload stamped with the current time.
    pub fn append(&mut self, payload: &[u8]) -> Result<WALRecord, WALError> {
        self.append_with_timestamp(payload, codec::now_millis())
    }

    /// Appends a payload with an explicit epoch-millisecond timestamp.
    pub fn append_with_timestamp(&mut self, payload: &[u8], timestamp_millis: i64) -> Result<WALRecord, WALError> {
        let payload_length = codec::payload_length(payload)?;
        if self.file.is_none() {
            return Err(WALError::WriterClosed);
        }
        self.sequence_number += 1;
        let seq = self.sequence_number;
        let offset = self.current_offset();
        let (crc, byte_size) = codec::encode_record(
            &mut self.buffer,
            self.format,
            self.magic,
            seq,
            timestamp_millis,
            payload,
            payload_length,
        );

        let due = match self.sync_policy {
            WALSyncPolicy::Always => true,
            WALSyncPolicy::EverySecond => self.last_sync.elapsed() >= EVERY_SECOND,
            WALSyncPolicy::No => false,
        };
        if due || self.buffer.len() >= self.buffer_capacity {
            self.write_buffer(self.sync_policy != WALSyncPolicy::No)?;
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

    /// Writes the buffer and, unless the policy is [`WALSyncPolicy::No`], `sync_data`s the file.
    pub fn flush(&mut self) -> Result<(), WALError> {
        self.write_buffer(self.sync_policy != WALSyncPolicy::No)
    }

    /// Writes the buffer and `sync_all`s the file whatever the policy (used at segment rollover).
    pub fn sync_all(&mut self) -> Result<(), WALError> {
        self.write_buffer(false)?;
        let file = self.file.as_mut().ok_or(WALError::WriterClosed)?;
        file.sync_all()
            .map_err(|e| WALError::IoError(format!("Fsync failed: {e}")))?;
        self.last_sync = Instant::now();
        Ok(())
    }

    /// Truncates the file to zero length (synced) and resets the sequence number (compaction).
    pub fn truncate(&mut self, new_sequence: u64) -> Result<(), WALError> {
        self.buffer.clear();
        let file = self.file.as_mut().ok_or(WALError::WriterClosed)?;
        file.set_len(0)
            .map_err(|e| WALError::IoError(format!("Truncate failed: {e}")))?;
        file.sync_all()
            .map_err(|e| WALError::IoError(format!("Sync after truncate failed: {e}")))?;
        self.sequence_number = new_sequence;
        self.file_offset = 0;
        Ok(())
    }

    /// Writes and (per policy) syncs the buffer, then closes the file. Closing a closed writer does nothing.
    pub fn close(&mut self) -> Result<(), WALError> {
        if self.file.is_none() {
            return Ok(());
        }
        let result = self.flush();
        self.file = None;
        result
    }

    fn write_buffer(&mut self, sync: bool) -> Result<(), WALError> {
        let file = self.file.as_mut().ok_or(WALError::WriterClosed)?;
        let bytes = std::mem::take(&mut self.buffer);
        if !bytes.is_empty() {
            file.write_all(&bytes)
                .map_err(|e| WALError::IoError(format!("Write failed: {e}")))?;
            self.file_offset += bytes.len() as u64;
        }
        file.flush()
            .map_err(|e| WALError::IoError(format!("Flush failed: {e}")))?;
        if sync {
            file.sync_data()
                .map_err(|e| WALError::IoError(format!("Fsync failed: {e}")))?;
            self.last_sync = Instant::now();
        }
        // Reuse the allocation for the next appends.
        self.buffer = bytes;
        self.buffer.clear();
        Ok(())
    }
}

impl Drop for SyncWALWriter {
    fn drop(&mut self) {
        if let Some(file) = self.file.as_mut() {
            if !self.buffer.is_empty() {
                if let Err(e) = file.write_all(&self.buffer) {
                    tracing::warn!("SyncWALWriter dropped with {} unwritten bytes: {e}", self.buffer.len());
                }
            }
        }
    }
}

/// Syncs a directory so that file creations and deletions in it survive an OS crash (Unix only; elsewhere a no-op,
/// since directories cannot be opened as files there).
pub(crate) fn sync_directory(directory: &Path) -> Result<(), WALError> {
    #[cfg(unix)]
    {
        let dir = File::open(directory).map_err(|e| WALError::IoError(format!("Failed to open WAL dir: {e}")))?;
        dir.sync_all()
            .map_err(|e| WALError::IoError(format!("Failed to sync WAL dir: {e}")))?;
    }
    #[cfg(not(unix))]
    let _ = directory;
    Ok(())
}
