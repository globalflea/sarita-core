// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::storage::{DEFAULT_WAL_BINARY_MAGIC, WALFormat, WALInspector, WALReader, WALSyncPolicy, WALWriter};
use tempfile::tempdir;

#[tokio::test]
async fn test_wal_writer_and_reader_roundtrip() {
    let dir = tempdir().expect("tempdir");
    let wal_path = dir.path().join("test.wal");

    let writer = WALWriter::new(
        &wal_path,
        WALFormat::Binary,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        1024,
        0,
    );

    writer.open().await.expect("open");
    assert!(writer.is_open());

    let rec1 = writer.append(b"payload_alpha").await.expect("append 1");
    assert_eq!(rec1.sequence_number, 1);

    let rec2 = writer.append(b"payload_beta").await.expect("append 2");
    assert_eq!(rec2.sequence_number, 2);

    writer.flush().await.expect("flush");

    let reader = WALReader::new(&wal_path, WALFormat::Binary, None, true);
    let records = reader.read_all().await.expect("read_all");
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].payload, b"payload_alpha");
    assert_eq!(records[1].payload, b"payload_beta");

    // CSV export test
    let csv = WALInspector::export_csv(&wal_path, WALFormat::Binary, None, false, |_| None)
        .await
        .expect("export csv");
    assert!(csv.contains("payload_alpha"));
    assert!(csv.contains("payload_beta"));

    writer.close().await.expect("close");
}

#[tokio::test]
async fn test_wal_truncated_crash_repair() {
    let dir = tempdir().expect("tempdir");
    let wal_path = dir.path().join("crash.wal");

    let writer = WALWriter::new(
        &wal_path,
        WALFormat::Binary,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        1024,
        0,
    );

    writer.open().await.expect("open");
    writer.append(b"valid_record_1").await.expect("append");
    writer.append(b"valid_record_2").await.expect("append");
    writer.flush().await.expect("flush");
    writer.close().await.expect("close");

    // Corrupt file by appending half of a header (torn write simulation)
    use tokio::io::AsyncWriteExt;
    let mut file = tokio::fs::OpenOptions::new()
        .append(true)
        .open(&wal_path)
        .await
        .expect("open for corrupt");
    file.write_all(b"torn_half_heade").await.expect("write corrupt");
    file.sync_all().await.expect("sync");
    drop(file);

    let reader = WALReader::new(&wal_path, WALFormat::Binary, None, true);
    let (records, tail) = reader.read_records(0).await.expect("read with tail");
    assert_eq!(records.len(), 2);
    assert!(tail.is_some());

    // Repair
    let (valid, truncated) = reader.repair().await.expect("repair");
    assert_eq!(valid, 2);
    assert_eq!(truncated, 15);

    // After repair, tail is gone
    let (rechecked, new_tail) = reader.read_records(0).await.expect("read after repair");
    assert_eq!(rechecked.len(), 2);
    assert_eq!(new_tail, None);
}
