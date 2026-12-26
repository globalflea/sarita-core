// Copyright (c) 2026 the Sarita project authors

//! Synchronous WAL drivers (`std::fs`, no Tokio): round trips, rollover, reopen, empty and oversized records, torn
//! tails at every byte, strict mode, and single-bit damage at every bit of a middle record.

use sarita_core::storage::{
    DEFAULT_WAL_BINARY_MAGIC, SyncSegmentedWALReader, SyncSegmentedWALWriter, SyncWALReader, SyncWALWriter, WALError,
    WALFormat, WALRecord, WALRetentionPolicy, WALSyncPolicy,
};
use std::path::Path;
use tempfile::tempdir;

const T0: i64 = 1_700_000_000_000;

fn payload(i: usize) -> Vec<u8> {
    format!("record-{i:03}-{}", "x".repeat(i % 7)).into_bytes()
}

fn segmented(dir: &Path, max_bytes: u64) -> SyncSegmentedWALWriter {
    SyncSegmentedWALWriter::new(
        dir,
        WALFormat::Binary,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        max_bytes,
        WALRetentionPolicy::Unlimited,
    )
}

fn write_segmented(dir: &Path, max_bytes: u64, payloads: &[Vec<u8>]) -> Vec<WALRecord> {
    let mut w = segmented(dir, max_bytes);
    w.open().unwrap();
    let recs = payloads
        .iter()
        .enumerate()
        .map(|(i, p)| w.append_with_timestamp(p, T0 + i as i64).unwrap())
        .collect();
    w.close().unwrap();
    recs
}

fn located(err: &WALError) -> (String, u64) {
    match err {
        WALError::InSegment { segment, offset, .. } => (segment.clone(), *offset),
        other => panic!("expected a located error, got {other:?}"),
    }
}

#[test]
fn single_file_round_trip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("one.wal");
    let mut w = SyncWALWriter::new(&path, WALFormat::Binary, WALSyncPolicy::Always, 0, 1024, 0);
    w.open().unwrap();
    let written: Vec<_> = (0..5)
        .map(|i| w.append_with_timestamp(&payload(i), T0 + i as i64).unwrap())
        .collect();
    assert_eq!(w.current_sequence_number(), 5);
    w.close().unwrap();
    assert!(matches!(w.append(b"late"), Err(WALError::WriterClosed)));

    let outcome = SyncWALReader::new(&path, WALFormat::Binary).read().unwrap();
    assert_eq!(outcome.records, written);
    assert_eq!(outcome.torn_tail, None);
    assert_eq!(written[0].offset, 0);
    assert_eq!(written[1].offset, written[0].byte_size as u64);
    assert_eq!(written[0].magic, DEFAULT_WAL_BINARY_MAGIC);
}

#[test]
fn buffered_policies_write_on_flush_and_drop() {
    let dir = tempdir().unwrap();
    for policy in [WALSyncPolicy::EverySecond, WALSyncPolicy::No] {
        let path = dir.path().join(format!("{policy:?}.wal"));
        let mut w = SyncWALWriter::new(&path, WALFormat::Binary, policy, 0, 4096, 0);
        w.open().unwrap();
        w.append_with_timestamp(b"a", T0).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0, "buffered until flush");
        w.flush().unwrap();
        assert_eq!(
            SyncWALReader::new(&path, WALFormat::Binary).read_all().unwrap().len(),
            1
        );
        w.append_with_timestamp(b"b", T0).unwrap();
        drop(w);
        assert_eq!(
            SyncWALReader::new(&path, WALFormat::Binary).read_all().unwrap().len(),
            2
        );
    }
}

