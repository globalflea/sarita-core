// Copyright (c) 2026 the Sarita project authors

//! Synchronous segmented Write-Ahead Log writer over `std::fs`, rotating across `wal-NNNNNN.wal` files.
//!
//! Same files and bytes as the async `SegmentedWALWriter` for the same appends (shared
//! encoder, naming, rotation rule and retention). Each segment is a [`SyncWALWriter`]; see its documentation for what
//! each [`WALSyncPolicy`] guarantees after a crash. In addition, whatever the policy, a segment is written and
//! `sync_all`-ed before the next one is created, and (unless the policy is `No`) the directory is synced after the
//! new segment is created. So after any crash only the newest segment can be torn, and the directory recovers to a
//! prefix of the appended records (with [`WALRetentionPolicy::Unlimited`]; other policies also delete whole oldest
//! segments, leaving a contiguous run that ends in such a prefix).
//!
//! Rollover steps and the state each leaves: (1) outgoing segment synced: complete; (2) new empty segment created:
//! the reader returns the same records, and reopening resumes in it; (3) first frame partly or wholly written, not
//! synced: a torn or complete tail in the newest segment, tolerated by the reader and cut by
//! [`SyncSegmentedWALWriter::open`];
//! (4) pruning: whole oldest segments gone. There is no separate index file: the segment numbers in the file names
//! are the index, so there is no "file created, index not updated" state.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::frame::DEFAULT_WAL_BINARY_MAGIC;
use super::record::WALRecord;
use super::retention::{WALRetentionPolicy, WALSegmentMetadata};
use super::sync_policy::WALSyncPolicy;
use super::sync_reader::SyncWALReader;
use super::sync_writer::SyncWALWriter;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Synchronous segmented Write-Ahead Log writer.
#[derive(Debug)]
pub struct SyncSegmentedWALWriter {
    directory_path: PathBuf,
    format: WALFormat,
    sync_policy: WALSyncPolicy,
    magic: u32,
    max_segment_bytes: u64,
    max_segment_duration: Option<Duration>,
    retention_policy: WALRetentionPolicy,
    buffer_capacity: usize,
    current_segment_index: usize,
    current_writer: Option<SyncWALWriter>,
    current_segment_start_time: Option<SystemTime>,
    sequence_number: u64,
    is_open: bool,
}

impl SyncSegmentedWALWriter {
    /// Creates an unopened writer. `max_segment_bytes` is at least 32; a `magic` of 0 selects
    /// [`DEFAULT_WAL_BINARY_MAGIC`].
    #[must_use]
    pub fn new(
        directory_path: impl Into<PathBuf>,
        format: WALFormat,
        sync_policy: WALSyncPolicy,
        magic: u32,
        max_segment_bytes: u64,
        retention_policy: WALRetentionPolicy,
    ) -> Self {
        Self {
            directory_path: directory_path.into(),
            format,
            sync_policy,
            magic: if magic == 0 { DEFAULT_WAL_BINARY_MAGIC } else { magic },
            max_segment_bytes: max_segment_bytes.max(32),
            max_segment_duration: None,
            retention_policy,
            buffer_capacity: 64 * 1024,
            current_segment_index: 1,
            current_writer: None,
            current_segment_start_time: None,
            sequence_number: 0,
            is_open: false,
        }
    }

    /// Sets the maximum lifespan of a segment before rotation.
    #[must_use]
    pub fn with_max_segment_duration(mut self, duration: Duration) -> Self {
        self.max_segment_duration = Some(duration);
        self
    }

    /// Directory holding the segments.
    #[must_use]
    pub fn directory(&self) -> &Path {
        &self.directory_path
    }

    /// Whether the writer is open.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Index of the active segment (1-based).
    #[must_use]
    pub fn current_segment_index(&self) -> usize {
        self.current_segment_index
    }

    /// Highest assigned sequence number (recovered from disk by [`Self::open`]).
    #[must_use]
    pub fn current_sequence_number(&self) -> u64 {
        self.sequence_number
    }

