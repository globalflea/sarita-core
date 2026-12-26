// Copyright (c) 2026 the Sarita project authors

//! Retention policies governing the lifecycle and pruning of archived Write-Ahead Log segments.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

/// Metadata descriptor for a single WAL segment file on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WALSegmentMetadata {
    /// 1-based monotonically increasing segment index.
    pub index: usize,
    /// Absolute filesystem path of this segment file.
    pub path: PathBuf,
    /// Physical file size on disk in bytes.
    pub byte_size: u64,
    /// Earliest record timestamp in this segment, if known.
    pub start_time: Option<SystemTime>,
    /// Latest record timestamp in this segment, if known.
    pub end_time: Option<SystemTime>,
    /// First sequence number recorded in this segment, if known.
    pub first_sequence_number: Option<u64>,
    /// Last sequence number recorded in this segment, if known.
    pub last_sequence_number: Option<u64>,
}

/// Retention policy governing segment pruning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WALRetentionPolicy {
    /// Preserves all historical segments without automated pruning.
    Unlimited,
    /// Retains at most `count` active segment files (the newest `count` segments).
    KeepLastSegments(usize),
    /// Retains segments whose cumulative file size does not exceed `bytes`.
    KeepTotalBytes(u64),
    /// Retains segments containing records written within the last duration window.
    KeepTimeWindow(Duration),
    /// Evaluates multiple retention policies; any segment exceeding any policy is pruned.
    Composite(Vec<WALRetentionPolicy>),
}

impl WALRetentionPolicy {
    /// Evaluates whether a set of segment files should be pruned, returning paths to unlink.
    ///
    /// Fixes the nil `end_time` bug by checking filesystem modified time as fallback.
    #[must_use]
    pub fn evaluate_pruning(&self, segments: &[WALSegmentMetadata], now: SystemTime) -> Vec<PathBuf> {
        if segments.is_empty() {
            return Vec::new();
        }

        match self {
            Self::Unlimited => Vec::new(),
            Self::KeepLastSegments(count) => {
                if *count > 0 && segments.len() > *count {
                    let excess = segments.len() - *count;
                    segments[..excess].iter().map(|s| s.path.clone()).collect()
                } else {
                    Vec::new()
                }
            }
            Self::KeepTotalBytes(max_bytes) => {
                let mut to_delete = Vec::new();
                let mut current_bytes: u64 = segments.iter().map(|s| s.byte_size).sum();

                // Prune from oldest, always preserving at least the newest segment
                for seg in segments.iter().take(segments.len().saturating_sub(1)) {
                    if current_bytes <= *max_bytes {
                        break;
                    }
                    to_delete.push(seg.path.clone());
                    current_bytes = current_bytes.saturating_sub(seg.byte_size);
                }
                to_delete
            }
            Self::KeepTimeWindow(window) => {
                let cutoff = now.checked_sub(*window).unwrap_or(SystemTime::UNIX_EPOCH);
                let mut to_delete = Vec::new();

                for seg in segments.iter().take(segments.len().saturating_sub(1)) {
                    let seg_time = seg
                        .end_time
                        .or_else(|| std::fs::metadata(&seg.path).ok().and_then(|m| m.modified().ok()));
                    if let Some(t) = seg_time {
                        if t < cutoff {
                            to_delete.push(seg.path.clone());
                        }
                    }
                }
                to_delete
            }
            Self::Composite(policies) => {
                let mut set = std::collections::HashSet::new();
                for p in policies {
                    for path in p.evaluate_pruning(segments, now) {
                        set.insert(path);
                    }
                }
                segments
                    .iter()
                    .filter(|s| set.contains(&s.path))
                    .map(|s| s.path.clone())
                    .collect()
            }
        }
    }
}
