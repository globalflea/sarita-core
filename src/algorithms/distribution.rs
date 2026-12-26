// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Statistical distributions for stochastic modeling and simulation.

use super::xoshiro256::Xoshiro256StarStar;

/// Smallest positive subnormal `f64` (bit pattern 1), Swift's `Double.leastNonzeroMagnitude`. A uniform draw of
/// exactly 0.0 is clamped to it before a logarithm or a product, as in the Swift reference.
const LEAST_NONZERO_MAGNITUDE: f64 = f64::from_bits(1);

/// 2^64 as `f64`: the first value that does not fit in a `u64`.
const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;

/// Why a `Distribution::try_*` sampler rejected its parameters or its sample. No draw is consumed when the
/// parameters are rejected.
#[derive(Debug, Clone, Copy, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum DistributionError {
    /// The exponential rate is not positive (zero, negative or NaN).
    #[error("Exponential lambda must be positive (got {0})")]
    ExponentialLambdaNotPositive(f64),
    /// The normal standard deviation is negative or NaN.
    #[error("Standard deviation cannot be negative (got {0})")]
    NegativeStandardDeviation(f64),
    /// The normal mean is NaN.
    #[error("Normal mean cannot be NaN")]
    NanMean,
    /// The Poisson parameter is not positive (zero, negative or NaN).
    #[error("Poisson lambda must be positive (got {0})")]
    PoissonLambdaNotPositive(f64),
    /// The Poisson sample is non-finite or does not fit in a `u64` (only possible for huge or infinite lambda).
    #[error("Poisson sample cannot be represented as u64 (got {0})")]
    UnrepresentablePoissonSample(f64),
}

/// Sampling methods for common statistical probability distributions.
pub struct Distribution;

impl Distribution {
    /// Samples from an Exponential distribution with rate $\lambda > 0$.
    ///
    /// Panics if `lambda` is not positive; see [`Distribution::try_exponential`] for the non-panicking variant.
    #[must_use]
    pub fn exponential(lambda: f64, prng: &mut Xoshiro256StarStar) -> f64 {
        assert!(lambda > 0.0, "Exponential lambda must be positive");
        Self::exponential_unchecked(lambda, prng)
    }

    /// Like [`Distribution::exponential`] but returns an error instead of panicking when `lambda` is not positive
    /// (zero, negative or NaN). Consumes no draw on error.
    pub fn try_exponential(lambda: f64, prng: &mut Xoshiro256StarStar) -> Result<f64, DistributionError> {
        if lambda > 0.0 {
            Ok(Self::exponential_unchecked(lambda, prng))
        } else {
            Err(DistributionError::ExponentialLambdaNotPositive(lambda))
        }
    }

    /// Samples from a Normal (Gaussian) distribution using Box-Muller transform.
    ///
    /// Panics if `std_dev` is negative; see [`Distribution::try_normal`] for the non-panicking variant.
    #[must_use]
    pub fn normal(mean: f64, std_dev: f64, prng: &mut Xoshiro256StarStar) -> f64 {
        assert!(std_dev >= 0.0, "Standard deviation cannot be negative");
        Self::normal_unchecked(mean, std_dev, prng)
    }

    /// Like [`Distribution::normal`] but returns an error instead of panicking when `std_dev` is negative or NaN,
    /// and also when `mean` is NaN. Consumes no draw on error.
    pub fn try_normal(mean: f64, std_dev: f64, prng: &mut Xoshiro256StarStar) -> Result<f64, DistributionError> {
        if std_dev.is_nan() || std_dev < 0.0 {
            return Err(DistributionError::NegativeStandardDeviation(std_dev));
        }
        if mean.is_nan() {
            return Err(DistributionError::NanMean);
        }
        Ok(Self::normal_unchecked(mean, std_dev, prng))
    }

    /// Samples from a Poisson distribution with parameter $\lambda > 0$.
    ///
    /// Panics if `lambda` is not positive; see [`Distribution::try_poisson`] for the non-panicking variant.
    #[must_use]
    pub fn poisson(lambda: f64, prng: &mut Xoshiro256StarStar) -> u64 {
        assert!(lambda > 0.0, "Poisson lambda must be positive");
        if lambda < 30.0 {
            Self::poisson_knuth(lambda, prng)
        } else {
            let sample = Self::normal_unchecked(lambda, lambda.sqrt(), prng);
            sample.round().max(0.0) as u64
        }
    }

