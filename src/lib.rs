// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! # Sarita Core
//!
//! Foundational computer science, storage, replication, and data structures engine
//! for the Sarita ecosystem in modern Rust 2024.
//!
//! ## Subsystems
//!
//! - [`storage`]: Generic framed Write-Ahead Log: async (`WALWriter`, `WALReader`, `WALInspector`) and synchronous (`SyncWALWriter`, `SyncSegmentedWALReader`, ...) drivers over one format.
//! - [`replication`]: Cluster sequence fan-out (`ReplicationBroadcaster`, `ReplicationFollowerEngine`).
//! - [`collections`]: Data structures (`BTree`, `RingBuffer`, `MonotonicDeque`, `PriorityQueue`, `PathTrie`, `IntervalTree2D`, `ChunkedMatrix2D`, `FlyweightPool`, `ConcurrentMap`).
//! - [`geometry`]: 2D vector geometry (`Point2D`, `Vector2D`, `Rect2D`, `Size2D`, `Line2D`, `Circle2D`, `Ellipse2D`, `Polyline2D`, `AffineTransform2D`, `Bezier2D`, `GridSliceGeometry`).
//! - [`layout`]: Graph & tree auto-layout (`DAGLayeringSolver`, `ForceDirectedSimulator`, `TidyTreeSolver`).
//! - [`hashing`]: High-performance checksums (`Crc64`, `Crc32`, `Adler32`).
//! - [`algorithms`]: Algorithmic foundations (`Glob`, `Xoshiro256StarStar`, `Distribution`, `VectorMath`, `DagWavefrontScheduler`).
//! - [`resilience`]: Event deduplication (`SlidingDeduplicator`), connection supervision (`ConnectionSupervisor`, `ExponentialBackoff`), and a self-retrying outbox (`ResilientOutbox`).
//! - [`animation`]: Robert Penner easing equations (`Easing`, `Tween`, `Interpolatable`).
//! - [`sheet`]: Non-UI spreadsheet computation engine (`SheetCoordinate`, `SheetRange`, `SheetEngine`, `FormulaParser`, `BytecodeVM`, `SortFilterEngine`, `FormatterEngine`).
//! - `ffi` (feature `ffi`): C-interface helpers shared by all Sarita domains and core's generator handle; exported
//!   only through the umbrella crate `sarita-ffi`.
//! - [`mindmap`]: Organic 2D mind map tree data structures, bilateral auto-layout, and persistence (`MindMapTree`, `MindMapLayoutEngine`, `SaritaMapDocument`).

#![deny(unsafe_code)]
#![warn(missing_docs)]

pub mod algorithms;
pub mod animation;
pub mod collections;
#[cfg(feature = "ffi")]
pub mod ffi;
pub mod geometry;
pub mod hashing;
pub mod layout;
pub mod mindmap;
pub mod replication;
pub mod resilience;
pub mod sheet;
pub mod storage;
