// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Structured Write-Ahead Log record envelope and SequencedRecord trait.

use serde::{Deserialize, Serialize};

/// Trait for domain records bearing a monotonic sequence number and timestamp.
pub trait SequencedRecord: Send + Sync + 'static {
    /// Monotonically increasing sequence number.
    fn sequence_number(&self) -> u64;

    /// Timestamp in epoch milliseconds.
    fn timestamp_millis(&self) -> i64;
}

/// A structured Write-Ahead Log record envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WALRecord {
    /// Monotonically increasing sequence number.
    pub sequence_number: u64,
    /// Timestamp in epoch milliseconds.
    pub timestamp_millis: i64,
    /// Raw payload bytes.
    pub payload: Vec<u8>,
    /// Byte offset within the WAL file where this record begins.
    pub offset: u64,
    /// Total framed byte size on disk (header + payload).
    pub byte_size: usize,
    /// 64-bit CRC checksum of the payload.
    pub crc64: u64,
    /// 4-byte magic identifier used for binary framing.
    pub magic: u32,
}

impl SequencedRecord for WALRecord {
    fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    fn timestamp_millis(&self) -> i64 {
        self.timestamp_millis
    }
}
