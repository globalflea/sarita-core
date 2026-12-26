// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tests of the C interface, calling every function through a function pointer of its exact C type (`unsafe
//! extern "C" fn(..)`), as C and Swift will.
//!
//! Ownership is checked with a counting allocator (live allocations per thread) because Miri is not available on
//! this toolchain; see `alloc_count`.

mod alloc_count;
mod cancel_tests;
mod error_tests;
mod handle_tests;
mod memory_tests;
mod rng_tests;

use std::os::raw::c_char;

use super::rng::{
    SaritaCoreRng, sarita_core_rng_fill_f64, sarita_core_rng_fill_u64, sarita_core_rng_free,
    sarita_core_rng_from_state_json, sarita_core_rng_new, sarita_core_rng_next_f64, sarita_core_rng_next_u64,
    sarita_core_rng_state_json,
};
use super::{
    SaritaBuffer, SaritaStatus, sarita_abi_version, sarita_buffer_free, sarita_last_error_code,
    sarita_last_error_detail_json, sarita_last_error_message, sarita_string_free,
};

/// The C interface as function pointers of their C types: a signature change breaks this table at compile time.
pub(super) struct Api {
    pub abi_version: extern "C" fn() -> u32,
    pub last_error_code: extern "C" fn() -> SaritaStatus,
    pub last_error_message: extern "C" fn() -> *mut c_char,
    pub last_error_detail_json: extern "C" fn() -> *mut c_char,
    pub string_free: unsafe extern "C" fn(*mut c_char),
    pub buffer_free: unsafe extern "C" fn(*mut SaritaBuffer) -> SaritaStatus,
    pub rng_new: unsafe extern "C" fn(u64, *mut *mut SaritaCoreRng) -> SaritaStatus,
    pub rng_from_state_json: unsafe extern "C" fn(*const c_char, *mut *mut SaritaCoreRng) -> SaritaStatus,
    pub rng_next_u64: unsafe extern "C" fn(*mut SaritaCoreRng, *mut u64) -> SaritaStatus,
    pub rng_next_f64: unsafe extern "C" fn(*mut SaritaCoreRng, *mut f64) -> SaritaStatus,
    pub rng_fill_f64: unsafe extern "C" fn(*mut SaritaCoreRng, usize, *mut SaritaBuffer) -> SaritaStatus,
    pub rng_fill_u64: unsafe extern "C" fn(*mut SaritaCoreRng, usize, *mut SaritaBuffer) -> SaritaStatus,
    pub rng_state_json: unsafe extern "C" fn(*mut SaritaCoreRng, *mut *mut c_char) -> SaritaStatus,
    pub rng_free: unsafe extern "C" fn(*mut SaritaCoreRng) -> SaritaStatus,
}

pub(super) const C: Api = Api {
    abi_version: sarita_abi_version,
    last_error_code: sarita_last_error_code,
    last_error_message: sarita_last_error_message,
    last_error_detail_json: sarita_last_error_detail_json,
    string_free: sarita_string_free,
    buffer_free: sarita_buffer_free,
    rng_new: sarita_core_rng_new,
    rng_from_state_json: sarita_core_rng_from_state_json,
    rng_next_u64: sarita_core_rng_next_u64,
    rng_next_f64: sarita_core_rng_next_f64,
    rng_fill_f64: sarita_core_rng_fill_f64,
    rng_fill_u64: sarita_core_rng_fill_u64,
    rng_state_json: sarita_core_rng_state_json,
    rng_free: sarita_core_rng_free,
};

/// Takes an owned C string returned by the interface: copies it and frees it exactly once.
pub(super) fn take_string(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: non-null strings returned by the interface are NUL-terminated and owned by us.
    let s = unsafe { std::ffi::CStr::from_ptr(ptr) }
        .to_str()
        .expect("UTF-8")
        .to_string();
    // SAFETY: freed once, here.
    unsafe { (C.string_free)(ptr) };
    Some(s)
}

/// The calling thread's last error message (freed after copying).
pub(super) fn last_message() -> Option<String> {
    take_string((C.last_error_message)())
}

/// The calling thread's last error detail, parsed.
pub(super) fn last_detail() -> Option<serde_json::Value> {
    take_string((C.last_error_detail_json)()).map(|s| serde_json::from_str(&s).expect("detail is JSON"))
}

/// Creates a generator through the C interface.
pub(super) fn new_rng(seed: u64) -> *mut SaritaCoreRng {
    let mut rng = std::ptr::null_mut();
    // SAFETY: `rng` is a valid out-parameter.
    assert_eq!(unsafe { (C.rng_new)(seed, &raw mut rng) }, SaritaStatus::Ok);
    assert!(!rng.is_null());
    rng
}

/// Frees a generator through the C interface, asserting success.
pub(super) fn free_rng(rng: *mut SaritaCoreRng) {
    // SAFETY: `rng` is a live handle, freed once.
    assert_eq!(unsafe { (C.rng_free)(rng) }, SaritaStatus::Ok);
}
