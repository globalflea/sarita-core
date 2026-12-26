// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! `PriorityQueue::from_elements` (O(n) heapify) and `into_sorted_vec`.

use sarita_core::algorithms::{Distribution, Xoshiro256StarStar};
use sarita_core::collections::PriorityQueue;
use std::cmp::Ordering;

fn sample(len: usize, seed: u64) -> Vec<i64> {
    let mut rng = Xoshiro256StarStar::new(seed);
    (0..len).map(|_| Distribution::uniform_int(-50, 50, &mut rng)).collect()
}

#[test]
fn from_elements_pops_in_comparator_order() {
    for len in [0, 1, 2, 3, 7, 8, 100, 1000] {
        let data = sample(len, len as u64);
        let mut ascending = data.clone();
        ascending.sort_unstable();
        let min_first = PriorityQueue::from_elements(data.clone(), |a: &i64, b: &i64| b.cmp(a));
        assert_eq!(min_first.len(), len);
        assert_eq!(min_first.into_sorted_vec(), ascending);
        let max_first = PriorityQueue::from_elements(data, |a: &i64, b: &i64| a.cmp(b));
        let descending: Vec<i64> = ascending.iter().rev().copied().collect();
        assert_eq!(max_first.into_sorted_vec(), descending);
    }
}

#[test]
fn from_elements_equals_pushing_one_by_one() {
    let data = sample(500, 99);
    let mut pushed = PriorityQueue::new_min();
    for &x in &data {
        pushed.push(x);
    }
    let mut built = PriorityQueue::from_elements(data, |a: &i64, b: &i64| b.cmp(a));
    assert_eq!(built.peek(), pushed.peek());
    built.push(-1000);
    pushed.push(-1000);
    while let Some(x) = pushed.pop() {
        assert_eq!(built.pop(), Some(x));
    }
    assert!(built.is_empty());
}

#[test]
fn from_elements_with_a_key_comparator() {
    // Ordered by priority only: equal keys may come out in any order, but keys never increase.
    let tasks: Vec<(u32, &str)> = vec![(2, "b"), (9, "z"), (2, "c"), (5, "m"), (9, "y"), (0, "a")];
    let cmp = |a: &(u32, &str), b: &(u32, &str)| -> Ordering { a.0.cmp(&b.0) };
    let out = PriorityQueue::from_elements(tasks.clone(), cmp).into_sorted_vec();
    assert_eq!(out.len(), tasks.len());
    assert!(out.windows(2).all(|w| w[0].0 >= w[1].0));
    let mut names: Vec<&str> = out.iter().map(|t| t.1).collect();
    names.sort_unstable();
    assert_eq!(names, ["a", "b", "c", "m", "y", "z"]);
}