#[test]
fn segmented_round_trip_across_rollovers_and_reopen() {
    let dir = tempdir().unwrap();
    let payloads: Vec<_> = (0..20).map(payload).collect();
    let written = write_segmented(dir.path(), 100, &payloads);
    let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary).with_sequence_check(true);
    assert!(reader.list_segments().unwrap().len() >= 5, "several rollovers");
    assert_eq!(reader.read_all().unwrap(), written);
    assert_eq!(reader.clone().strict(true).read_all().unwrap(), written);
    assert_eq!(
        written.iter().map(|r| r.sequence_number).collect::<Vec<_>>(),
        (1..=20).collect::<Vec<_>>()
    );

    let mut w = segmented(dir.path(), 100);
    w.open().unwrap();
    assert_eq!(w.current_sequence_number(), 20);
    assert_eq!(w.append_with_timestamp(b"after", T0).unwrap().sequence_number, 21);
    w.close().unwrap();
    assert_eq!(reader.read_all().unwrap().len(), 21);

    assert_eq!(reader.read_records_from_sequence(15).unwrap().len(), 7);
    assert_eq!(reader.read_records_from_timestamp(T0 + 18).unwrap().len(), 2);
    let index = reader.build_index(4).unwrap();
    let ptr = index.find_nearest_sequence(13).unwrap();
    let seg_records = SyncWALReader::new(&ptr.segment_path, WALFormat::Binary)
        .read_all()
        .unwrap();
    assert!(
        seg_records
            .iter()
            .any(|r| r.offset == ptr.offset && r.sequence_number == ptr.sequence_number)
    );
    assert!(ptr.sequence_number <= 13);
}

#[test]
fn empty_logs_and_a_single_record() {
    let dir = tempdir().unwrap();
    let missing = SyncSegmentedWALReader::new(dir.path().join("nope"), WALFormat::Binary);
    assert!(missing.read_all().unwrap().is_empty());
    assert!(matches!(
        SyncWALReader::new(dir.path().join("nope.wal"), WALFormat::Binary).read_all(),
        Err(WALError::FileNotFound(_))
    ));

    let seg_dir = dir.path().join("seg");
    write_segmented(&seg_dir, 100, &[]);
    let reader = SyncSegmentedWALReader::new(&seg_dir, WALFormat::Binary).strict(true);
    assert_eq!(reader.list_segments().unwrap().len(), 1);
    assert!(reader.read_all().unwrap().is_empty());

    let one = write_segmented(&seg_dir, 100, &[b"only".to_vec()]);
    assert_eq!(reader.read_all().unwrap(), one);
    assert_eq!(one[0].sequence_number, 1);
}

#[test]
fn record_larger_than_a_segment_goes_alone_into_its_own_segment() {
    let dir = tempdir().unwrap();
    let payloads = vec![b"small".to_vec(), vec![7u8; 500], b"next".to_vec()];
    let written = write_segmented(dir.path(), 64, &payloads);
    let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary);
    let sizes: Vec<_> = reader.list_segments().unwrap().iter().map(|s| s.byte_size).collect();
    assert_eq!(sizes, vec![37, 532, 36]);
    assert_eq!(reader.read_all().unwrap(), written);
}

#[test]
fn json_format_round_trip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("log.jsonl");
    let mut w = SyncWALWriter::new(&path, WALFormat::Json, WALSyncPolicy::Always, 0, 1024, 0);
    w.open().unwrap();
    w.append(br#"{"a":1}"#).unwrap();
    w.append(b"{\"b\":2}\n").unwrap();
    w.close().unwrap();
    let records = SyncWALReader::new(&path, WALFormat::Json).read_all().unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(records[1].payload, br#"{"b":2}"#);
    assert_eq!(std::fs::read(&path).unwrap(), b"{\"a\":1}\n{\"b\":2}\n");
}

#[test]
fn expected_magic_is_optional() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("custom.wal");
    let mut w = SyncWALWriter::new(&path, WALFormat::Binary, WALSyncPolicy::Always, 0xABCD_0001, 1024, 0);
    w.open().unwrap();
    w.append(b"x").unwrap();
    w.close().unwrap();
    let err = SyncWALReader::new(&path, WALFormat::Binary).read_all().unwrap_err();
    assert_eq!(
        err.root(),
        &WALError::InvalidMagic {
            expected: DEFAULT_WAL_BINARY_MAGIC,
            found: 0xABCD_0001
        }
    );
    let any = SyncWALReader::new(&path, WALFormat::Binary).with_expected_magic(None);
    assert_eq!(any.read_all().unwrap()[0].magic, 0xABCD_0001);
}

