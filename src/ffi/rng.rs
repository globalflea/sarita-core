// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Core's C surface: the seeded generator ([`Xoshiro256StarStar`]) as an opaque handle.
//!
//! Small on purpose: it exists to prove every shared helper end to end (handles, scalars through out-parameters,
//! owned buffers and strings, borrowed UTF-8 input, JSON with a `schema` field, error codes and details).
//!
//! State JSON (schema 1): `{"schema":1,"kind":"xoshiro256starstar","state":[s0,s1,s2,s3]}` with the four state words
//! as JSON integers (full `u64` range; decode them as unsigned 64-bit integers).

use std::os::raw::c_char;

use serde::{Deserialize, Serialize};

use super::barrier::ffi_call;
use super::handle::{HandleKind, free_handle, new_handle, with_handle};
use super::memory::{SaritaBuffer, borrow_str, check_out, owned_c_string, try_vec, write_out};
use super::status::{FfiError, FfiResult, SaritaStatus};
use crate::algorithms::Xoshiro256StarStar;

/// Opaque handle to a seeded `Xoshiro256**` generator. Created with `sarita_core_rng_new` or
/// `sarita_core_rng_from_state_json`, freed with `sarita_core_rng_free`.
pub struct SaritaCoreRng {
    _private: [u8; 0],
}

impl HandleKind for SaritaCoreRng {
    type Value = Xoshiro256StarStar;
    const TAG: u32 = 0x0001_0001;
    const NAME: &'static str = "SaritaCoreRng";
}

/// Schema version of the generator state JSON.
pub const RNG_STATE_SCHEMA: u32 = 1;
const RNG_KIND: &str = "xoshiro256starstar";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RngState {
    schema: u32,
    kind: String,
    state: [u64; 4],
}

fn rng_from_state_json(text: &str) -> FfiResult<Xoshiro256StarStar> {
    let parsed: RngState = serde_json::from_str(text).map_err(|e| {
        FfiError::new(SaritaStatus::Parse, format!("generator state JSON: {e}"))
            .with_detail(serde_json::json!({ "line": e.line(), "column": e.column() }))
    })?;
    if parsed.schema != RNG_STATE_SCHEMA {
        return Err(
            FfiError::invalid_argument(format!("unsupported generator state schema {}", parsed.schema)).with_detail(
                serde_json::json!({ "field": "schema", "expected": RNG_STATE_SCHEMA, "found": parsed.schema }),
            ),
        );
    }
    if parsed.kind != RNG_KIND {
        return Err(
            FfiError::invalid_argument(format!("unknown generator kind `{}`", parsed.kind))
                .with_detail(serde_json::json!({ "field": "kind", "expected": RNG_KIND, "found": parsed.kind })),
        );
    }
    let [s0, s1, s2, s3] = parsed.state;
    Xoshiro256StarStar::try_from_state(s0, s1, s2, s3).ok_or_else(|| {
        FfiError::invalid_argument("the all-zero generator state is not allowed")
            .with_detail(serde_json::json!({ "field": "state", "reason": "all_zero" }))
    })
}

/// Creates a generator seeded through SplitMix64 (same sequence as `Xoshiro256StarStar::new(seed)` in Rust).
///
/// # Safety
/// `out` must be null or valid for writing one pointer.
pub unsafe extern "C" fn sarita_core_rng_new(seed: u64, out: *mut *mut SaritaCoreRng) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, new_handle::<SaritaCoreRng>(Xoshiro256StarStar::new(seed)), "out") }
    })
}

/// Creates a generator from state JSON (schema 1, as returned by `sarita_core_rng_state_json`).
///
/// Errors: null pointers; invalid UTF-8; `SARITA_STATUS_PARSE` for malformed JSON (detail: `line`, `column`);
/// `SARITA_STATUS_INVALID_ARGUMENT` for another schema or kind, or the all-zero state (detail: `field`).
///
/// # Safety
/// `json` must be null or a NUL-terminated string; `out` must be null or valid for writing one pointer.
pub unsafe extern "C" fn sarita_core_rng_from_state_json(
    json: *const c_char,
    out: *mut *mut SaritaCoreRng,
) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        // SAFETY: the caller guarantees `json` is null or NUL-terminated and valid during the call.
        let text = unsafe { borrow_str(json, "json") }?;
        let rng = rng_from_state_json(text)?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, new_handle::<SaritaCoreRng>(rng), "out") }
    })
}

