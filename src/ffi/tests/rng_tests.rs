// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! The generator through the C interface: same values as the Rust API, the published known answers, state JSON.

use std::ffi::CString;

use super::super::{ABI_VERSION, SaritaBuffer, SaritaBufferKind, SaritaStatus};
use super::{C, free_rng, new_rng, take_string};
use crate::algorithms::Xoshiro256StarStar;

fn next_u64(rng: *mut super::SaritaCoreRng) -> u64 {
    let mut v = 0;
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_next_u64)(rng, &raw mut v) }, SaritaStatus::Ok);
    v
}

fn next_f64(rng: *mut super::SaritaCoreRng) -> f64 {
    let mut v = f64::NAN;
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_next_f64)(rng, &raw mut v) }, SaritaStatus::Ok);
    v
}

/// Copies an `f64` or `u64` buffer and frees it through the C interface.
fn take_buffer<T: Copy>(mut b: SaritaBuffer, kind: SaritaBufferKind) -> Vec<T> {
    let out = if b.len == 0 {
        assert!(b.data.is_null());
        assert_eq!(b.kind, SaritaBufferKind::Empty as u32);
        Vec::new()
    } else {
        assert_eq!(b.kind, kind as u32);
        // SAFETY: a non-empty buffer of `kind` holds `len` elements of `T`.
        unsafe { std::slice::from_raw_parts(b.data.cast::<T>(), b.len) }.to_vec()
    };
    // SAFETY: freed once.
    assert_eq!(unsafe { (C.buffer_free)(&raw mut b) }, SaritaStatus::Ok);
    assert!(
        b.data.is_null() && b.len == 0 && b.kind == SaritaBufferKind::Empty as u32,
        "reset after free"
    );
    out
}

#[test]
fn abi_version_is_the_constant() {
    assert_eq!((C.abi_version)(), ABI_VERSION);
    assert_eq!(ABI_VERSION, 1);
}

#[test]
fn values_through_the_c_interface_equal_the_rust_api() {
    for seed in [0, 1, 42, 0xDEAD_BEEF, u64::MAX] {
        let mut reference = Xoshiro256StarStar::new(seed);
        let rng = new_rng(seed);
        for _ in 0..100 {
            assert_eq!(next_u64(rng), reference.next_u64());
            assert_eq!(next_f64(rng).to_bits(), reference.next_f64().to_bits());
        }
        let mut b = SaritaBuffer::empty();
        // SAFETY: live handle, valid out-parameter.
        assert_eq!(unsafe { (C.rng_fill_f64)(rng, 1000, &raw mut b) }, SaritaStatus::Ok);
        let fs: Vec<f64> = take_buffer(b, SaritaBufferKind::F64);
        assert_eq!(fs.len(), 1000);
        for f in fs {
            assert_eq!(f.to_bits(), reference.next_f64().to_bits());
        }
        let mut b = SaritaBuffer::empty();
        // SAFETY: live handle, valid out-parameter.
        assert_eq!(unsafe { (C.rng_fill_u64)(rng, 333, &raw mut b) }, SaritaStatus::Ok);
        let us: Vec<u64> = take_buffer(b, SaritaBufferKind::U64);
        assert_eq!(us, (0..333).map(|_| reference.next_u64()).collect::<Vec<_>>());
        assert_eq!(
            next_u64(rng),
            reference.next_u64(),
            "fill advanced the generator by exactly n"
        );
        free_rng(rng);
    }
}

#[test]
fn fill_zero_gives_the_empty_buffer_and_does_not_advance() {
    let rng = new_rng(7);
    let mut reference = Xoshiro256StarStar::new(7);
    let mut b = SaritaBuffer::empty();
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_fill_f64)(rng, 0, &raw mut b) }, SaritaStatus::Ok);
    assert!(take_buffer::<f64>(b, SaritaBufferKind::F64).is_empty());
    assert_eq!(next_u64(rng), reference.next_u64());
    free_rng(rng);
}

#[test]
fn known_answers_for_state_1_2_3_4_through_state_json() {
    // The reference vector of xoshiro256** for state (1, 2, 3, 4), as in `tests/xoshiro_known_answer_tests.rs`.
    let json = CString::new(r#"{"schema":1,"kind":"xoshiro256starstar","state":[1,2,3,4]}"#).unwrap();
    let mut rng = std::ptr::null_mut();
    // SAFETY: valid NUL-terminated input and out-parameter.
    assert_eq!(
        unsafe { (C.rng_from_state_json)(json.as_ptr(), &raw mut rng) },
        SaritaStatus::Ok
    );
    for expected in [11520_u64, 0, 1509978240, 1215971899390074240] {
        assert_eq!(next_u64(rng), expected);
    }
    free_rng(rng);
}

#[test]
fn state_json_round_trips_and_continues_the_sequence() {
    let rng = new_rng(42);
    for _ in 0..17 {
        next_u64(rng);
    }
    let mut text = std::ptr::null_mut();
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_state_json)(rng, &raw mut text) }, SaritaStatus::Ok);
    let text = take_string(text).expect("state JSON");
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(parsed["schema"], 1);
    assert_eq!(parsed["kind"], "xoshiro256starstar");
    let mut reference = Xoshiro256StarStar::new(42);
    for _ in 0..17 {
        reference.next_u64();
    }
    let (s0, s1, s2, s3) = reference.state();
    assert_eq!(
        parsed["state"],
        serde_json::json!([s0, s1, s2, s3]),
        "full u64 words, exactly"
    );

    let c_text = CString::new(text).unwrap();
    let mut copy = std::ptr::null_mut();
    // SAFETY: valid NUL-terminated input and out-parameter.
    assert_eq!(
        unsafe { (C.rng_from_state_json)(c_text.as_ptr(), &raw mut copy) },
        SaritaStatus::Ok
    );
    for _ in 0..50 {
        let expected = reference.next_u64();
        assert_eq!(next_u64(rng), expected);
        assert_eq!(next_u64(copy), expected);
    }
    free_rng(rng);
    free_rng(copy);
}
