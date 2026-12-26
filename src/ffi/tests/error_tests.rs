// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Every error path of the C interface: null handles and out-parameters, wrong handle types, invalid UTF-8,
//! malformed and invalid JSON, and the behaviour of the per-thread error slot.

use std::ffi::CString;
use std::os::raw::c_char;

use super::super::handle::{HandleKind, free_handle, new_handle};
use super::super::{SaritaBuffer, SaritaStatus, ffi_call};
use super::{C, SaritaCoreRng, free_rng, last_detail, last_message, new_rng};
use crate::algorithms::Xoshiro256StarStar;

/// A second handle kind, to pass where a generator is expected.
struct OtherHandle {
    _private: [u8; 0],
}

impl HandleKind for OtherHandle {
    type Value = Vec<u64>;
    const TAG: u32 = 0x00FF_0001;
    const NAME: &'static str = "OtherHandle";
}

fn from_json(text: &[u8]) -> (SaritaStatus, *mut SaritaCoreRng) {
    let c = CString::new(text).unwrap();
    let mut rng = std::ptr::null_mut();
    // SAFETY: valid NUL-terminated input and out-parameter.
    let status = unsafe { (C.rng_from_state_json)(c.as_ptr(), &raw mut rng) };
    (status, rng)
}

#[test]
fn null_handle_is_an_error_for_every_function() {
    let null: *mut SaritaCoreRng = std::ptr::null_mut();
    let (mut u, mut f, mut b, mut s) = (0_u64, 0_f64, SaritaBuffer::empty(), std::ptr::null_mut::<c_char>());
    // SAFETY: null handles are checked; the out-parameters are valid.
    let statuses = unsafe {
        [
            (C.rng_next_u64)(null, &raw mut u),
            (C.rng_next_f64)(null, &raw mut f),
            (C.rng_fill_f64)(null, 3, &raw mut b),
            (C.rng_fill_u64)(null, 3, &raw mut b),
            (C.rng_state_json)(null, &raw mut s),
        ]
    };
    for status in statuses {
        assert_eq!(status, SaritaStatus::NullPointer);
    }
    assert_eq!((C.last_error_code)(), SaritaStatus::NullPointer);
    assert!(last_message().unwrap().contains("SaritaCoreRng"));
    assert!(b.data.is_null() && s.is_null(), "nothing written on failure");
    // SAFETY: freeing null is a documented no-op.
    assert_eq!(unsafe { (C.rng_free)(null) }, SaritaStatus::Ok);
}

#[test]
fn null_out_parameter_is_an_error_and_does_not_advance_the_generator() {
    let rng = new_rng(5);
    let mut reference = Xoshiro256StarStar::new(5);
    // SAFETY: live handle; null out-parameters are checked.
    let statuses = unsafe {
        [
            (C.rng_next_u64)(rng, std::ptr::null_mut()),
            (C.rng_next_f64)(rng, std::ptr::null_mut()),
            (C.rng_fill_f64)(rng, 10, std::ptr::null_mut()),
            (C.rng_state_json)(rng, std::ptr::null_mut()),
            (C.rng_new)(1, std::ptr::null_mut()),
            (C.rng_from_state_json)(c"{}".as_ptr(), std::ptr::null_mut()),
        ]
    };
    for status in statuses {
        assert_eq!(status, SaritaStatus::NullPointer);
    }
    assert!(last_message().unwrap().contains("`out`"));
    let mut v = 0;
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_next_u64)(rng, &raw mut v) }, SaritaStatus::Ok);
    assert_eq!(v, reference.next_u64());
    free_rng(rng);
}

#[test]
fn wrong_handle_type_is_an_error_not_undefined_behaviour() {
    let other = new_handle::<OtherHandle>(vec![1, 2, 3]);
    let as_rng = other.cast::<SaritaCoreRng>();
    let mut v = 0;
    // SAFETY: `as_rng` points to a live handle of another kind; the tag check rejects it.
    assert_eq!(
        unsafe { (C.rng_next_u64)(as_rng, &raw mut v) },
        SaritaStatus::WrongHandleType
    );
    let detail = last_detail().unwrap();
    assert_eq!(detail["code"], "wrong_handle_type");
    assert_eq!(detail["expected"], "SaritaCoreRng");
    assert_eq!(detail["found_tag"], OtherHandle::TAG);
    // SAFETY: as above; the generator's free function must refuse it and free nothing.
    assert_eq!(unsafe { (C.rng_free)(as_rng) }, SaritaStatus::WrongHandleType);
    // SAFETY: freed once, with its own kind.
    assert!(unsafe { free_handle(other) }.is_ok());

    // Readable memory that is not a handle at all.
    let not_a_handle = Box::new([0x1234_5678_u64; 8]);
    let p = Box::into_raw(not_a_handle);
    // SAFETY: `p` is readable, aligned memory; the magic check rejects it.
    assert_eq!(
        unsafe { (C.rng_next_u64)(p.cast(), &raw mut v) },
        SaritaStatus::WrongHandleType
    );
    assert!(last_message().unwrap().contains("not a Sarita handle"));
    // Misaligned pointer: rejected before anything is read.
    let misaligned = p.wrapping_byte_add(1).cast::<SaritaCoreRng>();
    // SAFETY: as above.
    assert_eq!(
        unsafe { (C.rng_next_u64)(misaligned, &raw mut v) },
        SaritaStatus::WrongHandleType
    );
    assert!(last_message().unwrap().contains("misaligned"));
    // SAFETY: reclaiming the box leaked above.
    drop(unsafe { Box::from_raw(p) });
}

