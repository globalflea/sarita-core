// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from Robert Penner's easing equations (http://robertpenner.com/easing/),
// Copyright (c) 2001 Robert Penner, BSD-3-Clause (LICENSES/robert-penner.txt).
// Changed: rewritten from ActionScript in Rust, for a progress from 0 to 1; ElasticIn and ElasticOut have the period 0.4, not 0.3.

//! 31 Robert Penner easing equations for vector animation and interpolation.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Robert Penner easing curve identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EasingType {
    /// Linear (constant velocity).
    Linear,
    /// Quadratic acceleration ($t^2$).
    QuadraticIn,
    /// Quadratic deceleration.
    QuadraticOut,
    /// Quadratic acceleration and deceleration.
    QuadraticInOut,
    /// Cubic acceleration ($t^3$).
    CubicIn,
    /// Cubic deceleration.
    CubicOut,
    /// Cubic acceleration and deceleration.
    CubicInOut,
    /// Quartic acceleration ($t^4$).
    QuarticIn,
    /// Quartic deceleration.
    QuarticOut,
    /// Quartic acceleration and deceleration.
    QuarticInOut,
    /// Quintic acceleration ($t^5$).
    QuinticIn,
    /// Quintic deceleration.
    QuinticOut,
    /// Quintic acceleration and deceleration.
    QuinticInOut,
    /// Sinusoidal acceleration.
    SinusoidalIn,
    /// Sinusoidal deceleration.
    SinusoidalOut,
    /// Sinusoidal acceleration and deceleration.
    SinusoidalInOut,
    /// Exponential acceleration ($2^{10(t-1)}$).
    ExponentialIn,
    /// Exponential deceleration ($1 - 2^{-10t}$).
    ExponentialOut,
    /// Exponential acceleration and deceleration.
    ExponentialInOut,
    /// Circular acceleration.
    CircularIn,
    /// Circular deceleration.
    CircularOut,
    /// Circular acceleration and deceleration.
    CircularInOut,
    /// Overshooting anticipation.
    BackIn,
    /// Overshooting landing.
    BackOut,
    /// Overshooting anticipation and landing.
    BackInOut,
    /// Elastic oscillating spring acceleration.
    ElasticIn,
    /// Elastic oscillating spring deceleration.
    ElasticOut,
    /// Elastic oscillating spring acceleration and deceleration.
    ElasticInOut,
    /// Decaying bounce acceleration.
    BounceIn,
    /// Decaying bounce deceleration.
    BounceOut,
    /// Decaying bounce acceleration and deceleration.
    BounceInOut,
}

/// Easing evaluator.
pub struct Easing;

