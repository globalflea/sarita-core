// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Typed opaque handles.
//!
//! A handle is a pointer to a heap box whose first field is a header: a magic number, the type tag of the handle
//! kind, an in-use flag and a poisoned flag. Every use checks, in this order: null, alignment, magic, type tag,
//! poisoned, in use. A null, a pointer to something else that happens to be readable, or a handle of another kind
//! is therefore an error status, not undefined behaviour, as far as Rust can check. (A dangling pointer to freed
//! memory cannot be detected; freeing clears the magic, which catches many such uses but is not a guarantee.)
//!
//! The in-use flag is one atomic swap per call and always on: a second concurrent caller gets
//! [`SaritaStatus::HandleBusy`] instead of a data race (F7). A panic while the handle is borrowed marks it poisoned;
//! every later use fails with [`SaritaStatus::HandlePoisoned`] and the only valid operation left is to free it (F6).
//!
//! **Shared handles** (the one exception to "one caller at a time"): a kind whose value is `Sync` (atomics only,
//! such as the cancel token) may also be used through [`with_shared_handle`], which does not take the in-use flag,
//! so another thread can use it while a long call holds it. Shared users are counted, and [`free_handle`] refuses
//! (busy) while any is inside a call, so a token cannot be freed under a running call that was given it.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use super::status::{FfiError, FfiResult, SaritaStatus};

/// "MRDH": first word of every live handle.
const HANDLE_MAGIC: u32 = 0x4D52_4448;
/// Written over the magic when a handle is freed.
const FREED_MAGIC: u32 = 0xDEAD_F4EE;

/// A kind of opaque handle: the C-visible marker type `Self` (never constructed; only pointers to it cross the
/// boundary) and the Rust value it owns.
///
/// Tags are `(domain << 16) | type`, unique across all Sarita domains. Domains: 1 core, 2 stream, 3 sim,
/// 4 math, 5 spatial, 6 arena. Registered so far: `0x0001_0001` core generator (`SaritaCoreRng`), `0x0001_0002`
/// cancel token (`SaritaCancelToken`), `0x0003_0001` scenario run (`SaritaSimHybrid`), `0x0003_0002` exploration
/// progress (`SaritaSimExploreProgress`).
pub trait HandleKind: 'static {
    /// The value the handle owns. `Send` because a handle may be used from any thread (one at a time).
    type Value: Send + 'static;
    /// Type tag checked on every use.
    const TAG: u32;
    /// C type name, used in error messages.
    const NAME: &'static str;
}

#[repr(C)]
struct HandleHeader {
    magic: AtomicU32,
    tag: u32,
    in_use: AtomicBool,
    poisoned: AtomicBool,
    /// Calls inside [`with_shared_handle`] now.
    shared_users: AtomicUsize,
}

#[repr(C)]
struct HandleBox<T> {
    header: HandleHeader,
    value: UnsafeCell<T>,
}

/// Releases the in-use flag; poisons the handle if released during a panic.
struct InUse<'a>(&'a HandleHeader);

impl Drop for InUse<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.poisoned.store(true, Ordering::Release);
        }
        self.0.in_use.store(false, Ordering::Release);
    }
}

/// Moves `value` into a new handle of kind `K`. The caller (C) owns it and frees it with the kind's free function.
pub fn new_handle<K: HandleKind>(value: K::Value) -> *mut K {
    let boxed = Box::new(HandleBox {
        header: HandleHeader {
            magic: AtomicU32::new(HANDLE_MAGIC),
            tag: K::TAG,
            in_use: AtomicBool::new(false),
            poisoned: AtomicBool::new(false),
            shared_users: AtomicUsize::new(0),
        },
        value: UnsafeCell::new(value),
    });
    Box::into_raw(boxed).cast::<K>()
}

/// Validates `ptr` as a live handle of kind `K` (null, alignment, magic, tag).
///
/// # Safety
/// `ptr` must be null or point to at least a readable `HandleHeader`-sized, suitably aligned region.
unsafe fn checked<'a, K: HandleKind>(ptr: *mut K) -> FfiResult<&'a HandleBox<K::Value>> {
    if ptr.is_null() {
        return Err(FfiError::null(K::NAME));
    }
    let boxed = ptr.cast::<HandleBox<K::Value>>();
    if !boxed.is_aligned() {
        return Err(FfiError::new(
            SaritaStatus::WrongHandleType,
            format!("misaligned pointer passed as {}", K::NAME),
        ));
    }
    // SAFETY: non-null and aligned; the caller guarantees the header is readable. Only the header is read until the
    // magic and tag prove that this is a live `HandleBox<K::Value>`.
    let header = unsafe { &*boxed.cast::<HandleHeader>() };
    let magic = header.magic.load(Ordering::Acquire);
    if magic != HANDLE_MAGIC {
        let what = if magic == FREED_MAGIC {
            "a freed handle"
        } else {
            "not a Sarita handle"
        };
        return Err(
            FfiError::new(SaritaStatus::WrongHandleType, format!("{what} passed as {}", K::NAME))
                .with_detail(serde_json::json!({ "expected": K::NAME, "magic": magic })),
        );
    }
    if header.tag != K::TAG {
        return Err(FfiError::new(
            SaritaStatus::WrongHandleType,
            format!(
                "handle of type tag {:#010x} passed as {} ({:#010x})",
                header.tag,
                K::NAME,
                K::TAG
            ),
        )
        .with_detail(serde_json::json!({ "expected": K::NAME, "expected_tag": K::TAG, "found_tag": header.tag })));
    }
    // SAFETY: magic and tag match, so `ptr` came from `new_handle::<K>` and points to a live `HandleBox<K::Value>`.
    Ok(unsafe { &*boxed })
}

