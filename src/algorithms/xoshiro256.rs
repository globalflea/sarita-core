// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-performance, deterministic pseudo-random number generator implementing `Xoshiro256**`.

/// High-performance PRNG providing period $2^{256} - 1$.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xoshiro256StarStar {
    s0: u64,
    s1: u64,
    s2: u64,
    s3: u64,
}

impl Xoshiro256StarStar {
    /// Initializes generator from a single 64-bit seed using SplitMix64.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut sm = seed;
        let s0 = Self::splitmix64(&mut sm);
        let s1 = Self::splitmix64(&mut sm);
        let s2 = Self::splitmix64(&mut sm);
        let s3 = Self::splitmix64(&mut sm);
        let mut res = Self { s0, s1, s2, s3 };
        if res.s0 == 0 && res.s1 == 0 && res.s2 == 0 && res.s3 == 0 {
            res.s0 = 1;
        }
        res
    }

    /// Initializes generator with explicit 256-bit state words.
    #[must_use]
    pub fn from_state(s0: u64, s1: u64, s2: u64, s3: u64) -> Self {
        assert!(s0 != 0 || s1 != 0 || s2 != 0 || s3 != 0, "Non-zero state required");
        Self { s0, s1, s2, s3 }
    }

    /// Like [`Xoshiro256StarStar::from_state`] but returns `None` for the all-zero state instead of panicking.
    #[must_use]
    pub fn try_from_state(s0: u64, s1: u64, s2: u64, s3: u64) -> Option<Self> {
        if s0 == 0 && s1 == 0 && s2 == 0 && s3 == 0 {
            None
        } else {
            Some(Self { s0, s1, s2, s3 })
        }
    }

    /// Current internal state tuple.
    #[must_use]
    pub const fn state(&self) -> (u64, u64, u64, u64) {
        (self.s0, self.s1, self.s2, self.s3)
    }

    /// Generates next pseudorandom 64-bit unsigned integer.
    pub fn next_u64(&mut self) -> u64 {
        let result = (self.s1.wrapping_mul(5)).rotate_left(7).wrapping_mul(9);
        let t = self.s1 << 17;

        self.s2 ^= self.s0;
        self.s3 ^= self.s1;
        self.s1 ^= self.s2;
        self.s0 ^= self.s3;
        self.s2 ^= t;
        self.s3 = self.s3.rotate_left(45);

        result
    }

    /// Generates a floating point number uniformly distributed in $[0.0, 1.0)$.
    pub fn next_f64(&mut self) -> f64 {
        let random53 = self.next_u64() >> 11;
        (random53 as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    /// Generates a double uniformly distributed in $[min, max)$.
    pub fn next_range(&mut self, min: f64, max: f64) -> f64 {
        min + self.next_f64() * (max - min)
    }

    fn splitmix64(state: &mut u64) -> u64 {
        *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = *state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_xoshiro_determinism() {
        let mut rng1 = Xoshiro256StarStar::new(42);
        let mut rng2 = Xoshiro256StarStar::new(42);

        for _ in 0..100 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
            let f1 = rng1.next_f64();
            let f2 = rng2.next_f64();
            assert_eq!(f1, f2);
            assert!((0.0..1.0).contains(&f1));
        }
    }
}
