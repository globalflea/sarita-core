// Copyright (c) 2026 the Sarita project authors

//! Tag-indexed monotonic double-ended queue for amortized $O(1)$ sliding-window min/max.

use std::collections::VecDeque;

/// Ordering policy determining whether a [`MonotonicDeque`] tracks running minimums or maximums.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonotonicOrder {
    /// Values are maintained in monotonically increasing order: front yields running minimum.
    Increasing,
    /// Values are maintained in monotonically decreasing order: front yields running maximum.
    Decreasing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry<T, Tag> {
    element: T,
    tag: Tag,
}

/// A generic, tag-indexed monotonic double-ended queue providing amortized $O(1)$ running extremum queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonotonicDeque<T, Tag = usize> {
    order: MonotonicOrder,
    deque: VecDeque<Entry<T, Tag>>,
    buffer: VecDeque<Entry<T, Tag>>,
}

impl<T: PartialOrd + Clone, Tag: PartialEq + Clone> MonotonicDeque<T, Tag> {
    /// Creates a monotonic deque with the specified ordering policy.
    #[must_use]
    pub const fn new(order: MonotonicOrder) -> Self {
        Self {
            order,
            deque: VecDeque::new(),
            buffer: VecDeque::new(),
        }
    }

    /// Number of active elements currently tracked in the buffer.
    #[must_use]
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Number of surviving candidate elements in the monotonic deque.
    #[must_use]
    pub fn deque_len(&self) -> usize {
        self.deque.len()
    }

    /// Whether the deque currently contains zero elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Returns a reference to the current running extremum element in $O(1)$ time.
    #[must_use]
    pub fn extremum(&self) -> Option<&T> {
        self.deque.front().map(|e| &e.element)
    }

    /// Pushes a new element with an associated sequence or timestamp tag.
    pub fn push(&mut self, element: T, tag: Tag) {
        match self.order {
            MonotonicOrder::Increasing => {
                while let Some(last) = self.deque.back() {
                    if last.element >= element {
                        self.deque.pop_back();
                    } else {
                        break;
                    }
                }
            }
            MonotonicOrder::Decreasing => {
                while let Some(last) = self.deque.back() {
                    if last.element <= element {
                        self.deque.pop_back();
                    } else {
                        break;
                    }
                }
            }
        }
        let entry = Entry { element, tag };
        self.buffer.push_back(entry.clone());
        self.deque.push_back(entry);
    }

    /// Removes an element identified by `tag`.
    ///
    /// In normal FIFO operation, removals occur at head in $O(1)$ time. If an entry is removed
    /// out-of-order, the monotonic chain is safely reconstructed from the buffer in $O(N)$ time.
    pub fn remove(&mut self, tag: &Tag) -> bool {
        let buf_pos = self.buffer.iter().position(|e| &e.tag == tag);
        let Some(idx) = buf_pos else {
            return false;
        };

        let is_head_removal = idx == 0;
        self.buffer.remove(idx);

        if let Some(front) = self.deque.front() {
            if &front.tag == tag {
                self.deque.pop_front();
            } else if let Some(d_idx) = self.deque.iter().position(|e| &e.tag == tag) {
                self.deque.remove(d_idx);
            }
        }

        if !is_head_removal {
            self.rebuild_deque();
        }

        true
    }

    /// Purges all entries from the deque and buffer.
    pub fn clear(&mut self) {
        self.deque.clear();
        self.buffer.clear();
    }

    fn rebuild_deque(&mut self) {
        self.deque.clear();
        for entry in &self.buffer {
            match self.order {
                MonotonicOrder::Increasing => {
                    while let Some(last) = self.deque.back() {
                        if last.element >= entry.element {
                            self.deque.pop_back();
                        } else {
                            break;
                        }
                    }
                }
                MonotonicOrder::Decreasing => {
                    while let Some(last) = self.deque.back() {
                        if last.element <= entry.element {
                            self.deque.pop_back();
                        } else {
                            break;
                        }
                    }
                }
            }
            self.deque.push_back(entry.clone());
        }
    }
}

impl<T, Tag> MonotonicDeque<T, Tag> {
    /// The current extremum and its tag (Swift `peek()`).
    #[must_use]
    pub fn peek(&self) -> Option<(&T, &Tag)> {
        self.deque.front().map(|e| (&e.element, &e.tag))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn running_minimum_increasing() {
        let mut deque = MonotonicDeque::new(MonotonicOrder::Increasing);
        deque.push(10.0, 1);
        assert_eq!(deque.extremum(), Some(&10.0));

        deque.push(5.0, 2);
        assert_eq!(deque.extremum(), Some(&5.0));

        deque.push(8.0, 3);
        assert_eq!(deque.extremum(), Some(&5.0));

        assert!(deque.remove(&1));
        assert_eq!(deque.extremum(), Some(&5.0));

        assert!(deque.remove(&2));
        assert_eq!(deque.extremum(), Some(&8.0));

        assert!(deque.remove(&3));
        assert_eq!(deque.extremum(), None);
        assert!(deque.is_empty());
    }
}
