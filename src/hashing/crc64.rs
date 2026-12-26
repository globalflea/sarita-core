// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-performance 64-bit Cyclic Redundancy Check (CRC-64) calculator.
//!
//! Implements ECMA-182 in reflected (LSB-first) form, polynomial `0xC96C_5795_D787_0F42`
//! (normal form `0x42F0_E1EB_A9EA_3693`), init 0, no final XOR, using a precomputed
//! 256-entry table for $O(N)$ byte-at-a-time throughput.
//!
//! The parameters are kept for compatibility with an earlier implementation: WAL
//! frames written by either implementation must verify in the other, so the parameters
//! here must match it exactly.

/// ECMA-182 polynomial in reflected form, as used by the reflected table algorithm below.
pub const POLYNOMIAL: u64 = 0xC96C_5795_D787_0F42;

/// Precomputed lookup table for byte-at-a-time CRC-64 computation.
static CRC_TABLE: [u64; 256] = {
    let mut table = [0u64; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u64;
        let mut j = 0;
        while j < 8 {
            if (crc & 1) == 1 {
                crc = (crc >> 1) ^ POLYNOMIAL;
            } else {
                crc >>= 1;
            }
            j += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// High-performance CRC-64 utility.
#[derive(Debug, Clone, Copy, Default)]
pub struct Crc64;

impl Crc64 {
    /// Computes the 64-bit CRC checksum of a contiguous byte slice.
    #[must_use]
    pub fn checksum(bytes: &[u8]) -> u64 {
        Self::update(0, bytes)
    }

    /// Incrementally updates an existing CRC-64 checksum with additional bytes.
    #[must_use]
    pub fn update(initial: u64, bytes: &[u8]) -> u64 {
        let mut crc = initial;
        for &byte in bytes {
            let index = ((crc ^ u64::from(byte)) & 0xFF) as usize;
            crc = (crc >> 8) ^ CRC_TABLE[index];
        }
        crc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_crc64_matches_published_xz_check_value() {
        // CRC-64/XZ (reveng catalogue) uses this exact table with init and xorout all ones;
        // its published check value for "123456789" is 0x995DC9BBDF1939FA.
        let xz = !Crc64::update(u64::MAX, b"123456789");
        assert_eq!(xz, 0x995D_C9BB_DF19_39FA);
    }

    #[test]
    fn test_crc64_matches_swift_reference() {
        // Value of the Swift implementation's `CRC64.checksum` (init 0, no final XOR) for "123456789".
        assert_eq!(Crc64::checksum(b""), 0);
        let c1 = Crc64::checksum(b"123456789");
        assert_eq!(c1, 0x2B9C_7EE4_E278_0C8A);

        // Incremental update matches one-shot checksum
        let part1 = Crc64::checksum(b"12345");
        let part2 = Crc64::update(part1, b"6789");
        assert_eq!(part2, c1);
    }
}
