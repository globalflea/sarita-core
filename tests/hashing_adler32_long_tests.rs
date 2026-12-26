// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Adler-32 on inputs longer than 5,552 bytes (the longest run zlib sums before reducing), against a naive reference
//! written from the RFC 1950 definition.

use sarita_core::hashing::Adler32;

/// RFC 1950: A = 1 + sum of bytes, B = sum of the A values, both mod 65521; checksum = B * 65536 + A.
fn naive(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1_u64, 0_u64);
    for &byte in bytes {
        a = (a + u64::from(byte)) % 65521;
        b = (b + a) % 65521;
    }
    ((b << 16) | a) as u32
}

fn pattern(len: usize) -> Vec<u8> {
    // Runs of 0xFF (the worst case for overflow), interleaved with a counter.
    (0..len)
        .map(|i| if (i / 997) % 3 == 0 { 0xFF } else { (i % 251) as u8 })
        .collect()
}

#[test]
fn long_inputs_match_the_definition() {
    for len in [5551, 5552, 5553, 11_104, 65_521, 100_000] {
        let data = pattern(len);
        assert_eq!(Adler32::checksum(&data), naive(&data), "len {len}");
    }
    let all_ff = vec![0xFF_u8; 100_000];
    assert_eq!(Adler32::checksum(&all_ff), naive(&all_ff));
}

#[test]
fn naive_reference_agrees_with_the_catalogue_value() {
    assert_eq!(naive(b"123456789"), 0x091E_01DE);
}
