// Copyright (c) 2026 the Sarita project authors

//! Cross-language check: WAL segments written by the Swift implementation read by the synchronous Rust reader.
//!
//! Layout (recorded on a Mac): every subdirectory of
//! `tests/fixtures/swift_wal/` is one case holding the `wal-NNNNNN.wal` files exactly as Swift wrote them and an
//! `expected.json`:
//!
//! ```json
//! { "magic": 1463897137,
//!   "records": [ { "sequence_number": 1, "timestamp_millis": 1700000000000, "payload_hex": "73776966742d31" } ] }
//! ```
//!
//! Each case is read strictly (no torn tail, sequence check) and must give exactly those records; each segment is then
//! re-encoded by the Rust writer from its records and must be byte-identical. With no fixture folder the test passes
//! (no Swift toolchain here).

use sarita_core::storage::{SyncSegmentedWALReader, SyncWALReader, SyncWALWriter, WALFormat, WALSyncPolicy};
use std::path::Path;

fn hex(s: &str) -> Vec<u8> {
    assert!(s.len() % 2 == 0, "odd hex length");
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex digit"))
        .collect()
}

fn check_case(case: &Path) {
    let expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(case.join("expected.json")).expect("expected.json")).expect("json");
    let magic = expected["magic"].as_u64().map(|m| u32::try_from(m).expect("u32 magic"));
    let reader = SyncSegmentedWALReader::new(case, WALFormat::Binary)
        .with_expected_magic(magic)
        .strict(true)
        .with_sequence_check(true);
    let records = reader.read_all().unwrap_or_else(|e| panic!("{}: {e}", case.display()));
    let want = expected["records"].as_array().expect("records array");
    assert_eq!(records.len(), want.len(), "{}", case.display());
    for (got, want) in records.iter().zip(want) {
        assert_eq!(Some(got.sequence_number), want["sequence_number"].as_u64());
        assert_eq!(Some(got.timestamp_millis), want["timestamp_millis"].as_i64());
        assert_eq!(got.payload, hex(want["payload_hex"].as_str().expect("payload_hex")));
    }

    // Byte parity: re-encode every segment with the Rust writer.
    let scratch = tempfile::tempdir().expect("tempdir");
    for seg in reader.list_segments().expect("segments") {
        let original = std::fs::read(&seg.path).expect("segment");
        let seg_records = SyncWALReader::new(&seg.path, WALFormat::Binary)
            .with_expected_magic(magic)
            .read_all()
            .expect("segment records");
        let Some(first) = seg_records.first() else {
            assert!(original.is_empty());
            continue;
        };
        let out = scratch.path().join(format!("{}.wal", seg.index));
        let mut w = SyncWALWriter::new(
            &out,
            WALFormat::Binary,
            WALSyncPolicy::No,
            first.magic,
            1024,
            first.sequence_number.saturating_sub(1),
        );
        w.open().expect("open");
        for r in &seg_records {
            w.append_with_timestamp(&r.payload, r.timestamp_millis).expect("append");
        }
        w.close().expect("close");
        assert_eq!(
            std::fs::read(&out).expect("re-encoded"),
            original,
            "{}",
            seg.path.display()
        );
    }
}

#[test]
fn swift_written_segments_read_back() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/swift_wal");
    let Ok(entries) = std::fs::read_dir(&root) else {
        eprintln!(
            "no {}: Swift fixtures not recorded yet, nothing to check",
            root.display()
        );
        return;
    };
    let mut cases: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    cases.sort();
    for case in &cases {
        check_case(case);
    }
}
