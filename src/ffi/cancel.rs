// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! The cancel token: a flag one thread sets while a long call on another thread, that was given the token, polls it.
//!
//! It is the one exception to "one caller per handle" (F7): every token function uses the handle through
//! [`with_shared_handle`], which does not take the in-use flag, so `sarita_cancel_token_cancel` from a UI thread
//! never finds the token busy while an exploration holds it. Its value is a single atomic, so concurrent use is safe.
//! `sarita_cancel_token_free` refuses with `SARITA_STATUS_HANDLE_BUSY` while a call holds the token; free it after
//! every call that was given it has returned.
//!
//! Domain calls take a `SaritaCancelToken *` (NULL: not cancellable) and read it through [`with_cancel_token`].

use std::sync::atomic::{AtomicBool, Ordering};

use super::barrier::ffi_call;
use super::handle::{HandleKind, free_handle, new_handle, with_shared_handle};
use super::memory::{check_out, write_out};
use super::status::{FfiResult, SaritaStatus};

/// Opaque cancel token. Created with `sarita_cancel_token_new`, freed with `sarita_cancel_token_free`. Unlike
/// other handles it may be used from several threads at once.
pub struct SaritaCancelToken {
    _private: [u8; 0],
}

impl HandleKind for SaritaCancelToken {
    type Value = AtomicBool;
    const TAG: u32 = 0x0001_0002;
    const NAME: &'static str = "SaritaCancelToken";
}

/// Creates a token, not cancelled, and writes it to `*out`. Free it with `sarita_cancel_token_free`.
///
/// # Safety
/// `out` must be null or valid for writing one pointer.
pub unsafe extern "C" fn sarita_cancel_token_new(out: *mut *mut SaritaCancelToken) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        let token = new_handle::<SaritaCancelToken>(AtomicBool::new(false));
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, token, "out") }
    })
}

/// Marks the token cancelled. Any thread, also while a call that was given the token is running; that call stops at
/// its next check and reports that it was cancelled.
///
/// # Safety
/// `token` must be null or a live token.
pub unsafe extern "C" fn sarita_cancel_token_cancel(token: *mut SaritaCancelToken) -> SaritaStatus {
    ffi_call(|| {
        // SAFETY: the caller guarantees `token` is null or a handle; `with_shared_handle` checks it.
        unsafe {
            with_shared_handle(token, |flag| {
                flag.store(true, Ordering::SeqCst);
                Ok(())
            })
        }
    })
}

/// Writes whether the token is cancelled to `*out`.
///
/// # Safety
/// `token` must be null or a live token; `out` must be null or valid for writing.
pub unsafe extern "C" fn sarita_cancel_token_is_cancelled(
    token: *mut SaritaCancelToken,
    out: *mut bool,
) -> SaritaStatus {
    ffi_call(|| {
        check_out(out, "out")?;
        // SAFETY: the caller guarantees `token` is null or a handle; `with_shared_handle` checks it.
        let cancelled = unsafe { with_shared_handle(token, |flag| Ok(flag.load(Ordering::SeqCst))) }?;
        // SAFETY: checked non-null; the caller guarantees it is writable.
        unsafe { write_out(out, cancelled, "out") }
    })
}

/// Clears the token, so it can be given to another call.
///
/// # Safety
/// `token` must be null or a live token.
pub unsafe extern "C" fn sarita_cancel_token_reset(token: *mut SaritaCancelToken) -> SaritaStatus {
    ffi_call(|| {
        // SAFETY: the caller guarantees `token` is null or a handle; `with_shared_handle` checks it.
        unsafe {
            with_shared_handle(token, |flag| {
                flag.store(false, Ordering::SeqCst);
                Ok(())
            })
        }
    })
}

/// Frees a token. NULL is a no-op. `SARITA_STATUS_HANDLE_BUSY` (nothing freed) while a call that was given the
/// token is running.
///
/// # Safety
/// `token` must be null or a live token; it must not be used after a successful free.
pub unsafe extern "C" fn sarita_cancel_token_free(token: *mut SaritaCancelToken) -> SaritaStatus {
    // SAFETY: the caller guarantees `token` is null or a handle; `free_handle` checks it.
    ffi_call(|| unsafe { free_handle(token) })
}

/// Runs `f` with a check that says whether `token` has been cancelled (always `false` for a null token). The token
/// is held for the whole of `f`, so it cannot be freed under it; other threads may cancel it meanwhile.
///
/// # Errors
/// A token that is not a live cancel token (wrong kind, freed), or whatever `f` returns.
///
/// # Safety
/// `token` must be null or point to a live handle (a token returned by `sarita_cancel_token_new`).
pub unsafe fn with_cancel_token<R>(
    token: *mut SaritaCancelToken,
    f: impl FnOnce(&dyn Fn() -> bool) -> FfiResult<R>,
) -> FfiResult<R> {
    if token.is_null() {
        return f(&|| false);
    }
    // SAFETY: forwarded from the caller; `with_shared_handle` checks the handle.
    unsafe { with_shared_handle(token, |flag| f(&|| flag.load(Ordering::SeqCst))) }
}
