// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Axis-aligned 2D rectangle specified by origin and size.

use super::edge_insets2d::EdgeInsets2D;
use super::point2d::Point2D;
use super::size2d::Size2D;
use serde::{Deserialize, Serialize};
use std::fmt;

/// An axis-aligned 2D bounding rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect2D {
    /// Minimum corner origin (top-left or bottom-left depending on coordinate convention).
    pub origin: Point2D,
    /// Extent dimensions.
    pub size: Size2D,
}

impl Rect2D {
    /// Zero rectangle.
    pub const ZERO: Self = Self {
        origin: Point2D::ZERO,
        size: Size2D::ZERO,
    };

    /// Creates a new `Rect2D`, automatically normalizing negative width or height.
    #[must_use]
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        let (ox, w) = if width < 0.0 { (x + width, -width) } else { (x, width) };
        let (oy, h) = if height < 0.0 {
            (y + height, -height)
        } else {
            (y, height)
        };
        Self {
            origin: Point2D::new(ox, oy),
            size: Size2D::new(w, h),
        }
    }

    /// Creates a rectangle bounding two opposing corner points.
    #[must_use]
    pub fn from_points(p1: Point2D, p2: Point2D) -> Self {
        let min_x = p1.x.min(p2.x);
        let min_y = p1.y.min(p2.y);
        let max_x = p1.x.max(p2.x);
        let max_y = p1.y.max(p2.y);
        Self {
            origin: Point2D::new(min_x, min_y),
            size: Size2D::new(max_x - min_x, max_y - min_y),
        }
    }

    /// Minimum X coordinate.
    #[must_use]
    pub const fn min_x(self) -> f64 {
        self.origin.x
    }

    /// Maximum X coordinate.
    #[must_use]
    pub fn max_x(self) -> f64 {
        self.origin.x + self.size.width
    }

    /// Center X coordinate.
    #[must_use]
    pub fn mid_x(self) -> f64 {
        self.origin.x + self.size.width * 0.5
    }

    /// Minimum Y coordinate.
    #[must_use]
    pub const fn min_y(self) -> f64 {
        self.origin.y
    }

    /// Maximum Y coordinate.
    #[must_use]
    pub fn max_y(self) -> f64 {
        self.origin.y + self.size.height
    }

    /// Center Y coordinate.
    #[must_use]
    pub fn mid_y(self) -> f64 {
        self.origin.y + self.size.height * 0.5
    }

    /// Center point.
    #[must_use]
    pub fn center(self) -> Point2D {
        Point2D::new(self.mid_x(), self.mid_y())
    }

    /// Tests if a point lies within or on the boundary of this rectangle.
    #[must_use]
    pub fn contains_point(self, p: Point2D) -> bool {
        p.x >= self.min_x() - 1e-9
            && p.x <= self.max_x() + 1e-9
            && p.y >= self.min_y() - 1e-9
            && p.y <= self.max_y() + 1e-9
    }

    /// Tests if this rectangle intersects another rectangle.
    #[must_use]
    pub fn intersects(self, other: Self) -> bool {
        self.min_x() <= other.max_x()
            && self.max_x() >= other.min_x()
            && self.min_y() <= other.max_y()
            && self.max_y() >= other.min_y()
    }

    /// Computes the union bounding rectangle enclosing both rectangles.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        let min_x = self.min_x().min(other.min_x());
        let min_y = self.min_y().min(other.min_y());
        let max_x = self.max_x().max(other.max_x());
        let max_y = self.max_y().max(other.max_y());
        Self::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Computes the intersection rectangle, returning `None` if they do not overlap.
    #[must_use]
    pub fn intersection(self, other: Self) -> Option<Self> {
        let min_x = self.min_x().max(other.min_x());
        let min_y = self.min_y().max(other.min_y());
        let max_x = self.max_x().min(other.max_x());
        let max_y = self.max_y().min(other.max_y());
        if min_x <= max_x && min_y <= max_y {
            Some(Self::new(min_x, min_y, max_x - min_x, max_y - min_y))
        } else {
            None
        }
    }
}

impl Rect2D {
    /// Rectangle of `size` centred on `center`.
    #[must_use]
    pub fn from_center(center: Point2D, size: Size2D) -> Self {
        Self::new(
            center.x - size.width / 2.0,
            center.y - size.height / 2.0,
            size.width,
            size.height,
        )
    }