#[test]
fn torn_tail_at_every_byte_of_the_last_record_single_file() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("t.wal");
    let mut w = SyncWALWriter::new(&path, WALFormat::Binary, WALSyncPolicy::Always, 0, 1024, 0);
    w.open().unwrap();
    let written: Vec<_> = (0..4)
        .map(|i| w.append_with_timestamp(&payload(i), T0).unwrap())
        .collect();
    w.close().unwrap();
    let full = std::fs::read(&path).unwrap();
    let last = written.last().unwrap();
    for cut in 0..last.byte_size {
        let len = last.offset as usize + cut;
        std::fs::write(&path, &full[..len]).unwrap();
        let outcome = SyncWALReader::new(&path, WALFormat::Binary).read().unwrap();
        assert_eq!(outcome.records, written[..3], "cut {cut}");
        assert_eq!(
            outcome.torn_tail.as_ref().map(|t| (t.offset, t.discarded_bytes)),
            (cut > 0).then_some((last.offset, cut as u64))
        );
        let strict = SyncWALReader::new(&path, WALFormat::Binary).strict(true).read();
        if cut == 0 {
            assert_eq!(strict.unwrap().records, written[..3]);
        } else {
            let err = strict.unwrap_err();
            assert_eq!(located(&err).1, last.offset);
            assert_eq!(err.root(), &WALError::TruncatedLog(last.offset));
        }
    }
}

#[test]
fn torn_tail_at_every_byte_of_the_last_record_segmented() {
    let dir = tempdir().unwrap();
    let payloads: Vec<_> = (0..10).map(payload).collect();
    let written = write_segmented(dir.path(), 100, &payloads);
    let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary);
    let newest = reader.list_segments().unwrap().last().unwrap().path.clone();
    let full = std::fs::read(&newest).unwrap();
    let last = written.last().unwrap();
    for cut in 0..last.byte_size {
        std::fs::write(&newest, &full[..last.offset as usize + cut]).unwrap();
        let outcome = reader.read().unwrap();
        assert_eq!(outcome.records, written[..9], "cut {cut}");
        assert_eq!(outcome.torn_tail.is_some(), cut > 0);
        if cut > 0 {
            let err = reader.clone().strict(true).read().unwrap_err();
            assert_eq!(located(&err), (newest.display().to_string(), last.offset));
        }
    }
}

#[test]
fn torn_older_segment_is_an_error_naming_it() {
    let dir = tempdir().unwrap();
    let written = write_segmented(dir.path(), 100, &(0..10).map(payload).collect::<Vec<_>>());
    let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary);
    let first = reader.list_segments().unwrap()[0].path.clone();
    let bytes = std::fs::read(&first).unwrap();
    std::fs::write(&first, &bytes[..bytes.len() - 1]).unwrap();
    let err = reader.read_all().unwrap_err();
    let (segment, offset) = located(&err);
    assert_eq!(segment, first.display().to_string());
    assert_eq!(offset, written[1].offset);
}

#[test]
fn every_bit_of_a_middle_record_is_detected_except_the_unchecked_header_fields() {
    // 3 frames of 48 bytes per segment (max 150), 9 records: record 5 is the middle of the middle segment.
    let dir = tempdir().unwrap();
    let payloads: Vec<_> = (0..9).map(|i| format!("payload-{i:08}").into_bytes()).collect();
    let written = write_segmented(dir.path(), 150, &payloads);
    let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary);
    let segments = reader.list_segments().unwrap();
    assert_eq!(segments.len(), 3);
    let middle = &written[4];
    assert_eq!(middle.offset, 48);
    let seg_path = segments[1].path.clone();
    let clean = std::fs::read(&seg_path).unwrap();
    let checked = reader.clone().with_sequence_check(true);
    for bit in 0..middle.byte_size * 8 {
        let byte = middle.offset as usize + bit / 8;
        let mut damaged = clean.clone();
        damaged[byte] ^= 1 << (bit % 8);
        std::fs::write(&seg_path, &damaged).unwrap();
        let field = bit / 8;
        let expect_location = (seg_path.display().to_string(), middle.offset);
        match field {
            // Timestamp: covered by no checksum in format 1; the damage reads back as a different timestamp.
            12..20 => {
                let records = checked.read_all().unwrap();
                assert_ne!(records[4].timestamp_millis, middle.timestamp_millis);
            }
            // Sequence number: undetected by default, a sequence gap with the opt-in check.
            4..12 => {
                assert_eq!(reader.read_all().unwrap().len(), 9);
                let err = checked.read_all().unwrap_err();
                assert_eq!(located(&err), expect_location, "bit {bit}");
                assert!(matches!(err.root(), WALError::SequenceGap { .. }));
            }
            _ => {
                let err = reader.read_all().unwrap_err();
                assert_eq!(located(&err), expect_location, "bit {bit}");
                assert!(
                    matches!(
                        err.root(),
                        WALError::InvalidMagic { .. } | WALError::ChecksumMismatch { .. } | WALError::TruncatedLog(_)
                    ),
                    "bit {bit}: {err:?}"
                );
            }
        }
    }
    std::fs::write(&seg_path, &clean).unwrap();
    assert_eq!(reader.read_all().unwrap(), written);
}

