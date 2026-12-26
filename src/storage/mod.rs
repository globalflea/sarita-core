// Copyright (c) 2026 the Sarita project authors

//! Storage engine, Write-Ahead Log (WAL), segmented logs, and durable persistence sinks.
//!
//! The WAL has two drivers over one byte format (`codec`): the async (Tokio) `WALWriter` / `WALReader` /
//! `SegmentedWALWriter` / `SegmentedWALReader` behind the `async` feature, and the synchronous `std::fs`
//! [`SyncWALWriter`] / [`SyncWALReader`] / [`SyncSegmentedWALWriter`] / [`SyncSegmentedWALReader`], always available.
//! A log written by either is read by both.

#[cfg(feature = "async")]
pub mod batch_coordinator;
mod codec;
pub mod distributed_record;
pub mod error;
pub mod format;
pub mod frame;
#[cfg(feature = "async")]
pub mod inspector;
#[cfg(feature = "async")]
pub mod persistence_sink;
#[cfg(feature = "async")]
pub mod playback_controller;
pub mod postgres_schema;
#[cfg(feature = "async")]
pub mod reader;
pub mod record;
pub mod retention;
#[cfg(feature = "async")]
pub mod segmented_reader;
#[cfg(feature = "async")]
pub mod segmented_writer;
pub mod sync_policy;
pub mod sync_reader;
pub mod sync_segmented_reader;
pub mod sync_segmented_writer;
pub mod sync_writer;
pub mod wal_index;
#[cfg(feature = "async")]
pub mod writer;

#[cfg(feature = "async")]
pub use batch_coordinator::{BatchCoordinatorConfig, WALBatchCoordinator};
pub use distributed_record::DistributedWALRecord;
pub use error::WALError;
pub use format::WALFormat;
pub use frame::{DEFAULT_WAL_BINARY_MAGIC, WAL_HEADER_SIZE, WALFrame};
#[cfg(feature = "async")]
pub use inspector::{WALInspector, WALRecordInspection, WALSummary, iso8601};
#[cfg(feature = "async")]
pub use persistence_sink::{InMemoryWALSink, WALPersistenceSink};
#[cfg(feature = "async")]
pub use playback_controller::{PlaybackState, WALPlaybackController};
pub use postgres_schema::{DEFAULT_POSTGRES_WAL_TABLE, PostgresSchemaContract};
#[cfg(feature = "async")]
pub use reader::WALReader;
pub use record::{SequencedRecord, WALRecord};
pub use retention::{WALRetentionPolicy, WALSegmentMetadata};
#[cfg(feature = "async")]
pub use segmented_reader::SegmentedWALReader;
#[cfg(feature = "async")]
pub use segmented_writer::SegmentedWALWriter;
pub use sync_policy::WALSyncPolicy;
pub use sync_reader::{SyncWALReader, WALReadOutcome, WALTornTail};
pub use sync_segmented_reader::SyncSegmentedWALReader;
pub use sync_segmented_writer::SyncSegmentedWALWriter;
pub use sync_writer::SyncWALWriter;
pub use wal_index::{WALIndex, WALRecordPointer};
#[cfg(feature = "async")]
pub use writer::WALWriter;
