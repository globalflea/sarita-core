// Copyright (c) 2026 the Sarita project authors

//! The WAL byte format, shared by the async (Tokio) and synchronous (`std::fs`) drivers: frame encoding and decoding,
//! sequence checks, segment naming and discovery, and the rotation and pruning decisions. One implementation of the
//! format, two drivers: neither driver encodes or decodes a byte on its own.

use super::error::WALError;
use super::format::WALFormat;
use super::frame::{DEFAULT_WAL_BINARY_MAGIC, FrameHeader, WAL_HEADER_SIZE, WALFrame};
use super::record::WALRecord;
use super::retention::{WALRetentionPolicy, WALSegmentMetadata};
use crate::hashing::Crc64;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// A decoding error together with the byte offset of the frame it was found in.
#[derive(Debug)]
pub(crate) struct DecodeFailure {
    /// Byte offset of the frame (or line) that failed.
    pub offset: u64,
    /// The error, exactly as the async reader has always reported it.
    pub error: WALError,
}

/// Records decoded from one file, and the offset of a tolerated torn tail, if any.
pub(crate) type Decoded = (Vec<WALRecord>, Option<u64>);

/// Current wall-clock time in epoch milliseconds (saturating; 0 before the epoch).
pub(crate) fn now_millis() -> i64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    i64::try_from(now).unwrap_or(i64::MAX)
}

/// The payload length as stored in the header, or an error for payloads over `u32::MAX` bytes.
pub(crate) fn payload_length(payload: &[u8]) -> Result<u32, WALError> {
    u32::try_from(payload.len())
        .map_err(|_| WALError::IoError(format!("Payload of {} bytes exceeds u32::MAX", payload.len())))
}

/// Appends one encoded record to `buffer` and returns `(crc64, byte_size)`.
///
/// Binary: 32-byte header (magic, sequence, timestamp, length, CRC-64 of the payload) then the payload. JSON: the
/// payload, then `\n` unless it already ends with one (CRC 0).
pub(crate) fn encode_record(
    buffer: &mut Vec<u8>,
    format: WALFormat,
    magic: u32,
    sequence_number: u64,
    timestamp_millis: i64,
    payload: &[u8],
    payload_length: u32,
) -> (u64, usize) {
    match format {
        WALFormat::Binary => {
            let crc = Crc64::checksum(payload);
            let header = FrameHeader {
                magic,
                sequence_number,
                timestamp_millis,
                payload_length,
                crc64: crc,
            };
            buffer.extend_from_slice(&WALFrame::encode_header(header));
            buffer.extend_from_slice(payload);
            (crc, WAL_HEADER_SIZE + payload.len())
        }
        WALFormat::Json => {
            buffer.extend_from_slice(payload);
            let mut size = payload.len();
            if !payload.ends_with(b"\n") {
                buffer.push(b'\n');
                size += 1;
            }
            (0, size)
        }
    }
}

/// Decodes the records of one file's bytes from `start_offset`.
///
/// With `allow_truncated_tail`, a frame that runs past the end of `data` (or a header shorter than 32 bytes) ends the
/// read and its offset is returned as the torn tail; without it, it is [`WALError::TruncatedLog`]. A magic mismatch
/// (when `expected_magic` is set) and a CRC-64 mismatch are always errors.
pub(crate) fn decode_records(
    data: &[u8],
    start_offset: u64,
    format: WALFormat,
    expected_magic: Option<u32>,
    allow_truncated_tail: bool,
) -> Result<Decoded, DecodeFailure> {
    if data.is_empty() || (start_offset as usize) >= data.len() {
        return Ok((Vec::new(), None));
    }
    match format {
        WALFormat::Binary => decode_binary(data, start_offset, expected_magic, allow_truncated_tail),
        WALFormat::Json => Ok(decode_json(data, start_offset)),
    }
}

fn decode_binary(
    data: &[u8],
    start_offset: u64,
    expected_magic: Option<u32>,
    allow_truncated_tail: bool,
) -> Result<Decoded, DecodeFailure> {
    let mut records = Vec::new();
    let mut offset = start_offset as usize;
    let total_bytes = data.len();

    while offset < total_bytes {
        let record_start = offset as u64;
        let remaining = total_bytes - offset;
        let fail = |error| DecodeFailure {
            offset: record_start,
            error,
        };

        if remaining < WAL_HEADER_SIZE {
            if allow_truncated_tail {
                return Ok((records, Some(record_start)));
            }
            return Err(fail(WALError::TruncatedLog(record_start)));
        }

        let Some(header) = WALFrame::decode_header(&data[offset..offset + WAL_HEADER_SIZE]) else {
            if allow_truncated_tail {
                return Ok((records, Some(record_start)));
            }
            return Err(fail(WALError::CorruptedRecord {
                offset: record_start,
                reason: "Invalid frame header".into(),
            }));
        };

        if let Some(expected) = expected_magic {
            if header.magic != expected {
                return Err(fail(WALError::InvalidMagic {
                    expected,
                    found: header.magic,
                }));
            }
        }

        let payload_len = header.payload_length as usize;
        let frame_total_size = WAL_HEADER_SIZE + payload_len;
        if remaining < frame_total_size {
            if allow_truncated_tail {
                return Ok((records, Some(record_start)));
            }
            return Err(fail(WALError::TruncatedLog(record_start)));
        }

        let payload = &data[offset + WAL_HEADER_SIZE..offset + frame_total_size];
        let computed_crc = Crc64::checksum(payload);
        if computed_crc != header.crc64 {
            // A complete frame whose payload fails its CRC is corruption, not a torn tail: report it instead of
            // letting `repair()` cut every valid record after it (Swift `WALReader` throws here too).
            return Err(fail(WALError::ChecksumMismatch {
                expected: header.crc64,
                actual: computed_crc,
            }));
        }

        records.push(WALRecord {
            sequence_number: header.sequence_number,
            timestamp_millis: header.timestamp_millis,
            payload: payload.to_vec(),
            offset: record_start,
            byte_size: frame_total_size,
            crc64: header.crc64,
            magic: header.magic,
        });
        offset += frame_total_size;
    }
    Ok((records, None))
}

