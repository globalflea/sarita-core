// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Quadratic Bézier curve.

use super::bezier2d::{BezierClosestPointResult, CubicBezier2D, closest_parameter, sampled_length};
use super::point2d::Point2D;
use super::rect2d::Rect2D;
use super::vector2d::Vector2D;
use serde::{Deserialize, Serialize};

/// A quadratic Bézier curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QuadraticBezier2D {
    /// Start point.
    pub p0: Point2D,
    /// Control point.
    pub p1: Point2D,
    /// End point.
    pub p2: Point2D,
}

impl QuadraticBezier2D {
    /// All points at the origin.
    pub const ZERO: Self = Self {
        p0: Point2D::ZERO,
        p1: Point2D::ZERO,
        p2: Point2D::ZERO,
    };

    /// Creates a curve.
    #[must_use]
    pub const fn new(p0: Point2D, p1: Point2D, p2: Point2D) -> Self {
        Self { p0, p1, p2 }
    }

    /// Point at parameter `t`.
    #[must_use]
    pub fn evaluate(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let (uu, ut2, tt) = (u * u, 2.0 * u * t, t * t);
        Point2D::new(
            uu * self.p0.x + ut2 * self.p1.x + tt * self.p2.x,
            uu * self.p0.y + ut2 * self.p1.y + tt * self.p2.y,
        )
    }

    /// First derivative at `t`.
    #[must_use]
    pub fn derivative(self, t: f64) -> Vector2D {
        ((self.p1 - self.p0) * (1.0 - t) + (self.p2 - self.p1) * t) * 2.0
    }

    /// Second derivative (constant along the curve).
    #[must_use]
    pub fn second_derivative(self) -> Vector2D {
        ((self.p2 - self.p1) - (self.p1 - self.p0)) * 2.0
    }

    /// Tangent at `t` — the raw derivative, not normalised (as in Swift).
    #[must_use]
    pub fn tangent(self, t: f64) -> Vector2D {
        self.derivative(t)
    }

    /// De Casteljau split at `t`.
    #[must_use]
    pub fn split(self, t: f64) -> (Self, Self) {
        let (q0, q1) = (self.p0.lerp(self.p1, t), self.p1.lerp(self.p2, t));
        let r = q0.lerp(q1, t);
        (Self::new(self.p0, q0, r), Self::new(r, q1, self.p2))
    }

    /// Length of the polyline through `samples` (at least 4) equal steps in `t` (Swift default 16).
    #[must_use]
    pub fn arc_length(self, samples: usize) -> f64 {
        sampled_length(|t| self.evaluate(t), self.p0, samples)
    }

    /// Adaptive length within `tolerance` (subdivision depth ≤ 12).
    #[must_use]
    pub fn approximate_length(self, tolerance: f64) -> f64 {
        fn go(c: QuadraticBezier2D, tol: f64, depth: u32) -> f64 {
            let chord = c.p0.distance_to(c.p2);
            let poly = c.p0.distance_to(c.p1) + c.p1.distance_to(c.p2);
            let (l, r) = c.split(0.5);
            let split_chord = l.p0.distance_to(l.p2) + r.p0.distance_to(r.p2);
            if depth >= 12 || ((poly - chord).abs() <= tol && (split_chord - chord).abs() <= tol) {
                return split_chord;
            }
            go(l, tol * 0.5, depth + 1) + go(r, tol * 0.5, depth + 1)
        }
        go(self, tolerance.max(1e-9), 0)
    }

    /// Exact axis-aligned bounds.
    #[must_use]
    pub fn bounding_box(self) -> Rect2D {
        let extreme = |a: f64, b: f64, c: f64| {
            let denom = a - 2.0 * b + c;
            let t = (a - b) / denom;
            (denom.abs() > 1e-9 && t > 0.0 && t < 1.0).then_some(t)
        };
        let (mut min_x, mut max_x) = (self.p0.x.min(self.p2.x), self.p0.x.max(self.p2.x));
        let (mut min_y, mut max_y) = (self.p0.y.min(self.p2.y), self.p0.y.max(self.p2.y));
        if let Some(t) = extreme(self.p0.x, self.p1.x, self.p2.x) {
            let x = self.evaluate(t).x;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
        }
        if let Some(t) = extreme(self.p0.y, self.p1.y, self.p2.y) {
            let y = self.evaluate(t).y;
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        Rect2D::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Parameter of the point closest to `target` (Swift default 20 samples).
    #[must_use]
    pub fn closest_parameter(self, target: Point2D, samples: usize) -> f64 {
        let d2 = self.second_derivative();
        closest_parameter(|t| self.evaluate(t), |t| self.derivative(t), |_| d2, target, samples)
    }

    /// Closest point to `target`.
    #[must_use]
    pub fn closest_point(self, target: Point2D, steps: usize) -> BezierClosestPointResult {
        let t = self.closest_parameter(target, steps);
        let point = self.evaluate(t);
        BezierClosestPointResult {
            point,
            t,
            distance: point.distance_to(target),
        }
    }

    /// The identical curve as a cubic.
    #[must_use]
    pub fn elevate_to_cubic(self) -> CubicBezier2D {
        let c1 = self.p0 + (self.p1 - self.p0) * (2.0 / 3.0);
        let c2 = self.p2 + (self.p1 - self.p2) * (2.0 / 3.0);
        CubicBezier2D::new(self.p0, c1, c2, self.p2)
    }

    /// Control points equal within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        self.p0.is_approximately_equal(other.p0, tolerance)
            && self.p1.is_approximately_equal(other.p1, tolerance)
            && self.p2.is_approximately_equal(other.p2, tolerance)
    }
}

impl std::fmt::Display for QuadraticBezier2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "QuadraticBezier2D({} -> {} -> {})", self.p0, self.p1, self.p2)
    }
}
