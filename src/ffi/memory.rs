// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Ownership across the boundary: owned strings and buffers returned to the caller, borrowed inputs, and
//! out-parameters.
//!
//! - A string returned by Rust (`char *`) is owned by the caller until it passes it to `sarita_string_free`, once.
//! - A [`SaritaBuffer`] returned by Rust is owned by the caller until it passes its address to
//!   `sarita_buffer_free`, which frees the storage and resets the struct to the empty buffer, so a second free of
//!   the same struct is a harmless no-op.
//! - Input strings and slices are borrowed for the duration of the call only.

use std::ffi::{CStr, CString, c_void};
use std::os::raw::c_char;

use super::barrier::catch_or;
use super::error_slot::set_last_error;
use super::status::{FfiError, FfiResult, SaritaStatus};

/// Element type of a [`SaritaBuffer`] (the value of its `kind` field).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaritaBufferKind {
    /// No storage: `data` is null and `len` is 0.
    Empty = 0,
    /// `data` points to `len` values of type `double`.
    F64 = 1,
    /// `data` points to `len` values of type `uint64_t`.
    U64 = 2,
    /// `data` points to `len` bytes.
    Bytes = 3,
}

impl SaritaBufferKind {
    fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Empty),
            1 => Some(Self::F64),
            2 => Some(Self::U64),
            3 => Some(Self::Bytes),
            _ => None,
        }
    }
}

/// A Rust-owned contiguous series returned to the caller (F5): `len` elements of the type named by `kind` (a
/// `SaritaBufferKind` value) at `data`. Read it or copy it, then free it once with `sarita_buffer_free`.
///
/// An empty series has `data == NULL`, `len == 0` and `kind == SARITA_BUFFER_KIND_EMPTY`.
#[repr(C)]
#[derive(Debug)]
pub struct SaritaBuffer {
    /// First element, or null for an empty buffer.
    pub data: *mut c_void,
    /// Number of elements (not bytes).
    pub len: usize,
    /// Element type: a `SaritaBufferKind` value.
    pub kind: u32,
}

impl SaritaBuffer {
    /// The empty buffer.
    pub const fn empty() -> Self {
        Self {
            data: std::ptr::null_mut(),
            len: 0,
            kind: SaritaBufferKind::Empty as u32,
        }
    }

    /// Takes ownership of a series of `f64`.
    pub fn from_f64(values: Vec<f64>) -> Self {
        Self::from_vec(values, SaritaBufferKind::F64)
    }

    /// Takes ownership of a series of `u64`.
    pub fn from_u64(values: Vec<u64>) -> Self {
        Self::from_vec(values, SaritaBufferKind::U64)
    }

    /// Takes ownership of bytes.
    pub fn from_bytes(values: Vec<u8>) -> Self {
        Self::from_vec(values, SaritaBufferKind::Bytes)
    }

    fn from_vec<T>(values: Vec<T>, kind: SaritaBufferKind) -> Self {
        if values.is_empty() {
            return Self::empty();
        }
        let len = values.len();
        let data = Box::into_raw(values.into_boxed_slice()).cast::<T>().cast::<c_void>();
        Self {
            data,
            len,
            kind: kind as u32,
        }
    }
}

/// Reserves exactly `n` elements, turning an impossible or failed allocation into
/// [`SaritaStatus::AllocationFailed`] instead of an abort.
pub(crate) fn try_vec<T>(n: usize) -> FfiResult<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|e| {
        FfiError::new(
            SaritaStatus::AllocationFailed,
            format!("cannot allocate {n} elements: {e}"),
        )
        .with_detail(serde_json::json!({ "elements": n }))
    })?;
    Ok(v)
}

/// Copies `s` into a new owned C string for the caller (freed with `sarita_string_free`). An interior NUL, which
/// a C string cannot hold, is replaced by U+FFFD.
pub fn owned_c_string(s: &str) -> *mut c_char {
    let c = CString::new(s).unwrap_or_else(|_| {
        let cleaned = s.replace('\0', "\u{FFFD}");
        CString::new(cleaned).unwrap_or_default()
    });
    c.into_raw()
}

/// Frees a string returned by any Sarita function. Null is ignored. Does not touch the error slot.
///
/// # Safety
/// `ptr` must be null or a string returned by a Sarita function and not freed before.
pub unsafe extern "C" fn sarita_string_free(ptr: *mut c_char) {
    catch_or((), || {
        if !ptr.is_null() {
            // SAFETY: the caller guarantees `ptr` came from `CString::into_raw` in `owned_c_string` and is freed once.
            drop(unsafe { CString::from_raw(ptr) });
        }
    });
}