    /// Opens the writer: creates the directory, cuts a torn tail off the newest segment, recovers the sequence number,
    /// and resumes the newest segment if it has room or starts the next one.
    pub fn open(&mut self) -> Result<(), WALError> {
        if self.is_open {
            return Ok(());
        }
        std::fs::create_dir_all(&self.directory_path).map_err(|e| WALError::IoError(e.to_string()))?;
        let existing = codec::list_segments(&self.directory_path)?;
        let resume_start = self.recover_sequence(&existing)?;
        if let Some(latest) = existing.last() {
            self.current_segment_index = latest.index;
            if latest.byte_size < self.max_segment_bytes {
                let mut writer = self.segment_writer(&latest.path);
                writer.open()?;
                self.current_writer = Some(writer);
                self.current_segment_start_time = Some(resume_start.unwrap_or_else(SystemTime::now));
            } else {
                self.current_segment_index = latest.index + 1;
                self.open_segment(self.current_segment_index)?;
            }
        } else {
            self.current_segment_index = 1;
            self.open_segment(self.current_segment_index)?;
        }
        self.is_open = true;
        codec::prune_segments(
            &self.directory_path,
            &self.retention_policy,
            self.current_segment_index,
            SystemTime::now(),
        )
    }

    /// As the async writer: repairs the newest segment (binary), then takes the sequence number from the newest
    /// segment holding a record. Returns the newest segment's first record time.
    fn recover_sequence(&mut self, segments: &[WALSegmentMetadata]) -> Result<Option<SystemTime>, WALError> {
        let mut resume_start = None;
        for (i, seg) in segments.iter().enumerate().rev() {
            let reader = SyncWALReader::new(&seg.path, self.format).with_expected_magic(Some(self.magic));
            let is_latest = i + 1 == segments.len();
            if is_latest && self.format == WALFormat::Binary {
                reader.repair()?;
            }
            let records = reader.read_all()?;
            if is_latest {
                resume_start = records.first().and_then(|r| codec::record_time(r.timestamp_millis));
            }
            if let Some(last) = records.last() {
                self.sequence_number = self.sequence_number.max(last.sequence_number);
                break;
            }
        }
        Ok(resume_start)
    }

    /// Appends a payload stamped with the current time, rotating first if the size or age limit requires it.
    pub fn append(&mut self, payload: &[u8]) -> Result<WALRecord, WALError> {
        self.append_with_timestamp(payload, codec::now_millis())
    }

    /// Appends a payload with an explicit epoch-millisecond timestamp, rotating like [`Self::append`].
    pub fn append_with_timestamp(&mut self, payload: &[u8], timestamp_millis: i64) -> Result<WALRecord, WALError> {
        if !self.is_open {
            return Err(WALError::WriterClosed);
        }
        let current_offset = self.current_writer.as_ref().map_or(0, SyncWALWriter::current_offset);
        let expired = codec::segment_expired(
            self.max_segment_duration,
            self.current_segment_start_time,
            SystemTime::now(),
        );
        if codec::should_rotate(current_offset, payload.len(), self.max_segment_bytes, expired) {
            self.rotate()?;
        }
        let writer = self.current_writer.as_mut().ok_or(WALError::WriterClosed)?;
        let record = writer.append_with_timestamp(payload, timestamp_millis)?;
        self.sequence_number = record.sequence_number;
        Ok(record)
    }

    /// Closes the active segment (written and `sync_all`-ed whatever the policy) and starts the next one.
    pub fn rotate(&mut self) -> Result<(), WALError> {
        if let Some(mut writer) = self.current_writer.take() {
            // Written and `sync_all`-ed; dropping it then closes the file with nothing left to write.
            writer.sync_all()?;
        }
        self.current_segment_index += 1;
        self.open_segment(self.current_segment_index)?;
        codec::prune_segments(
            &self.directory_path,
            &self.retention_policy,
            self.current_segment_index,
            SystemTime::now(),
        )
    }

    /// Writes the active segment's buffer and syncs it unless the policy is `No`.
    pub fn flush(&mut self) -> Result<(), WALError> {
        if let Some(writer) = self.current_writer.as_mut() {
            writer.flush()?;
        }
        Ok(())
    }

    /// Flushes (per policy) and closes the active segment.
    pub fn close(&mut self) -> Result<(), WALError> {
        let result = match self.current_writer.take() {
            Some(mut writer) => writer.close(),
            None => Ok(()),
        };
        self.is_open = false;
        result
    }

    fn segment_writer(&self, path: &Path) -> SyncWALWriter {
        SyncWALWriter::new(
            path,
            self.format,
            self.sync_policy,
            self.magic,
            self.buffer_capacity,
            self.sequence_number,
        )
    }

    fn open_segment(&mut self, index: usize) -> Result<(), WALError> {
        let path = self.directory_path.join(codec::segment_file_name(index));
        let mut writer = self.segment_writer(&path);
        // `SyncWALWriter::open` syncs the directory after creating the file (policies other than `No`).
        writer.open()?;
        self.current_writer = Some(writer);
        self.current_segment_start_time = Some(SystemTime::now());
        Ok(())
    }
}