    /// Like [`Distribution::poisson`] but returns an error instead of panicking when `lambda` is not positive
    /// (zero, negative or NaN), and when the sample is non-finite or does not fit in a `u64` (where
    /// [`Distribution::poisson`] saturates). Negative normal-approximation samples are clamped to 0 as in
    /// [`Distribution::poisson`]. Consumes no draw when `lambda` is rejected.
    pub fn try_poisson(lambda: f64, prng: &mut Xoshiro256StarStar) -> Result<u64, DistributionError> {
        if lambda.is_nan() || lambda <= 0.0 {
            return Err(DistributionError::PoissonLambdaNotPositive(lambda));
        }
        if lambda < 30.0 {
            return Ok(Self::poisson_knuth(lambda, prng));
        }
        let sample = Self::normal_unchecked(lambda, lambda.sqrt(), prng);
        let rounded = sample.round().max(0.0);
        if !sample.is_finite() || rounded >= TWO_POW_64 {
            return Err(DistributionError::UnrepresentablePoissonSample(sample));
        }
        Ok(rounded as u64)
    }

    /// Samples an unbiased integer in range $[min, max]$. Returns `min` without drawing when `min >= max`. Works for
    /// every range, including the full `i64` range (one draw, reinterpreted).
    ///
    /// The multiply-and-reject method of D. Lemire, "Fast Random Integer Generation in an Interval", ACM Transactions
    /// on Modeling and Computer Simulation 29 (2019). A random word times the number `n` of outcomes is a
    /// 128-bit number; its upper half is the outcome. Each outcome has `⌊2^64 / n⌋` words whose lower half is at least
    /// `2^64 mod n`; words with a smaller lower half are surplus and are drawn again.
    ///
    /// Written from that description on 2026-12-26; the values for a seed are the same as before.
    #[must_use]
    pub fn uniform_int(min: i64, max: i64, prng: &mut Xoshiro256StarStar) -> i64 {
        if min >= max {
            return min;
        }
        let outcomes = (max.wrapping_sub(min) as u64).wrapping_add(1);
        if outcomes == 0 {
            return prng.next_u64() as i64; // all 2^64 values of an `i64`
        }
        loop {
            let product = u128::from(prng.next_u64()) * u128::from(outcomes);
            let (outcome, lower) = ((product >> 64) as u64, product as u64);
            // `2^64 mod n` is less than `n`, so the slow remainder is needed only for a lower half below `n`.
            if lower >= outcomes || lower >= outcomes.wrapping_neg() % outcomes {
                return min.wrapping_add_unsigned(outcome);
            }
        }
    }

    fn exponential_unchecked(lambda: f64, prng: &mut Xoshiro256StarStar) -> f64 {
        let u = f64::max(LEAST_NONZERO_MAGNITUDE, prng.next_f64());
        -(1.0 - u).ln() / lambda
    }

    fn normal_unchecked(mean: f64, std_dev: f64, prng: &mut Xoshiro256StarStar) -> f64 {
        if std_dev == 0.0 {
            return mean;
        }

        let u1 = f64::max(LEAST_NONZERO_MAGNITUDE, prng.next_f64());
        let u2 = prng.next_f64();

        let z0 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        mean + std_dev * z0
    }

    fn poisson_knuth(lambda: f64, prng: &mut Xoshiro256StarStar) -> u64 {
        let l = (-lambda).exp();
        let mut k = 0;
        let mut p = 1.0;
        loop {
            k += 1;
            p *= f64::max(LEAST_NONZERO_MAGNITUDE, prng.next_f64());
            if p <= l {
                break;
            }
        }
        k - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distributions() {
        let mut rng = Xoshiro256StarStar::new(12345);
        let e = Distribution::exponential(1.5, &mut rng);
        assert!(e >= 0.0);

        let n = Distribution::normal(10.0, 2.0, &mut rng);
        assert!((0.0..20.0).contains(&n));

        let p = Distribution::poisson(5.0, &mut rng);
        assert!(p < 30);

        let u = Distribution::uniform_int(5, 10, &mut rng);
        assert!((5..=10).contains(&u));
    }
}