#[test]
fn invalid_utf8_input_is_an_error_with_the_byte_offset() {
    let (status, rng) = from_json(b"{\"schema\":1,\xff}");
    assert_eq!(status, SaritaStatus::InvalidUtf8);
    assert!(rng.is_null());
    let detail = last_detail().unwrap();
    assert_eq!(detail["code"], "invalid_utf8");
    assert_eq!(detail["argument"], "json");
    assert_eq!(detail["valid_up_to"], 12);
    let mut out = std::ptr::null_mut();
    // SAFETY: null input is checked.
    assert_eq!(
        unsafe { (C.rng_from_state_json)(std::ptr::null(), &raw mut out) },
        SaritaStatus::NullPointer
    );
}

#[test]
fn malformed_and_invalid_state_json_are_errors_with_details() {
    let (status, rng) = from_json(b"{\"schema\":1,");
    assert_eq!((status, rng.is_null()), (SaritaStatus::Parse, true));
    let detail = last_detail().unwrap();
    assert_eq!(
        (detail["schema"].clone(), detail["code"].clone()),
        (1.into(), "parse".into())
    );
    assert!(detail["line"].is_u64() && detail["column"].is_u64());

    let (status, _) = from_json(br#"{"schema":2,"kind":"xoshiro256starstar","state":[1,2,3,4]}"#);
    assert_eq!(status, SaritaStatus::InvalidArgument);
    assert_eq!(last_detail().unwrap()["field"], "schema");

    let (status, _) = from_json(br#"{"schema":1,"kind":"pcg","state":[1,2,3,4]}"#);
    assert_eq!(status, SaritaStatus::InvalidArgument);
    assert_eq!(last_detail().unwrap()["field"], "kind");

    let (status, _) = from_json(br#"{"schema":1,"kind":"xoshiro256starstar","state":[0,0,0,0]}"#);
    assert_eq!(status, SaritaStatus::InvalidArgument);
    let detail = last_detail().unwrap();
    assert_eq!(
        (detail["field"].clone(), detail["reason"].clone()),
        ("state".into(), "all_zero".into())
    );

    let (status, _) = from_json(br#"{"schema":1,"kind":"xoshiro256starstar","state":[1,2,3,4],"extra":0}"#);
    assert_eq!(status, SaritaStatus::Parse, "unknown fields are rejected");
}

#[test]
fn the_error_slot_is_cleared_by_the_next_call_but_not_by_readers_or_frees() {
    let (status, _) = from_json(b"not json");
    assert_eq!(status, SaritaStatus::Parse);
    // Reading the message and freeing it leaves the slot intact: the detail is still there.
    let message = last_message().unwrap();
    assert!(message.starts_with("generator state JSON"));
    assert_eq!(last_message().unwrap(), message);
    let mut empty = SaritaBuffer::empty();
    // SAFETY: freeing an empty buffer is a no-op.
    assert_eq!(unsafe { (C.buffer_free)(&raw mut empty) }, SaritaStatus::Ok);
    assert_eq!((C.abi_version)(), 1);
    assert!(last_detail().is_some());
    assert_eq!((C.last_error_code)(), SaritaStatus::Parse);
    // The next ordinary call clears it.
    let rng = new_rng(1);
    assert_eq!((C.last_error_code)(), SaritaStatus::Ok);
    assert!((C.last_error_message)().is_null());
    assert!((C.last_error_detail_json)().is_null());
    free_rng(rng);
}

#[test]
fn the_error_slot_is_per_thread() {
    let (status, _) = from_json(b"[");
    assert_eq!(status, SaritaStatus::Parse);
    let other = std::thread::spawn(|| ((C.last_error_code)(), last_message()))
        .join()
        .unwrap();
    assert_eq!(other, (SaritaStatus::Ok, None));
    assert_eq!((C.last_error_code)(), SaritaStatus::Parse);
}

#[test]
fn an_error_without_detail_has_a_message_but_no_detail_json() {
    let status = ffi_call(|| Err(super::super::FfiError::new(SaritaStatus::NotFound, "no such thing")));
    assert_eq!(status, SaritaStatus::NotFound);
    assert_eq!(last_message().as_deref(), Some("no such thing"));
    assert!(last_detail().is_none());
}
