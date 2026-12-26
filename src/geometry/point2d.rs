// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D Cartesian point with 64-bit precision.

use super::vector2d::Vector2D;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// A point in 2D Cartesian coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2D {
    /// Horizontal X coordinate.
    pub x: f64,
    /// Vertical Y coordinate.
    pub y: f64,
}

impl Point2D {
    /// The origin `(0.0, 0.0)`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Creates a new `Point2D`.
    #[must_use]
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Computes Euclidean distance to another point.
    #[must_use]
    pub fn distance_to(self, other: Self) -> f64 {
        (self - other).magnitude()
    }

    /// Computes squared Euclidean distance (avoids square root).
    #[must_use]
    pub fn distance_squared_to(self, other: Self) -> f64 {
        (self - other).magnitude_squared()
    }

    /// Linear interpolation between `self` and `target` by factor `t`.
    #[must_use]
    pub fn lerp(self, target: Self, t: f64) -> Self {
        Self {
            x: self.x + (target.x - self.x) * t,
            y: self.y + (target.y - self.y) * t,
        }
    }

    /// Tests if this point is approximately equal to another within tolerance.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        (self.x - other.x).abs() <= tolerance && (self.y - other.y).abs() <= tolerance
    }
}

impl Add<Vector2D> for Point2D {
    type Output = Self;
    fn add(self, rhs: Vector2D) -> Self {
        Self::new(self.x + rhs.dx, self.y + rhs.dy)
    }
}

impl AddAssign<Vector2D> for Point2D {
    fn add_assign(&mut self, rhs: Vector2D) {
        self.x += rhs.dx;
        self.y += rhs.dy;
    }
}

impl Sub<Vector2D> for Point2D {
    type Output = Self;
    fn sub(self, rhs: Vector2D) -> Self {
        Self::new(self.x - rhs.dx, self.y - rhs.dy)
    }
}

impl SubAssign<Vector2D> for Point2D {
    fn sub_assign(&mut self, rhs: Vector2D) {
        self.x -= rhs.dx;
        self.y -= rhs.dy;
    }
}

impl Sub for Point2D {
    type Output = Vector2D;
    fn sub(self, rhs: Self) -> Vector2D {
        Vector2D::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Neg for Point2D {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y)
    }
}

impl Point2D {
    /// Distance from the origin.
    #[must_use]
    pub fn magnitude(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// Squared distance from the origin.
    #[must_use]
    pub fn squared_magnitude(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    /// Dot product treating both points as position vectors.
    #[must_use]
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }

    /// 2D cross product (z component) treating both points as position vectors.
    #[must_use]
    pub fn cross(self, other: Self) -> f64 {
        self.x * other.y - self.y * other.x
    }

    /// Unit-length position vector, or the origin when the magnitude is below `1e-9` (Swift `normalized()`).
    #[must_use]
    pub fn normalized(self) -> Self {
        let mag = self.magnitude();
        if mag > 1e-9 {
            Self::new(self.x / mag, self.y / mag)
        } else {
            Self::ZERO
        }
    }

    /// Polar angle `atan2(y, x)` in radians.
    #[must_use]
    pub fn theta(self) -> f64 {
        self.y.atan2(self.x)
    }

    /// Signed angle in radians from this position vector to `other`'s, in `(-π, π]`.
    #[must_use]
    pub fn angle_to(self, other: Self) -> f64 {
        self.cross(other).atan2(self.dot(other))
    }

    /// Rotates counter-clockwise by `radians` around `pivot`.
    #[must_use]
    pub fn rotated(self, radians: f64, pivot: Self) -> Self {
        let (sin, cos) = radians.sin_cos();
        let (dx, dy) = (self.x - pivot.x, self.y - pivot.y);
        Self::new(dx * cos - dy * sin + pivot.x, dx * sin + dy * cos + pivot.y)
    }

    /// The point as a displacement from the origin.
    #[must_use]
    pub const fn as_vector(self) -> Vector2D {
        Vector2D::new(self.x, self.y)
    }
}

impl From<Vector2D> for Point2D {
    fn from(v: Vector2D) -> Self {
        Self::new(v.dx, v.dy)
    }
}

impl Add for Point2D {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl AddAssign for Point2D {
    fn add_assign(&mut self, rhs: Self) {
        self.x += rhs.x;
        self.y += rhs.y;
    }
}

impl SubAssign for Point2D {
    fn sub_assign(&mut self, rhs: Self) {
        self.x -= rhs.x;
        self.y -= rhs.y;
    }
}

impl Mul<f64> for Point2D {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.x * rhs, self.y * rhs)
    }
}

impl Mul<Point2D> for f64 {
    type Output = Point2D;
    fn mul(self, rhs: Point2D) -> Point2D {
        rhs * self
    }
}

/// Division by zero yields infinities/NaN (IEEE 754) instead of trapping like Swift's precondition.
impl Div<f64> for Point2D {
    type Output = Self;
    fn div(self, rhs: f64) -> Self {
        Self::new(self.x / rhs, self.y / rhs)
    }
}

/// Lexicographic order: by `x`, then `y` (Swift `Comparable`). `None` when a coordinate is NaN.
impl PartialOrd for Point2D {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        match self.x.partial_cmp(&other.x)? {
            Ordering::Equal => self.y.partial_cmp(&other.y),
            ord => Some(ord),
        }
    }
}

impl fmt::Display for Point2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Point2D({:.3}, {:.3})", self.x, self.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_point_operations() {
        let p1 = Point2D::new(1.0, 2.0);
        let v = Vector2D::new(3.0, 4.0);
        let p2 = p1 + v;
        assert_eq!(p2, Point2D::new(4.0, 6.0));
        assert_eq!(p2 - p1, v);
        assert_eq!(p1.distance_to(Point2D::new(4.0, 6.0)), 5.0);
    }
}
