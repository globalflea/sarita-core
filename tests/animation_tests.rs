// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

use sarita_core::animation::{Easing, EasingType, Tween};

#[test]
fn test_easing_curves_and_tween() {
    assert_eq!(Easing::evaluate(EasingType::Linear, 0.0), 0.0);
    assert_eq!(Easing::evaluate(EasingType::Linear, 0.5), 0.5);
    assert_eq!(Easing::evaluate(EasingType::Linear, 1.0), 1.0);

    let quad = Easing::evaluate(EasingType::QuadraticIn, 0.5);
    assert_eq!(quad, 0.25);

    let bounce = Easing::evaluate(EasingType::BounceOut, 1.0);
    assert_eq!(bounce, 1.0);

    let tween = Tween::new(0.0, 100.0, 2.0, EasingType::Linear);
    assert_eq!(tween.evaluate(0.0), 0.0);
    assert_eq!(tween.evaluate(1.0), 50.0);
    assert_eq!(tween.evaluate(2.0), 100.0);
    assert_eq!(tween.evaluate(3.0), 100.0); // clamped
}

fn elastic(t: f64) -> f64 {
    Easing::evaluate(EasingType::ElasticInOut, t)
}

/// Penner's equation as he publishes it, for a run of `change` from `start` in the time `duration`.
fn elastic_as_published(time: f64, start: f64, change: f64, duration: f64) -> f64 {
    let period = duration * (0.3 * 1.5);
    let shift = period / 4.0;
    let after_middle = time / (duration / 2.0) - 1.0;
    let wave = ((after_middle * duration - shift) * std::f64::consts::TAU / period).sin();
    if after_middle < 0.0 {
        start - 0.5 * change * 2.0_f64.powf(10.0 * after_middle) * wave
    } else {
        start + change + 0.5 * change * 2.0_f64.powf(-10.0 * after_middle) * wave
    }
}

#[test]
fn elastic_in_out_is_the_published_equation() {
    for i in 1..1000 {
        let t = f64::from(i) / 1000.0;
        assert!(
            (elastic(t) - elastic_as_published(t, 0.0, 1.0, 1.0)).abs() < 1e-14,
            "t = {t}"
        );
        let scaled = elastic_as_published(4.0 * t, 5.0, 3.0, 4.0);
        assert!((5.0 + 3.0 * elastic(t) - scaled).abs() < 1e-13, "t = {t}");
    }
}

/// Where the cosine is 0, 1 or -1 the value is known: `w = p k/4`, `t = (1 + w)/2`.
#[test]
fn elastic_in_out_known_points_and_symmetry() {
    assert_eq!((elastic(0.0), elastic(0.5), elastic(1.0)), (0.0, 0.5, 1.0));
    assert_eq!((elastic(-0.1), elastic(1.1)), (0.0, 1.0));
    assert!(elastic(f64::NAN).is_nan());
    assert!((elastic(0.5 + 0.45 / 8.0) - 1.0).abs() < 1e-15); // quarter period: at the target
    let overshoot = 1.0 + 0.5 * 2.0_f64.powf(-2.25); // half a period after the middle
    assert!((elastic(0.5 + 0.45 / 4.0) - overshoot).abs() < 1e-15);
    assert!((elastic(0.5 - 0.45 / 4.0) - (1.0 - overshoot)).abs() < 1e-15);
    for i in 1..500 {
        let t = f64::from(i) / 1000.0;
        assert!((elastic(t) + elastic(1.0 - t) - 1.0).abs() < 1e-14, "t = {t}");
    }
}
