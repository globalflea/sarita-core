// Copyright (c) 2026 the Sarita project authors

//! Segmented Write-Ahead Log writer rotating across generation-indexed files.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::reader::WALReader;
use super::record::WALRecord;
use super::retention::{WALRetentionPolicy, WALSegmentMetadata};
use super::sync_policy::WALSyncPolicy;
use super::writer::WALWriter;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// Actor-like asynchronous segmented Write-Ahead Log writer.
pub struct SegmentedWALWriter {
    directory_path: PathBuf,
    format: WALFormat,
    sync_policy: WALSyncPolicy,
    magic: u32,
    max_segment_bytes: u64,
    max_segment_duration: Option<Duration>,
    retention_policy: WALRetentionPolicy,
    buffer_capacity: usize,
    current_segment_index: usize,
    current_writer: Option<WALWriter>,
    current_segment_start_time: Option<SystemTime>,
    sequence_number: u64,
    is_open: bool,
}

impl SegmentedWALWriter {
    /// Constructs an un-opened segmented WAL writer.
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
            magic,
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

    /// Opens the segmented writer, discovering existing segments or creating segment 1.
    pub async fn open(&mut self) -> Result<(), WALError> {
        if self.is_open {
            return Ok(());
        }
        tokio::fs::create_dir_all(&self.directory_path)
            .await
            .map_err(|e| WALError::IoError(e.to_string()))?;

        let existing = self.discover_segments()?;
        let resume_start = self.recover_sequence(&existing).await?;
        if let Some(latest) = existing.last() {
            self.current_segment_index = latest.index;
            if latest.byte_size < self.max_segment_bytes {
                let writer = WALWriter::new(
                    &latest.path,
                    self.format,
                    self.sync_policy,
                    self.magic,
                    self.buffer_capacity,
                    self.sequence_number,
                );
                writer.open().await?;
                self.current_writer = Some(writer);
                self.current_segment_start_time = Some(resume_start.unwrap_or_else(SystemTime::now));
            } else {
                self.current_segment_index = latest.index + 1;
                self.open_segment(self.current_segment_index).await?;
            }
        } else {
            self.current_segment_index = 1;
            self.open_segment(self.current_segment_index).await?;
        }

        self.is_open = true;
        self.prune_expired_segments(SystemTime::now())?;
        Ok(())
    }

    /// Recovers the global sequence number from the newest segment holding a record, so appends continue after a
    /// reopen instead of restarting at 1. A torn tail in the latest segment is cut first, otherwise new frames would
    /// land behind it where no reader can reach them. Returns the latest segment's first record time, if any.
    async fn recover_sequence(&mut self, segments: &[WALSegmentMetadata]) -> Result<Option<SystemTime>, WALError> {
        let mut resume_start = None;
        for (i, seg) in segments.iter().enumerate().rev() {
            let reader = WALReader::new(&seg.path, self.format, Some(self.magic), true);
            if i + 1 == segments.len() && self.format == WALFormat::Binary {
                reader.repair().await?;
            }
            let records = reader.read_all().await?;
            if i + 1 == segments.len() {
                resume_start = records.first().and_then(|r| codec::record_time(r.timestamp_millis));
            }
            if let Some(last) = records.last() {
                self.sequence_number = self.sequence_number.max(last.sequence_number);
                break;
            }
        }
        Ok(resume_start)
    }

    /// Configures the maximum lifespan of a segment before rotation.
    #[must_use]
    pub fn with_max_segment_duration(mut self, duration: Duration) -> Self {
        self.max_segment_duration = Some(duration);
        self
    }

    /// Appends a payload, automatically rotating if size or duration threshold is exceeded.
    pub async fn append(&mut self, payload: &[u8]) -> Result<WALRecord, WALError> {
        self.append_with_timestamp(payload, codec::now_millis()).await
    }

    /// Appends a payload with an explicit epoch-millisecond timestamp, rotating like [`Self::append`].
    pub async fn append_with_timestamp(
        &mut self,
        payload: &[u8],
        timestamp_millis: i64,
    ) -> Result<WALRecord, WALError> {
        if !self.is_open {
            return Err(WALError::WriterClosed);
        }

        let current_offset = if let Some(ref writer) = self.current_writer {
            writer.current_offset().await
        } else {
            0
        };

        let expired = codec::segment_expired(
            self.max_segment_duration,
            self.current_segment_start_time,
            SystemTime::now(),
        );
        if codec::should_rotate(current_offset, payload.len(), self.max_segment_bytes, expired) {
            self.rotate().await?;
        }

        let writer = self.current_writer.as_mut().ok_or(WALError::WriterClosed)?;
        let rec = writer.append_with_timestamp(payload, timestamp_millis).await?;
        self.sequence_number = rec.sequence_number;
        Ok(rec)
    }

    /// Forces a segment rotation, closing current segment and advancing to next.
    pub async fn rotate(&mut self) -> Result<(), WALError> {
        if let Some(writer) = self.current_writer.take() {
            writer.close().await?;
        }
        self.current_segment_index += 1;
        self.open_segment(self.current_segment_index).await?;
        self.prune_expired_segments(SystemTime::now())?;
        Ok(())
    }

    /// Flushes the active segment writer.
    pub async fn flush(&mut self) -> Result<(), WALError> {
        if let Some(ref writer) = self.current_writer {
            writer.flush().await?;
        }
        Ok(())
    }

    /// Closes the segmented writer.
    pub async fn close(&mut self) -> Result<(), WALError> {
        if let Some(writer) = self.current_writer.take() {
            writer.close().await?;
        }
        self.is_open = false;
        Ok(())
    }

    async fn open_segment(&mut self, index: usize) -> Result<(), WALError> {
        let seg_path = self.directory_path.join(codec::segment_file_name(index));
        let writer = WALWriter::new(
            &seg_path,
            self.format,
            self.sync_policy,
            self.magic,
            self.buffer_capacity,
            self.sequence_number,
        );
        writer.open().await?;
        self.current_writer = Some(writer);
        self.current_segment_start_time = Some(SystemTime::now());
        Ok(())
    }

    fn discover_segments(&self) -> Result<Vec<WALSegmentMetadata>, WALError> {
        codec::list_segments(&self.directory_path)
    }

    fn prune_expired_segments(&self, now: SystemTime) -> Result<(), WALError> {
        codec::prune_segments(
            &self.directory_path,
            &self.retention_policy,
            self.current_segment_index,
            now,
        )
    }
}
