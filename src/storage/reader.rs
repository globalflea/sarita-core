// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Sequential stream reader for decoding and replaying Write-Ahead Log entries.

use super::codec;
use super::error::WALError;
use super::format::WALFormat;
use super::record::WALRecord;
use std::path::{Path, PathBuf};
use tokio::fs::{File, OpenOptions};
use tokio::io::AsyncReadExt;

/// Sequential stream reader for decoding Write-Ahead Log entries.
pub struct WALReader {
    path: PathBuf,
    format: WALFormat,
    expected_magic: Option<u32>,
    allow_truncated_tail: bool,
}

impl WALReader {
    /// Creates a new `WALReader`.
    ///
    /// `expected_magic: None` accepts any frame magic, as Swift's `expectedMagic: nil` does; pass
    /// `Some(DEFAULT_WAL_BINARY_MAGIC)` to enforce the default stream identifier.
    #[must_use]
    pub fn new(
        path: impl AsRef<Path>,
        format: WALFormat,
        expected_magic: Option<u32>,
        allow_truncated_tail: bool,
    ) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            format,
            expected_magic,
            allow_truncated_tail,
        }
    }

    /// Reads and decodes all valid records sequentially from the log file.
    pub async fn read_all(&self) -> Result<Vec<WALRecord>, WALError> {
        let (records, _) = self.read_records(0).await?;
        Ok(records)
    }

    /// Reads records starting from a specific byte offset.
    pub async fn read_records(&self, start_offset: u64) -> Result<(Vec<WALRecord>, Option<u64>), WALError> {
        if !tokio::fs::try_exists(&self.path).await.unwrap_or(false) {
            return Err(WALError::FileNotFound(self.path.display().to_string()));
        }

        let mut file = File::open(&self.path)
            .await
            .map_err(|e| WALError::IoError(format!("Failed to open WAL file: {e}")))?;

        let mut data = Vec::new();
        file.read_to_end(&mut data)
            .await
            .map_err(|e| WALError::IoError(format!("Failed to read WAL data: {e}")))?;

        codec::decode_records(
            &data,
            start_offset,
            self.format,
            self.expected_magic,
            self.allow_truncated_tail,
        )
        .map_err(|failure| failure.error)
    }

    /// Repairs a corrupted log file by truncating partial or damaged trailing writes at EOF.
    pub async fn repair(&self) -> Result<(usize, usize), WALError> {
        let (records, tail_offset) = self.read_records(0).await?;
        let Some(tail) = tail_offset else {
            return Ok((records.len(), 0));
        };

        let file = OpenOptions::new()
            .write(true)
            .open(&self.path)
            .await
            .map_err(|e| WALError::IoError(format!("Failed to open for repair: {e}")))?;

        let current_len = file
            .metadata()
            .await
            .map_err(|e| WALError::IoError(format!("Failed to read metadata: {e}")))?
            .len();

        file.set_len(tail)
            .await
            .map_err(|e| WALError::IoError(format!("Failed to truncate for repair: {e}")))?;

        file.sync_all()
            .await
            .map_err(|e| WALError::IoError(format!("Failed to sync repaired file: {e}")))?;

        let truncated_bytes = current_len.saturating_sub(tail) as usize;
        Ok((records.len(), truncated_bytes))
    }
}