/// Frees the storage of a buffer returned by any Sarita function and resets `*buffer` to the empty buffer. A null
/// `buffer` or an empty buffer is ignored. An unknown `kind` returns `SARITA_STATUS_INVALID_ARGUMENT` and frees
/// nothing. Does not clear the error slot (it sets it only on failure).
///
/// # Safety
/// `buffer` must be null or point to a `SaritaBuffer` returned by a Sarita function (or already reset by this
/// function), whose fields the caller has not changed.
pub unsafe extern "C" fn sarita_buffer_free(buffer: *mut SaritaBuffer) -> SaritaStatus {
    catch_or(SaritaStatus::Panic, || {
        if buffer.is_null() {
            return SaritaStatus::Ok;
        }
        // SAFETY: non-null; the caller guarantees it points to a valid, exclusively accessible `SaritaBuffer`.
        let b = unsafe { &mut *buffer };
        let Some(kind) = SaritaBufferKind::from_raw(b.kind) else {
            set_last_error(FfiError::invalid_argument(format!("unknown buffer kind {}", b.kind)));
            return SaritaStatus::InvalidArgument;
        };
        if b.data.is_null() {
            *b = SaritaBuffer::empty();
            return SaritaStatus::Ok;
        }
        // The caller guarantees `data`/`len`/`kind` are unchanged from `from_vec`, which leaked a `Box<[T]>` of
        // exactly `len` elements of the type named by `kind`.
        match kind {
            SaritaBufferKind::Empty => {
                set_last_error(FfiError::invalid_argument("empty-kind buffer with non-null data"));
                return SaritaStatus::InvalidArgument;
            }
            // SAFETY: `kind` is F64, so `data` is a leaked `Box<[f64]>` of `len` elements (see above).
            SaritaBufferKind::F64 => drop(unsafe { reclaim::<f64>(b) }),
            // SAFETY: `kind` is U64, so `data` is a leaked `Box<[u64]>` of `len` elements (see above).
            SaritaBufferKind::U64 => drop(unsafe { reclaim::<u64>(b) }),
            // SAFETY: `kind` is Bytes, so `data` is a leaked `Box<[u8]>` of `len` elements (see above).
            SaritaBufferKind::Bytes => drop(unsafe { reclaim::<u8>(b) }),
        }
        *b = SaritaBuffer::empty();
        SaritaStatus::Ok
    })
}

/// # Safety
/// `b.data` must be a leaked `Box<[T]>` of `b.len` elements.
unsafe fn reclaim<T>(b: &SaritaBuffer) -> Box<[T]> {
    let slice = std::ptr::slice_from_raw_parts_mut(b.data.cast::<T>(), b.len);
    // SAFETY: guaranteed by the caller of `reclaim`.
    unsafe { Box::from_raw(slice) }
}

/// Borrows a NUL-terminated UTF-8 input string for the duration of the call.
///
/// # Errors
/// [`SaritaStatus::NullPointer`] for null, [`SaritaStatus::InvalidUtf8`] (with the byte offset in the detail)
/// for invalid UTF-8.
///
/// # Safety
/// `ptr` must be null or point to a NUL-terminated string that stays valid and unchanged for `'a`.
pub unsafe fn borrow_str<'a>(ptr: *const c_char, what: &str) -> FfiResult<&'a str> {
    if ptr.is_null() {
        return Err(FfiError::null(what));
    }
    // SAFETY: non-null; the caller guarantees NUL termination and validity for `'a`.
    let bytes = unsafe { CStr::from_ptr(ptr) };
    bytes.to_str().map_err(|e| {
        FfiError::new(
            SaritaStatus::InvalidUtf8,
            format!("`{what}` is not valid UTF-8 (byte {})", e.valid_up_to()),
        )
        .with_detail(serde_json::json!({ "argument": what, "valid_up_to": e.valid_up_to() }))
    })
}

/// Borrows an input slice of `len` elements for the duration of the call. `len == 0` gives an empty slice whatever
/// `ptr` is.
///
/// # Errors
/// [`SaritaStatus::NullPointer`] for a null `ptr` with `len > 0`; [`SaritaStatus::InvalidArgument`] for a
/// misaligned pointer or a length whose byte size exceeds `isize::MAX`.
///
/// # Safety
/// For `len > 0`, `ptr` must point to `len` initialised elements that stay valid and unchanged for `'a`.
pub unsafe fn borrow_slice<'a, T>(ptr: *const T, len: usize, what: &str) -> FfiResult<&'a [T]> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(FfiError::null(what));
    }
    if !ptr.is_aligned() {
        return Err(FfiError::invalid_argument(format!(
            "`{what}` is not aligned for its element type"
        )));
    }
    if len
        .checked_mul(std::mem::size_of::<T>())
        .is_none_or(|bytes| bytes > isize::MAX as usize)
    {
        return Err(FfiError::invalid_argument(format!(
            "`{what}` length {len} is too large"
        )));
    }
    // SAFETY: non-null, aligned, size checked; the caller guarantees `len` initialised elements valid for `'a`.
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

/// Checks an out-parameter before any work is done.
///
/// # Errors
/// [`SaritaStatus::NullPointer`] if `out` is null.
pub fn check_out<T>(out: *mut T, what: &str) -> FfiResult<()> {
    if out.is_null() {
        Err(FfiError::null(what))
    } else {
        Ok(())
    }
}

/// Writes `value` to an out-parameter (which may be uninitialised; the old contents are not dropped).
///
/// # Errors
/// [`SaritaStatus::NullPointer`] if `out` is null; `value` is then dropped.
///
/// # Safety
/// `out` must be null or valid for a write of `T` and suitably aligned.
pub unsafe fn write_out<T>(out: *mut T, value: T, what: &str) -> FfiResult<()> {
    check_out(out, what)?;
    // SAFETY: non-null; the caller guarantees validity and alignment for a write of `T`.
    unsafe { out.write(value) };
    Ok(())
}
