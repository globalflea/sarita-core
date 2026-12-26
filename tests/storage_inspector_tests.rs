// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! WALInspector parity with Swift. Timestamp strings were checked with Python's `datetime` (UTC).

// The Tokio-based parts this suite tests exist only with the `async` feature.
#![cfg(feature = "async")]

use sarita_core::storage::{
    DEFAULT_WAL_BINARY_MAGIC, WALFormat, WALInspector, WALRecord, WALSyncPolicy, WALWriter, iso8601,
};

#[test]
fn iso8601_matches_reference_dates() {
    assert_eq!(iso8601(0, false), "1970-01-01T00:00:00Z");
    assert_eq!(iso8601(1_700_000_000_123, true), "2023-11-14T22:13:20.123Z");
    assert_eq!(iso8601(-1, true), "1969-12-31T23:59:59.999Z");
    assert_eq!(iso8601(951_782_400_000, false), "2000-02-29T00:00:00Z");
    assert_eq!(iso8601(253_402_300_799_999, true), "9999-12-31T23:59:59.999Z");
}

#[test]
fn csv_escaping_follows_swift_rules() {
    assert_eq!(WALInspector::escape_csv_field("plain"), "plain");
    assert_eq!(WALInspector::escape_csv_field("a,b"), "\"a,b\"");
    assert_eq!(WALInspector::escape_csv_field("say \"hi\""), "\"say \"\"hi\"\"\"");
    assert_eq!(WALInspector::escape_csv_field("x\r\ny\0"), "\"x\ny\"");
}

fn rec(seq: u64, ts: i64, payload: &[u8]) -> WALRecord {
    WALRecord {
        sequence_number: seq,
        timestamp_millis: ts,
        payload: payload.to_vec(),
        offset: 0,
        byte_size: 32 + payload.len(),
        crc64: 0xAB,
        magic: DEFAULT_WAL_BINARY_MAGIC,
    }
}

#[test]
fn csv_is_sorted_by_time_then_sequence_and_hexes_binary_payloads() {
    let records = vec![rec(2, 1000, b"b"), rec(1, 1000, b"a"), rec(3, 500, &[0x00, 0xff])];
    let csv = WALInspector::format_csv(&records, false, |_| None);
    let lines: Vec<&str> = csv.split("\r\n").collect();
    assert_eq!(
        lines[0],
        "sequence_number,timestamp_iso8601,offset,byte_size,payload_size,crc64_hex,magic_hex,payload"
    );
    assert_eq!(
        lines[1],
        "3,1970-01-01T00:00:00.500Z,0,34,2,0x00000000000000AB,0x57414C31,00ff"
    );
    assert!(lines[2].starts_with("1,") && lines[3].starts_with("2,"));
    let newest_first = WALInspector::format_csv(&records, true, |_| None);
    assert!(newest_first.split("\r\n").nth(1).is_some_and(|l| l.starts_with("2,")));
}

#[tokio::test]
async fn summary_inspect_and_dump() {
    let dir = tempfile::tempdir().expect("tempdir");
    let p = dir.path().join("i.wal");
    let w = WALWriter::new(
        &p,
        WALFormat::Binary,
        WALSyncPolicy::No,
        DEFAULT_WAL_BINARY_MAGIC,
        1024,
        0,
    );
    w.open().await.expect("open");
    w.append_with_timestamp(b"line one\nline two", 1_000).await.expect("a");
    w.append_with_timestamp(&[0xff, 0xfe, 0x00], 2_000).await.expect("b");
    w.close().await.expect("close");
    let mut bytes = std::fs::read(&p).expect("read");
    bytes.extend_from_slice(&[0x57, 0x41]); // torn tail
    std::fs::write(&p, &bytes).expect("write");

    let inspector = WALInspector::binary(&p);
    let s = inspector.summary().await.expect("summary");
    assert_eq!(
        (s.total_records, s.first_sequence_number, s.last_sequence_number),
        (2, Some(1), Some(2))
    );
    assert_eq!((s.total_payload_bytes, s.file_size_bytes), (20, bytes.len() as u64));
    assert_eq!(s.truncated_tail_offset, Some(32 + 17 + 32 + 3));
    assert!(s.to_string().contains("Sequence Range:  1 -> 2"));

    let rows = inspector.inspect(|_| None).await.expect("inspect");
    assert_eq!(rows[0].payload_summary, "line one line two");
    assert_eq!(rows[1].payload_summary, "3 bytes");
    assert_eq!(rows[0].magic_hex, "0x57414C31");

    let dump = inspector.dump(false, |_| None).await.expect("dump");
    assert!(dump.contains("1970-01-01T00:00:01Z"));
    assert!(dump.contains("NOTICE: File contains incomplete / truncated write at offset 84"));
}
