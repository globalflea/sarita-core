// Copyright (c) 2026 the Sarita project authors

//! 2D interval bounding hierarchy enabling $O(\log N)$ spatial point containment
//! and rectangle intersection queries without expanding full coordinate rasters.

use super::interval_2d::Interval2D;
use std::collections::HashSet;
use std::hash::Hash;

#[derive(Debug, Clone)]
struct Entry<V> {
    interval: Interval2D,
    value: V,
}

#[derive(Debug, Clone)]
struct Node<V> {
    bounds: Interval2D,
    entries: Vec<Entry<V>>,
    children: Vec<Node<V>>,
}

impl<V: Clone> Node<V> {
    fn leaf(bounds: Interval2D, entries: Vec<Entry<V>>) -> Self {
        Self {
            bounds,
            entries,
            children: Vec::new(),
        }
    }

    fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }

    fn update_bounds(&mut self) {
        if self.is_leaf() {
            if let Some(first) = self.entries.first() {
                let mut b = first.interval;
                for e in &self.entries[1..] {
                    b = b.union(&e.interval);
                }
                self.bounds = b;
            }
        } else if let Some(first) = self.children.first() {
            let mut b = first.bounds;
            for c in &self.children[1..] {
                b = b.union(&c.bounds);
            }
            self.bounds = b;
        }
    }
}

/// 2D interval tree for efficient point and rectangle queries.
#[derive(Debug, Clone)]
pub struct IntervalTree2D<V> {
    root: Option<Node<V>>,
    count: usize,
    max_leaf_capacity: usize,
}

