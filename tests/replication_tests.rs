// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::replication::ReplicationBroadcaster;
use sarita_core::storage::WALRecord;

#[tokio::test]
async fn test_replication_broadcaster_fanout_and_catchup() {
    let broadcaster = ReplicationBroadcaster::<WALRecord>::new(10);

    // Initial broadcast of 3 records
    for seq in 1..=3 {
        broadcaster.broadcast(WALRecord {
            sequence_number: seq,
            timestamp_millis: seq as i64 * 1000,
            payload: format!("payload_{seq}").into_bytes(),
            offset: 0,
            byte_size: 32,
            crc64: 0,
            magic: 0,
        });
    }

    assert_eq!(broadcaster.last_sequence_number(), 3);
    assert_eq!(broadcaster.total_broadcasted_records(), 3);

    // Follower A subscribes from seq 1 (should catch up 2, 3)
    let (mut rx_a, needs_snapshot) = broadcaster.subscribe("follower_a", 1);
    assert!(!needs_snapshot);

    let rec2 = rx_a.recv().await.expect("recv 2");
    assert_eq!(rec2.sequence_number, 2);
    let rec3 = rx_a.recv().await.expect("recv 3");
    assert_eq!(rec3.sequence_number, 3);

    // Follower B (fresh follower joining after records were written) requires snapshot
    let (_rx_b, needs_snap_b) = broadcaster.subscribe("follower_b", 0);
    assert!(needs_snap_b);

    // Live broadcast dispatched to active subscribers
    broadcaster.broadcast(WALRecord {
        sequence_number: 4,
        timestamp_millis: 4000,
        payload: b"payload_4".to_vec(),
        offset: 0,
        byte_size: 32,
        crc64: 0,
        magic: 0,
    });

    let rec4 = rx_a.recv().await.expect("recv 4");
    assert_eq!(rec4.sequence_number, 4);

    broadcaster.unsubscribe("follower_a");
    assert_eq!(broadcaster.connected_followers_count(), 1);
}
