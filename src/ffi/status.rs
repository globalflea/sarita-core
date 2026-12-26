// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Status codes and the error value carried to the per-thread error slot.

use std::fmt;

/// Status code returned by every fallible Sarita C function (`0` is success).
///
/// The numeric values are part of the ABI: new codes are appended, existing ones never change meaning.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SaritaStatus {
    /// The call succeeded.
    Ok = 0,
    /// A required pointer argument (handle, input or out-parameter) was null.
    NullPointer = 1,
    /// An input string was not valid UTF-8.
    InvalidUtf8 = 2,
    /// An argument was outside its allowed range or otherwise invalid.
    InvalidArgument = 3,
    /// A handle was misaligned, not a Sarita handle, or a handle of another type.
    WrongHandleType = 4,
    /// Another caller is using the handle right now (one caller at a time, F7).
    HandleBusy = 5,
    /// An earlier call on the handle panicked; the handle can only be freed.
    HandlePoisoned = 6,
    /// A panic was caught at the C boundary.
    Panic = 7,
    /// A JSON (or other text) input could not be parsed.
    Parse = 8,
    /// A requested item does not exist.
    NotFound = 9,
    /// A domain operation failed.
    Execution = 10,
    /// Memory for a result could not be allocated.
    AllocationFailed = 11,
}

impl SaritaStatus {
    /// Stable lower-case name of the code, used in error messages and JSON details.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::NullPointer => "null_pointer",
            Self::InvalidUtf8 => "invalid_utf8",
            Self::InvalidArgument => "invalid_argument",
            Self::WrongHandleType => "wrong_handle_type",
            Self::HandleBusy => "handle_busy",
            Self::HandlePoisoned => "handle_poisoned",
            Self::Panic => "panic",
            Self::Parse => "parse",
            Self::NotFound => "not_found",
            Self::Execution => "execution",
            Self::AllocationFailed => "allocation_failed",
        }
    }
}

/// An error on its way to the per-thread error slot: a status code, a message and an optional JSON detail.
#[derive(Debug, Clone, PartialEq)]
pub struct FfiError {
    /// The status code returned to the caller (never [`SaritaStatus::Ok`]).
    pub code: SaritaStatus,
    /// Human-readable message.
    pub message: String,
    /// Optional structured detail; serialised to JSON text for `sarita_last_error_detail_json`.
    pub detail: Option<serde_json::Value>,
}

impl FfiError {
    /// An error without detail.
    pub fn new(code: SaritaStatus, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }

    /// Adds a structured detail.
    #[must_use]
    pub fn with_detail(mut self, detail: serde_json::Value) -> Self {
        self.detail = Some(detail);
        self
    }

    /// A [`SaritaStatus::NullPointer`] error naming the argument.
    pub fn null(what: &str) -> Self {
        Self::new(SaritaStatus::NullPointer, format!("null pointer passed for `{what}`"))
    }

    /// A [`SaritaStatus::InvalidArgument`] error.
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::new(SaritaStatus::InvalidArgument, message)
    }
}

impl fmt::Display for FfiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.message, self.code.name())
    }
}

impl std::error::Error for FfiError {}

/// Result of the Rust body of a C function.
pub type FfiResult<T> = Result<T, FfiError>;