impl<V: Clone + Eq + Hash> Default for IntervalTree2D<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Clone + Eq + Hash> IntervalTree2D<V> {
    /// Creates an empty `IntervalTree2D`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            root: None,
            count: 0,
            max_leaf_capacity: 16,
        }
    }

    /// Number of elements stored in the tree.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns `true` if tree is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Inserts a value mapped to the given 2D interval.
    pub fn insert(&mut self, value: V, interval: Interval2D) {
        let entry = Entry { interval, value };
        self.count += 1;

        if let Some(ref mut root) = self.root {
            Self::insert_entry(root, entry, self.max_leaf_capacity);
            root.update_bounds();
            if root.entries.len() > self.max_leaf_capacity {
                Self::split_root(root);
            }
        } else {
            self.root = Some(Node::leaf(interval, vec![entry]));
        }
    }

    fn split_root(root: &mut Node<V>) {
        if !root.is_leaf() {
            return;
        }
        let (left_e, right_e) = Self::split_entries(&root.entries);
        let mut left = Node::leaf(left_e[0].interval, left_e);
        left.update_bounds();
        let mut right = Node::leaf(right_e[0].interval, right_e);
        right.update_bounds();

        let union_bounds = left.bounds.union(&right.bounds);
        root.bounds = union_bounds;
        root.entries.clear();
        root.children = vec![left, right];
    }

    fn insert_entry(node: &mut Node<V>, entry: Entry<V>, max_cap: usize) {
        node.bounds = node.bounds.union(&entry.interval);
        if node.is_leaf() {
            node.entries.push(entry);
            return;
        }

        let mut best_idx = 0;
        let mut min_exp = f64::INFINITY;
        for (i, child) in node.children.iter().enumerate() {
            let exp = child.bounds.union(&entry.interval);
            let diff = exp.area() - child.bounds.area();
            if diff < min_exp {
                min_exp = diff;
                best_idx = i;
            }
        }

        Self::insert_entry(&mut node.children[best_idx], entry, max_cap);
        node.update_bounds();

        if node.children[best_idx].is_leaf() && node.children[best_idx].entries.len() > max_cap {
            let target = node.children.remove(best_idx);
            let (left_e, right_e) = Self::split_entries(&target.entries);
            let mut left = Node::leaf(left_e[0].interval, left_e);
            left.update_bounds();
            let mut right = Node::leaf(right_e[0].interval, right_e);
            right.update_bounds();
            node.children.push(left);
            node.children.push(right);
            node.update_bounds();
        }
    }

    fn split_entries(entries: &[Entry<V>]) -> (Vec<Entry<V>>, Vec<Entry<V>>) {
        if entries.len() <= 1 {
            return (entries.to_vec(), Vec::new());
        }
        let mut sorted = entries.to_vec();
        let min_x = sorted.iter().map(|e| e.interval.min_x).min().unwrap_or(0);
        let max_x = sorted.iter().map(|e| e.interval.max_x).max().unwrap_or(0);
        let min_y = sorted.iter().map(|e| e.interval.min_y).min().unwrap_or(0);
        let max_y = sorted.iter().map(|e| e.interval.max_y).max().unwrap_or(0);

        if (max_x - min_x) >= (max_y - min_y) {
            sorted.sort_by(|a, b| {
                let ca = a.interval.min_x + a.interval.max_x;
                let cb = b.interval.min_x + b.interval.max_x;
                ca.cmp(&cb)
            });
        } else {
            sorted.sort_by(|a, b| {
                let ca = a.interval.min_y + a.interval.max_y;
                let cb = b.interval.min_y + b.interval.max_y;
                ca.cmp(&cb)
            });
        }

        let mid = sorted.len() / 2;
        let left = sorted[..mid].to_vec();
        let right = sorted[mid..].to_vec();
        (left, right)
    }

    /// Finds all values whose intervals enclose the given discrete coordinate.
    #[must_use]
    pub fn search_point(&self, x: i64, y: i64) -> HashSet<V> {
        let mut results = HashSet::new();
        if let Some(ref root) = self.root {
            Self::query_point(root, x, y, &mut results);
        }
        results
    }

    fn query_point(node: &Node<V>, x: i64, y: i64, out: &mut HashSet<V>) {
        if !node.bounds.contains_point(x, y) {
            return;
        }
        if node.is_leaf() {
            for entry in &node.entries {
                if entry.interval.contains_point(x, y) {
                    out.insert(entry.value.clone());
                }
            }
        } else {
            for child in &node.children {
                Self::query_point(child, x, y, out);
            }
        }
    }

    /// Finds all values whose intervals intersect the given query bounding box.
    #[must_use]
    pub fn search_intersecting(&self, query: &Interval2D) -> HashSet<V> {
        let mut results = HashSet::new();
        if let Some(ref root) = self.root {
            Self::query_range(root, query, &mut results);
        }
        results
    }

    fn query_range(node: &Node<V>, query: &Interval2D, out: &mut HashSet<V>) {
        if !node.bounds.intersects(query) {
            return;
        }
        if node.is_leaf() {
            for entry in &node.entries {
                if entry.interval.intersects(query) {
                    out.insert(entry.value.clone());
                }
            }
        } else {
            for child in &node.children {
                Self::query_range(child, query, out);
            }
        }
    }

    /// Removes all occurrences of the specified value across the entire tree.
    pub fn remove(&mut self, value: &V) {
        if let Some(ref mut root) = self.root {
            let mut removed = 0;
            Self::remove_value(root, value, &mut removed);
            self.count = self.count.saturating_sub(removed);
            if self.count == 0 {
                self.root = None;
            }
        }
    }

    fn remove_value(node: &mut Node<V>, value: &V, removed: &mut usize) {
        if node.is_leaf() {
            let initial = node.entries.len();
            node.entries.retain(|e| &e.value != value);
            *removed += initial - node.entries.len();
            if !node.entries.is_empty() {
                node.update_bounds();
            }
        } else {
            for child in &mut node.children {
                Self::remove_value(child, value, removed);
            }
            node.children.retain(|c| !c.is_leaf() || !c.entries.is_empty());
            if !node.children.is_empty() {
                node.update_bounds();
            }
        }
    }

    /// Clears all entries from the tree.
    pub fn clear(&mut self) {
        self.root = None;
        self.count = 0;
    }
}
