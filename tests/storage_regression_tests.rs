// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Regression tests for WAL bugs found by comparing this crate with its Swift original. Expected behaviour was checked
//! against the Swift implementation's storage types run on macOS.

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::storage::{
    DEFAULT_WAL_BINARY_MAGIC, SegmentedWALReader, SegmentedWALWriter, WALError, WALFormat, WALReader,
    WALRetentionPolicy, WALSyncPolicy, WALWriter,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

fn writer(path: &std::path::Path, sync: WALSyncPolicy, magic: u32) -> WALWriter {
    WALWriter::new(path, WALFormat::Binary, sync, magic, 64 * 1024, 0)
}

#[tokio::test]
async fn segmented_writer_continues_sequence_after_reopen() {
    let dir = tempfile::tempdir().expect("tempdir");
    for _ in 0..2 {
        let mut w = SegmentedWALWriter::new(
            dir.path(),
            WALFormat::Binary,
            WALSyncPolicy::No,
            DEFAULT_WAL_BINARY_MAGIC,
            1 << 20,
            WALRetentionPolicy::Unlimited,
        );
        w.open().await.expect("open");
        w.append(b"x").await.expect("append");
        w.close().await.expect("close");
    }
    let reader = SegmentedWALReader::new(dir.path(), WALFormat::Binary, DEFAULT_WAL_BINARY_MAGIC);
    let seqs: Vec<u64> = reader
        .read_all()
        .await
        .expect("read")
        .iter()
        .map(|r| r.sequence_number)
        .collect();
    assert_eq!(seqs, vec![1, 2]); // Swift: [1, 2]
}

#[tokio::test]
async fn segmented_writer_reopen_after_rotation_into_empty_segment() {
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = SegmentedWALWriter::new(
        dir.path(),
        WALFormat::Binary,
        WALSyncPolicy::No,
        DEFAULT_WAL_BINARY_MAGIC,
        1 << 20,
        WALRetentionPolicy::Unlimited,
    );
    w.open().await.expect("open");
    w.append(b"a").await.expect("a");
    w.append(b"b").await.expect("b");
    w.rotate().await.expect("rotate"); // leaves an empty newest segment
    w.close().await.expect("close");

    let mut w = SegmentedWALWriter::new(
        dir.path(),
        WALFormat::Binary,
        WALSyncPolicy::No,
        DEFAULT_WAL_BINARY_MAGIC,
        1 << 20,
        WALRetentionPolicy::Unlimited,
    );
    w.open().await.expect("reopen");
    assert_eq!(w.append(b"c").await.expect("c").sequence_number, 3);
    w.close().await.expect("close");
}

#[tokio::test]
async fn every_second_policy_flushes_in_the_background() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("a.wal");
    let w = writer(&p, WALSyncPolicy::EverySecond, DEFAULT_WAL_BINARY_MAGIC);
    w.open().await.expect("open");
    w.append(b"hello").await.expect("append");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(std::fs::metadata(&p).expect("meta").len(), 32 + 5);
    w.close().await.expect("close");
}

#[tokio::test]
async fn dropping_an_open_writer_flushes_its_buffer() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("d.wal");
    {
        let w = writer(&p, WALSyncPolicy::No, DEFAULT_WAL_BINARY_MAGIC);
        w.open().await.expect("open");
        w.append(b"kept").await.expect("append");
    }
    let recs = WALReader::new(&p, WALFormat::Binary, None, false)
        .read_all()
        .await
        .expect("read");
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].payload, b"kept");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn concurrent_appends_keep_disk_order_and_offsets() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("c.wal");
    let w = Arc::new(WALWriter::new(
        &p,
        WALFormat::Binary,
        WALSyncPolicy::No,
        DEFAULT_WAL_BINARY_MAGIC,
        1024,
        0,
    ));
    w.open().await.expect("open");
    let mut handles = Vec::new();
    for _ in 0..16 {
        let w = Arc::clone(&w);
        handles.push(tokio::spawn(async move {
            let mut out = Vec::new();
            for _ in 0..100 {
                out.push(w.append(&[7u8; 100]).await.expect("append"));
            }
            out
        }));
    }
    let mut returned = Vec::new();
    for h in handles {
        returned.extend(h.await.expect("join"));
    }
    w.close().await.expect("close");

    let disk = WALReader::new(&p, WALFormat::Binary, None, false)
        .read_all()
        .await
        .expect("read");
    assert_eq!(disk.len(), 1600);
    assert!(
        disk.windows(2)
            .all(|x| x[1].sequence_number == x[0].sequence_number + 1)
    );
    let by_seq: HashMap<u64, u64> = disk.iter().map(|r| (r.sequence_number, r.offset)).collect();
    assert!(
        returned
            .iter()
            .all(|r| by_seq.get(&r.sequence_number) == Some(&r.offset))
    );
}

