// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! WAL inspection: summaries, per-record listings, a text dump and RFC 4180 CSV export
//! (CSV columns, ordering, escaping and ISO 8601 timestamps are kept for compatibility with earlier versions).

use super::error::WALError;
use super::format::WALFormat;
use super::frame::DEFAULT_WAL_BINARY_MAGIC;
use super::reader::WALReader;
use super::record::WALRecord;
use std::fmt;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// Aggregate facts about one WAL file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WALSummary {
    /// File path.
    pub path: PathBuf,
    /// Wire format.
    pub format: WALFormat,
    /// Valid records.
    pub total_records: usize,
    /// File size on disk.
    pub file_size_bytes: u64,
    /// Sum of payload sizes.
    pub total_payload_bytes: u64,
    /// First record's sequence number.
    pub first_sequence_number: Option<u64>,
    /// Last record's sequence number.
    pub last_sequence_number: Option<u64>,
    /// First record's timestamp (epoch ms).
    pub start_time_millis: Option<i64>,
    /// Last record's timestamp (epoch ms).
    pub end_time_millis: Option<i64>,
    /// Offset of a torn trailing record, if one was found.
    pub truncated_tail_offset: Option<u64>,
}

impl WALSummary {
    /// Whether a torn trailing record was found.
    #[must_use]
    pub fn is_truncated(&self) -> bool {
        self.truncated_tail_offset.is_some()
    }
}

impl fmt::Display for WALSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let format = match self.format {
            WALFormat::Binary => "binary",
            WALFormat::Json => "json",
        };
        writeln!(f, "=== WAL Inspection Summary ===")?;
        writeln!(f, "File Path:       {}", self.path.display())?;
        writeln!(f, "Format:          {format}")?;
        writeln!(f, "Total Records:   {}", self.total_records)?;
        writeln!(f, "File Size:       {} bytes", self.file_size_bytes)?;
        writeln!(f, "Payload Size:    {} bytes", self.total_payload_bytes)?;
        match (self.first_sequence_number, self.last_sequence_number) {
            (Some(a), Some(b)) => writeln!(f, "Sequence Range:  {a} -> {b}")?,
            _ => writeln!(f, "Sequence Range:  None")?,
        }
        if let (Some(a), Some(b)) = (self.start_time_millis, self.end_time_millis) {
            writeln!(f, "Time Range:      {} -> {}", iso8601(a, false), iso8601(b, false))?;
        }
        match self.truncated_tail_offset {
            Some(tail) => {
                writeln!(
                    f,
                    "Integrity:       ⚠️ Torn trailing record detected and recovered at byte offset {tail}"
                )?;
            }
            None => writeln!(f, "Integrity:       ✅ All records valid (CRC-64 verified)")?,
        }
        write!(f, "==============================")
    }
}

/// One record as shown by [`WALInspector::inspect`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WALRecordInspection {
    /// Sequence number.
    pub sequence_number: u64,
    /// Timestamp (epoch ms).
    pub timestamp_millis: i64,
    /// Byte offset in the file.
    pub offset: u64,
    /// Framed size on disk.
    pub byte_size: usize,
    /// Payload size.
    pub payload_size: usize,
    /// CRC-64 as `0x` + 16 upper-case hex digits.
    pub crc64_hex: String,
    /// Magic as `0x` + 8 upper-case hex digits.
    pub magic_hex: String,
    /// Decoded payload, its UTF-8 text with newlines as spaces, or "N bytes".
    pub payload_summary: String,
}

/// Inspector for one WAL file.
#[derive(Debug, Clone)]
pub struct WALInspector {
    path: PathBuf,
    format: WALFormat,
    expected_magic: Option<u32>,
}

impl WALInspector {
    /// Creates an inspector; `expected_magic: None` accepts any magic.
    #[must_use]
    pub fn new(path: impl AsRef<Path>, format: WALFormat, expected_magic: Option<u32>) -> Self {
        Self {
            path: path.as_ref().to_path_buf(),
            format,
            expected_magic,
        }
    }

