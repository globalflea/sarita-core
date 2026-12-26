// Copyright (c) 2026 the Sarita project authors

//! Sparse B-Tree backed index for sub-millisecond random-access seeking by timestamp or sequence number.

use super::record::WALRecord;
use crate::collections::BTree;
use std::path::{Path, PathBuf};

/// Random-access pointer locating a specific record within a WAL segment file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WALRecordPointer {
    /// 1-based index of containing segment.
    pub segment_index: usize,
    /// Absolute path to the segment file.
    pub segment_path: PathBuf,
    /// Byte offset within segment file.
    pub offset: u64,
    /// Monotonic sequence number.
    pub sequence_number: u64,
    /// Record timestamp in milliseconds since epoch.
    pub timestamp_millis: i64,
}

/// Sparse B-Tree backed index for seeking by sequence number or timestamp.
#[derive(Debug, Clone)]
pub struct WALIndex {
    time_tree: BTree<i64, WALRecordPointer>,
    sequence_tree: BTree<u64, WALRecordPointer>,
}

impl Default for WALIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl WALIndex {
    /// Creates an empty sparse `WALIndex`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            time_tree: BTree::new(16),
            sequence_tree: BTree::new(16),
        }
    }

    /// Number of checkpoints stored in the index.
    #[must_use]
    pub fn len(&self) -> usize {
        self.sequence_tree.len()
    }

    /// Returns `true` if index has no checkpoints.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.sequence_tree.is_empty()
    }

    /// Inserts a checkpoint pointer.
    pub fn insert(&mut self, pointer: WALRecordPointer) {
        self.time_tree.insert(pointer.timestamp_millis, pointer.clone());
        self.sequence_tree.insert(pointer.sequence_number, pointer);
    }

    /// Indexes an array of records, adding a checkpoint every `interval` records plus first and last.
    pub fn index_records(&mut self, records: &[WALRecord], segment_index: usize, segment_path: &Path, interval: usize) {
        if records.is_empty() {
            return;
        }
        let step = interval.max(1);
        for (i, rec) in records.iter().enumerate() {
            let is_cp = i == 0 || i == records.len() - 1 || i % step == 0;
            if is_cp {
                self.insert(WALRecordPointer {
                    segment_index,
                    segment_path: segment_path.to_path_buf(),
                    offset: rec.offset,
                    sequence_number: rec.sequence_number,
                    timestamp_millis: rec.timestamp_millis,
                });
            }
        }
    }

    /// Finds nearest checkpoint at or immediately preceding `sequence_number` in $O(\log N)$ time.
    #[must_use]
    pub fn find_nearest_sequence(&self, sequence_number: u64) -> Option<&WALRecordPointer> {
        self.sequence_tree.find_predecessor(&sequence_number).map(|(_, v)| v)
    }

    /// Finds nearest checkpoint at or immediately preceding `timestamp_millis` in $O(\log N)$ time.
    #[must_use]
    pub fn find_nearest_timestamp(&self, timestamp_millis: i64) -> Option<&WALRecordPointer> {
        self.time_tree.find_predecessor(&timestamp_millis).map(|(_, v)| v)
    }
}
