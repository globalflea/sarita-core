// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Panic barrier, poisoning (F6) and the one-caller-at-a-time check (F7).

use std::sync::{Arc, Barrier};

use super::super::{SaritaStatus, ffi_call, handle_is_poisoned, with_handle};
use super::{C, SaritaCoreRng, free_rng, last_detail, last_message, new_rng};

/// A raw handle moved to another thread (the test guarantees the handle outlives the thread).
#[derive(Clone, Copy)]
struct SendPtr(*mut SaritaCoreRng);
// SAFETY: handles may be used from any thread; the in-use flag serialises access.
unsafe impl Send for SendPtr {}

#[test]
fn a_panic_becomes_an_error_status_and_never_crosses_the_boundary() {
    let status = ffi_call(|| panic!("boom {}", 42));
    assert_eq!(status, SaritaStatus::Panic);
    assert_eq!(
        last_message().as_deref(),
        Some("panic caught at the C boundary: boom 42")
    );
    assert_eq!(last_detail().unwrap()["panic"], "boom 42");
    assert_eq!(ffi_call(|| std::panic::panic_any(7_u8)), SaritaStatus::Panic);
    assert!(last_message().unwrap().contains("non-string panic payload"));
}

#[test]
fn a_handle_whose_call_panicked_is_poisoned_for_every_later_call() {
    let rng = new_rng(3);
    // A domain operation that panics while it holds the generator.
    let status = ffi_call(|| {
        // SAFETY: live handle.
        unsafe { with_handle(rng, |_g| -> super::super::FfiResult<()> { panic!("half-updated") }) }
    });
    assert_eq!(status, SaritaStatus::Panic);
    // SAFETY: live handle.
    assert!(unsafe { handle_is_poisoned(rng) }.unwrap());

    let (mut u, mut f) = (0_u64, 0_f64);
    let mut b = super::super::SaritaBuffer::empty();
    let mut s = std::ptr::null_mut();
    // SAFETY: live (poisoned) handle, valid out-parameters.
    let statuses = unsafe {
        [
            (C.rng_next_u64)(rng, &raw mut u),
            (C.rng_next_f64)(rng, &raw mut f),
            (C.rng_fill_f64)(rng, 4, &raw mut b),
            (C.rng_fill_u64)(rng, 4, &raw mut b),
            (C.rng_state_json)(rng, &raw mut s),
        ]
    };
    for status in statuses {
        assert_eq!(status, SaritaStatus::HandlePoisoned);
    }
    assert!(last_message().unwrap().contains("poisoned"));
    assert!(b.data.is_null() && s.is_null());
    free_rng(rng); // a poisoned handle can still be freed
}

#[test]
fn a_second_concurrent_caller_gets_handle_busy() {
    let rng = new_rng(9);
    let inside = Arc::new(Barrier::new(2));
    let release = Arc::new(Barrier::new(2));
    let holder = {
        let (inside, release, h) = (Arc::clone(&inside), Arc::clone(&release), SendPtr(rng));
        std::thread::spawn(move || {
            let h = h;
            ffi_call(|| {
                // SAFETY: live handle; the main thread frees it only after this thread is joined.
                unsafe {
                    with_handle(h.0, |g| {
                        inside.wait(); // holding the generator
                        release.wait();
                        let _ = g.next_u64();
                        Ok(())
                    })
                }
            })
        })
    };
    inside.wait();
    let mut v = 0;
    // SAFETY: live handle in use by the other thread: refused, not raced.
    assert_eq!(unsafe { (C.rng_next_u64)(rng, &raw mut v) }, SaritaStatus::HandleBusy);
    assert!(last_message().unwrap().contains("in use by another caller"));
    // SAFETY: as above; freeing a handle in use is refused and frees nothing.
    assert_eq!(unsafe { (C.rng_free)(rng) }, SaritaStatus::HandleBusy);
    release.wait();
    assert_eq!(holder.join().unwrap(), SaritaStatus::Ok);

    // Busy is not poison: the handle works again, and continues the sequence (one value drawn by the holder).
    let mut reference = crate::algorithms::Xoshiro256StarStar::new(9);
    reference.next_u64();
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_next_u64)(rng, &raw mut v) }, SaritaStatus::Ok);
    assert_eq!(v, reference.next_u64());
    free_rng(rng);
}

#[test]
fn two_threads_hammering_one_handle_get_ok_or_busy_and_lose_no_draws() {
    let rng = new_rng(11);
    let h = SendPtr(rng);
    let workers: Vec<_> = (0..2)
        .map(|_| {
            std::thread::spawn(move || {
                let h = h;
                let (mut ok, mut busy) = (0_u64, 0_u64);
                for _ in 0..20_000 {
                    let mut v = 0;
                    // SAFETY: live handle until both threads are joined.
                    match unsafe { (C.rng_next_u64)(h.0, &raw mut v) } {
                        SaritaStatus::Ok => ok += 1,
                        SaritaStatus::HandleBusy => busy += 1,
                        other => panic!("unexpected {other:?}"),
                    }
                }
                (ok, busy)
            })
        })
        .collect();
    let draws: u64 = workers.into_iter().map(|w| w.join().unwrap().0).sum();
    // The generator advanced exactly once per successful call: no torn or lost updates.
    let mut reference = crate::algorithms::Xoshiro256StarStar::new(11);
    for _ in 0..draws {
        reference.next_u64();
    }
    let mut v = 0;
    // SAFETY: live handle, valid out-parameter.
    assert_eq!(unsafe { (C.rng_next_u64)(rng, &raw mut v) }, SaritaStatus::Ok);
    assert_eq!(v, reference.next_u64());
    free_rng(rng);
}
