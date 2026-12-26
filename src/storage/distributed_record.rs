// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Structured record envelope augmenting a local `WALRecord` with distributed multi-node identifiers.

use serde::{Deserialize, Serialize};

use super::record::{SequencedRecord, WALRecord};

/// A distributed Write-Ahead Log record envelope tagged with an originating node identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistributedWALRecord {
    /// Unique identifier of the originating node or partition worker.
    pub node_id: String,
    /// Monotonically increasing sequence number within the originating node.
    pub sequence_number: u64,
    /// Timestamp in epoch milliseconds.
    pub timestamp_millis: i64,
    /// Raw binary or serialized payload bytes.
    pub payload: Vec<u8>,
    /// Byte offset within the originating WAL file.
    pub offset: u64,
    /// Total framed byte size.
    pub byte_size: usize,
    /// Computed 64-bit CRC checksum of the payload.
    pub crc64: u64,
    /// 4-byte magic identifier distinguishing the stream format.
    pub magic: u32,
}

impl DistributedWALRecord {
    /// Creates a new `DistributedWALRecord`.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        node_id: impl Into<String>,
        sequence_number: u64,
        timestamp_millis: i64,
        payload: Vec<u8>,
        offset: u64,
        byte_size: usize,
        crc64: u64,
        magic: u32,
    ) -> Self {
        Self {
            node_id: node_id.into(),
            sequence_number,
            timestamp_millis,
            payload,
            offset,
            byte_size,
            crc64,
            magic,
        }
    }

    /// Converts a local `WALRecord` into a `DistributedWALRecord` with the designated node ID.
    #[must_use]
    pub fn from_local(record: &WALRecord, node_id: impl Into<String>) -> Self {
        Self {
            node_id: node_id.into(),
            sequence_number: record.sequence_number,
            timestamp_millis: record.timestamp_millis,
            payload: record.payload.clone(),
            offset: record.offset,
            byte_size: record.byte_size,
            crc64: record.crc64,
            magic: record.magic,
        }
    }

    /// Converts this distributed record back to a local `WALRecord`.
    #[must_use]
    pub fn to_local(&self) -> WALRecord {
        WALRecord {
            sequence_number: self.sequence_number,
            timestamp_millis: self.timestamp_millis,
            payload: self.payload.clone(),
            offset: self.offset,
            byte_size: self.byte_size,
            crc64: self.crc64,
            magic: self.magic,
        }
    }
}

impl SequencedRecord for DistributedWALRecord {
    fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    fn timestamp_millis(&self) -> i64 {
        self.timestamp_millis
    }
}
