// Copyright (c) 2026 the Sarita project authors

//! 2D ellipse defined by its center point and radii along X and Y axes.

use super::{Point2D, Rect2D};
use std::f64::consts::PI;

/// A 2D ellipse defined by center point and radii along X and Y axes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ellipse2D {
    /// Center point of the ellipse.
    pub center: Point2D,
    /// Semi-major / semi-minor horizontal radius.
    pub radius_x: f64,
    /// Semi-major / semi-minor vertical radius.
    pub radius_y: f64,
}

impl Ellipse2D {
    /// Zero-sized ellipse at the coordinate origin.
    pub const ZERO: Self = Self {
        center: Point2D::ZERO,
        radius_x: 0.0,
        radius_y: 0.0,
    };

    /// Creates an ellipse with center and horizontal/vertical radii.
    #[must_use]
    pub fn new(center: Point2D, radius_x: f64, radius_y: f64) -> Self {
        Self {
            center,
            radius_x: radius_x.max(0.0),
            radius_y: radius_y.max(0.0),
        }
    }

    /// Creates a circular ellipse with uniform radius.
    #[must_use]
    pub fn circle(center: Point2D, radius: f64) -> Self {
        Self::new(center, radius, radius)
    }

    /// Surface area of the ellipse ($\pi \cdot r_x \cdot r_y$).
    #[inline]
    #[must_use]
    pub fn area(&self) -> f64 {
        PI * self.radius_x * self.radius_y
    }

    /// Perimeter circumference approximation using Ramanujan's formula.
    #[must_use]
    pub fn circumference(&self) -> f64 {
        let a = self.radius_x;
        let b = self.radius_y;
        if (a + b) < 1e-12 {
            return 0.0;
        }
        let h = ((a - b) * (a - b)) / ((a + b) * (a + b));
        PI * (a + b) * (1.0 + (3.0 * h) / (10.0 + (4.0 - 3.0 * h).sqrt()))
    }

    /// Tests whether the given point lies inside or on the ellipse perimeter.
    #[must_use]
    pub fn contains_point(&self, point: Point2D) -> bool {
        if self.radius_x <= 1e-9 || self.radius_y <= 1e-9 {
            return false;
        }
        let dx = (point.x - self.center.x) / self.radius_x;
        let dy = (point.y - self.center.y) / self.radius_y;
        (dx * dx + dy * dy) <= 1.0 + 1e-9
    }

    /// Computes the point on the perimeter at a given angle in radians.
    #[must_use]
    pub fn point_at_angle(&self, radians: f64) -> Point2D {
        Point2D::new(
            self.center.x + self.radius_x * radians.cos(),
            self.center.y + self.radius_y * radians.sin(),
        )
    }

    /// Smallest axis-aligned bounding box enclosing this ellipse.
    #[must_use]
    pub fn bounding_box(&self) -> Rect2D {
        Rect2D::new(
            self.center.x - self.radius_x,
            self.center.y - self.radius_y,
            self.radius_x * 2.0,
            self.radius_y * 2.0,
        )
    }

    /// Intersects a ray from center toward `target`, returning the boundary point.
    #[must_use]
    pub fn intersection_with_ray(&self, target: Point2D) -> Point2D {
        let angle = (target.y - self.center.y).atan2(target.x - self.center.x);
        self.point_at_angle(angle)
    }

    /// Epsilon-tolerant comparison.
    #[must_use]
    pub fn is_approximately_equal(&self, other: &Self, tolerance: f64) -> bool {
        self.center.is_approximately_equal(other.center, tolerance)
            && (self.radius_x - other.radius_x).abs() <= tolerance
            && (self.radius_y - other.radius_y).abs() <= tolerance
    }
}

impl std::fmt::Display for Ellipse2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Ellipse2D(center: {}, rx: {:.2}, ry: {:.2})",
            self.center, self.radius_x, self.radius_y
        )
    }
}
