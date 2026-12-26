// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-performance priority queue (binary heap) with support for custom ordering.

use std::cmp::Ordering;

/// A binary heap priority queue with custom element comparator.
#[derive(Debug, Clone)]
pub struct PriorityQueue<T, F> {
    data: Vec<T>,
    compare: F,
}

impl<T: Ord> PriorityQueue<T, fn(&T, &T) -> Ordering> {
    /// Creates a max-heap with natural ordering.
    #[must_use]
    pub fn new_max() -> Self {
        Self::with_comparator(|a, b| a.cmp(b))
    }

    /// Creates a min-heap with reverse ordering.
    #[must_use]
    pub fn new_min() -> Self {
        Self::with_comparator(|a, b| b.cmp(a))
    }
}

impl<T, F: Fn(&T, &T) -> Ordering> PriorityQueue<T, F> {
    /// Creates a priority queue with a custom comparator.
    pub fn with_comparator(compare: F) -> Self {
        Self {
            data: Vec::new(),
            compare,
        }
    }

    /// Builds a queue from `elements` in O(n) (bottom-up heapify) with a custom comparator. Popping then yields
    /// the elements in the comparator's order, greatest first.
    pub fn from_elements(elements: Vec<T>, compare: F) -> Self {
        let mut queue = Self {
            data: elements,
            compare,
        };
        for idx in (0..queue.data.len() / 2).rev() {
            queue.sift_down(idx);
        }
        queue
    }

    /// Consumes the queue and returns its elements in pop order (highest priority first). Note: this is the
    /// reverse of `std::collections::BinaryHeap::into_sorted_vec`, which returns ascending order.
    #[must_use]
    pub fn into_sorted_vec(mut self) -> Vec<T> {
        let mut out = Vec::with_capacity(self.data.len());
        while let Some(item) = self.pop() {
            out.push(item);
        }
        out
    }

    /// Number of elements in the queue.
    #[must_use]
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// Whether the queue contains zero elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// Pushes an item onto the priority queue.
    pub fn push(&mut self, item: T) {
        self.data.push(item);
        self.sift_up(self.data.len() - 1);
    }

    /// Returns a reference to the top item.
    #[must_use]
    pub fn peek(&self) -> Option<&T> {
        self.data.first()
    }

    /// Pops the highest-priority item.
    pub fn pop(&mut self) -> Option<T> {
        if self.data.is_empty() {
            return None;
        }
        let last = self.data.len() - 1;
        self.data.swap(0, last);
        let res = self.data.pop();
        if !self.data.is_empty() {
            self.sift_down(0);
        }
        res
    }

    fn sift_up(&mut self, mut idx: usize) {
        while idx > 0 {
            let parent = (idx - 1) / 2;
            if (self.compare)(&self.data[idx], &self.data[parent]) == Ordering::Greater {
                self.data.swap(idx, parent);
                idx = parent;
            } else {
                break;
            }
        }
    }

    fn sift_down(&mut self, mut idx: usize) {
        let len = self.data.len();
        while 2 * idx + 1 < len {
            let left = 2 * idx + 1;
            let right = left + 1;
            let mut best = left;

            if right < len && (self.compare)(&self.data[right], &self.data[left]) == Ordering::Greater {
                best = right;
            }

            if (self.compare)(&self.data[best], &self.data[idx]) == Ordering::Greater {
                self.data.swap(idx, best);
                idx = best;
            } else {
                break;
            }
        }
    }
}

impl<T, F> PriorityQueue<T, F> {
    /// Removes every element.
    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Elements in heap order (not sorted), Swift `elements`.
    #[must_use]
    pub fn elements(&self) -> &[T] {
        &self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_priority_queue_min_and_max() {
        let mut min_q = PriorityQueue::new_min();
        min_q.push(10);
        min_q.push(5);
        min_q.push(20);
        assert_eq!(min_q.pop(), Some(5));
        assert_eq!(min_q.pop(), Some(10));
        assert_eq!(min_q.pop(), Some(20));

        let mut max_q = PriorityQueue::new_max();
        max_q.push(10);
        max_q.push(5);
        max_q.push(20);
        assert_eq!(max_q.pop(), Some(20));
        assert_eq!(max_q.pop(), Some(10));
        assert_eq!(max_q.pop(), Some(5));
    }
}
