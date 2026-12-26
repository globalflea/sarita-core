// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! ABI version (F11).

/// Version of the Sarita C interface. Raised whenever a signature, a struct layout, a status code's meaning or a
/// JSON schema changes incompatibly. The Swift package checks `sarita_abi_version()` against the value it was built
/// for at start-up.
pub const ABI_VERSION: u32 = 1;

/// The ABI version of the linked library ([`ABI_VERSION`]).
#[must_use]
pub extern "C" fn sarita_abi_version() -> u32 {
    ABI_VERSION
}
