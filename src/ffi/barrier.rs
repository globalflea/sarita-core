// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! The panic barrier every C function body runs behind.

use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::error_slot::{clear_last_error, set_last_error};
use super::status::{FfiError, FfiResult, SaritaStatus};

/// Runs the body of a C function: clears the calling thread's error slot, runs `body`, catches any panic, records
/// a failure in the error slot and returns the status code.
///
/// A panic becomes [`SaritaStatus::Panic`] with the panic message; if the panic happened while a handle was
/// borrowed through [`super::with_handle`], that handle is poisoned as well.
pub fn ffi_call<F>(body: F) -> SaritaStatus
where
    F: FnOnce() -> FfiResult<()>,
{
    clear_last_error();
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(Ok(())) => SaritaStatus::Ok,
        Ok(Err(error)) => {
            let code = error.code;
            set_last_error(error);
            code
        }
        Err(payload) => {
            let message = panic_message(payload.as_ref());
            set_last_error(
                FfiError::new(
                    SaritaStatus::Panic,
                    format!("panic caught at the C boundary: {message}"),
                )
                .with_detail(serde_json::json!({ "panic": message })),
            );
            SaritaStatus::Panic
        }
    }
}

/// The message of a panic payload (`&str` or `String`), or a fixed text for other payloads.
pub fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_string()
    }
}

/// Runs `body` behind a panic barrier without touching the error slot, returning `fallback` if it panics.
///
/// For the few functions that must leave the slot alone: the error readers and the free functions, so that a
/// caller can free the message string and still read the detail of the same error.
pub fn catch_or<T, F>(fallback: T, body: F) -> T
where
    F: FnOnce() -> T,
{
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}