#[tokio::test]
async fn json_reader_honours_start_offset() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("j.wal");
    std::fs::write(&p, b"{\"a\":1}\n{\"b\":2}\n").expect("write");
    let (recs, _) = WALReader::new(&p, WALFormat::Json, None, true)
        .read_records(8)
        .await
        .expect("read");
    assert_eq!(recs.len(), 1); // Swift: 1 record, {"b":2} at offset 8
    assert_eq!(recs[0].payload, b"{\"b\":2}");
    assert_eq!(recs[0].offset, 8);
    assert_eq!(recs[0].byte_size, 8);
}

#[tokio::test]
async fn reader_without_expected_magic_accepts_custom_magic() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("m.wal");
    let w = writer(&p, WALSyncPolicy::No, 0xABCD_0001);
    w.open().await.expect("open");
    for i in 0..3u8 {
        w.append(&[i; 4]).await.expect("append");
    }
    w.close().await.expect("close");
    let recs = WALReader::new(&p, WALFormat::Binary, None, true)
        .read_all()
        .await
        .expect("read");
    assert_eq!(recs.len(), 3); // Swift: read 3
    let strict = WALReader::new(&p, WALFormat::Binary, Some(DEFAULT_WAL_BINARY_MAGIC), true)
        .read_all()
        .await;
    assert!(matches!(strict, Err(WALError::InvalidMagic { .. })));
}

#[tokio::test]
async fn repair_refuses_to_cut_valid_records_after_a_corrupt_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("r.wal");
    let w = writer(&p, WALSyncPolicy::No, DEFAULT_WAL_BINARY_MAGIC);
    w.open().await.expect("open");
    for _ in 0..3 {
        w.append(b"abcd").await.expect("append");
    }
    w.close().await.expect("close");
    let mut bytes = std::fs::read(&p).expect("read");
    bytes[32] ^= 0xFF; // first payload byte
    std::fs::write(&p, &bytes).expect("write");

    let result = WALReader::new(&p, WALFormat::Binary, None, true).repair().await;
    assert!(matches!(result, Err(WALError::ChecksumMismatch { .. }))); // Swift: checksum error
    assert_eq!(std::fs::metadata(&p).expect("meta").len(), bytes.len() as u64);
}

#[tokio::test]
async fn repair_still_cuts_a_torn_tail() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("t.wal");
    let w = writer(&p, WALSyncPolicy::No, DEFAULT_WAL_BINARY_MAGIC);
    w.open().await.expect("open");
    w.append(b"abcd").await.expect("append");
    w.close().await.expect("close");
    let mut bytes = std::fs::read(&p).expect("read");
    bytes.extend_from_slice(&[0x57, 0x41, 0x4C]); // 3 bytes of a next header
    std::fs::write(&p, &bytes).expect("write");
    let (kept, cut) = WALReader::new(&p, WALFormat::Binary, None, true)
        .repair()
        .await
        .expect("repair");
    assert_eq!((kept, cut), (1, 3));
}

#[tokio::test]
async fn explicit_timestamp_is_stored() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("ts.wal");
    let w = writer(&p, WALSyncPolicy::No, DEFAULT_WAL_BINARY_MAGIC);
    w.open().await.expect("open");
    w.append_with_timestamp(b"x", 1_700_000_000_123).await.expect("append");
    w.close().await.expect("close");
    let recs = WALReader::new(&p, WALFormat::Binary, None, false)
        .read_all()
        .await
        .expect("read");
    assert_eq!(recs[0].timestamp_millis, 1_700_000_000_123);
}
