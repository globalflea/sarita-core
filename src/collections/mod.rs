// Copyright (c) 2026 the Sarita project authors

//! Reusable high-performance data structures and collections.

pub mod btree;
pub mod chunked_matrix_2d;
pub mod circular_event_buffer;
pub mod concurrent_map;
pub mod dependency_trie;
pub mod flyweight_pool;
pub mod interval_2d;
pub mod interval_tree_2d;
pub mod monotonic_deque;
pub mod path_trie;
pub mod prefix_sum;
pub mod priority_queue;
pub mod ring_buffer;

pub use btree::BTree;
pub use chunked_matrix_2d::{ChunkKey2D, ChunkedMatrix2D};
pub use circular_event_buffer::{CircularEventBuffer, TimestampedItem};
pub use concurrent_map::{ConcurrentMap, ConcurrentSet};
pub use dependency_trie::{DependencyTrie, DependencyTrieNode};
pub use flyweight_pool::{FlyweightPool, PoolCapacityExceededError};
pub use interval_2d::Interval2D;
pub use interval_tree_2d::IntervalTree2D;
pub use monotonic_deque::{MonotonicDeque, MonotonicOrder};
pub use path_trie::PathTrie;
pub use prefix_sum::{PrefixSumArray, PrefixSumIndex};
pub use priority_queue::PriorityQueue;
pub use ring_buffer::RingBuffer;
