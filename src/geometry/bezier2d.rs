// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Cubic Bézier curve and the helpers shared with [`super::QuadraticBezier2D`].

use super::point2d::Point2D;
use super::rect2d::Rect2D;
use super::vector2d::Vector2D;
use serde::{Deserialize, Serialize};

/// Closest point on a curve to a query point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BezierClosestPointResult {
    /// Closest point on the curve.
    pub point: Point2D,
    /// Curve parameter of `point`, in `[0, 1]`.
    pub t: f64,
    /// Distance from the query point.
    pub distance: f64,
}

/// A cubic Bézier curve.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CubicBezier2D {
    /// Start point.
    pub p0: Point2D,
    /// First control point.
    pub p1: Point2D,
    /// Second control point.
    pub p2: Point2D,
    /// End point.
    pub p3: Point2D,
}

impl CubicBezier2D {
    /// All points at the origin.
    pub const ZERO: Self = Self {
        p0: Point2D::ZERO,
        p1: Point2D::ZERO,
        p2: Point2D::ZERO,
        p3: Point2D::ZERO,
    };

    /// Creates a curve.
    #[must_use]
    pub const fn new(p0: Point2D, p1: Point2D, p2: Point2D, p3: Point2D) -> Self {
        Self { p0, p1, p2, p3 }
    }

    /// The exact cubic form of a quadratic curve (degree elevation).
    #[must_use]
    pub fn from_quadratic(start: Point2D, control: Point2D, end: Point2D) -> Self {
        super::QuadraticBezier2D::new(start, control, end).elevate_to_cubic()
    }

    /// Point at parameter `t` (Swift `point(at:)` / `evaluate(at:)`).
    #[must_use]
    pub fn evaluate(self, t: f64) -> Point2D {
        let u = 1.0 - t;
        let (uuu, c1, c2, ttt) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        Point2D::new(
            uuu * self.p0.x + c1 * self.p1.x + c2 * self.p2.x + ttt * self.p3.x,
            uuu * self.p0.y + c1 * self.p1.y + c2 * self.p2.y + ttt * self.p3.y,
        )
    }

    /// First derivative at `t`.
    #[must_use]
    pub fn derivative(self, t: f64) -> Vector2D {
        let u = 1.0 - t;
        let (c0, c1, c2) = (3.0 * u * u, 6.0 * u * t, 3.0 * t * t);
        (self.p1 - self.p0) * c0 + (self.p2 - self.p1) * c1 + (self.p3 - self.p2) * c2
    }

    /// Second derivative at `t`.
    #[must_use]
    pub fn second_derivative(self, t: f64) -> Vector2D {
        let u = 1.0 - t;
        let a = (self.p2 - self.p1) - (self.p1 - self.p0);
        let b = (self.p3 - self.p2) - (self.p2 - self.p1);
        a * (6.0 * u) + b * (6.0 * t)
    }

    /// Unit tangent at `t`; falls back to the chord direction, then `(1, 0)`, when the derivative vanishes.
    #[must_use]
    pub fn tangent(self, t: f64) -> Vector2D {
        let unit = |v: Vector2D| (v.magnitude() > 1e-9).then(|| v / v.magnitude());
        unit(self.derivative(t))
            .or_else(|| unit(self.p3 - self.p0))
            .unwrap_or(Vector2D::new(1.0, 0.0))
    }

    /// Left-hand unit normal at `t`.
    #[must_use]
    pub fn normal(self, t: f64) -> Vector2D {
        let tan = self.tangent(t);
        Vector2D::new(-tan.dy, tan.dx)
    }

    /// De Casteljau split at `t` into the left and right halves.
    #[must_use]
    pub fn split(self, t: f64) -> (Self, Self) {
        let (q0, q1, q2) = (
            self.p0.lerp(self.p1, t),
            self.p1.lerp(self.p2, t),
            self.p2.lerp(self.p3, t),
        );
        let (r0, r1) = (q0.lerp(q1, t), q1.lerp(q2, t));
        let s = r0.lerp(r1, t);
        (Self::new(self.p0, q0, r0, s), Self::new(s, r1, q2, self.p3))
    }

    /// Length of the polyline through `samples` (at least 4) equal steps in `t` (Swift default 24).
    #[must_use]
    pub fn arc_length(self, samples: usize) -> f64 {
        sampled_length(|t| self.evaluate(t), self.p0, samples)
    }

