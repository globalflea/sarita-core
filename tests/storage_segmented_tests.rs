// Copyright (c) 2026 the Sarita project authors

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::storage::{
    DEFAULT_WAL_BINARY_MAGIC, SegmentedWALReader, SegmentedWALWriter, WALFormat, WALIndex, WALRecordPointer,
    WALRetentionPolicy, WALSyncPolicy,
};
use std::path::PathBuf;
use std::time::SystemTime;

#[tokio::test]
async fn test_segmented_wal_writer_and_reader() {
    let dir = PathBuf::from(format!(
        "target/test_segmented_{}",
        SystemTime::now().elapsed().unwrap().as_nanos()
    ));
    let _ = tokio::fs::remove_dir_all(&dir).await;

    // Small segment size to force rotation after ~2 records
    let mut writer = SegmentedWALWriter::new(
        &dir,
        WALFormat::Binary,
        WALSyncPolicy::No,
        DEFAULT_WAL_BINARY_MAGIC,
        64, // Small segment limit
        WALRetentionPolicy::Unlimited,
    );

    writer.open().await.expect("open");
    let _rec1 = writer.append(b"payload_1").await.expect("rec1");
    let rec2 = writer.append(b"payload_2").await.expect("rec2");
    let _rec3 = writer.append(b"payload_3").await.expect("rec3");
    writer.close().await.expect("close");

    let reader = SegmentedWALReader::new(&dir, WALFormat::Binary, DEFAULT_WAL_BINARY_MAGIC);
    let segments = reader.list_segments().expect("list");
    assert!(segments.len() >= 2, "Should have rotated into multiple segments");

    let all_records = reader.read_all().await.expect("read_all");
    assert_eq!(all_records.len(), 3);
    assert_eq!(all_records[0].payload, b"payload_1");
    assert_eq!(all_records[1].payload, b"payload_2");
    assert_eq!(all_records[2].payload, b"payload_3");

    let from_seq2 = reader
        .read_records_from_sequence(rec2.sequence_number)
        .await
        .expect("from_seq2");
    assert_eq!(from_seq2.len(), 2);
    assert_eq!(from_seq2[0].sequence_number, rec2.sequence_number);

    let _ = tokio::fs::remove_dir_all(&dir).await;
}

#[test]
fn test_wal_index_predecessor() {
    let mut index = WALIndex::new();
    index.insert(WALRecordPointer {
        segment_index: 1,
        segment_path: PathBuf::from("wal-000001.wal"),
        offset: 0,
        sequence_number: 10,
        timestamp_millis: 1000,
    });
    index.insert(WALRecordPointer {
        segment_index: 1,
        segment_path: PathBuf::from("wal-000001.wal"),
        offset: 128,
        sequence_number: 20,
        timestamp_millis: 2000,
    });

    let ptr = index.find_nearest_sequence(15).expect("found");
    assert_eq!(ptr.sequence_number, 10);

    let ptr_time = index.find_nearest_timestamp(2500).expect("found time");
    assert_eq!(ptr_time.timestamp_millis, 2000);
}
