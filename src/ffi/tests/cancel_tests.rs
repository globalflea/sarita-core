// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! The cancel token: its five C functions, and the exception to "one caller per handle": another thread sets it
//! while a call holds it, and it cannot be freed under that call.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::super::cancel::{
    SaritaCancelToken, sarita_cancel_token_cancel, sarita_cancel_token_free, sarita_cancel_token_is_cancelled,
    sarita_cancel_token_new, sarita_cancel_token_reset,
};
use super::super::{FfiResult, SaritaStatus, ffi_call, with_cancel_token};
use super::{C, last_message, new_rng};

/// The token functions as pointers of their C types.
type New = unsafe extern "C" fn(*mut *mut SaritaCancelToken) -> SaritaStatus;
type Set = unsafe extern "C" fn(*mut SaritaCancelToken) -> SaritaStatus;
type Get = unsafe extern "C" fn(*mut SaritaCancelToken, *mut bool) -> SaritaStatus;

const NEW: New = sarita_cancel_token_new;
const CANCEL: Set = sarita_cancel_token_cancel;
const IS_CANCELLED: Get = sarita_cancel_token_is_cancelled;
const RESET: Set = sarita_cancel_token_reset;
const FREE: Set = sarita_cancel_token_free;

/// A raw token moved to another thread (the test keeps it alive until the thread is joined).
#[derive(Clone, Copy)]
struct SendToken(*mut SaritaCancelToken);
// SAFETY: a token may be used from any thread, also concurrently (its value is one atomic).
unsafe impl Send for SendToken {}

fn new_token() -> *mut SaritaCancelToken {
    let mut token = std::ptr::null_mut();
    // SAFETY: valid out-parameter.
    assert_eq!(unsafe { NEW(&raw mut token) }, SaritaStatus::Ok);
    assert!(!token.is_null());
    token
}

fn is_cancelled(token: *mut SaritaCancelToken) -> bool {
    let mut out = false;
    // SAFETY: live token, valid out-parameter.
    assert_eq!(unsafe { IS_CANCELLED(token, &raw mut out) }, SaritaStatus::Ok);
    out
}

#[test]
fn a_token_starts_clear_is_cancelled_reset_and_freed() {
    let token = new_token();
    assert!(!is_cancelled(token));
    // SAFETY: live token.
    unsafe {
        assert_eq!(CANCEL(token), SaritaStatus::Ok);
        assert!(is_cancelled(token));
        assert_eq!(CANCEL(token), SaritaStatus::Ok, "cancelling twice is harmless");
        assert_eq!(RESET(token), SaritaStatus::Ok);
        assert!(!is_cancelled(token));
        assert_eq!(FREE(token), SaritaStatus::Ok);
        assert_eq!(FREE(std::ptr::null_mut()), SaritaStatus::Ok);
    }
}

#[test]
fn null_and_wrong_handles_are_errors() {
    let mut out = true;
    // SAFETY: null handles and a handle of another kind are checked, not dereferenced as tokens.
    unsafe {
        assert_eq!(NEW(std::ptr::null_mut()), SaritaStatus::NullPointer);
        assert_eq!(CANCEL(std::ptr::null_mut()), SaritaStatus::NullPointer);
        assert_eq!(
            IS_CANCELLED(std::ptr::null_mut(), &raw mut out),
            SaritaStatus::NullPointer
        );
        let token = new_token();
        assert_eq!(IS_CANCELLED(token, std::ptr::null_mut()), SaritaStatus::NullPointer);
        let rng = new_rng(1);
        assert_eq!(CANCEL(rng.cast()), SaritaStatus::WrongHandleType);
        assert!(last_message().unwrap().contains("SaritaCancelToken"));
        assert_eq!((C.rng_free)(rng), SaritaStatus::Ok);
        assert_eq!(FREE(token), SaritaStatus::Ok);
    }
    // A null token given to a call means "not cancellable".
    let status = ffi_call(|| {
        // SAFETY: null is allowed.
        unsafe { with_cancel_token(std::ptr::null_mut(), |stop| if stop() { Err(boom()) } else { Ok(()) }) }
    });
    assert_eq!(status, SaritaStatus::Ok);
}

fn boom() -> super::super::FfiError {
    super::super::FfiError::invalid_argument("cancelled")
}

/// A long call holds the token; another thread cancels it (never busy), the call sees it promptly; while the call
/// runs the token cannot be freed; afterwards it can.
#[test]
fn another_thread_cancels_a_running_call_that_holds_the_token() {
    let token = SendToken(new_token());
    let (started_tx, started_rx) = mpsc::channel();
    let (seen_tx, seen_rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let token = token;
        let status = ffi_call(|| {
            // SAFETY: the token is live until the main thread frees it after `join`.
            unsafe {
                with_cancel_token(token.0, |stop| -> FfiResult<()> {
                    started_tx.send(()).expect("main thread waits");
                    let deadline = Instant::now() + Duration::from_secs(10);
                    while !stop() {
                        assert!(Instant::now() < deadline, "the cancel never arrived");
                        std::thread::yield_now();
                    }
                    seen_tx.send(Instant::now()).expect("main thread waits");
                    Ok(())
                })
            }
        });
        assert_eq!(status, SaritaStatus::Ok);
    });
    started_rx.recv().expect("the call started");
    // SAFETY: live token, used concurrently on purpose.
    unsafe {
        assert_eq!(FREE(token.0), SaritaStatus::HandleBusy, "held by the running call");
        assert!(last_message().unwrap().contains("running call"));
        assert!(!is_cancelled(token.0));
        let sent = Instant::now();
        assert_eq!(CANCEL(token.0), SaritaStatus::Ok, "never busy while the call holds it");
        let seen = seen_rx.recv().expect("the call saw the cancel");
        assert!(seen.duration_since(sent) < Duration::from_secs(5));
    }
    worker.join().expect("worker");
    assert!(is_cancelled(token.0));
    // SAFETY: the call returned; freed once.
    assert_eq!(unsafe { FREE(token.0) }, SaritaStatus::Ok);
}

/// Many threads set and read one token at once while a call holds it: no busy status, no lost write.
#[test]
fn concurrent_users_never_get_busy() {
    let token = SendToken(new_token());
    let holding = AtomicBool::new(true);
    std::thread::scope(|scope| {
        let holding = &holding;
        let holder = scope.spawn(move || {
            let token = token;
            // SAFETY: live token for the whole scope.
            unsafe {
                with_cancel_token(token.0, |_| {
                    while holding.load(Ordering::SeqCst) {
                        std::thread::yield_now();
                    }
                    Ok(())
                })
            }
        });
        let users: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(move || {
                    let token = token;
                    for _ in 0..200 {
                        // SAFETY: live token.
                        assert_eq!(unsafe { CANCEL(token.0) }, SaritaStatus::Ok);
                        assert!(is_cancelled(token.0));
                    }
                })
            })
            .collect();
        for user in users {
            user.join().expect("user");
        }
        holding.store(false, Ordering::SeqCst);
        assert!(holder.join().expect("holder").is_ok());
    });
    // SAFETY: no call holds it any more; freed once.
    assert_eq!(unsafe { FREE(token.0) }, SaritaStatus::Ok);
}