    /// Inspector for a binary WAL with the default magic (Swift defaults).
    #[must_use]
    pub fn binary(path: impl AsRef<Path>) -> Self {
        Self::new(path, WALFormat::Binary, Some(DEFAULT_WAL_BINARY_MAGIC))
    }

    async fn read(&self) -> Result<(Vec<WALRecord>, Option<u64>), WALError> {
        WALReader::new(&self.path, self.format, self.expected_magic, true)
            .read_records(0)
            .await
    }

    /// Reads the file and summarises it.
    pub async fn summary(&self) -> Result<WALSummary, WALError> {
        let (records, tail) = self.read().await?;
        let file_size_bytes = tokio::fs::metadata(&self.path).await.map_or(0, |m| m.len());
        Ok(WALSummary {
            path: self.path.clone(),
            format: self.format,
            total_records: records.len(),
            file_size_bytes,
            total_payload_bytes: records.iter().map(|r| r.payload.len() as u64).sum(),
            first_sequence_number: records.first().map(|r| r.sequence_number),
            last_sequence_number: records.last().map(|r| r.sequence_number),
            start_time_millis: records.first().map(|r| r.timestamp_millis),
            end_time_millis: records.last().map(|r| r.timestamp_millis),
            truncated_tail_offset: tail,
        })
    }

    /// Lists every valid record; `decode` may render a payload, otherwise UTF-8 text or "N bytes" is shown.
    pub async fn inspect<F>(&self, mut decode: F) -> Result<Vec<WALRecordInspection>, WALError>
    where
        F: FnMut(&[u8]) -> Option<String>,
    {
        let (records, _) = self.read().await?;
        Ok(records
            .iter()
            .map(|rec| WALRecordInspection {
                sequence_number: rec.sequence_number,
                timestamp_millis: rec.timestamp_millis,
                offset: rec.offset,
                byte_size: rec.byte_size,
                payload_size: rec.payload.len(),
                crc64_hex: format!("0x{:016X}", rec.crc64),
                magic_hex: format!("0x{:08X}", rec.magic),
                payload_summary: decode(&rec.payload).unwrap_or_else(|| match std::str::from_utf8(&rec.payload) {
                    Ok(s) if !s.is_empty() => s.replace('\n', " "),
                    _ => format!("{} bytes", rec.payload.len()),
                }),
            })
            .collect())
    }

    /// Summary plus a fixed-width table of records; payloads are cut to 60 characters unless `verbose`.
    pub async fn dump<F>(&self, verbose: bool, decode: F) -> Result<String, WALError>
    where
        F: FnMut(&[u8]) -> Option<String>,
    {
        let summary = self.summary().await?;
        let rows = self.inspect(decode).await?;
        let col = |s: &str, w: usize| format!("{:<w$}", s.chars().take(w).collect::<String>());
        let rule = "-".repeat(96);
        let mut out = format!("{summary}\n\n");
        let _ = writeln!(
            out,
            "{} | {} | {} | {} | {} | PAYLOAD",
            col("SEQ", 8),
            col("TIMESTAMP", 24),
            col("OFFSET", 10),
            col("SIZE", 8),
            col("CRC-64", 18)
        );
        out.push_str(&rule);
        for r in &rows {
            let payload: String = if verbose {
                r.payload_summary.clone()
            } else {
                r.payload_summary.chars().take(60).collect()
            };
            let _ = write!(
                out,
                "\n{} | {} | {} | {} | {} | {payload}",
                col(&r.sequence_number.to_string(), 8),
                col(&iso8601(r.timestamp_millis, false), 24),
                col(&r.offset.to_string(), 10),
                col(&r.byte_size.to_string(), 8),
                col(&r.crc64_hex, 18)
            );
        }
        if let Some(tail) = summary.truncated_tail_offset {
            let _ = write!(
                out,
                "\n{rule}\n⚠️ NOTICE: File contains incomplete / truncated write at offset {tail}. Tail was safely isolated."
            );
        }
        Ok(out)
    }

