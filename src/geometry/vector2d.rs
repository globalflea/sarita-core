// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D Cartesian displacement vector with 64-bit precision.

use super::point2d::Point2D;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

/// A displacement vector in 2D Cartesian coordinate space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Vector2D {
    /// Horizontal delta.
    pub dx: f64,
    /// Vertical delta.
    pub dy: f64,
}

impl Vector2D {
    /// Zero displacement vector.
    pub const ZERO: Self = Self { dx: 0.0, dy: 0.0 };

    /// Creates a new `Vector2D`.
    #[must_use]
    pub const fn new(dx: f64, dy: f64) -> Self {
        Self { dx, dy }
    }

    /// Computes vector magnitude (Euclidean length).
    #[must_use]
    pub fn magnitude(self) -> f64 {
        self.magnitude_squared().sqrt()
    }

    /// Computes squared magnitude.
    #[must_use]
    pub fn magnitude_squared(self) -> f64 {
        self.dx * self.dx + self.dy * self.dy
    }

    /// Normalizes vector to unit length. Returns `None` if zero vector.
    #[must_use]
    pub fn normalized(self) -> Option<Self> {
        let mag = self.magnitude();
        if mag <= f64::EPSILON {
            None
        } else {
            Some(Self::new(self.dx / mag, self.dy / mag))
        }
    }

    /// Dot product with another vector.
    #[must_use]
    pub fn dot(self, other: Self) -> f64 {
        self.dx * other.dx + self.dy * other.dy
    }

    /// 2D cross product scalar ($dx_1 dy_2 - dy_1 dx_2$).
    #[must_use]
    pub fn cross(self, other: Self) -> f64 {
        self.dx * other.dy - self.dy * other.dx
    }
}

impl Add for Vector2D {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.dx + rhs.dx, self.dy + rhs.dy)
    }
}

impl AddAssign for Vector2D {
    fn add_assign(&mut self, rhs: Self) {
        self.dx += rhs.dx;
        self.dy += rhs.dy;
    }
}

impl Sub for Vector2D {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.dx - rhs.dx, self.dy - rhs.dy)
    }
}

impl SubAssign for Vector2D {
    fn sub_assign(&mut self, rhs: Self) {
        self.dx -= rhs.dx;
        self.dy -= rhs.dy;
    }
}

impl Mul<f64> for Vector2D {
    type Output = Self;
    fn mul(self, rhs: f64) -> Self {
        Self::new(self.dx * rhs, self.dy * rhs)
    }
}

impl Div<f64> for Vector2D {
    type Output = Self;
    fn div(self, rhs: f64) -> Self {
        // IEEE 754 semantics (infinities/NaN) rather than a panic; Swift traps here.
        Self::new(self.dx / rhs, self.dy / rhs)
    }
}

impl Neg for Vector2D {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.dx, -self.dy)
    }
}

impl Vector2D {
    /// Unit vector, or zero when the magnitude is below `1e-9` (Swift `normalized()`).
    #[must_use]
    pub fn normalized_or_zero(self) -> Self {
        let mag = self.magnitude();
        if mag > 1e-9 { self / mag } else { Self::ZERO }
    }

    /// Distance between the tips of two vectors.
    #[must_use]
    pub fn distance_to(self, other: Self) -> f64 {
        (self - other).magnitude()
    }

    /// Squared distance between the tips of two vectors.
    #[must_use]
    pub fn distance_squared_to(self, other: Self) -> f64 {
        (self - other).magnitude_squared()
    }

    /// Direction `atan2(dy, dx)` in radians (Swift `angle` / `theta`).
    #[must_use]
    pub fn angle(self) -> f64 {
        self.dy.atan2(self.dx)
    }

    /// Rotates counter-clockwise by `radians`.
    #[must_use]
    pub fn rotated(self, radians: f64) -> Self {
        let (sin, cos) = radians.sin_cos();
        Self::new(self.dx * cos - self.dy * sin, self.dx * sin + self.dy * cos)
    }

    /// Linear interpolation towards `target`.
    #[must_use]
    pub fn lerp(self, target: Self, t: f64) -> Self {
        self + (target - self) * t
    }

    /// Component-wise comparison within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        (self.dx - other.dx).abs() <= tolerance && (self.dy - other.dy).abs() <= tolerance
    }

    /// The vector's tip as a point.
    #[must_use]
    pub const fn as_point(self) -> Point2D {
        Point2D::new(self.dx, self.dy)
    }
}

impl From<Point2D> for Vector2D {
    fn from(p: Point2D) -> Self {
        Self::new(p.x, p.y)
    }
}

impl Mul<Vector2D> for f64 {
    type Output = Vector2D;
    fn mul(self, rhs: Vector2D) -> Vector2D {
        rhs * self
    }
}

impl fmt::Display for Vector2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Vector2D({:.3}, {:.3})", self.dx, self.dy)
    }
}
