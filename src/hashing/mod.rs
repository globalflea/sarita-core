// Copyright (c) 2026 the Sarita project authors

//! Cryptographic and non-cryptographic hashing algorithms.

pub mod adler32;
pub mod crc32;
pub mod crc64;
pub mod fnv1a;

pub use adler32::Adler32;
pub use crc32::crc32_checksum;
pub use crc64::Crc64;
pub use fnv1a::{FNV1A_64_OFFSET_BASIS, FNV1A_64_PRIME, fnv1a64};
