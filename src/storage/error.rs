// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Error types for Write-Ahead Log operations.

use thiserror::Error;

/// Errors thrown during Write-Ahead Log operations.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum WALError {
    /// Target file was not found.
    #[error("WAL file not found at path: {0}")]
    FileNotFound(String),

    /// I/O failure during disk read or write.
    #[error("WAL I/O error: {0}")]
    IoError(String),

    /// Magic byte mismatch.
    #[error("WAL invalid magic header: expected 0x{expected:X}, found 0x{found:X}")]
    InvalidMagic {
        /// Expected magic value.
        expected: u32,
        /// Actual magic value discovered.
        found: u32,
    },

    /// CRC64 checksum failure.
    #[error("WAL CRC-64 checksum mismatch: expected 0x{expected:X}, actual 0x{actual:X}")]
    ChecksumMismatch {
        /// Expected checksum from header.
        expected: u64,
        /// Computed checksum from payload.
        actual: u64,
    },

    /// Incomplete write detected at EOF.
    #[error("WAL truncated incomplete write encountered at byte offset {0}")]
    TruncatedLog(u64),

    /// Corrupted record payload.
    #[error("WAL corrupted record at offset {offset}: {reason}")]
    CorruptedRecord {
        /// Byte offset of corrupted record.
        offset: u64,
        /// Diagnostic failure reason.
        reason: String,
    },

    /// The writer has already been closed.
    #[error("WAL writer is closed")]
    WriterClosed,

    /// A record's sequence number is not its predecessor's plus one (synchronous readers, opt-in check).
    #[error("WAL sequence gap: expected {expected}, found {found}")]
    SequenceGap {
        /// Sequence number the record should have had.
        expected: u64,
        /// Sequence number it has.
        found: u64,
    },

    /// An error located in a file: the synchronous readers wrap decoding errors in this to name the segment (or
    /// single log file) and the byte offset of the frame that failed.
    #[error("WAL error in {segment} at byte offset {offset}: {error}")]
    InSegment {
        /// Path of the segment or log file.
        segment: String,
        /// Byte offset of the failing frame within that file.
        offset: u64,
        /// The underlying error.
        #[source]
        error: Box<WALError>,
    },
}

impl WALError {
    /// The underlying error, with any [`WALError::InSegment`] location removed.
    #[must_use]
    pub fn root(&self) -> &WALError {
        match self {
            Self::InSegment { error, .. } => error.root(),
            other => other,
        }
    }
}
