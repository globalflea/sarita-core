// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Known answers for `Xoshiro256StarStar`. Independent references: the `rand_xoshiro` crate (a separate
//! implementation of Blackman and Vigna's published xoshiro256** and SplitMix64), and the reference test vector of
//! xoshiro256** for state (1, 2, 3, 4).

use rand_xoshiro::rand_core::{Rng, SeedableRng};
use sarita_core::algorithms::Xoshiro256StarStar;

fn reference_from_state(s0: u64, s1: u64, s2: u64, s3: u64) -> rand_xoshiro::Xoshiro256StarStar {
    let mut seed = [0_u8; 32];
    for (chunk, word) in seed.chunks_exact_mut(8).zip([s0, s1, s2, s3]) {
        chunk.copy_from_slice(&word.to_le_bytes());
    }
    rand_xoshiro::Xoshiro256StarStar::from_seed(seed)
}

#[test]
fn from_state_matches_rand_xoshiro() {
    let states = [
        (1, 2, 3, 4),
        (0x0123_4567_89AB_CDEF, 0xFEDC_BA98_7654_3210, 0, u64::MAX),
        (1, 0, 0, 0),
        (u64::MAX, u64::MAX, u64::MAX, u64::MAX),
    ];
    for (s0, s1, s2, s3) in states {
        let mut ours = Xoshiro256StarStar::from_state(s0, s1, s2, s3);
        let mut theirs = reference_from_state(s0, s1, s2, s3);
        for i in 0..10_000 {
            assert_eq!(
                ours.next_u64(),
                theirs.next_u64(),
                "state {:?}, output {i}",
                (s0, s1, s2, s3)
            );
        }
    }
}

#[test]
fn new_seeds_through_splitmix64_like_the_reference() {
    for seed in [0, 1, 42, u64::MAX] {
        let mut sm = rand_xoshiro::SplitMix64::from_seed(seed.to_le_bytes());
        let expected = (sm.next_u64(), sm.next_u64(), sm.next_u64(), sm.next_u64());
        let ours = Xoshiro256StarStar::new(seed);
        assert_eq!(ours.state(), expected, "seed {seed}");
        let mut ours = ours;
        let mut theirs = reference_from_state(expected.0, expected.1, expected.2, expected.3);
        for _ in 0..1000 {
            assert_eq!(ours.next_u64(), theirs.next_u64());
        }
    }
}

#[test]
fn reference_vector_for_state_1_2_3_4() {
    // First two by hand: rotl(2 * 5, 7) * 9 = 1280 * 9 = 11520; after one step s1 = 2 ^ (3 ^ 1) = 0, so the second
    // output is 0.
    let expected = [11520_u64, 0, 1509978240, 1215971899390074240];
    let mut ours = Xoshiro256StarStar::from_state(1, 2, 3, 4);
    let mut theirs = reference_from_state(1, 2, 3, 4);
    for &e in &expected {
        assert_eq!(theirs.next_u64(), e, "rand_xoshiro agrees with the literal vector");
        assert_eq!(ours.next_u64(), e);
    }
}

#[test]
fn next_f64_is_top_53_bits_times_two_to_minus_53() {
    let scale = 1.0 / (1_u64 << 53) as f64;
    assert_eq!(scale, f64::from_bits((1023 - 53) << 52), "2^-53 exactly");
    for seed in [0, 7, 42] {
        let mut a = Xoshiro256StarStar::new(seed);
        let mut b = a.clone();
        for _ in 0..10_000 {
            let f = a.next_f64();
            assert_eq!(f.to_bits(), (((b.next_u64() >> 11) as f64) * scale).to_bits());
            assert!((0.0..1.0).contains(&f));
        }
    }
    // Extremes: an all-ones output maps to 1 - 2^-53, the largest value below 1.
    assert_eq!(((u64::MAX >> 11) as f64) * scale, 1.0 - scale);
}
