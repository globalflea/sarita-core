// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D circle and circular arc.

use super::line2d::Line2D;
use super::point2d::Point2D;
use super::rect2d::Rect2D;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
use std::fmt;

/// A circle given by its center and a non-negative radius.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Circle2D {
    /// Center.
    pub center: Point2D,
    /// Radius (≥ 0).
    pub radius: f64,
}

impl Circle2D {
    /// Zero-radius circle at the origin.
    pub const ZERO: Self = Self {
        center: Point2D::ZERO,
        radius: 0.0,
    };

    /// Creates a circle; a negative radius is clamped to 0 (Swift `max(0, radius)`).
    #[must_use]
    pub fn new(center: Point2D, radius: f64) -> Self {
        Self {
            center,
            radius: radius.max(0.0),
        }
    }

    /// Circle centred at `(x, y)`.
    #[must_use]
    pub fn from_coords(x: f64, y: f64, radius: f64) -> Self {
        Self::new(Point2D::new(x, y), radius)
    }

    /// `2r`.
    #[must_use]
    pub fn diameter(self) -> f64 {
        self.radius * 2.0
    }

    /// `πr²`.
    #[must_use]
    pub fn area(self) -> f64 {
        PI * self.radius * self.radius
    }

    /// `2πr`.
    #[must_use]
    pub fn circumference(self) -> f64 {
        TAU * self.radius
    }

    /// Whether `point` is inside or on the circle (1e-9 tolerance on the squared distance).
    #[must_use]
    pub fn contains_point(self, point: Point2D) -> bool {
        self.center.distance_squared_to(point) <= self.radius * self.radius + 1e-9
    }

    /// Axis-aligned bounds.
    #[must_use]
    pub fn bounding_box(self) -> Rect2D {
        Rect2D::new(
            self.center.x - self.radius,
            self.center.y - self.radius,
            self.radius * 2.0,
            self.radius * 2.0,
        )
    }

    /// Whether the two discs overlap or touch.
    #[must_use]
    pub fn intersects_circle(self, other: Self) -> bool {
        let max_r = self.radius + other.radius;
        self.center.distance_squared_to(other.center) <= max_r * max_r + 1e-9
    }

    /// Whether the disc overlaps `rect` (closest point of the rectangle is inside the circle).
    #[must_use]
    pub fn intersects_rect(self, rect: Rect2D) -> bool {
        let closest = Point2D::new(
            self.center.x.clamp(rect.min_x(), rect.max_x()),
            self.center.y.clamp(rect.min_y(), rect.max_y()),
        );
        self.contains_point(closest)
    }

    /// Points where the circle meets the segment `line`, in order along the segment (0, 1 or 2 points).
    #[must_use]
    pub fn intersection_points(self, line: Line2D) -> Vec<Point2D> {
        let d = line.unit_vector();
        let f = line.start - self.center;
        let a = d.dot(d);
        let b = 2.0 * f.dot(d);
        let c = f.magnitude_squared() - self.radius * self.radius;
        let disc = b * b - 4.0 * a * c;
        if disc < 0.0 || a == 0.0 {
            return Vec::new();
        }
        let root = disc.sqrt();
        let (t1, t2) = ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
        let len = line.length();
        let on_segment = |t: f64| t >= -1e-9 && t <= len + 1e-9;
        let at = |t: f64| line.point_at(if len > 0.0 { t / len } else { 0.0 });
        let mut points = Vec::new();
        if on_segment(t1) {
            points.push(at(t1));
        }
        if disc > 1e-9 && on_segment(t2) {
            points.push(at(t2));
        }
        points
    }
}

impl fmt::Display for Circle2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Circle2D(center: {}, radius: {})", self.center, self.radius)
    }
}

/// A circular arc from `start_angle` to `end_angle` (radians), counter-clockwise unless `is_clockwise`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Arc2D {
    /// Center.
    pub center: Point2D,
    /// Radius (≥ 0).
    pub radius: f64,
    /// Start angle in radians.
    pub start_angle: f64,
    /// End angle in radians.
    pub end_angle: f64,
    /// Direction of travel from start to end.
    pub is_clockwise: bool,
}

impl Arc2D {
    /// Creates an arc; a negative radius is clamped to 0.
    #[must_use]
    pub fn new(center: Point2D, radius: f64, start_angle: f64, end_angle: f64, is_clockwise: bool) -> Self {
        Self {
            center,
            radius: radius.max(0.0),
            start_angle,
            end_angle,
            is_clockwise,
        }
    }

    /// Point at the start angle.
    #[must_use]
    pub fn start_point(self) -> Point2D {
        let (s, c) = self.start_angle.sin_cos();
        Point2D::new(self.center.x + self.radius * c, self.center.y + self.radius * s)
    }

    /// Point at the end angle.
    #[must_use]
    pub fn end_point(self) -> Point2D {
        let (s, c) = self.end_angle.sin_cos();
        Point2D::new(self.center.x + self.radius * c, self.center.y + self.radius * s)
    }

    /// Unsigned angle swept in the arc's direction, with one wrap of 2π (Swift `sweepAngle`).
    #[must_use]
    pub fn sweep_angle(self) -> f64 {
        let mut diff = self.end_angle - self.start_angle;
        if self.is_clockwise {
            if diff > 0.0 {
                diff -= TAU;
            }
        } else if diff < 0.0 {
            diff += TAU;
        }
        diff.abs()
    }

    /// `r × sweep`.
    #[must_use]
    pub fn arc_length(self) -> f64 {
        self.radius * self.sweep_angle()
    }
}

impl fmt::Display for Arc2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Arc2D(center: {}, r: {}, start: {}, end: {})",
            self.center, self.radius, self.start_angle, self.end_angle
        )
    }
}
