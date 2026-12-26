// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! The per-thread error slot and the three C functions that read it.
//!
//! The slot is cleared at the start of every call that goes through [`super::ffi_call`] and set when such a call
//! fails. The readers do not clear it, and neither do `sarita_string_free` and `sarita_buffer_free`, so a caller
//! can read the code, the message and the detail in any order and free each string as it goes.

use std::cell::RefCell;
use std::os::raw::c_char;

use super::barrier::catch_or;
use super::memory::owned_c_string;
use super::status::{FfiError, SaritaStatus};

thread_local! {
    static LAST_ERROR: RefCell<Option<FfiError>> = const { RefCell::new(None) };
}

/// Clears the calling thread's error slot.
pub fn clear_last_error() {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = None);
}

/// Stores `error` in the calling thread's error slot, replacing any earlier error.
pub fn set_last_error(error: FfiError) {
    LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(error));
}

/// A copy of the calling thread's last error, if any.
pub fn last_error() -> Option<FfiError> {
    LAST_ERROR.with(|slot| slot.borrow().clone())
}

/// Status code of the calling thread's last failed call, or `SARITA_STATUS_OK` if the last call succeeded.
#[must_use]
pub extern "C" fn sarita_last_error_code() -> SaritaStatus {
    catch_or(SaritaStatus::Panic, || {
        LAST_ERROR.with(|slot| slot.borrow().as_ref().map_or(SaritaStatus::Ok, |e| e.code))
    })
}

/// Message of the calling thread's last failed call as an owned UTF-8 C string, or null if there is none.
///
/// The caller owns the result and frees it with `sarita_string_free`. Reading does not clear the slot.
#[must_use]
pub extern "C" fn sarita_last_error_message() -> *mut c_char {
    catch_or(std::ptr::null_mut(), || {
        let message = LAST_ERROR.with(|slot| slot.borrow().as_ref().map(|e| e.message.clone()));
        message.map_or(std::ptr::null_mut(), |m| owned_c_string(&m))
    })
}

/// JSON detail of the calling thread's last failed call as an owned UTF-8 C string, or null if the error has no
/// detail (or there is no error).
///
/// The detail is an object with at least `schema` (currently 1) and `code` (the status name). The caller owns the
/// result and frees it with `sarita_string_free`. Reading does not clear the slot.
#[must_use]
pub extern "C" fn sarita_last_error_detail_json() -> *mut c_char {
    catch_or(std::ptr::null_mut(), detail_json)
}

fn detail_json() -> *mut c_char {
    let detail = LAST_ERROR.with(|slot| {
        slot.borrow().as_ref().and_then(|e| {
            e.detail.as_ref().map(|d| {
                let mut object = serde_json::Map::new();
                object.insert("schema".into(), 1.into());
                object.insert("code".into(), e.code.name().into());
                match d {
                    serde_json::Value::Object(fields) => {
                        object.extend(fields.iter().map(|(k, v)| (k.clone(), v.clone())));
                    }
                    other => {
                        object.insert("value".into(), other.clone());
                    }
                }
                serde_json::Value::Object(object).to_string()
            })
        })
    });
    detail.map_or(std::ptr::null_mut(), |d| owned_c_string(&d))
}
