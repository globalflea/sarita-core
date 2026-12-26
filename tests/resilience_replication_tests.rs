// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Replication and resilience behaviour after the 2026-11-08 Swift-parity fixes.

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::replication::{
    FollowerBackoff, ReplicationBroadcaster, ReplicationFollowerEngine, ReplicationFollowerState,
};
use sarita_core::resilience::{ConnectionSupervisor, OutboxState, ResilientOutbox, SupervisorConfig, SupervisorState};
use sarita_core::storage::SequencedRecord;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

#[derive(Clone, Debug)]
struct Rec(u64);
impl SequencedRecord for Rec {
    fn sequence_number(&self) -> u64 {
        self.0
    }
    fn timestamp_millis(&self) -> i64 {
        0
    }
}

#[tokio::test]
async fn slow_follower_is_disconnected_and_can_resume_without_gaps() {
    let b = ReplicationBroadcaster::<Rec>::new(100);
    let (mut rx, snap) = b.subscribe("f", 0);
    assert!(!snap);
    for s in 1..=150 {
        b.broadcast(Rec(s));
    }
    let mut got = Vec::new();
    while let Some(r) = rx.recv().await {
        got.push(r.0); // ends with None: the follower was disconnected, not silently skipped
    }
    assert_eq!(got, (1..=100).collect::<Vec<_>>());
    assert_eq!(b.lagged_disconnects(), 1);
    assert_eq!(b.connected_followers_count(), 0);

    let (mut rx, snap) = b.subscribe("f", 100);
    assert!(!snap); // seq 101..150 are still in the ring buffer (51..150)
    let mut resumed = Vec::new();
    while let Ok(r) = rx.try_recv() {
        resumed.push(r.0);
    }
    assert_eq!(resumed, (101..=150).collect::<Vec<_>>());
}

#[tokio::test]
async fn follower_too_far_behind_needs_snapshot_and_catchup_is_not_truncated() {
    let b = ReplicationBroadcaster::<Rec>::new(1000);
    for s in 1..=1500 {
        b.broadcast(Rec(s));
    }
    assert_eq!(b.oldest_buffered_sequence_number(), Some(501));
    assert!(b.subscribe("old", 100).1);
    let (mut rx, snap) = b.subscribe("near", 600);
    assert!(!snap);
    let mut n = 0;
    while rx.try_recv().is_ok() {
        n += 1;
    }
    assert_eq!(n, 900); // more than the old fixed 256-record channel
    assert_eq!(
        b.active_subscribers().iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        vec!["near", "old"]
    );
}

#[test]
fn follower_engine_follows_swift_semantics() {
    let backoff = FollowerBackoff {
        initial: Duration::from_millis(250),
        max: Duration::from_secs(1),
        multiplier: 2.0,
    };
    let f = ReplicationFollowerEngine::with_backoff(0, backoff);
    assert!(f.should_apply(0)); // nothing applied yet
    f.record_applied(5);
    f.record_applied(3); // late duplicate never moves the high-water mark back
    assert_eq!(f.last_applied_sequence_number(), 5);
    assert!(!f.should_apply(5));
    assert_eq!(f.state(), ReplicationFollowerState::Streaming { last_sequence: 5 });

    let delays: Vec<u64> = (0..4)
        .map(|_| f.record_connection_failure().as_millis() as u64)
        .collect();
    assert_eq!(delays, vec![250, 500, 1000, 1000]);
    assert_eq!(f.status().reconnect_attempts, 4);
    f.record_connection_success();
    assert_eq!(f.record_connection_failure(), Duration::from_millis(250));

    f.start_syncing_snapshot();
    assert_eq!(f.state(), ReplicationFollowerState::SyncingSnapshot);
    f.snapshot_applied(42);
    assert_eq!(f.last_applied_sequence_number(), 42);
    assert_eq!(f.state().to_string(), "streaming(seq: 42)");
}

