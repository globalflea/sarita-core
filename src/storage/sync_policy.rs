// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Durability synchronization policies for the Write-Ahead Log.

use serde::{Deserialize, Serialize};

/// Durability synchronization policy controlling `fsync` frequency.
///
/// The async writer flushes `EverySecond` from a background task; the synchronous `SyncWALWriter` has no thread and
/// syncs on the first append (or flush/close) at least a second after the last sync. What each policy guarantees after
/// a crash is documented on `SyncWALWriter` and `SyncSegmentedWALWriter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WALSyncPolicy {
    /// Forces synchronous `fsync` to physical disk on every append (highest durability).
    Always,
    /// Groups writes in memory and dispatches `fsync` once per second (recommended default).
    #[default]
    EverySecond,
    /// Delegates syncing entirely to operating system kernel page cache writeback.
    No,
}
