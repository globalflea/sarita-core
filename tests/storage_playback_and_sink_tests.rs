// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::storage::{
    DistributedWALRecord, InMemoryWALSink, PlaybackState, PostgresSchemaContract, SequencedRecord, WALPersistenceSink,
    WALPlaybackController, WALRecord,
};
use std::time::Duration;

fn make_sample_records(count: usize) -> Vec<WALRecord> {
    (0..count)
        .map(|i| WALRecord {
            sequence_number: (i + 1) as u64,
            timestamp_millis: 1_700_000_000_000 + (i as i64 * 10),
            payload: format!("payload_{i}").into_bytes(),
            offset: (i * 32) as u64,
            byte_size: 32,
            crc64: 12345 + i as u64,
            magic: 0x4D45_5249,
        })
        .collect()
}

#[tokio::test]
async fn test_distributed_record_roundtrip() {
    let records = make_sample_records(2);
    let dist = DistributedWALRecord::from_local(&records[0], "node-eu-1");
    assert_eq!(dist.node_id, "node-eu-1");
    assert_eq!(dist.sequence_number(), 1);
    assert_eq!(dist.timestamp_millis(), 1_700_000_000_000);

    let local = dist.to_local();
    assert_eq!(local.sequence_number, records[0].sequence_number);
    assert_eq!(local.payload, records[0].payload);

    let serialized = serde_json::to_string(&dist).expect("serialization failed");
    let deserialized: DistributedWALRecord = serde_json::from_str(&serialized).expect("deserialization failed");
    assert_eq!(dist, deserialized);
}

#[tokio::test]
async fn test_in_memory_persistence_sink() {
    let sink = InMemoryWALSink::new();
    assert_eq!(sink.last_committed_sequence().await.unwrap(), None);

    let records = make_sample_records(5);
    sink.persist(&records[0..2]).await.unwrap();
    assert_eq!(sink.last_committed_sequence().await.unwrap(), Some(2));
    assert_eq!(sink.persist_call_count(), 1);

    sink.persist(&records[2..5]).await.unwrap();
    assert_eq!(sink.last_committed_sequence().await.unwrap(), Some(5));
    assert_eq!(sink.persisted_records().len(), 5);

    // Test error injection
    sink.set_simulated_error(Some("Disk quota exceeded".into()));
    assert!(sink.persist(&records).await.is_err());
    sink.set_simulated_error(None);

    sink.clear();
    assert_eq!(sink.persisted_records().len(), 0);
    assert_eq!(sink.last_committed_sequence().await.unwrap(), None);
}

#[test]
fn test_postgres_schema_contract() {
    let ddl_single = PostgresSchemaContract::create_table_sql("wal_events", false, false);
    assert!(ddl_single.contains("PRIMARY KEY (sequence_number)"));
    assert!(!ddl_single.contains("create_hypertable"));

    let ddl_multi = PostgresSchemaContract::create_table_sql("wal_events", true, true);
    assert!(ddl_multi.contains("node_id               VARCHAR(64) NOT NULL"));
    assert!(ddl_multi.contains("PRIMARY KEY (node_id, sequence_number)"));
    assert!(ddl_multi.contains("SELECT create_hypertable"));

    let idxs = PostgresSchemaContract::create_indexes_sql("wal_events", true);
    assert_eq!(idxs.len(), 2);
    assert!(idxs[0].contains("idx_wal_events_node_timestamp"));

    let insert_sql = PostgresSchemaContract::insert_sql("wal_events", true);
    assert!(insert_sql.contains("ON CONFLICT (node_id, sequence_number) DO NOTHING"));
}

#[tokio::test]
async fn test_playback_controller_transport_and_step() {
    let records = make_sample_records(10);
    let mut controller = WALPlaybackController::new(records, 0.0);
    assert_eq!(controller.state(), PlaybackState::Idle);
    assert_eq!(controller.cursor(), 0);

    let stepped = controller.step(3);
    assert_eq!(stepped.len(), 3);
    assert_eq!(controller.cursor(), 3);
    assert_eq!(controller.state(), PlaybackState::Paused);

    // Step remainder
    let remaining = controller.step(10);
    assert_eq!(remaining.len(), 7);
    assert_eq!(controller.cursor(), 10);
    assert_eq!(controller.state(), PlaybackState::Completed);

    // Rewind with stop
    controller.stop();
    assert_eq!(controller.cursor(), 0);
    assert_eq!(controller.state(), PlaybackState::Stopped);
}

#[tokio::test]
async fn test_playback_controller_seeking() {
    let records = make_sample_records(10);
    let mut controller = WALPlaybackController::new(records, 0.0);

    controller.seek_sequence(5);
    assert_eq!(controller.cursor(), 4); // 0-indexed cursor for sequence 5

    controller.seek_timestamp(1_700_000_000_070);
    assert_eq!(controller.cursor(), 7);
}

#[tokio::test]
async fn test_playback_controller_virtual_pacing_and_speed_switch() {
    let records = make_sample_records(5);
    let mut controller = WALPlaybackController::new(records, 100.0);
    let mut rx = controller.subscribe();

    controller.play(Some(100.0));
    assert!(matches!(controller.state(), PlaybackState::Playing { .. }));

    // Switch speed rapidly while playing
    for s in [50.0, 200.0, 500.0, 0.0] {
        controller.set_speed(s);
    }

    let mut received = 0;
    while let Ok(_rec) = rx.recv().await {
        received += 1;
        if received == 5 {
            break;
        }
    }
    assert_eq!(received, 5);

    // Wait briefly for controller to finish marking Completed
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert_eq!(controller.state(), PlaybackState::Completed);
    assert_eq!(controller.cursor(), 5);
}