fn decode_json(data: &[u8], start_offset: u64) -> Decoded {
    // Byte-oriented like Swift `readJSONRecords`: scans for `\n` from `start_offset`, keeps offsets exact for any
    // payload bytes, and numbers records from 1 within the scanned range.
    let mut records = Vec::new();
    let mut offset = usize::try_from(start_offset).unwrap_or(usize::MAX).min(data.len());
    let mut seq = 0u64;
    while offset < data.len() {
        let line_end = data[offset..]
            .iter()
            .position(|&b| b == b'\n')
            .map_or(data.len(), |p| offset + p);
        let line = &data[offset..line_end];
        if !line.is_empty() {
            seq += 1;
            let has_newline = line_end < data.len();
            records.push(WALRecord {
                sequence_number: seq,
                timestamp_millis: 0,
                payload: line.to_vec(),
                offset: offset as u64,
                byte_size: line.len() + usize::from(has_newline),
                crc64: 0,
                magic: DEFAULT_WAL_BINARY_MAGIC,
            });
        }
        offset = line_end + 1;
    }
    (records, None)
}

/// Checks that every record's sequence number is its predecessor's plus one, carrying `previous` across calls (and
/// so across segments).
pub(crate) fn check_sequence(records: &[WALRecord], previous: &mut Option<u64>) -> Result<(), DecodeFailure> {
    for record in records {
        if let Some(prev) = *previous {
            let expected = prev.wrapping_add(1);
            if record.sequence_number != expected {
                return Err(DecodeFailure {
                    offset: record.offset,
                    error: WALError::SequenceGap {
                        expected,
                        found: record.sequence_number,
                    },
                });
            }
        }
        *previous = Some(record.sequence_number);
    }
    Ok(())
}

/// Sequence number of a binary frame header, if `header` holds one.
pub(crate) fn header_sequence_number(header: &[u8]) -> Option<u64> {
    WALFrame::decode_header(header).map(|h| h.sequence_number)
}

/// File name of segment `index`: `wal-000001.wal`.
pub(crate) fn segment_file_name(index: usize) -> String {
    format!("wal-{index:06}.wal")
}

/// Segment index of a file name of the form `wal-<digits>.wal` (extension case-insensitive).
fn parse_segment_index(path: &Path) -> Option<usize> {
    let name = path.file_name()?.to_str()?;
    if !name.starts_with("wal-") || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wal")) {
        return None;
    }
    name.get(4..name.len().checked_sub(4)?)?.parse::<usize>().ok()
}

/// Segment files in `directory`, sorted by index. The directory must exist.
pub(crate) fn list_segments(directory: &Path) -> Result<Vec<WALSegmentMetadata>, WALError> {
    let mut segments = Vec::new();
    let entries = std::fs::read_dir(directory).map_err(|e| WALError::IoError(e.to_string()))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if let Some(index) = parse_segment_index(&path) {
            let byte_size = entry.metadata().map_or(0, |m| m.len());
            segments.push(WALSegmentMetadata {
                index,
                path,
                byte_size,
                start_time: None,
                end_time: None,
                first_sequence_number: None,
                last_sequence_number: None,
            });
        }
    }
    segments.sort_by_key(|s| s.index);
    Ok(segments)
}

/// Whether the active segment has outlived `max_duration`.
pub(crate) fn segment_expired(max_duration: Option<Duration>, start: Option<SystemTime>, now: SystemTime) -> bool {
    match (max_duration, start) {
        (Some(max), Some(start)) => now.duration_since(start).unwrap_or_default() >= max,
        _ => false,
    }
}

/// Whether to rotate before appending `payload_len` bytes: the frame would push a non-empty segment past
/// `max_segment_bytes`, or the segment has expired. A record larger than a segment therefore goes alone into a fresh
/// segment.
pub(crate) fn should_rotate(current_offset: u64, payload_len: usize, max_segment_bytes: u64, expired: bool) -> bool {
    let projected = current_offset + (WAL_HEADER_SIZE as u64) + (payload_len as u64);
    (projected > max_segment_bytes && current_offset > 0) || expired
}

/// The first record time of a segment, from its epoch-millisecond timestamp.
pub(crate) fn record_time(timestamp_millis: i64) -> Option<SystemTime> {
    u64::try_from(timestamp_millis)
        .ok()
        .map(|ms| UNIX_EPOCH + Duration::from_millis(ms))
}

/// Deletes the segments `policy` prunes, never the active one. Deletion failures are ignored (best effort).
pub(crate) fn prune_segments(
    directory: &Path,
    policy: &WALRetentionPolicy,
    active_index: usize,
    now: SystemTime,
) -> Result<(), WALError> {
    let segments = list_segments(directory)?;
    if segments.len() <= 1 {
        return Ok(());
    }
    let active_name = segment_file_name(active_index);
    for path in policy.evaluate_pruning(&segments, now) {
        if !path.ends_with(&active_name) {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}
