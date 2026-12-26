// Copyright (c) 2026 the Sarita project authors

//! Axis-aligned 2D integer interval representing a rectangular bounding box.

/// Axis-aligned 2D integer interval representing a rectangular bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval2D {
    /// Minimum X coordinate.
    pub min_x: i64,
    /// Maximum X coordinate.
    pub max_x: i64,
    /// Minimum Y coordinate.
    pub min_y: i64,
    /// Maximum Y coordinate.
    pub max_y: i64,
}

impl Interval2D {
    /// Constructs a normalized 2D interval where min <= max.
    #[must_use]
    pub fn new(x1: i64, x2: i64, y1: i64, y2: i64) -> Self {
        Self {
            min_x: x1.min(x2),
            max_x: x1.max(x2),
            min_y: y1.min(y2),
            max_y: y1.max(y2),
        }
    }

    /// Tests if this interval contains the discrete 2D point (x, y).
    #[inline]
    #[must_use]
    pub fn contains_point(&self, x: i64, y: i64) -> bool {
        x >= self.min_x && x <= self.max_x && y >= self.min_y && y <= self.max_y
    }

    /// Tests if this interval intersects another interval.
    #[inline]
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        self.min_x <= other.max_x && self.max_x >= other.min_x && self.min_y <= other.max_y && self.max_y >= other.min_y
    }

    /// Computes the minimal bounding union of this interval and another.
    #[inline]
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            max_x: self.max_x.max(other.max_x),
            min_y: self.min_y.min(other.min_y),
            max_y: self.max_y.max(other.max_y),
        }
    }

    /// Computes the discrete coordinate area of the interval.
    #[inline]
    #[must_use]
    pub fn area(&self) -> f64 {
        ((self.max_x - self.min_x + 1) as f64) * ((self.max_y - self.min_y + 1) as f64)
    }
}
