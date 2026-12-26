// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Collection API ported from Swift (2026-11-08). Expected values are computed by hand.

use sarita_core::collections::{
    ChunkedMatrix2D, CircularEventBuffer, ConcurrentMap, DependencyTrie, MonotonicDeque, MonotonicOrder,
    PrefixSumArray, PrefixSumIndex, PriorityQueue, RingBuffer, TimestampedItem,
};
use std::collections::{HashMap, HashSet};

#[test]
fn prefix_sum_index_offsets_and_hit_testing() {
    // 5 rows of 10 with row 2 = 30 and row 4 = 5: sizes 10, 30, 10, 5, 10 -> offsets 0, 10, 40, 50, 55; total 65.
    let mut idx = PrefixSumIndex::new(5, 10.0, HashMap::from([(2, 30.0), (4, 5.0)]));
    assert_eq!(
        (1..=6).map(|i| idx.offset(i)).collect::<Vec<_>>(),
        vec![0.0, 10.0, 40.0, 50.0, 55.0, 65.0]
    );
    assert_eq!(idx.total_extent(), 65.0);
    assert_eq!(idx.size(2), 30.0);
    assert_eq!(idx.size(9), 10.0);
    let hits: Vec<_> = [0.0, 9.9, 10.0, 39.9, 40.0, 54.9, 64.9]
        .iter()
        .map(|&o| idx.index_at(o, false))
        .collect();
    assert_eq!(
        hits,
        vec![Some(1), Some(1), Some(2), Some(2), Some(3), Some(4), Some(5)]
    );
    assert_eq!(
        (
            idx.index_at(65.0, false),
            idx.index_at(65.0, true),
            idx.index_at(-1.0, true)
        ),
        (None, Some(5), Some(1))
    );

    idx.set_override(20.0, 3); // incremental path: sizes 10, 30, 20, 5, 10
    assert_eq!((idx.offset(4), idx.total_extent()), (60.0, 75.0));
    idx.remove_override(2); // sizes 10, 10, 20, 5, 10
    assert_eq!((idx.offset(4), idx.index_at(25.0, false)), (40.0, Some(3)));
    idx.set_override(1.0, 8); // grows to 8 items: 10, 10, 20, 5, 10, 10, 10, 1
    assert_eq!((idx.count(), idx.total_extent()), (8, 76.0));
    idx.remove_all_overrides();
    assert_eq!((idx.total_extent(), idx.index_at(79.0, false)), (80.0, Some(8)));
    idx.set_default_value(2.0);
    assert_eq!(idx.offset(8), 14.0);
}

#[test]
fn prefix_sum_array_is_checked() {
    let a = PrefixSumArray::new(&[1.0, 2.0, 3.0]);
    assert_eq!(
        (a.range_sum(0, 2), a.range_sum(2, 1), a.range_sum(0, 4)),
        (Some(3.0), None, None)
    );
}

#[test]
fn dependency_trie_tokenizer_matches_swift() {
    let t = DependencyTrie::tokenize_path;
    assert_eq!(t("order.items[0].price"), vec!["order", "items", "[0]", "price"]);
    assert_eq!(t("a[b[c]].d"), vec!["a", "[b[c]]", "d"]);
    assert_eq!(t("sum(items[1].qty).total"), vec!["sum(items[1].qty)", "total"]);
    assert!(t("").is_empty());

    let mut trie = DependencyTrie::new();
    trie.insert("order.total", "R1");
    trie.insert("order.total", "R2");
    trie.insert("order.items", "R3");
    assert_eq!(
        trie.remove_path("order.total"),
        Some(HashSet::from(["R1".to_string(), "R2".to_string()]))
    );
    assert_eq!(trie.len(), 1);
    assert_eq!(trie.remove_path("order.total"), None);
    assert_eq!(trie.find_invalidated_rules("order"), HashSet::from(["R3".to_string()]));
}

#[derive(Clone, Debug, PartialEq)]
struct Ev(i64);
impl TimestampedItem for Ev {
    fn timestamp_millis(&self) -> i64 {
        self.0
    }
}

#[test]
fn ring_and_event_buffers() {
    let mut ring = RingBuffer::new(3);
    for i in 1..=5 {
        ring.push(i);
    }
    assert_eq!((ring.get(0), ring.get(2), ring.get(3)), (Some(&3), Some(&5), None));

    let mut events = CircularEventBuffer::new(4);
    for t in [10, 20, 30, 40, 50, 60] {
        events.push(Ev(t));
    }
    assert!(events.is_full());
    assert_eq!(events.events_since(35, |_| true), vec![Ev(40), Ev(50), Ev(60)]);
    assert_eq!(events.events_since(0, |e| e.0 % 20 == 0), vec![Ev(40), Ev(60)]);
    assert_eq!(events.all_events().len(), 4);
}

#[test]
fn small_additions() {
    let mut q = PriorityQueue::new_max();
    q.push(3);
    q.push(9);
    assert_eq!(q.elements().len(), 2);
    q.clear();
    assert!(q.is_empty());

    let mut d: MonotonicDeque<i32, u32> = MonotonicDeque::new(MonotonicOrder::Decreasing);
    d.push(5, 1);
    d.push(7, 2);
    d.push(6, 3);
    assert_eq!(d.peek(), Some((&7, &2)));

    let mut m = ChunkedMatrix2D::new(4);
    m.set(1, 1, 'a');
    m.set(9, 2, 'b');
    m.set(2, 10, 'c');
    assert_eq!(m.populated_coordinates(), vec![(1, 1), (2, 10), (9, 2)]);
    assert_eq!(m.elements_in(1..=9, 1..=5), vec![(1, 1, &'a'), (9, 2, &'b')]);

    let map = ConcurrentMap::new();
    map.insert("k", 1);
    assert_eq!(map.snapshot(), HashMap::from([("k", 1)]));
}