    /// Origin x.
    #[must_use]
    pub const fn x(self) -> f64 {
        self.origin.x
    }

    /// Origin y.
    #[must_use]
    pub const fn y(self) -> f64 {
        self.origin.y
    }

    /// Width.
    #[must_use]
    pub const fn width(self) -> f64 {
        self.size.width
    }

    /// Height.
    #[must_use]
    pub const fn height(self) -> f64 {
        self.size.height
    }

    /// `(min_x, min_y)` (y grows downwards, as in Swift).
    #[must_use]
    pub fn top_left(self) -> Point2D {
        Point2D::new(self.min_x(), self.min_y())
    }

    /// `(max_x, min_y)`.
    #[must_use]
    pub fn top_right(self) -> Point2D {
        Point2D::new(self.max_x(), self.min_y())
    }

    /// `(min_x, max_y)`.
    #[must_use]
    pub fn bottom_left(self) -> Point2D {
        Point2D::new(self.min_x(), self.max_y())
    }

    /// `(max_x, max_y)`.
    #[must_use]
    pub fn bottom_right(self) -> Point2D {
        Point2D::new(self.max_x(), self.max_y())
    }

    /// `(mid_x, min_y)`.
    #[must_use]
    pub fn top_middle(self) -> Point2D {
        Point2D::new(self.mid_x(), self.min_y())
    }

    /// `(mid_x, max_y)`.
    #[must_use]
    pub fn bottom_middle(self) -> Point2D {
        Point2D::new(self.mid_x(), self.max_y())
    }

    /// `(min_x, mid_y)`.
    #[must_use]
    pub fn left_middle(self) -> Point2D {
        Point2D::new(self.min_x(), self.mid_y())
    }

    /// `(max_x, mid_y)`.
    #[must_use]
    pub fn right_middle(self) -> Point2D {
        Point2D::new(self.max_x(), self.mid_y())
    }

    /// Whether `other` lies inside this rectangle (1e-9 tolerance).
    #[must_use]
    pub fn contains_rect(self, other: Self) -> bool {
        other.min_x() >= self.min_x() - 1e-9
            && other.max_x() <= self.max_x() + 1e-9
            && other.min_y() >= self.min_y() - 1e-9
            && other.max_y() <= self.max_y() + 1e-9
    }

    /// Shrinks by `dx`/`dy` on each side (negative values grow); size never goes below 0.
    #[must_use]
    pub fn inset_by(self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.origin.x + dx,
            self.origin.y + dy,
            (self.size.width - 2.0 * dx).max(0.0),
            (self.size.height - 2.0 * dy).max(0.0),
        )
    }

    /// Grows by `dx`/`dy` on each side.
    #[must_use]
    pub fn expanded_by(self, dx: f64, dy: f64) -> Self {
        self.inset_by(-dx, -dy)
    }

    /// Moves by `(dx, dy)`.
    #[must_use]
    pub fn offset_by(self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.origin.x + dx,
            self.origin.y + dy,
            self.size.width,
            self.size.height,
        )
    }

    /// Shrinks by per-edge insets; size never goes below 0.
    #[must_use]
    pub fn inset_by_insets(self, insets: EdgeInsets2D) -> Self {
        Self::new(
            self.origin.x + insets.left,
            self.origin.y + insets.top,
            (self.size.width - insets.left - insets.right).max(0.0),
            (self.size.height - insets.top - insets.bottom).max(0.0),
        )
    }

    /// Whether either side is at most 1e-9.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.size.width <= 1e-9 || self.size.height <= 1e-9
    }

    /// Origin and size equal within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        self.origin.is_approximately_equal(other.origin, tolerance)
            && self.size.is_approximately_equal(other.size, tolerance)
    }
}

impl fmt::Display for Rect2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Rect2D(x: {:.2}, y: {:.2}, w: {:.2}, h: {:.2})",
            self.origin.x, self.origin.y, self.size.width, self.size.height
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rect2d_ops() {
        let r1 = Rect2D::new(0.0, 0.0, 10.0, 10.0);
        let r2 = Rect2D::new(5.0, 5.0, 10.0, 10.0);
        assert!(r1.intersects(r2));
        assert!(r1.contains_point(Point2D::new(5.0, 5.0)));
        assert_eq!(r1.intersection(r2), Some(Rect2D::new(5.0, 5.0, 5.0, 5.0)));
        assert_eq!(r1.union(r2), Rect2D::new(0.0, 0.0, 15.0, 15.0));
    }
}