/// Draws the next `uint64_t` into `*out`.
///
/// # Safety
/// `rng` must be null or a live generator handle; `out` must be null or valid for writing.
pub unsafe extern "C" fn sarita_core_rng_next_u64(rng: *mut SaritaCoreRng, out: *mut u64) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        // SAFETY: the caller guarantees `rng` is null or a handle; `with_handle` checks it.
        let value = unsafe { with_handle(rng, |g| Ok(g.next_u64())) }?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, value, "out") }
    })
}

/// Draws the next `double` in `[0, 1)` into `*out` (the top 53 bits of the next `uint64_t` times 2^-53).
///
/// # Safety
/// `rng` must be null or a live generator handle; `out` must be null or valid for writing.
pub unsafe extern "C" fn sarita_core_rng_next_f64(rng: *mut SaritaCoreRng, out: *mut f64) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        // SAFETY: the caller guarantees `rng` is null or a handle; `with_handle` checks it.
        let value = unsafe { with_handle(rng, |g| Ok(g.next_f64())) }?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, value, "out") }
    })
}

/// Draws `n` doubles (as `next_f64`) into a new buffer of kind `SARITA_BUFFER_KIND_F64` written to `*out`; free it
/// with `sarita_buffer_free`. `n == 0` gives the empty buffer. If the storage cannot be allocated the generator is
/// not advanced.
///
/// # Safety
/// `rng` must be null or a live generator handle; `out` must be null or valid for writing a `SaritaBuffer`.
pub unsafe extern "C" fn sarita_core_rng_fill_f64(
    rng: *mut SaritaCoreRng,
    n: usize,
    out: *mut SaritaBuffer,
) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        let mut values = try_vec::<f64>(n)?;
        // SAFETY: the caller guarantees `rng` is null or a handle; `with_handle` checks it.
        unsafe {
            with_handle(rng, |g| {
                values.extend((0..n).map(|_| g.next_f64()));
                Ok(())
            })
        }?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, SaritaBuffer::from_f64(values), "out") }
    })
}

/// Draws `n` `uint64_t` values into a new buffer of kind `SARITA_BUFFER_KIND_U64` written to `*out`; free it with
/// `sarita_buffer_free`.
///
/// # Safety
/// `rng` must be null or a live generator handle; `out` must be null or valid for writing a `SaritaBuffer`.
pub unsafe extern "C" fn sarita_core_rng_fill_u64(
    rng: *mut SaritaCoreRng,
    n: usize,
    out: *mut SaritaBuffer,
) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        let mut values = try_vec::<u64>(n)?;
        // SAFETY: the caller guarantees `rng` is null or a handle; `with_handle` checks it.
        unsafe {
            with_handle(rng, |g| {
                values.extend((0..n).map(|_| g.next_u64()));
                Ok(())
            })
        }?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, SaritaBuffer::from_u64(values), "out") }
    })
}

/// Writes the generator's state as JSON (schema 1) to `*out` as an owned string; free it with
/// `sarita_string_free`. Feeding it to `sarita_core_rng_from_state_json` continues the same sequence.
///
/// # Safety
/// `rng` must be null or a live generator handle; `out` must be null or valid for writing one pointer.
pub unsafe extern "C" fn sarita_core_rng_state_json(rng: *mut SaritaCoreRng, out: *mut *mut c_char) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        // SAFETY: the caller guarantees `rng` is null or a handle; `with_handle` checks it.
        let (s0, s1, s2, s3) = unsafe { with_handle(rng, |g| Ok(g.state())) }?;
        let state = RngState {
            schema: RNG_STATE_SCHEMA,
            kind: RNG_KIND.to_string(),
            state: [s0, s1, s2, s3],
        };
        let text = serde_json::to_string(&state)
            .map_err(|e| FfiError::new(SaritaStatus::Execution, format!("serialising generator state: {e}")))?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, owned_c_string(&text), "out") }
    })
}

/// Frees a generator. Null is a no-op. Fails (freeing nothing) for a handle of another type or one in use by
/// another caller. A poisoned generator can be freed.
///
/// # Safety
/// `rng` must be null or a live generator handle; it must not be used after a successful free.
pub unsafe extern "C" fn sarita_core_rng_free(rng: *mut SaritaCoreRng) -> SaritaStatus {
    // SAFETY: the caller guarantees `rng` is null or a handle; `free_handle` checks it.
    ffi_call(|| unsafe { free_handle(rng) })
}