    /// Adaptive length: subdivides until the control polygon and the chord agree within `tolerance` (depth ≤ 12).
    #[must_use]
    pub fn approximate_length(self, tolerance: f64) -> f64 {
        fn go(c: CubicBezier2D, tol: f64, depth: u32) -> f64 {
            let chord = c.p0.distance_to(c.p3);
            let poly = c.p0.distance_to(c.p1) + c.p1.distance_to(c.p2) + c.p2.distance_to(c.p3);
            let (l, r) = c.split(0.5);
            let split_chord = l.p0.distance_to(l.p3) + r.p0.distance_to(r.p3);
            if depth >= 12 || ((poly - chord).abs() <= tol && (split_chord - chord).abs() <= tol) {
                return split_chord;
            }
            go(l, tol * 0.5, depth + 1) + go(r, tol * 0.5, depth + 1)
        }
        go(self, tolerance.max(1e-9), 0)
    }

    /// Exact axis-aligned bounds (endpoints plus interior derivative roots).
    #[must_use]
    pub fn bounding_box(self) -> Rect2D {
        let (mut min_x, mut max_x) = (self.p0.x.min(self.p3.x), self.p0.x.max(self.p3.x));
        let (mut min_y, mut max_y) = (self.p0.y.min(self.p3.y), self.p0.y.max(self.p3.y));
        for t in derivative_roots(self.p0.x, self.p1.x, self.p2.x, self.p3.x) {
            let x = self.evaluate(t).x;
            min_x = min_x.min(x);
            max_x = max_x.max(x);
        }
        for t in derivative_roots(self.p0.y, self.p1.y, self.p2.y, self.p3.y) {
            let y = self.evaluate(t).y;
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        Rect2D::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Parameter of the point closest to `target`: coarse sampling (`samples` ≥ 4, Swift default 20) refined by a
    /// guarded Newton–Raphson.
    #[must_use]
    pub fn closest_parameter(self, target: Point2D, samples: usize) -> f64 {
        closest_parameter(
            |t| self.evaluate(t),
            |t| self.derivative(t),
            |t| self.second_derivative(t),
            target,
            samples,
        )
    }

    /// Closest point to `target` (Swift default 30 steps).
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

    /// Control points equal within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        [
            (self.p0, other.p0),
            (self.p1, other.p1),
            (self.p2, other.p2),
            (self.p3, other.p3),
        ]
        .iter()
        .all(|(a, b)| a.is_approximately_equal(*b, tolerance))
    }
}

impl std::fmt::Display for CubicBezier2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "CubicBezier2D({} -> {} -> {} -> {})",
            self.p0, self.p1, self.p2, self.p3
        )
    }
}

/// Roots of one coordinate's derivative strictly inside `(0, 1)`.
fn derivative_roots(p0: f64, p1: f64, p2: f64, p3: f64) -> Vec<f64> {
    let a = 3.0 * (-p0 + 3.0 * p1 - 3.0 * p2 + p3);
    let b = 6.0 * (p0 - 2.0 * p1 + p2);
    let c = 3.0 * (p1 - p0);
    let inside = |t: f64| t > 0.0 && t < 1.0;
    if a.abs() < 1e-9 {
        return if b.abs() > 1e-9 && inside(-c / b) {
            vec![-c / b]
        } else {
            Vec::new()
        };
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return Vec::new();
    }
    let root = disc.sqrt();
    let (t1, t2) = ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
    let mut roots = Vec::with_capacity(2);
    if inside(t1) {
        roots.push(t1);
    }
    if inside(t2) && (t2 - t1).abs() > 1e-6 {
        roots.push(t2);
    }
    roots
}

pub(super) fn sampled_length(point: impl Fn(f64) -> Point2D, start: Point2D, samples: usize) -> f64 {
    let n = samples.max(4);
    let mut prev = start;
    let mut len = 0.0;
    for i in 1..=n {
        let curr = point(i as f64 / n as f64);
        len += prev.distance_to(curr);
        prev = curr;
    }
    len
}

pub(super) fn closest_parameter(
    point: impl Fn(f64) -> Point2D,
    d1: impl Fn(f64) -> Vector2D,
    d2: impl Fn(f64) -> Vector2D,
    target: Point2D,
    samples: usize,
) -> f64 {
    let steps = samples.max(4);
    let (mut best_t, mut best) = (0.0, point(0.0).distance_squared_to(target));
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let d = point(t).distance_squared_to(target);
        if d < best {
            (best_t, best) = (t, d);
        }
    }
    let mut t = best_t;
    for _ in 0..8 {
        let (diff, v1, v2) = (point(t) - target, d1(t), d2(t));
        let f = diff.dot(v1);
        let f_prime = v1.magnitude_squared() + diff.dot(v2);
        if f_prime.abs() <= 1e-12 {
            break;
        }
        let next = (t - f / f_prime).clamp(0.0, 1.0);
        let next_d = point(next).distance_squared_to(target);
        if next_d < best {
            (best_t, best, t) = (next, next_d, next);
            continue;
        }
        let half = (0.5 * (t + next)).clamp(0.0, 1.0);
        let half_d = point(half).distance_squared_to(target);
        if half_d < best {
            (best_t, best, t) = (half, half_d, half);
        } else {
            break;
        }
    }
    best_t
}
