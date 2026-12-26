// Copyright (c) 2026 the Sarita project authors

//! Synchronous Write-Ahead Log reader over `std::fs` (single file).
//!
//! Decodes with the same shared code as the async `WALReader`. Defaults: a torn tail is tolerated
//! (the valid prefix is returned and the tear reported), any other damage is an error, and frames must carry
//! [`DEFAULT_WAL_BINARY_MAGIC`]. Errors from decoding are wrapped in [`WALError::InSegment`] with the file and the
//! byte offset of the failing frame.

use super::codec::{self, DecodeFailure};
use super::error::WALError;
use super::format::WALFormat;
use super::frame::DEFAULT_WAL_BINARY_MAGIC;
use super::record::WALRecord;
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

/// A torn tail the reader tolerated: a final frame cut short by a crash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WALTornTail {
    /// File holding the torn frame.
    pub segment: PathBuf,
    /// Byte offset where the torn frame starts (the length of the valid prefix).
    pub offset: u64,
    /// Bytes from `offset` to the end of the file, which were not returned.
    pub discarded_bytes: u64,
}

/// What a read returned: the valid records, and the tolerated torn tail if there was one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WALReadOutcome {
    /// Records in file order.
    pub records: Vec<WALRecord>,
    /// The torn tail that ended the read, if any (never set in strict mode).
    pub torn_tail: Option<WALTornTail>,
}

/// Synchronous single-file Write-Ahead Log reader.
#[derive(Debug, Clone)]
pub struct SyncWALReader {
    path: PathBuf,
    format: WALFormat,
    expected_magic: Option<u32>,
    strict: bool,
    check_sequence: bool,
}

impl SyncWALReader {
    /// A tolerant reader expecting [`DEFAULT_WAL_BINARY_MAGIC`], without the sequence check.
    #[must_use]
    pub fn new(path: impl AsRef<Path>, format: WALFormat) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            format,
            expected_magic: Some(DEFAULT_WAL_BINARY_MAGIC),
            strict: false,
            check_sequence: false,
        }
    }

    /// Sets the magic every frame must carry; `None` accepts any (Swift `expectedMagic: nil`).
    #[must_use]
    pub fn with_expected_magic(mut self, expected_magic: Option<u32>) -> Self {
        self.expected_magic = expected_magic;
        self
    }

    /// Strict mode: a torn tail is an error ([`WALError::TruncatedLog`]) instead of being tolerated.
    #[must_use]
    pub fn strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Requires every record's sequence number to be its predecessor's plus one ([`WALError::SequenceGap`]
    /// otherwise). Binary format only. Catches damage to the header's sequence field, which no checksum covers.
    #[must_use]
    pub fn with_sequence_check(mut self, check: bool) -> Self {
        self.check_sequence = check;
        self
    }

    /// Path of the log file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// All valid records (a tolerated torn tail is dropped silently; use [`Self::read`] to see it).
    pub fn read_all(&self) -> Result<Vec<WALRecord>, WALError> {
        Ok(self.read()?.records)
    }

    /// All valid records and the torn tail, if one was tolerated.
    pub fn read(&self) -> Result<WALReadOutcome, WALError> {
        self.read_from_offset(0)
    }

    /// Records from byte `start_offset`, which must be a frame boundary (as the async reader's `read_records`).
    pub fn read_from_offset(&self, start_offset: u64) -> Result<WALReadOutcome, WALError> {
        let mut previous = None;
        self.read_segment(start_offset, !self.strict, &mut previous)
    }

    /// Truncates a torn tail, returning `(valid records, bytes cut)`. Damage other than a torn tail is an error and
    /// nothing is cut.
    pub fn repair(&self) -> Result<(usize, usize), WALError> {
        let outcome = self.clone().strict(false).read()?;
        let Some(tail) = outcome.torn_tail else {
            return Ok((outcome.records.len(), 0));
        };
        let file = OpenOptions::new()
            .write(true)
            .open(&self.path)
            .map_err(|e| WALError::IoError(format!("Failed to open for repair: {e}")))?;
        file.set_len(tail.offset)
            .map_err(|e| WALError::IoError(format!("Failed to truncate for repair: {e}")))?;
        file.sync_all()
            .map_err(|e| WALError::IoError(format!("Failed to sync repaired file: {e}")))?;
        Ok((outcome.records.len(), tail.discarded_bytes as usize))
    }

    /// Reads this file, tolerating a torn tail if `allow_tail`, continuing the sequence check from `previous`.
    pub(crate) fn read_segment(
        &self,
        start_offset: u64,
        allow_tail: bool,
        previous: &mut Option<u64>,
    ) -> Result<WALReadOutcome, WALError> {
        let data = match std::fs::read(&self.path) {
            Ok(data) => data,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(WALError::FileNotFound(self.path.display().to_string()));
            }
            Err(e) => return Err(WALError::IoError(format!("Failed to read WAL data: {e}"))),
        };
        let locate = |failure: DecodeFailure| WALError::InSegment {
            segment: self.path.display().to_string(),
            offset: failure.offset,
            error: Box::new(failure.error),
        };
        let (records, tail) =
            codec::decode_records(&data, start_offset, self.format, self.expected_magic, allow_tail).map_err(locate)?;
        if self.check_sequence && self.format == WALFormat::Binary {
            codec::check_sequence(&records, previous).map_err(locate)?;
        }
        let torn_tail = tail.map(|offset| WALTornTail {
            segment: self.path.clone(),
            offset,
            discarded_bytes: (data.len() as u64).saturating_sub(offset),
        });
        Ok(WALReadOutcome { records, torn_tail })
    }
}