impl Easing {
    /// Evaluates an easing curve at normalized progress parameter $t \in [0, 1]$.
    #[must_use]
    #[rustfmt::skip] // keeps the dense table layout; reflowing pushes it past clippy::too_many_lines
    pub fn evaluate(curve: EasingType, progress: f64) -> f64 {
        if progress <= 0.0 {
            return 0.0;
        }
        if progress >= 1.0 {
            return 1.0;
        }
        let t = progress;

        match curve {
            EasingType::Linear => t,
            EasingType::QuadraticIn => t * t,
            EasingType::QuadraticOut => t * (2.0 - t),
            EasingType::QuadraticInOut => {
                if t < 0.5 { 2.0 * t * t } else { -1.0 + (4.0 - 2.0 * t) * t }
            }
            EasingType::CubicIn => t * t * t,
            EasingType::CubicOut => { let f = t - 1.0; f * f * f + 1.0 }
            EasingType::CubicInOut => {
                if t < 0.5 { 4.0 * t * t * t } else { (t - 1.0) * (2.0 * t - 2.0).powi(2) + 1.0 }
            }
            EasingType::QuarticIn => t * t * t * t,
            EasingType::QuarticOut => { let f = t - 1.0; f * f * f * (1.0 - t) + 1.0 }
            EasingType::QuarticInOut => {
                if t < 0.5 { 8.0 * t.powi(4) } else { let f = t - 1.0; -8.0 * f.powi(4) + 1.0 }
            }
            EasingType::QuinticIn => t.powi(5),
            EasingType::QuinticOut => { let f = t - 1.0; f.powi(5) + 1.0 }
            EasingType::QuinticInOut => {
                if t < 0.5 { 16.0 * t.powi(5) } else { let f = 2.0 * t - 2.0; 0.5 * f.powi(5) + 1.0 }
            }
            EasingType::SinusoidalIn => 1.0 - (t * PI * 0.5).cos(),
            EasingType::SinusoidalOut => (t * PI * 0.5).sin(),
            EasingType::SinusoidalInOut => 0.5 * (1.0 - (PI * t).cos()),
            EasingType::ExponentialIn => 2.0_f64.powf(10.0 * (t - 1.0)),
            EasingType::ExponentialOut => 1.0 - 2.0_f64.powf(-10.0 * t),
            EasingType::ExponentialInOut => {
                if t < 0.5 { 0.5 * 2.0_f64.powf(20.0 * t - 10.0) } else { -0.5 * 2.0_f64.powf(-20.0 * t + 10.0) + 1.0 }
            }
            EasingType::CircularIn => 1.0 - (1.0 - t * t).sqrt(),
            EasingType::CircularOut => (1.0 - (t - 1.0).powi(2)).sqrt(),
            EasingType::CircularInOut => {
                if t < 0.5 { 0.5 * (1.0 - (1.0 - 4.0 * t * t).sqrt()) } else { 0.5 * ((-((2.0 * t - 2.0).powi(2)) + 1.0).sqrt() + 1.0) }
            }
            EasingType::BackIn => { let s = 1.70158; t * t * ((s + 1.0) * t - s) }
            EasingType::BackOut => { let s = 1.70158; let f = t - 1.0; f * f * ((s + 1.0) * f + s) + 1.0 }
            EasingType::BackInOut => {
                let s = 1.70158 * 1.525;
                if t < 0.5 { 0.5 * (2.0 * t).powi(2) * ((s + 1.0) * 2.0 * t - s) }
                else { let f = 2.0 * t - 2.0; 0.5 * (f * f * ((s + 1.0) * f + s) + 2.0) }
            }
            EasingType::ElasticIn => {
                -2.0_f64.powf(10.0 * (t - 1.0)) * ((t - 1.1) * 2.0 * PI / 0.4).sin()
            }
            EasingType::ElasticOut => {
                2.0_f64.powf(-10.0 * t) * ((t - 0.1) * 2.0 * PI / 0.4).sin() + 1.0
            }
            EasingType::ElasticInOut => Self::elastic_in_out(t),
            EasingType::BounceIn => 1.0 - Self::bounce_out(1.0 - t),
            EasingType::BounceOut => Self::bounce_out(t),
            EasingType::BounceInOut => {
                if t < 0.5 { 0.5 * (1.0 - Self::bounce_out(1.0 - 2.0 * t)) }
                else { 0.5 * Self::bounce_out(2.0 * t - 1.0) + 0.5 }
            }
        }
    }

    /// Penner's elastic in-and-out curve for a run from 0 to 1 in unit time, with his default period of `0.3 · 1.5`
    /// (`ElasticIn` and `ElasticOut` use 0.4 instead of his 0.3).
    ///
    /// He counts time from the middle in half durations, `w = 2t − 1`, shifts the sine by a quarter of the period, and
    /// has `−½ 2^(10w) sin(2π (w − p/4) / p)` before the middle and `1 + ½ 2^(−10w) sin(2π (w − p/4) / p)` after it.
    /// Since `sin(θ − π/2) = −cos θ`, both halves are the same swing, taken from 0 or from 1.
    ///
    /// Written from his equation on 2026-12-26.
    fn elastic_in_out(t: f64) -> f64 {
        const PERIOD: f64 = 0.3 * 1.5;
        let from_middle = 2.0 * t - 1.0;
        let swing = 0.5 * (-10.0 * from_middle.abs()).exp2() * (2.0 * PI * from_middle / PERIOD).cos();
        if from_middle < 0.0 { swing } else { 1.0 - swing }
    }

    fn bounce_out(t: f64) -> f64 {
        if t < 1.0 / 2.75 {
            7.5625 * t * t
        } else if t < 2.0 / 2.75 {
            let f = t - 1.5 / 2.75;
            7.5625 * f * f + 0.75
        } else if t < 2.5 / 2.75 {
            let f = t - 2.25 / 2.75;
            7.5625 * f * f + 0.9375
        } else {
            let f = t - 2.625 / 2.75;
            7.5625 * f * f + 0.984375
        }
    }
}
