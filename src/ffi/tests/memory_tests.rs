// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Ownership: every string and buffer returned is freed exactly once, checked with the counting allocator;
//! borrowed inputs; buffer edge cases.

use std::ffi::{CStr, c_void};

use super::super::{
    SaritaBuffer, SaritaBufferKind, SaritaStatus, borrow_slice, borrow_str, clear_last_error, owned_c_string,
};
use super::alloc_count::live;
use super::{C, free_rng, last_detail, last_message, new_rng, take_string};

#[test]
fn a_full_session_frees_everything_it_allocates() {
    clear_last_error();
    let before = live();
    let rng = new_rng(42);
    let mut b = SaritaBuffer::empty();
    // SAFETY: live handle, valid out-parameters; each result is freed once below.
    unsafe {
        assert_eq!((C.rng_fill_f64)(rng, 4096, &raw mut b), SaritaStatus::Ok);
        assert_eq!((C.buffer_free)(&raw mut b), SaritaStatus::Ok);
        assert_eq!((C.rng_fill_u64)(rng, 100, &raw mut b), SaritaStatus::Ok);
        assert_eq!((C.buffer_free)(&raw mut b), SaritaStatus::Ok);
        let mut s = std::ptr::null_mut();
        assert_eq!((C.rng_state_json)(rng, &raw mut s), SaritaStatus::Ok);
        (C.string_free)(s);
        assert_eq!((C.rng_next_u64)(rng, std::ptr::null_mut()), SaritaStatus::NullPointer);
    }
    assert!(last_message().is_some() && last_detail().is_none());
    free_rng(rng);
    assert_eq!(live(), before, "every handle, buffer, string and error is freed");
}

#[test]
fn freeing_a_buffer_twice_through_the_same_struct_is_a_no_op() {
    let before = live();
    for mut b in [
        SaritaBuffer::from_f64(vec![1.0, 2.0]),
        SaritaBuffer::from_u64(vec![7; 9]),
        SaritaBuffer::from_bytes(b"bytes".to_vec()),
    ] {
        // SAFETY: a buffer made by the interface, freed through the same struct twice.
        unsafe {
            assert_eq!((C.buffer_free)(&raw mut b), SaritaStatus::Ok);
            assert_eq!((C.buffer_free)(&raw mut b), SaritaStatus::Ok);
        }
    }
    assert_eq!(live(), before);
    // SAFETY: a null buffer pointer is ignored.
    assert_eq!(unsafe { (C.buffer_free)(std::ptr::null_mut()) }, SaritaStatus::Ok);
}

#[test]
fn a_bytes_buffer_holds_its_bytes() {
    let mut b = SaritaBuffer::from_bytes(vec![0, 1, 254, 255]);
    assert_eq!((b.len, b.kind), (4, SaritaBufferKind::Bytes as u32));
    // SAFETY: four bytes at `data`.
    assert_eq!(
        unsafe { std::slice::from_raw_parts(b.data.cast::<u8>(), b.len) },
        &[0, 1, 254, 255]
    );
    // SAFETY: freed once.
    assert_eq!(unsafe { (C.buffer_free)(&raw mut b) }, SaritaStatus::Ok);
    assert!(
        SaritaBuffer::from_bytes(Vec::new()).data.is_null(),
        "empty input gives the empty buffer"
    );
}

#[test]
fn a_buffer_with_a_corrupted_kind_is_refused_and_not_freed() {
    let mut storage = [0_u8; 4];
    let mut forged = SaritaBuffer {
        data: storage.as_mut_ptr().cast::<c_void>(),
        len: 4,
        kind: 99,
    };
    // SAFETY: an unknown kind is refused before anything is freed.
    assert_eq!(
        unsafe { (C.buffer_free)(&raw mut forged) },
        SaritaStatus::InvalidArgument
    );
    assert!(last_message().unwrap().contains("unknown buffer kind 99"));
    forged.kind = SaritaBufferKind::Empty as u32;
    // SAFETY: an empty kind with data is refused before anything is freed.
    assert_eq!(
        unsafe { (C.buffer_free)(&raw mut forged) },
        SaritaStatus::InvalidArgument
    );
    assert_eq!(storage, [0; 4]);
}

#[test]
fn owned_strings_replace_interior_nul_and_free_once() {
    let before = live();
    let p = owned_c_string("a\0b");
    // SAFETY: NUL-terminated string just made.
    assert_eq!(unsafe { CStr::from_ptr(p) }.to_str().unwrap(), "a\u{FFFD}b");
    assert_eq!(take_string(p).unwrap(), "a\u{FFFD}b");
    // SAFETY: null is ignored.
    unsafe { (C.string_free)(std::ptr::null_mut()) };
    assert_eq!(live(), before);
}

#[test]
fn borrowed_strings_and_slices_are_checked() {
    // SAFETY: valid, null and invalid inputs; each is checked.
    unsafe {
        assert_eq!(borrow_str(c"héllo".as_ptr(), "s").unwrap(), "héllo");
        assert_eq!(
            borrow_str(std::ptr::null(), "s").unwrap_err().code,
            SaritaStatus::NullPointer
        );
        let bad = [0x61_u8, 0xC3, 0x28, 0];
        let e = borrow_str(bad.as_ptr().cast(), "s").unwrap_err();
        assert_eq!(
            (e.code, e.detail.unwrap()["valid_up_to"].as_u64()),
            (SaritaStatus::InvalidUtf8, Some(1))
        );

        let xs = [1.5_f64, 2.5];
        assert_eq!(borrow_slice(xs.as_ptr(), 2, "xs").unwrap(), &xs);
        assert!(borrow_slice::<f64>(std::ptr::null(), 0, "xs").unwrap().is_empty());
        assert_eq!(
            borrow_slice::<f64>(std::ptr::null(), 1, "xs").unwrap_err().code,
            SaritaStatus::NullPointer
        );
        let misaligned = xs.as_ptr().wrapping_byte_add(1);
        assert_eq!(
            borrow_slice(misaligned, 1, "xs").unwrap_err().code,
            SaritaStatus::InvalidArgument
        );
        assert_eq!(
            borrow_slice(xs.as_ptr(), usize::MAX / 4, "xs").unwrap_err().code,
            SaritaStatus::InvalidArgument
        );
    }
}

#[test]
fn an_impossible_fill_is_allocation_failed_and_does_not_advance() {
    let rng = new_rng(2);
    let mut b = SaritaBuffer::empty();
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(
        unsafe { (C.rng_fill_f64)(rng, usize::MAX, &raw mut b) },
        SaritaStatus::AllocationFailed
    );
    assert!(b.data.is_null());
    let mut v = 0;
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_next_u64)(rng, &raw mut v) }, SaritaStatus::Ok);
    assert_eq!(v, crate::algorithms::Xoshiro256StarStar::new(2).next_u64());
    free_rng(rng);
}
