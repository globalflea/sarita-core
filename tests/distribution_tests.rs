// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! `Distribution`: the zero-draw clamp (Swift `Double.leastNonzeroMagnitude`), the non-panicking `try_*` samplers
//! and `Xoshiro256StarStar::try_from_state`. `uniform_int` is in `distribution_uniform_int_tests.rs`.

use sarita_core::algorithms::{Distribution, DistributionError, Xoshiro256StarStar};
use std::f64::consts::PI;

/// `from_state(1, 0, 0, 0)` has s1 == 0, so its first output is `rotl(0 * 5, 7) * 9 == 0`.
fn zero_first_draw() -> Xoshiro256StarStar {
    Xoshiro256StarStar::from_state(1, 0, 0, 0)
}

/// The second `next_f64` of `zero_first_draw()`.
fn second_uniform() -> f64 {
    let mut probe = zero_first_draw();
    assert_eq!(probe.clone().next_u64(), 0);
    assert_eq!(
        probe.next_f64().to_bits(),
        0.0_f64.to_bits(),
        "first next_f64 must be exactly +0.0"
    );
    probe.next_f64()
}

#[test]
fn normal_clamps_a_zero_draw_to_the_smallest_subnormal() {
    let u2 = second_uniform();
    let z = (-2.0 * f64::from_bits(1).ln()).sqrt() * (2.0 * PI * u2).cos();
    let expected = 0.0 + 1.0 * z;
    let mut rng = zero_first_draw();
    assert_eq!(Distribution::normal(0.0, 1.0, &mut rng).to_bits(), expected.to_bits());
    // The old clamp (smallest normal) gives a different value, so the test does see the change.
    let old = (-2.0 * f64::MIN_POSITIVE.ln()).sqrt() * (2.0 * PI * u2).cos();
    assert_ne!(old, z);
}

#[test]
fn exponential_is_unchanged_by_the_clamp_change() {
    // With u = clamp, the sample is -ln(1 - u) / lambda. Both clamps (2^-1022 and 2^-1074) are far below half an
    // ulp of 1.0 (2^-53), so 1 - u rounds to exactly 1.0 for either, ln(1.0) = 0 and the sample is -0.0 for both.
    assert_eq!(1.0 - f64::MIN_POSITIVE, 1.0);
    assert_eq!(1.0 - f64::from_bits(1), 1.0);
    let old = -(1.0 - f64::MIN_POSITIVE).ln() / 1.5;
    let mut rng = zero_first_draw();
    let e = Distribution::exponential(1.5, &mut rng);
    assert_eq!(e.to_bits(), old.to_bits());
    assert_eq!(e.to_bits(), (-0.0_f64).to_bits());
}

#[test]
fn poisson_small_lambda_is_unchanged_by_the_clamp_change() {
    // Knuth's method multiplies p by the clamped draw and stops when p <= exp(-lambda). For lambda < 30,
    // exp(-lambda) > 9e-14, and p * clamp <= 2^-1022 for either clamp, so the loop stops after this draw with k = 1
    // and returns 0 for both clamps: only one draw is consumed.
    for lambda in [0.5, 5.0, 29.9] {
        let mut rng = zero_first_draw();
        assert_eq!(Distribution::poisson(lambda, &mut rng), 0);
        let mut after_one = zero_first_draw();
        after_one.next_u64();
        assert_eq!(rng.state(), after_one.state());
    }
}

#[test]
fn poisson_large_lambda_follows_the_normal_clamp() {
    // For lambda >= 30 the sample is the normal approximation, which does see the new clamp.
    let u2 = second_uniform();
    let z = (-2.0 * f64::from_bits(1).ln()).sqrt() * (2.0 * PI * u2).cos();
    let expected = (100.0 + 10.0 * z).round().max(0.0) as u64;
    let mut rng = zero_first_draw();
    assert_eq!(Distribution::poisson(100.0, &mut rng), expected);
}

