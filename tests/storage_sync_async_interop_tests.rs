// Copyright (c) 2026 the Sarita project authors

//! The synchronous and async WAL drivers share one byte format: the same appends give byte-identical files (single
//! file and segmented, across rollovers and an oversized record), and each reads what the other wrote.

#![cfg(feature = "async")]

use sarita_core::storage::{
    DEFAULT_WAL_BINARY_MAGIC, SegmentedWALReader, SegmentedWALWriter, SyncSegmentedWALReader, SyncSegmentedWALWriter,
    SyncWALReader, SyncWALWriter, WALFormat, WALReader, WALRecord, WALRetentionPolicy, WALSyncPolicy, WALWriter,
};
use std::path::Path;
use tempfile::tempdir;

const MAX_SEGMENT: u64 = 100;

fn payloads() -> Vec<Vec<u8>> {
    let mut p: Vec<Vec<u8>> = (0..25)
        .map(|i| format!("rec-{i}-{}", "y".repeat(i % 9)).into_bytes())
        .collect();
    p.insert(10, vec![0x5A; 300]);
    p.insert(0, Vec::new());
    p
}

fn sync_segmented(dir: &Path, format: WALFormat) -> Vec<WALRecord> {
    let mut w = SyncSegmentedWALWriter::new(
        dir,
        format,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        MAX_SEGMENT,
        WALRetentionPolicy::Unlimited,
    );
    w.open().unwrap();
    let recs = payloads()
        .iter()
        .enumerate()
        .map(|(i, p)| w.append_with_timestamp(p, 5_000 + i as i64).unwrap())
        .collect();
    w.close().unwrap();
    recs
}

async fn async_segmented(dir: &Path, format: WALFormat) -> Vec<WALRecord> {
    let mut w = SegmentedWALWriter::new(
        dir,
        format,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        MAX_SEGMENT,
        WALRetentionPolicy::Unlimited,
    );
    w.open().await.unwrap();
    let mut recs = Vec::new();
    for (i, p) in payloads().iter().enumerate() {
        recs.push(w.append_with_timestamp(p, 5_000 + i as i64).await.unwrap());
    }
    w.close().await.unwrap();
    recs
}

fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| {
            let e = e.unwrap();
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn segmented_logs_are_byte_identical_and_cross_readable() {
    let (a, s) = (tempdir().unwrap(), tempdir().unwrap());
    let from_async = async_segmented(a.path(), WALFormat::Binary).await;
    let from_sync = sync_segmented(s.path(), WALFormat::Binary);
    assert_eq!(from_async, from_sync);
    let (fa, fs) = (files(a.path()), files(s.path()));
    assert!(fa.len() >= 6, "several rollovers");
    assert_eq!(fa, fs, "same file names and bytes");

    // sync -> async and async -> sync
    let async_reads_sync = SegmentedWALReader::new(s.path(), WALFormat::Binary, DEFAULT_WAL_BINARY_MAGIC)
        .read_all()
        .await
        .unwrap();
    assert_eq!(async_reads_sync, from_sync);
    let sync_reads_async = SyncSegmentedWALReader::new(a.path(), WALFormat::Binary)
        .strict(true)
        .with_sequence_check(true)
        .read_all()
        .unwrap();
    assert_eq!(sync_reads_async, from_async);

    // The segment index and from-sequence skipping agree too.
    for start in [1, 9, 12, 27] {
        let async_from = SegmentedWALReader::new(s.path(), WALFormat::Binary, DEFAULT_WAL_BINARY_MAGIC)
            .read_records_from_sequence(start)
            .await
            .unwrap();
        let sync_from = SyncSegmentedWALReader::new(s.path(), WALFormat::Binary)
            .read_records_from_sequence(start)
            .unwrap();
        assert_eq!(async_from, sync_from, "from {start}");
    }
    let async_listing = SegmentedWALReader::new(a.path(), WALFormat::Binary, 0)
        .list_segments()
        .unwrap();
    let sync_listing = SyncSegmentedWALReader::new(a.path(), WALFormat::Binary)
        .list_segments()
        .unwrap();
    assert_eq!(async_listing, sync_listing);
}

#[tokio::test]
async fn each_writer_resumes_the_other_writers_log() {
    let dir = tempdir().unwrap();
    sync_segmented(dir.path(), WALFormat::Binary);
    let mut w = SegmentedWALWriter::new(
        dir.path(),
        WALFormat::Binary,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        MAX_SEGMENT,
        WALRetentionPolicy::Unlimited,
    );
    w.open().await.unwrap();
    let n = payloads().len() as u64;
    assert_eq!(w.append(b"async").await.unwrap().sequence_number, n + 1);
    w.close().await.unwrap();

    let mut s = SyncSegmentedWALWriter::new(
        dir.path(),
        WALFormat::Binary,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        MAX_SEGMENT,
        WALRetentionPolicy::Unlimited,
    );
    s.open().unwrap();
    assert_eq!(s.append(b"sync").unwrap().sequence_number, n + 2);
    s.close().unwrap();
    let all = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary)
        .with_sequence_check(true)
        .read_all()
        .unwrap();
    assert_eq!(all.len() as u64, n + 2);
}

#[tokio::test]
async fn json_segmented_logs_are_byte_identical() {
    let (a, s) = (tempdir().unwrap(), tempdir().unwrap());
    async_segmented(a.path(), WALFormat::Json).await;
    sync_segmented(s.path(), WALFormat::Json);
    assert_eq!(files(a.path()), files(s.path()));
}

#[tokio::test]
async fn single_files_are_byte_identical_and_cross_readable() {
    let dir = tempdir().unwrap();
    let (pa, ps) = (dir.path().join("a.wal"), dir.path().join("s.wal"));
    let aw = WALWriter::new(&pa, WALFormat::Binary, WALSyncPolicy::No, 0, 1024, 41);
    aw.open().await.unwrap();
    let mut sw = SyncWALWriter::new(&ps, WALFormat::Binary, WALSyncPolicy::No, 0, 1024, 41);
    sw.open().unwrap();
    for (i, p) in payloads().iter().enumerate() {
        let x = aw.append_with_timestamp(p, -3 + i as i64).await.unwrap();
        let y = sw.append_with_timestamp(p, -3 + i as i64).unwrap();
        assert_eq!(x, y);
    }
    aw.close().await.unwrap();
    sw.close().unwrap();
    assert_eq!(std::fs::read(&pa).unwrap(), std::fs::read(&ps).unwrap());

    let by_async = WALReader::new(&ps, WALFormat::Binary, Some(DEFAULT_WAL_BINARY_MAGIC), false)
        .read_all()
        .await
        .unwrap();
    let by_sync = SyncWALReader::new(&pa, WALFormat::Binary)
        .strict(true)
        .read_all()
        .unwrap();
    assert_eq!(by_async, by_sync);
    assert_eq!(by_sync.first().unwrap().sequence_number, 42);

    // Same torn-tail verdicts.
    let full = std::fs::read(&pa).unwrap();
    std::fs::write(&pa, &full[..full.len() - 5]).unwrap();
    let (a_recs, a_tail) = WALReader::new(&pa, WALFormat::Binary, None, true)
        .read_records(0)
        .await
        .unwrap();
    let s_out = SyncWALReader::new(&pa, WALFormat::Binary).read().unwrap();
    assert_eq!(a_recs, s_out.records);
    assert_eq!(a_tail, s_out.torn_tail.map(|t| t.offset));
}
