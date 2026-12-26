// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Prefix sums.
//!
//! - [`PrefixSumIndex`]: sizes of `count` items (rows, columns) that are mostly a
//!   default value with sparse overrides; O(log n) offset of an item and item at an offset (Fenwick tree of deltas).
//!   Indices are **1-based**.
//! - [`PrefixSumArray`]: immutable cumulative sums of a slice for O(1) range sums (the type previously named
//!   `PrefixSumIndex` here; renamed 2026-11-08, no crate used it).

use std::collections::HashMap;

/// Sizes of `count` items: a default size plus sparse per-item overrides, with fast offset/hit-test queries.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrefixSumIndex {
    count: usize,
    default_value: f64,
    overrides: HashMap<usize, f64>,
    /// Fenwick tree of `override - default` (index 1..=count); empty while there are no overrides.
    delta_tree: Vec<f64>,
    total_delta: f64,
}

impl PrefixSumIndex {
    /// Creates an index of `count` items of `default_value`, with optional 1-based overrides.
    #[must_use]
    pub fn new(count: usize, default_value: f64, overrides: HashMap<usize, f64>) -> Self {
        let mut s = Self {
            count,
            default_value,
            overrides,
            delta_tree: Vec::new(),
            total_delta: 0.0,
        };
        s.rebuild();
        s
    }

    /// Number of items.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Default item size.
    #[must_use]
    pub fn default_value(&self) -> f64 {
        self.default_value
    }

    /// Per-item overrides (1-based keys; keys beyond `count` are kept but ignored).
    #[must_use]
    pub fn overrides(&self) -> &HashMap<usize, f64> {
        &self.overrides
    }

    /// Size of item `index` (1-based); the default for an index outside `1..=count`.
    #[must_use]
    pub fn size(&self, index: usize) -> f64 {
        if (1..=self.count).contains(&index) {
            self.overrides.get(&index).copied().unwrap_or(self.default_value)
        } else {
            self.default_value
        }
    }

    /// Start offset of item `index` (1-based): the sum of the sizes before it. 0 for index ≤ 1; indices past the end
    /// give the total extent.
    #[must_use]
    pub fn offset(&self, index: usize) -> f64 {
        if index <= 1 || self.count == 0 {
            return 0.0;
        }
        let n = (index - 1).min(self.count);
        n as f64 * self.default_value + self.query_delta(n)
    }

    /// Sum of all item sizes.
    #[must_use]
    pub fn total_extent(&self) -> f64 {
        self.count as f64 * self.default_value + self.total_delta
    }

    /// Item (1-based) containing `target_offset`. Outside `[0, total_extent)` it returns `None`, or the first/last item
    /// when `clamped`.
    #[must_use]
    pub fn index_at(&self, target_offset: f64, clamped: bool) -> Option<usize> {
        if self.count == 0 {
            return None;
        }
        if target_offset < 0.0 {
            return clamped.then_some(1);
        }
        if target_offset >= self.total_extent() {
            return clamped.then_some(self.count);
        }
        if self.delta_tree.is_empty() {
            if self.default_value <= 0.0 {
                return Some(1);
            }
            let calculated = (target_offset / self.default_value) as usize + 1;
            return Some(calculated.clamp(1, self.count));
        }
        // Binary lifting over the Fenwick tree.
        let (mut idx, mut acc) = (0usize, 0.0);
        let mut bit = 1usize << (usize::BITS - 1 - self.count.leading_zeros());
        while bit > 0 {
            let next = idx + bit;
            if next <= self.count {
                let block = bit as f64 * self.default_value + self.delta_tree[next];
                if acc + block <= target_offset {
                    idx = next;
                    acc += block;
                }
            }
            bit >>= 1;
        }
        Some((idx + 1).min(self.count))
    }

    /// Sets the size of item `index` (1-based); an index past `count` grows `count` to it. Index 0 is ignored.
    pub fn set_override(&mut self, value: f64, index: usize) {
        if index == 0 {
            return;
        }
        let old = self.overrides.insert(index, value).unwrap_or(self.default_value);
        if index > self.count || self.delta_tree.len() <= self.count {
            self.count = self.count.max(index);
            self.rebuild();
            return;
        }
        let diff = value - old;
        self.total_delta += diff;
        self.add_delta(diff, index);
    }

    /// Restores item `index` to the default size.
    pub fn remove_override(&mut self, index: usize) {
        let Some(old) = self.overrides.remove(&index) else {
            return;
        };
        if self.overrides.is_empty() {
            self.delta_tree.clear();
            self.total_delta = 0.0;
        } else if (1..=self.count).contains(&index) && self.delta_tree.len() > self.count {
            let diff = self.default_value - old;
            self.total_delta += diff;
            self.add_delta(diff, index);
        } else {
            self.rebuild();
        }
    }

    /// Restores every item to the default size.
    pub fn remove_all_overrides(&mut self) {
        self.overrides.clear();
        self.delta_tree.clear();
        self.total_delta = 0.0;
    }

    /// Changes the number of items (overrides beyond it are kept but ignored).
    pub fn resize(&mut self, new_count: usize) {
        self.count = new_count;
        self.rebuild();
    }

    /// Changes the default size.
    pub fn set_default_value(&mut self, value: f64) {
        self.default_value = value;
        self.rebuild();
    }

    fn query_delta(&self, index: usize) -> f64 {
        if self.delta_tree.is_empty() {
            return 0.0;
        }
        let mut i = index.min(self.count);
        let mut sum = 0.0;
        while i > 0 {
            sum += self.delta_tree[i];
            i &= i - 1;
        }
        sum
    }

    fn add_delta(&mut self, delta: f64, index: usize) {
        let mut i = index;
        while i <= self.count {
            self.delta_tree[i] += delta;
            i += i & i.wrapping_neg();
        }
    }

    fn rebuild(&mut self) {
        self.delta_tree.clear();
        self.total_delta = 0.0;
        if self.overrides.is_empty() || self.count == 0 {
            return;
        }
        self.delta_tree = vec![0.0; self.count + 1];
        let deltas: Vec<(usize, f64)> = self
            .overrides
            .iter()
            .filter(|(i, _)| (1..=self.count).contains(*i))
            .map(|(&i, &v)| (i, v - self.default_value))
            .collect();
        for (i, d) in deltas {
            self.total_delta += d;
            self.add_delta(d, i);
        }
    }
}

/// Immutable cumulative sums of a slice for O(1) range sums.
#[derive(Debug, Clone, PartialEq)]
pub struct PrefixSumArray {
    prefix_sums: Vec<f64>,
}

impl PrefixSumArray {
    /// Builds the cumulative sums of `values`.
    #[must_use]
    pub fn new(values: &[f64]) -> Self {
        let mut prefix_sums = Vec::with_capacity(values.len() + 1);
        prefix_sums.push(0.0);
        let mut running = 0.0;
        for &v in values {
            running += v;
            prefix_sums.push(running);
        }
        Self { prefix_sums }
    }

    /// Sum of `values[start..end]`, or `None` if the range is invalid.
    #[must_use]
    pub fn range_sum(&self, start: usize, end: usize) -> Option<f64> {
        (start <= end && end < self.prefix_sums.len()).then(|| self.prefix_sums[end] - self.prefix_sums[start])
    }

    /// Sum of all values.
    #[must_use]
    pub fn total_sum(&self) -> f64 {
        self.prefix_sums.last().copied().unwrap_or(0.0)
    }

    /// Number of values.
    #[must_use]
    pub fn len(&self) -> usize {
        self.prefix_sums.len().saturating_sub(1)
    }

    /// Whether there are no values.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