#[test]
fn try_variants_match_the_panicking_ones_on_valid_input() {
    for seed in [0_u64, 1, 42, 12345] {
        let (mut a, mut b) = (Xoshiro256StarStar::new(seed), Xoshiro256StarStar::new(seed));
        for _ in 0..200 {
            let x = Distribution::exponential(0.7, &mut a);
            assert_eq!(
                Distribution::try_exponential(0.7, &mut b).map(f64::to_bits),
                Ok(x.to_bits())
            );
            let n = Distribution::normal(-3.0, 2.5, &mut a);
            assert_eq!(
                Distribution::try_normal(-3.0, 2.5, &mut b).map(f64::to_bits),
                Ok(n.to_bits())
            );
            assert_eq!(
                Distribution::try_poisson(4.0, &mut b),
                Ok(Distribution::poisson(4.0, &mut a))
            );
            assert_eq!(
                Distribution::try_poisson(250.0, &mut b),
                Ok(Distribution::poisson(250.0, &mut a))
            );
        }
        assert_eq!(a, b);
    }
    let mut rng = Xoshiro256StarStar::new(9);
    let before = rng.clone();
    assert_eq!(
        Distribution::try_normal(f64::INFINITY, 0.0, &mut rng),
        Ok(f64::INFINITY)
    );
    assert_eq!(rng, before, "std_dev == 0 returns the mean without drawing");
}

#[test]
fn try_variants_reject_bad_parameters_without_drawing() {
    let mut rng = Xoshiro256StarStar::new(7);
    let before = rng.clone();
    for lambda in [0.0, -1.0, -0.0, f64::NEG_INFINITY] {
        assert_eq!(
            Distribution::try_exponential(lambda, &mut rng),
            Err(DistributionError::ExponentialLambdaNotPositive(lambda))
        );
        assert_eq!(
            Distribution::try_poisson(lambda, &mut rng),
            Err(DistributionError::PoissonLambdaNotPositive(lambda))
        );
    }
    assert!(matches!(
        Distribution::try_exponential(f64::NAN, &mut rng),
        Err(DistributionError::ExponentialLambdaNotPositive(x)) if x.is_nan()
    ));
    assert!(matches!(
        Distribution::try_poisson(f64::NAN, &mut rng),
        Err(DistributionError::PoissonLambdaNotPositive(x)) if x.is_nan()
    ));
    assert_eq!(
        Distribution::try_normal(0.0, -1.0, &mut rng),
        Err(DistributionError::NegativeStandardDeviation(-1.0))
    );
    assert!(matches!(
        Distribution::try_normal(0.0, f64::NAN, &mut rng),
        Err(DistributionError::NegativeStandardDeviation(x)) if x.is_nan()
    ));
    assert_eq!(
        Distribution::try_normal(f64::NAN, 1.0, &mut rng),
        Err(DistributionError::NanMean)
    );
    assert_eq!(
        Distribution::try_normal(f64::NAN, 0.0, &mut rng),
        Err(DistributionError::NanMean)
    );
    assert_eq!(rng, before);
}

#[test]
fn try_poisson_rejects_unrepresentable_samples() {
    for lambda in [1e300, f64::INFINITY, 1e20] {
        let mut rng = Xoshiro256StarStar::new(3);
        assert!(matches!(
            Distribution::try_poisson(lambda, &mut rng),
            Err(DistributionError::UnrepresentablePoissonSample(_))
        ));
    }
    // The panicking variant keeps its old saturating behaviour.
    let mut rng = Xoshiro256StarStar::new(3);
    assert_eq!(Distribution::poisson(1e300, &mut rng), u64::MAX);
}

#[test]
fn error_messages_name_the_parameter() {
    assert_eq!(
        DistributionError::ExponentialLambdaNotPositive(0.0).to_string(),
        "Exponential lambda must be positive (got 0)"
    );
    assert_eq!(DistributionError::NanMean.to_string(), "Normal mean cannot be NaN");
}

#[test]
#[should_panic(expected = "Exponential lambda must be positive")]
fn exponential_still_panics() {
    let _ = Distribution::exponential(0.0, &mut Xoshiro256StarStar::new(1));
}

#[test]
#[should_panic(expected = "Standard deviation cannot be negative")]
fn normal_still_panics() {
    let _ = Distribution::normal(0.0, -1.0, &mut Xoshiro256StarStar::new(1));
}

#[test]
#[should_panic(expected = "Poisson lambda must be positive")]
fn poisson_still_panics() {
    let _ = Distribution::poisson(f64::NAN, &mut Xoshiro256StarStar::new(1));
}

#[test]
fn try_from_state_rejects_only_the_zero_state() {
    assert_eq!(Xoshiro256StarStar::try_from_state(0, 0, 0, 0), None);
    for s in [(1, 0, 0, 0), (0, 0, 0, 1), (u64::MAX, 2, 3, 4)] {
        assert_eq!(
            Xoshiro256StarStar::try_from_state(s.0, s.1, s.2, s.3),
            Some(Xoshiro256StarStar::from_state(s.0, s.1, s.2, s.3))
        );
    }
}