    /// CSV of this file's records (see [`Self::format_csv`]).
    pub async fn csv<F>(&self, reverse_order: bool, decode: F) -> Result<String, WALError>
    where
        F: FnMut(&[u8]) -> Option<String>,
    {
        let (records, _) = self.read().await?;
        Ok(Self::format_csv(&records, reverse_order, decode))
    }

    /// Writes this file's CSV to `destination`.
    pub async fn export_csv_to<F>(
        &self,
        destination: impl AsRef<Path>,
        reverse_order: bool,
        decode: F,
    ) -> Result<(), WALError>
    where
        F: FnMut(&[u8]) -> Option<String>,
    {
        let csv = self.csv(reverse_order, decode).await?;
        tokio::fs::write(destination, csv)
            .await
            .map_err(|e| WALError::IoError(format!("CSV write failed: {e}")))
    }

    /// Reads a WAL file and returns its CSV (kept for existing callers; same as `WALInspector::new(..).csv(..)`).
    pub async fn export_csv<F>(
        path: impl AsRef<Path>,
        format: WALFormat,
        magic: Option<u32>,
        reverse_order: bool,
        decode: F,
    ) -> Result<String, WALError>
    where
        F: FnMut(&[u8]) -> Option<String>,
    {
        Self::new(path, format, magic).csv(reverse_order, decode).await
    }

    /// RFC 4180 CSV, CRLF line ends, sorted by timestamp then sequence (newest first when `reverse_order`).
    /// Columns: `sequence_number,timestamp_iso8601,offset,byte_size,payload_size,crc64_hex,magic_hex,payload`.
    /// The payload is `decode`'s result, else its UTF-8 text, else lower-case hex.
    pub fn format_csv<F>(records: &[WALRecord], reverse_order: bool, mut decode: F) -> String
    where
        F: FnMut(&[u8]) -> Option<String>,
    {
        let mut sorted: Vec<&WALRecord> = records.iter().collect();
        sorted.sort_by_key(|r| (r.timestamp_millis, r.sequence_number));
        if reverse_order {
            sorted.reverse();
        }
        let mut rows = vec![String::from(
            "sequence_number,timestamp_iso8601,offset,byte_size,payload_size,crc64_hex,magic_hex,payload",
        )];
        for rec in sorted {
            let payload = decode(&rec.payload).unwrap_or_else(|| match std::str::from_utf8(&rec.payload) {
                Ok(s) if !s.is_empty() => s.to_string(),
                _ => rec.payload.iter().fold(String::new(), |mut acc, b| {
                    let _ = write!(acc, "{b:02x}");
                    acc
                }),
            });
            rows.push(format!(
                "{},{},{},{},{},0x{:016X},0x{:08X},{}",
                rec.sequence_number,
                iso8601(rec.timestamp_millis, true),
                rec.offset,
                rec.byte_size,
                rec.payload.len(),
                rec.crc64,
                rec.magic,
                Self::escape_csv_field(&payload)
            ));
        }
        rows.join("\r\n")
    }

    /// Escapes one CSV field: strips NUL bytes, normalises CR/CRLF to LF, and quotes fields holding `,` `"` or LF.
    #[must_use]
    pub fn escape_csv_field(value: &str) -> String {
        let sanitized = value.replace('\0', "").replace("\r\n", "\n").replace('\r', "\n");
        if sanitized.contains([',', '"', '\n']) {
            format!("\"{}\"", sanitized.replace('"', "\"\""))
        } else {
            sanitized
        }
    }
}

/// Formats epoch milliseconds as UTC ISO 8601 (`2026-11-08T10:00:00Z`, or `…:00.123Z` with `fractional`).
#[must_use]
pub fn iso8601(epoch_millis: i64, fractional: bool) -> String {
    let secs = epoch_millis.div_euclid(1000);
    let millis = epoch_millis.rem_euclid(1000);
    let (days, sod) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil-from-days (H. Hinnant, "chrono-compatible low-level date algorithms").
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    let (h, m, s) = (sod / 3600, sod % 3600 / 60, sod % 60);
    if fractional {
        format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}.{millis:03}Z")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{s:02}Z")
    }
}
