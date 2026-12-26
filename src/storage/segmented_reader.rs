// Copyright (c) 2026 the Sarita project authors

//! Multi-file segmented Write-Ahead Log reader with cross-boundary sequencing.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::inspector::WALInspector;
use super::reader::WALReader;
use super::record::WALRecord;
use super::retention::WALSegmentMetadata;
use std::path::PathBuf;

/// Sequential reader traversing multi-file segmented Write-Ahead Logs.
pub struct SegmentedWALReader {
    directory_path: PathBuf,
    format: WALFormat,
    expected_magic: u32,
}

impl SegmentedWALReader {
    /// Creates a reader for the specified segmented WAL directory.
    #[must_use]
    pub fn new(directory_path: impl Into<PathBuf>, format: WALFormat, expected_magic: u32) -> Self {
        Self {
            directory_path: directory_path.into(),
            format,
            expected_magic,
        }
    }

    /// Discovers all available segment files sorted by index.
    pub fn list_segments(&self) -> Result<Vec<WALSegmentMetadata>, WALError> {
        if !self.directory_path.exists() {
            return Ok(Vec::new());
        }
        codec::list_segments(&self.directory_path)
    }

    /// Reads all valid records across all segment files in chronological order.
    pub async fn read_all(&self) -> Result<Vec<WALRecord>, WALError> {
        let segments = self.list_segments()?;
        let mut all_records = Vec::new();

        for (i, seg) in segments.iter().enumerate() {
            let is_latest = i == segments.len() - 1;
            let reader = WALReader::new(&seg.path, self.format, Some(self.expected_magic), is_latest);
            let records = reader.read_all().await?;
            all_records.extend(records);
        }

        Ok(all_records)
    }

    /// Records with `sequence_number >= start_seq`, oldest first. Segments whose successor starts at or below
    /// `start_seq` are skipped without being read (only their successor's 32-byte header is read).
    pub async fn read_records_from_sequence(&self, start_seq: u64) -> Result<Vec<WALRecord>, WALError> {
        let segments = self.list_segments()?;
        let mut matching = Vec::new();
        for (i, seg) in segments.iter().enumerate() {
            let is_latest = i == segments.len() - 1;
            if !is_latest && self.format == WALFormat::Binary {
                let next_first = first_sequence_number(&segments[i + 1].path).await;
                if next_first.is_some_and(|n| n <= start_seq) {
                    continue;
                }
            }
            let reader = WALReader::new(&seg.path, self.format, Some(self.expected_magic), is_latest);
            matching.extend(
                reader
                    .read_all()
                    .await?
                    .into_iter()
                    .filter(|r| r.sequence_number >= start_seq),
            );
        }
        Ok(matching)
    }

    /// Records with `timestamp_millis >= start_millis`, oldest first (Swift `readRecords(fromTimestamp:)`).
    pub async fn read_records_from_timestamp(&self, start_millis: i64) -> Result<Vec<WALRecord>, WALError> {
        let mut matching = self.read_all().await?;
        matching.retain(|r| r.timestamp_millis >= start_millis);
        Ok(matching)
    }

    /// Exports all records across all segments into standard RFC 4180 CSV format.
    pub async fn export_csv(&self, reverse_order: bool) -> Result<String, WALError> {
        let records = self.read_all().await?;
        Ok(WALInspector::format_csv(&records, reverse_order, |_| None))
    }
}

/// Sequence number of a binary segment's first frame, read from its header only.
async fn first_sequence_number(path: &std::path::Path) -> Option<u64> {
    use tokio::io::AsyncReadExt;
    let mut header = [0u8; super::frame::WAL_HEADER_SIZE];
    let mut file = tokio::fs::File::open(path).await.ok()?;
    file.read_exact(&mut header).await.ok()?;
    codec::header_sequence_number(&header)
}
