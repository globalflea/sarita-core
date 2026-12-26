// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Circular FIFO ring buffer with fixed capacity and $O(1)$ operations.

/// A fixed-capacity, circular FIFO buffer providing $O(1)$ push and pop operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingBuffer<T> {
    data: Vec<Option<T>>,
    capacity: usize,
    head: usize,
    tail: usize,
    count: usize,
}

impl<T> RingBuffer<T> {
    /// Creates a ring buffer with the specified maximum capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "RingBuffer capacity must be strictly positive");
        let mut data = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            data.push(None);
        }
        Self {
            data,
            capacity,
            head: 0,
            tail: 0,
            count: 0,
        }
    }

    /// Number of elements currently in the buffer.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Whether the buffer contains zero elements.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Whether the buffer is at maximum capacity.
    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.count == self.capacity
    }

    /// Maximum capacity of this buffer.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        self.capacity
    }

    /// Appends an item to the buffer. If capacity is exceeded, evicts and returns the oldest item.
    pub fn push(&mut self, item: T) -> Option<T> {
        let mut evicted = None;
        if self.is_full() {
            evicted = self.pop_front();
        }

        self.data[self.tail] = Some(item);
        self.tail = (self.tail + 1) % self.capacity;
        self.count += 1;
        evicted
    }

    /// Removes and returns the oldest item from the front in $O(1)$ time.
    pub fn pop_front(&mut self) -> Option<T> {
        if self.is_empty() {
            return None;
        }

        let item = self.data[self.head].take();
        self.head = (self.head + 1) % self.capacity;
        self.count -= 1;
        item
    }

    /// Returns a reference to the oldest item.
    #[must_use]
    pub fn front(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            self.data[self.head].as_ref()
        }
    }

    /// Returns a reference to the newest item.
    #[must_use]
    pub fn back(&self) -> Option<&T> {
        if self.is_empty() {
            None
        } else {
            let idx = if self.tail == 0 {
                self.capacity - 1
            } else {
                self.tail - 1
            };
            self.data[idx].as_ref()
        }
    }

    /// Clears all elements from the buffer.
    pub fn clear(&mut self) {
        for slot in &mut self.data {
            *slot = None;
        }
        self.head = 0;
        self.tail = 0;
        self.count = 0;
    }

    /// Returns an iterator over elements from oldest to newest.
    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            buffer: self,
            offset: 0,
        }
    }

    /// Collects the buffer elements from oldest to newest into a `Vec<T>`.
    #[must_use]
    pub fn to_vec(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.iter().cloned().collect()
    }
}

impl<'a, T> IntoIterator for &'a RingBuffer<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Iterator over elements in a `RingBuffer`.
pub struct Iter<'a, T> {
    buffer: &'a RingBuffer<T>,
    offset: usize,
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        if self.offset >= self.buffer.count {
            None
        } else {
            let idx = (self.buffer.head + self.offset) % self.buffer.capacity;
            self.offset += 1;
            self.buffer.data[idx].as_ref()
        }
    }
}

impl<T> RingBuffer<T> {
    /// Element at logical position `index` (0 = oldest), Swift `subscript`.
    #[must_use]
    pub fn get(&self, index: usize) -> Option<&T> {
        if index >= self.count {
            return None;
        }
        self.data[(self.head + index) % self.capacity].as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_buffer_fifo() {
        let mut rb = RingBuffer::new(3);
        assert_eq!(rb.push(1), None);
        assert_eq!(rb.push(2), None);
        assert_eq!(rb.push(3), None);
        assert_eq!(rb.push(4), Some(1)); // Evicted 1

        let items: Vec<_> = rb.iter().copied().collect();
        assert_eq!(items, vec![2, 3, 4]);
    }
}