#[test]
fn repair_cuts_a_torn_tail_only() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("r.wal");
    let mut w = SyncWALWriter::new(&path, WALFormat::Binary, WALSyncPolicy::Always, 0, 1024, 0);
    w.open().unwrap();
    for i in 0..3 {
        w.append(&payload(i)).unwrap();
    }
    w.close().unwrap();
    let full = std::fs::read(&path).unwrap();
    std::fs::write(&path, &full[..full.len() - 3]).unwrap();
    let reader = SyncWALReader::new(&path, WALFormat::Binary);
    let last_size = full.len()
        - reader
            .read_all()
            .unwrap()
            .last()
            .map_or(0, |r| (r.offset as usize) + r.byte_size);
    assert_eq!(reader.repair().unwrap(), (2, last_size - 3));
    assert_eq!(reader.clone().strict(true).read_all().unwrap().len(), 2);

    let mut damaged = std::fs::read(&path).unwrap();
    damaged[40] ^= 1;
    std::fs::write(&path, &damaged).unwrap();
    assert!(reader.repair().is_err());
    assert_eq!(std::fs::read(&path).unwrap(), damaged, "nothing cut");
}

#[test]
fn retention_and_duration_rotation() {
    let dir = tempdir().unwrap();
    let mut w = SyncSegmentedWALWriter::new(
        dir.path(),
        WALFormat::Binary,
        WALSyncPolicy::No,
        0,
        100,
        WALRetentionPolicy::KeepLastSegments(2),
    );
    w.open().unwrap();
    let written: Vec<_> = (0..20)
        .map(|i| w.append_with_timestamp(&payload(i), T0).unwrap())
        .collect();
    w.close().unwrap();
    let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary).with_sequence_check(true);
    assert_eq!(reader.list_segments().unwrap().len(), 2);
    let kept = reader.read_all().unwrap();
    assert_eq!(kept, written[written.len() - kept.len()..]);

    let dir2 = tempdir().unwrap();
    let mut w = segmented(dir2.path(), 1 << 20).with_max_segment_duration(std::time::Duration::ZERO);
    w.open().unwrap();
    w.append(b"a").unwrap();
    w.append(b"b").unwrap();
    w.close().unwrap();
    assert_eq!(
        SyncSegmentedWALReader::new(dir2.path(), WALFormat::Binary)
            .list_segments()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn frame_bytes_match_the_hand_worked_layout() {
    // Header: magic "WAL1", sequence 1, timestamp 0, length 9, CRC-64 check value of "123456789".
    let dir = tempdir().unwrap();
    let path = dir.path().join("k.wal");
    let mut w = SyncWALWriter::new(&path, WALFormat::Binary, WALSyncPolicy::Always, 0, 1024, 0);
    w.open().unwrap();
    w.append_with_timestamp(b"123456789", 0).unwrap();
    w.close().unwrap();
    let mut expected = Vec::new();
    expected.extend_from_slice(&[0x57, 0x41, 0x4C, 0x31]);
    expected.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]);
    expected.extend_from_slice(&[0; 8]);
    expected.extend_from_slice(&[0, 0, 0, 9]);
    expected.extend_from_slice(&[0x2B, 0x9C, 0x7E, 0xE4, 0xE2, 0x78, 0x0C, 0x8A]);
    expected.extend_from_slice(b"123456789");
    assert_eq!(std::fs::read(&path).unwrap(), expected);
}
