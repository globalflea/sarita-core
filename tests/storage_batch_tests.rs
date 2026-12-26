// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! WALBatchCoordinator (Swift parity), segment skipping and small algorithm additions.

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::algorithms::{DagWavefrontScheduler, VectorMath};
use sarita_core::storage::{
    BatchCoordinatorConfig, DEFAULT_WAL_BINARY_MAGIC, InMemoryWALSink, SegmentedWALReader, SegmentedWALWriter,
    WALBatchCoordinator, WALError, WALFormat, WALPersistenceSink, WALRecord, WALRetentionPolicy, WALSyncPolicy,
};
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

fn rec(seq: u64) -> WALRecord {
    WALRecord {
        sequence_number: seq,
        timestamp_millis: 0,
        payload: vec![],
        offset: 0,
        byte_size: 0,
        crc64: 0,
        magic: 0,
    }
}

/// Fails the first `failures` persist calls, then delegates to an in-memory sink.
struct Flaky {
    failures: AtomicU32,
    inner: InMemoryWALSink,
}

impl WALPersistenceSink for Flaky {
    async fn persist(&self, records: &[WALRecord]) -> Result<(), WALError> {
        if self.failures.load(Ordering::SeqCst) > 0 {
            self.failures.fetch_sub(1, Ordering::SeqCst);
            return Err(WALError::IoError("down".into()));
        }
        self.inner.persist(records).await
    }

    async fn last_committed_sequence(&self) -> Result<Option<u64>, WALError> {
        self.inner.last_committed_sequence().await
    }
}

fn config(batch: usize, retries: u32) -> BatchCoordinatorConfig {
    BatchCoordinatorConfig {
        max_batch_size: batch,
        flush_interval: Duration::from_secs(60),
        max_retry_attempts: retries,
        base_retry_delay: Duration::from_millis(1),
    }
}

#[tokio::test]
async fn retries_then_commits_and_restores_on_exhaustion() {
    let sink = Arc::new(Flaky {
        failures: AtomicU32::new(2),
        inner: InMemoryWALSink::new(),
    });
    let c = WALBatchCoordinator::with_config(Arc::clone(&sink), config(10, 3));
    c.submit_many((1..=3).map(rec).collect()).await.expect("submit");
    c.flush().await.expect("two failures are within three retries");
    assert_eq!(c.last_committed_sequence_number().await.expect("seq"), Some(3));

    sink.failures.store(10, Ordering::SeqCst);
    c.submit(rec(4)).await.expect("submit");
    assert!(c.flush().await.is_err());
    assert_eq!(c.pending_count().await, 1); // batch put back for the next attempt
    sink.failures.store(0, Ordering::SeqCst);
    c.close().await.expect("close flushes");
    assert_eq!(sink.inner.persisted_records().len(), 4);
    assert!(matches!(c.submit(rec(5)).await, Err(WALError::WriterClosed)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_submitters_commit_in_order() {
    let sink = Arc::new(InMemoryWALSink::new());
    sink.set_simulated_latency(Some(Duration::from_millis(2)));
    let c = WALBatchCoordinator::with_config(Arc::clone(&sink), config(5, 0));
    let mut handles = Vec::new();
    for base in 0..4u64 {
        let c = c.clone();
        handles.push(tokio::spawn(async move {
            for i in 0..25 {
                c.submit(rec(base * 1000 + i)).await.expect("submit");
            }
        }));
    }
    for h in handles {
        h.await.expect("join");
    }
    c.close().await.expect("close");
    let seqs: Vec<u64> = sink.persisted_records().iter().map(|r| r.sequence_number).collect();
    assert_eq!(seqs.len(), 100);
    for base in 0..4u64 {
        let mine: Vec<u64> = seqs.iter().copied().filter(|s| s / 1000 == base).collect();
        assert!(mine.windows(2).all(|w| w[0] < w[1]), "submitter {base} reordered");
    }
}

#[tokio::test]
async fn timer_flushes_without_a_full_batch() {
    let sink = Arc::new(InMemoryWALSink::new());
    let cfg = BatchCoordinatorConfig {
        flush_interval: Duration::from_millis(20),
        ..config(100, 0)
    };
    let c = WALBatchCoordinator::with_config(Arc::clone(&sink), cfg);
    c.submit(rec(1)).await.expect("submit");
    tokio::time::sleep(Duration::from_millis(120)).await;
    assert_eq!(sink.persisted_records().len(), 1);
}

#[tokio::test]
async fn segmented_reads_from_sequence_and_timestamp() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = SegmentedWALWriter::new(
        dir.path(),
        WALFormat::Binary,
        WALSyncPolicy::No,
        DEFAULT_WAL_BINARY_MAGIC,
        80,
        WALRetentionPolicy::Unlimited,
    );
    w.open().await.expect("open");
    for i in 0..6 {
        w.append_with_timestamp(b"x", 1000 + i).await.expect("append");
    }
    w.close().await.expect("close");
    let r = SegmentedWALReader::new(dir.path(), WALFormat::Binary, DEFAULT_WAL_BINARY_MAGIC);
    assert!(r.list_segments().expect("list").len() >= 3);
    let from4: Vec<u64> = r
        .read_records_from_sequence(4)
        .await
        .expect("seq")
        .iter()
        .map(|x| x.sequence_number)
        .collect();
    assert_eq!(from4, vec![4, 5, 6]);
    let from_ts: Vec<u64> = r
        .read_records_from_timestamp(1003)
        .await
        .expect("ts")
        .iter()
        .map(|x| x.sequence_number)
        .collect();
    assert_eq!(from_ts, vec![4, 5, 6]);
}

#[test]
fn small_algorithm_additions() {
    assert_eq!(VectorMath::min_max(&[3.0, -1.0, 7.5]), Some((-1.0, 7.5)));
    assert_eq!(VectorMath::min_max(&[]), None);
    let nodes: HashSet<&str> = HashSet::from(["a", "b", "c"]);
    let precedents = |n: &&str| {
        if *n == "b" {
            HashSet::from(["a"])
        } else {
            HashSet::new()
        }
    };
    let dependents = |n: &&str| {
        if *n == "a" {
            HashSet::from(["b"])
        } else {
            HashSet::new()
        }
    };
    let result = DagWavefrontScheduler::stratify(&nodes, precedents, dependents);
    assert_eq!(result.scheduled_count(), 3);
}
