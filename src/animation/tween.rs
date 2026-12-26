// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tween animation state tracking and value interpolation.

use super::easing::{Easing, EasingType};

/// Trait for types capable of continuous linear interpolation.
pub trait Interpolatable: Sized + Copy {
    /// Linearly interpolates between `self` and `target` with fraction `t \in [0, 1]`.
    #[must_use]
    fn interpolate(self, target: Self, t: f64) -> Self;
}

impl Interpolatable for f64 {
    fn interpolate(self, target: Self, t: f64) -> Self {
        self + (target - self) * t
    }
}

/// A tween animator computing eased transitions over normalized time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tween<T: Interpolatable> {
    /// Initial value.
    pub start: T,
    /// Destination target value.
    pub end: T,
    /// Easing equation.
    pub curve: EasingType,
    /// Duration in seconds.
    pub duration_seconds: f64,
}

impl<T: Interpolatable> Tween<T> {
    /// Creates a new `Tween`.
    #[must_use]
    pub fn new(start: T, end: T, duration_seconds: f64, curve: EasingType) -> Self {
        Self {
            start,
            end,
            curve,
            duration_seconds: duration_seconds.max(0.001),
        }
    }

    /// Evaluates value at elapsed time in seconds.
    #[must_use]
    pub fn evaluate(&self, elapsed_seconds: f64) -> T {
        let progress = (elapsed_seconds / self.duration_seconds).clamp(0.0, 1.0);
        let eased_t = Easing::evaluate(self.curve, progress);
        self.start.interpolate(self.end, eased_t)
    }
}
