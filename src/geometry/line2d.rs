// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D line segment between two endpoints.

use super::point2d::Point2D;
use super::rect2d::Rect2D;
use super::vector2d::Vector2D;
use serde::{Deserialize, Serialize};

/// A finite 2D line segment between start and end points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Line2D {
    /// Start coordinate.
    pub start: Point2D,
    /// End coordinate.
    pub end: Point2D,
}

impl Line2D {
    /// Creates a new `Line2D`.
    #[must_use]
    pub const fn new(start: Point2D, end: Point2D) -> Self {
        Self { start, end }
    }

    /// Displacement vector from start to end.
    #[must_use]
    pub fn vector(self) -> Vector2D {
        self.end - self.start
    }

    /// Length of the segment.
    #[must_use]
    pub fn length(self) -> f64 {
        self.vector().magnitude()
    }

    /// Midpoint of the segment.
    #[must_use]
    pub fn midpoint(self) -> Point2D {
        self.start.lerp(self.end, 0.5)
    }

    /// Returns the point along this line segment at parameter `t` in [0, 1].
    #[must_use]
    pub fn point_at(self, t: f64) -> Point2D {
        self.start.lerp(self.end, t)
    }

    /// Computes the point on this line segment closest to `point`.
    #[must_use]
    pub fn closest_point(self, point: Point2D) -> Point2D {
        let v = self.vector();
        let l2 = v.magnitude_squared();
        if l2 <= f64::EPSILON {
            return self.start;
        }
        let t = ((point - self.start).dot(v) / l2).clamp(0.0, 1.0);
        self.start + v * t
    }

    /// Computes the shortest distance from a query point to this segment.
    #[must_use]
    pub fn distance_to_point(self, point: Point2D) -> f64 {
        let cp = self.closest_point(point);
        point.distance_to(cp)
    }
}

impl Line2D {
    /// Segment from `(x1, y1)` to `(x2, y2)`.
    #[must_use]
    pub const fn from_coords(x1: f64, y1: f64, x2: f64, y2: f64) -> Self {
        Self::new(Point2D::new(x1, y1), Point2D::new(x2, y2))
    }

    /// `end.x - start.x`.
    #[must_use]
    pub fn dx(self) -> f64 {
        self.end.x - self.start.x
    }

    /// `end.y - start.y`.
    #[must_use]
    pub fn dy(self) -> f64 {
        self.end.y - self.start.y
    }

    /// Squared length.
    #[must_use]
    pub fn length_squared(self) -> f64 {
        self.start.distance_squared_to(self.end)
    }

    /// Direction `atan2(dy, dx)` in radians (Swift `angle` and `bearing`).
    #[must_use]
    pub fn angle(self) -> f64 {
        self.dy().atan2(self.dx())
    }

    /// Unit direction, or zero for a (near) zero-length segment.
    #[must_use]
    pub fn unit_vector(self) -> Vector2D {
        let len = self.length();
        if len > 1e-9 {
            Vector2D::new(self.dx() / len, self.dy() / len)
        } else {
            Vector2D::ZERO
        }
    }

    /// Left-hand unit normal `(-u.dy, u.dx)`.
    #[must_use]
    pub fn normal(self) -> Vector2D {
        let u = self.unit_vector();
        Vector2D::new(-u.dy, u.dx)
    }

    /// Unclamped parameter `t` of the projection of `point` onto the infinite line (0 for a degenerate segment).
    #[must_use]
    pub fn projection_parameter(self, point: Point2D) -> f64 {
        let l2 = self.length_squared();
        if l2 <= 1e-9 {
            return 0.0;
        }
        ((point.x - self.start.x) * self.dx() + (point.y - self.start.y) * self.dy()) / l2
    }

    /// Intersection with `other`: as segments (both parameters within `[0, 1]`, 1e-9 tolerance) or as infinite
    /// lines. `None` for parallel lines.
    #[must_use]
    pub fn intersection(self, other: Self, is_segment: bool) -> Option<Point2D> {
        let d = self.dx() * other.dy() - self.dy() * other.dx();
        if d.abs() <= 1e-9 {
            return None;
        }
        let (qx, qy) = (other.start.x - self.start.x, other.start.y - self.start.y);
        let t = (qx * other.dy() - qy * other.dx()) / d;
        if !is_segment {
            return Some(self.point_at(t));
        }
        let u = (qx * self.dy() - qy * self.dx()) / d;
        let inside = |v: f64| (-1e-9..=1.0 + 1e-9).contains(&v);
        (inside(t) && inside(u)).then(|| self.point_at(t.clamp(0.0, 1.0)))
    }

    /// Whether the two segments intersect.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.intersection(other, true).is_some()
    }

    /// Points where this segment crosses the edges of `rect` (duplicates within 1e-6 merged; Swift order:
    /// top, right, bottom, left).
    #[must_use]
    pub fn intersections_with_rect(self, rect: Rect2D) -> Vec<Point2D> {
        let edges = [
            Self::new(rect.top_left(), rect.top_right()),
            Self::new(rect.top_right(), rect.bottom_right()),
            Self::new(rect.bottom_right(), rect.bottom_left()),
            Self::new(rect.bottom_left(), rect.top_left()),
        ];
        let mut hits: Vec<Point2D> = Vec::new();
        for edge in edges {
            if let Some(hit) = self.intersection(edge, true) {
                if !hits.iter().any(|h| h.distance_to(hit) < 1e-6) {
                    hits.push(hit);
                }
            }
        }
        hits
    }

    /// Endpoints equal within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        self.start.is_approximately_equal(other.start, tolerance)
            && self.end.is_approximately_equal(other.end, tolerance)
    }

    /// Axis-aligned bounds.
    #[must_use]
    pub fn bounding_box(self) -> Rect2D {
        Rect2D::from_points(self.start, self.end)
    }
}

impl std::fmt::Display for Line2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Line2D({} -> {})", self.start, self.end)
    }
}