fn acquire<K: HandleKind>(header: &HandleHeader) -> FfiResult<InUse<'_>> {
    if header
        .in_use
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return Err(FfiError::new(
            SaritaStatus::HandleBusy,
            format!("{} is in use by another caller (one caller at a time)", K::NAME),
        ));
    }
    Ok(InUse(header))
}

fn poisoned_error<K: HandleKind>() -> FfiError {
    FfiError::new(
        SaritaStatus::HandlePoisoned,
        format!("{} is poisoned: an earlier call on it panicked", K::NAME),
    )
}

/// Runs `f` with exclusive access to the value of handle `ptr`.
///
/// # Errors
/// Null, wrong kind, poisoned or busy handle (see the module doc), or whatever `f` returns.
///
/// # Safety
/// `ptr` must be null or point to readable memory at least as large as a handle header (in practice: a handle
/// returned by a Sarita function and not yet freed).
pub unsafe fn with_handle<K, R, F>(ptr: *mut K, f: F) -> FfiResult<R>
where
    K: HandleKind,
    F: FnOnce(&mut K::Value) -> FfiResult<R>,
{
    // SAFETY: forwarded from the caller.
    let boxed = unsafe { checked::<K>(ptr) }?;
    let guard = acquire::<K>(&boxed.header)?;
    if boxed.header.poisoned.load(Ordering::Acquire) {
        return Err(poisoned_error::<K>());
    }
    // SAFETY: the in-use flag was acquired above, so this is the only reference to the value until `guard` drops.
    let value = unsafe { &mut *boxed.value.get() };
    let result = f(value);
    drop(guard);
    result
}

/// Leaves the shared-user count when dropped (also during a panic).
struct SharedUse<'a>(&'a HandleHeader);

impl Drop for SharedUse<'_> {
    fn drop(&mut self) {
        self.0.shared_users.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Runs `f` with shared access to the value of handle `ptr`, without the in-use flag: several threads may be inside
/// at once, and a call holding the handle this way does not make another caller busy. Only for kinds whose value is
/// `Sync` (atomics). While any shared user is inside, [`free_handle`] refuses with [`SaritaStatus::HandleBusy`].
/// A panic inside does not poison a shared handle (its value has no invariant a panic can break).
///
/// # Errors
/// Null, wrong kind or poisoned handle, or whatever `f` returns.
///
/// # Safety
/// As for [`with_handle`].
pub unsafe fn with_shared_handle<K, R, F>(ptr: *mut K, f: F) -> FfiResult<R>
where
    K: HandleKind,
    K::Value: Sync,
    F: FnOnce(&K::Value) -> FfiResult<R>,
{
    // SAFETY: forwarded from the caller.
    let boxed = unsafe { checked::<K>(ptr) }?;
    boxed.header.shared_users.fetch_add(1, Ordering::SeqCst);
    let guard = SharedUse(&boxed.header);
    // Re-checked after joining: a free that raced with this call either sees the count or is seen here.
    if boxed.header.magic.load(Ordering::SeqCst) != HANDLE_MAGIC {
        return Err(FfiError::new(
            SaritaStatus::WrongHandleType,
            format!("a freed handle passed as {}", K::NAME),
        ));
    }
    if boxed.header.poisoned.load(Ordering::Acquire) {
        return Err(poisoned_error::<K>());
    }
    // SAFETY: the value is `Sync` and only shared references are handed out while the handle is live; `free_handle`
    // refuses while the shared-user count is above zero.
    let value = unsafe { &*boxed.value.get() };
    let result = f(value);
    drop(guard);
    result
}

/// Whether handle `ptr` is poisoned.
///
/// # Errors
/// Null or wrong kind.
///
/// # Safety
/// As for [`with_handle`].
pub unsafe fn handle_is_poisoned<K: HandleKind>(ptr: *mut K) -> FfiResult<bool> {
    // SAFETY: forwarded from the caller.
    let boxed = unsafe { checked::<K>(ptr) }?;
    Ok(boxed.header.poisoned.load(Ordering::Acquire))
}

/// Frees handle `ptr`. Null is a no-op. A poisoned handle can (and should) be freed.
///
/// # Errors
/// Wrong kind, or [`SaritaStatus::HandleBusy`] if another caller is using it, exclusively or (a shared handle)
/// inside a running call (nothing is freed then).
///
/// # Safety
/// As for [`with_handle`]; after success `ptr` is dangling and must not be used again.
pub unsafe fn free_handle<K: HandleKind>(ptr: *mut K) -> FfiResult<()> {
    if ptr.is_null() {
        return Ok(());
    }
    // SAFETY: forwarded from the caller.
    let boxed = unsafe { checked::<K>(ptr) }?;
    let guard = acquire::<K>(&boxed.header)?;
    boxed.header.magic.store(FREED_MAGIC, Ordering::SeqCst);
    if boxed.header.shared_users.load(Ordering::SeqCst) > 0 {
        boxed.header.magic.store(HANDLE_MAGIC, Ordering::SeqCst);
        drop(guard);
        return Err(FfiError::new(
            SaritaStatus::HandleBusy,
            format!("{} is held by a running call: free it after that call returns", K::NAME),
        ));
    }
    std::mem::forget(guard);
    // SAFETY: `ptr` came from `Box::into_raw` in `new_handle::<K>` (magic and tag checked) and no other caller holds
    // it (in-use flag acquired and never released), so ownership can be taken back exactly once.
    drop(unsafe { Box::from_raw(ptr.cast::<HandleBox<K::Value>>()) });
    Ok(())
}
