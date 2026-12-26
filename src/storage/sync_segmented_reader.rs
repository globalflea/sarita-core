// Copyright (c) 2026 the Sarita project authors

//! Synchronous reader for segmented Write-Ahead Logs over `std::fs`.
//!
//! Defaults as the async `SegmentedWALReader`: a torn tail on the newest segment is
//! tolerated (the valid prefix is returned and the tear reported by [`SyncSegmentedWALReader::read`]), any damage in
//! an older segment, and any damage other than a torn tail in the newest, is an error naming the segment and offset
//! ([`WALError::InSegment`]). Unlike the async reader, strict mode is available and the expected magic is optional.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::frame::{DEFAULT_WAL_BINARY_MAGIC, WAL_HEADER_SIZE};
use super::record::WALRecord;
use super::retention::WALSegmentMetadata;
use super::sync_reader::{SyncWALReader, WALReadOutcome};
use super::wal_index::WALIndex;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Synchronous reader of a segmented Write-Ahead Log directory.
#[derive(Debug, Clone)]
pub struct SyncSegmentedWALReader {
    directory_path: PathBuf,
    format: WALFormat,
    expected_magic: Option<u32>,
    strict: bool,
    check_sequence: bool,
}

impl SyncSegmentedWALReader {
    /// A tolerant reader expecting [`DEFAULT_WAL_BINARY_MAGIC`], without the sequence check.
    #[must_use]
    pub fn new(directory_path: impl Into<PathBuf>, format: WALFormat) -> Self {
        Self {
            directory_path: directory_path.into(),
            format,
            expected_magic: Some(DEFAULT_WAL_BINARY_MAGIC),
            strict: false,
            check_sequence: false,
        }
    }

    /// Sets the magic every frame must carry; `None` accepts any.
    #[must_use]
    pub fn with_expected_magic(mut self, expected_magic: Option<u32>) -> Self {
        self.expected_magic = expected_magic;
        self
    }

    /// Strict mode: a torn tail on the newest segment is an error too.
    #[must_use]
    pub fn strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Requires sequence numbers to increase by exactly one, within and across segments (binary only).
    #[must_use]
    pub fn with_sequence_check(mut self, check: bool) -> Self {
        self.check_sequence = check;
        self
    }

    /// Directory holding the segments.
    #[must_use]
    pub fn directory(&self) -> &Path {
        &self.directory_path
    }

    /// Segment files sorted by index; empty if the directory does not exist.
    pub fn list_segments(&self) -> Result<Vec<WALSegmentMetadata>, WALError> {
        if !self.directory_path.exists() {
            return Ok(Vec::new());
        }
        codec::list_segments(&self.directory_path)
    }

    /// All valid records, oldest first.
    pub fn read_all(&self) -> Result<Vec<WALRecord>, WALError> {
        Ok(self.read()?.records)
    }

    /// All valid records, oldest first, and the torn tail of the newest segment if one was tolerated.
    pub fn read(&self) -> Result<WALReadOutcome, WALError> {
        self.read_segments(None)
    }

    /// Records with `sequence_number >= start_seq`. Segments whose successor starts at or below `start_seq` are
    /// skipped unread (binary), as in the async reader.
    pub fn read_records_from_sequence(&self, start_seq: u64) -> Result<Vec<WALRecord>, WALError> {
        let mut records = self.read_segments(Some(start_seq))?.records;
        records.retain(|r| r.sequence_number >= start_seq);
        Ok(records)
    }

    /// Records with `timestamp_millis >= start_millis`, oldest first.
    pub fn read_records_from_timestamp(&self, start_millis: i64) -> Result<Vec<WALRecord>, WALError> {
        let mut records = self.read_all()?;
        records.retain(|r| r.timestamp_millis >= start_millis);
        Ok(records)
    }

    /// A sparse index of the log: a pointer to every `interval`-th record of each segment plus its first and last.
    pub fn build_index(&self, interval: usize) -> Result<WALIndex, WALError> {
        let mut index = WALIndex::new();
        let segments = self.list_segments()?;
        let mut previous = None;
        for (i, seg) in segments.iter().enumerate() {
            let outcome = self.segment_reader(&seg.path).read_segment(
                0,
                self.tolerates_tail(i, segments.len()),
                &mut previous,
            )?;
            index.index_records(&outcome.records, seg.index, &seg.path, interval);
        }
        Ok(index)
    }

    fn tolerates_tail(&self, position: usize, count: usize) -> bool {
        !self.strict && position + 1 == count
    }

    fn segment_reader(&self, path: &Path) -> SyncWALReader {
        SyncWALReader::new(path, self.format)
            .with_expected_magic(self.expected_magic)
            .with_sequence_check(self.check_sequence)
    }

    fn read_segments(&self, skip_before: Option<u64>) -> Result<WALReadOutcome, WALError> {
        let segments = self.list_segments()?;
        let mut outcome = WALReadOutcome::default();
        let mut previous = None;
        for (i, seg) in segments.iter().enumerate() {
            if let Some(start_seq) = skip_before {
                let has_successor = i + 1 < segments.len();
                if has_successor && self.format == WALFormat::Binary {
                    let next_first = first_sequence_number(&segments[i + 1].path);
                    if next_first.is_some_and(|n| n <= start_seq) {
                        // The sequence check restarts after a skipped segment.
                        previous = None;
                        continue;
                    }
                }
            }
            let part = self.segment_reader(&seg.path).read_segment(
                0,
                self.tolerates_tail(i, segments.len()),
                &mut previous,
            )?;
            outcome.records.extend(part.records);
            outcome.torn_tail = part.torn_tail;
        }
        Ok(outcome)
    }
}

/// Sequence number of a binary segment's first frame, read from its header only.
fn first_sequence_number(path: &Path) -> Option<u64> {
    let mut header = [0u8; WAL_HEADER_SIZE];
    let mut file = std::fs::File::open(path).ok()?;
    file.read_exact(&mut header).ok()?;
    codec::header_sequence_number(&header)
}
