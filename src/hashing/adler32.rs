// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Fast Adler-32 checksum calculator (RFC 1950) for telemetry and data integrity verification.

const MOD_ADLER: u32 = 65521;

/// Adler-32 checksum implementation.
#[derive(Debug, Clone, Copy, Default)]
pub struct Adler32;

impl Adler32 {
    /// Computes the Adler-32 checksum of a byte slice.
    #[must_use]
    pub fn checksum(bytes: &[u8]) -> u32 {
        let mut a: u32 = 1;
        let mut b: u32 = 0;
        for &byte in bytes {
            a = (a + u32::from(byte)) % MOD_ADLER;
            b = (b + a) % MOD_ADLER;
        }
        (b << 16) | a
    }

    /// Computes the Adler-32 checksum of a string.
    #[must_use]
    pub fn checksum_str(s: &str) -> u32 {
        Self::checksum(s.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_adler32_known_values() {
        assert_eq!(Adler32::checksum(b""), 1);
        assert_eq!(Adler32::checksum(b"a"), 0x0062_0062);
        assert_eq!(Adler32::checksum(b"123456789"), 0x091E_01DE);
        assert_eq!(Adler32::checksum_str("Wikipedia"), 0x11E6_0398);
    }
}