#[tokio::test]
async fn outbox_flushes_on_enqueue_and_retries_on_its_own() {
    let outbox = ResilientOutbox::<u32>::new(10, Duration::from_millis(20), Duration::from_millis(100));
    let fail_first = Arc::new(AtomicU32::new(2));
    let delivered = Arc::new(parking_lot::Mutex::new(Vec::new()));
    let (ff, dd) = (Arc::clone(&fail_first), Arc::clone(&delivered));
    outbox.set_dispatcher(Some(move |item: u32| {
        let (ff, dd) = (Arc::clone(&ff), Arc::clone(&dd));
        async move {
            if ff.load(Ordering::SeqCst) > 0 {
                ff.fetch_sub(1, Ordering::SeqCst);
                return Err("network down");
            }
            dd.lock().push(item);
            Ok::<bool, &str>(true)
        }
    }));
    outbox.enqueue(1).await;
    outbox.enqueue(2).await;
    tokio::time::sleep(Duration::from_millis(600)).await; // two failures, then the scheduled retries drain it
    assert_eq!(*delivered.lock(), vec![1, 2]);
    assert_eq!(outbox.state(), OutboxState::Idle);
    assert!(outbox.is_empty());
}

#[tokio::test]
async fn outbox_without_dispatcher_pauses_and_counts_evictions() {
    let outbox = ResilientOutbox::<u32>::new(3, Duration::from_millis(10), Duration::from_millis(50));
    for i in 0..5 {
        assert!(outbox.enqueue(i).await);
    }
    assert_eq!(outbox.pending_count(), 3);
    assert_eq!(outbox.dropped_count(), 2);
    assert!(!outbox.flush().await);
    assert_eq!(outbox.state(), OutboxState::Paused);
}

#[tokio::test]
async fn outbox_enqueue_is_not_blocked_by_a_slow_dispatch() {
    let outbox = ResilientOutbox::<u32>::new(10, Duration::from_millis(10), Duration::from_millis(50));
    outbox.set_dispatcher(Some(|_item: u32| async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        Ok::<bool, String>(true)
    }));
    outbox.enqueue(1).await;
    tokio::time::sleep(Duration::from_millis(20)).await; // dispatch of item 1 is in flight
    let started = std::time::Instant::now();
    outbox.enqueue(2).await;
    assert!(started.elapsed() < Duration::from_millis(100));
}

#[tokio::test]
async fn supervisor_connects_probes_and_reconnects() {
    let config = SupervisorConfig {
        reconnect_min_backoff: Duration::from_millis(10),
        reconnect_max_backoff: Duration::from_millis(40),
        heartbeat_interval: Duration::from_millis(20),
        heartbeat_timeout: Duration::from_millis(200),
    };
    let sup = ConnectionSupervisor::<u32>::new(config);
    let connects = Arc::new(AtomicU32::new(0));
    let healthy = Arc::new(AtomicBool::new(true));
    let disconnects = Arc::new(AtomicU32::new(0));
    let c = Arc::clone(&connects);
    sup.set_connect_factory(move || {
        let id = c.fetch_add(1, Ordering::SeqCst) + 1;
        async move { Ok(id) }
    });
    let h = Arc::clone(&healthy);
    sup.set_health_probe(move |_client| {
        let ok = h.load(Ordering::SeqCst);
        async move { Ok(ok) }
    });
    let d = Arc::clone(&disconnects);
    sup.add_on_disconnected(move || {
        d.fetch_add(1, Ordering::SeqCst);
        async {}
    });

    sup.start();
    tokio::time::sleep(Duration::from_millis(60)).await;
    assert_eq!(sup.state(), SupervisorState::Connected);
    assert_eq!(sup.active_client(), Some(1));

    healthy.store(false, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert!(sup.total_reconnects() >= 1);
    assert!(disconnects.load(Ordering::SeqCst) >= 1);

    healthy.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(sup.state(), SupervisorState::Connected);
    assert!(sup.active_client().unwrap_or(0) >= 2);

    sup.stop().await;
    assert_eq!(sup.state(), SupervisorState::Closed);
    assert_eq!(sup.active_client(), None);
}

#[test]
fn irr_takes_cash_flows_from_the_first_argument_and_the_guess_from_the_second() {
    use sarita_core::sheet::functions::FunctionRegistry;
    use sarita_core::sheet::value::SheetValue;
    let reg = FunctionRegistry::new();
    let flows = SheetValue::Range(vec![
        SheetValue::Number(-100.0),
        SheetValue::Number(60.0),
        SheetValue::Number(60.0),
    ]);
    // Exact root of -100 + 60x + 60x², x = 1/(1+r): r = 0.1306623862918075
    for guess in [None, Some(0.5)] {
        let mut args = vec![flows.clone()];
        args.extend(guess.map(SheetValue::Number));
        let Ok(SheetValue::Number(r)) = reg.call("IRR", &args) else {
            panic!("IRR failed")
        };
        assert!((r - 0.130_662_386_291_807_5).abs() < 1e-6, "guess {guess:?} gave {r}");
    }
}
