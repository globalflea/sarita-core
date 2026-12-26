// Copyright (c) 2026 the Sarita project authors

//! Crash points of the synchronous segmented writer. A reference run records, for every append, which segment it
//! went to and where. Each crash state is then rebuilt as a directory: the segments before the one being written,
//! complete; the segment being written, cut at every byte of the frame in flight (0 = segment created or reached,
//! nothing written; a partial cut = frame written but not synced and partly lost; the full frame = written, the
//! append returned). A state where the next segment does not exist yet is the previous append's full state. Every
//! state must read back as exactly a prefix of the appends, and reopening the writer there must continue it.

use sarita_core::storage::{
    DEFAULT_WAL_BINARY_MAGIC, SyncSegmentedWALReader, SyncSegmentedWALWriter, WALFormat, WALRecord, WALRetentionPolicy,
    WALSyncPolicy,
};
use std::path::Path;
use tempfile::tempdir;

const MAX_SEGMENT: u64 = 120;

fn writer(dir: &Path) -> SyncSegmentedWALWriter {
    SyncSegmentedWALWriter::new(
        dir,
        WALFormat::Binary,
        WALSyncPolicy::Always,
        DEFAULT_WAL_BINARY_MAGIC,
        MAX_SEGMENT,
        WALRetentionPolicy::Unlimited,
    )
}

fn payloads() -> Vec<Vec<u8>> {
    let mut p: Vec<Vec<u8>> = (0..12).map(|i| vec![b'a' + i as u8; 5 + (i * 7) % 40]).collect();
    p.insert(6, vec![0xEE; 200]); // larger than a segment
    p
}

struct Reference {
    records: Vec<WALRecord>,
    segment_of: Vec<usize>,
    segment_bytes: Vec<Vec<u8>>,
}

fn reference_run() -> Reference {
    let dir = tempdir().unwrap();
    let mut w = writer(dir.path());
    w.open().unwrap();
    let mut records = Vec::new();
    let mut segment_of = Vec::new();
    for (i, p) in payloads().iter().enumerate() {
        records.push(w.append_with_timestamp(p, 1_000 + i as i64).unwrap());
        segment_of.push(w.current_segment_index());
    }
    w.close().unwrap();
    let segments = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary)
        .list_segments()
        .unwrap();
    assert!(segments.len() >= 5, "the run must roll over several times");
    let segment_bytes = segments.iter().map(|s| std::fs::read(&s.path).unwrap()).collect();
    Reference {
        records,
        segment_of,
        segment_bytes,
    }
}

fn build_state(dir: &Path, reference: &Reference, k: usize, cut: usize) {
    let seg = reference.segment_of[k];
    for s in 1..seg {
        std::fs::write(dir.join(format!("wal-{s:06}.wal")), &reference.segment_bytes[s - 1]).unwrap();
    }
    let end = reference.records[k].offset as usize + cut;
    std::fs::write(
        dir.join(format!("wal-{seg:06}.wal")),
        &reference.segment_bytes[seg - 1][..end],
    )
    .unwrap();
}

#[test]
fn every_crash_point_recovers_to_a_prefix_and_continues() {
    let reference = reference_run();
    let mut states = 0;
    for (k, record) in reference.records.iter().enumerate() {
        for cut in 0..=record.byte_size {
            let dir = tempdir().unwrap();
            build_state(dir.path(), &reference, k, cut);
            let expected = if cut == record.byte_size { k + 1 } else { k };
            let reader = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary).with_sequence_check(true);
            let outcome = reader.read().unwrap();
            assert_eq!(outcome.records, reference.records[..expected], "k {k} cut {cut}");
            assert_eq!(
                outcome.torn_tail.is_some(),
                cut > 0 && cut < record.byte_size,
                "k {k} cut {cut}"
            );

            // Recovery: reopen, append, and the log is the prefix plus the new record, with no tear left.
            let mut w = writer(dir.path());
            w.open().unwrap();
            assert_eq!(w.current_sequence_number(), expected as u64);
            let next = w.append_with_timestamp(b"after-crash", 9_999).unwrap();
            w.close().unwrap();
            assert_eq!(next.sequence_number, expected as u64 + 1);
            let after = reader.clone().strict(true).read_all().unwrap();
            assert_eq!(after[..expected], reference.records[..expected], "k {k} cut {cut}");
            assert_eq!(after.len(), expected + 1);
            assert_eq!(after[expected].payload, b"after-crash");
            states += 1;
        }
    }
    assert!(states > 500, "{states} states");
}

#[test]
fn interrupted_pruning_leaves_a_contiguous_run() {
    // Retention deletes whole oldest segments; any crash during it leaves some of them gone.
    let reference = reference_run();
    for removed in 0..reference.segment_bytes.len() {
        let dir = tempdir().unwrap();
        for (i, bytes) in reference.segment_bytes.iter().enumerate().skip(removed) {
            std::fs::write(dir.path().join(format!("wal-{:06}.wal", i + 1)), bytes).unwrap();
        }
        let records = SyncSegmentedWALReader::new(dir.path(), WALFormat::Binary)
            .with_sequence_check(true)
            .read_all()
            .unwrap();
        let first = reference.records.len() - records.len();
        assert_eq!(records, reference.records[first..]);
    }
}
