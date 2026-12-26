// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D dimensions (width and height) with 64-bit precision.

use serde::{Deserialize, Serialize};
use std::fmt;

/// 2D dimensions representing width and height.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Size2D {
    /// Non-negative horizontal extent.
    pub width: f64,
    /// Non-negative vertical extent.
    pub height: f64,
}

impl Size2D {
    /// Zero size.
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    /// Creates a new `Size2D`; negative dimensions are clamped to 0 (Swift `Size2D.init`).
    #[must_use]
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    /// Computes enclosed area.
    #[must_use]
    pub fn area(self) -> f64 {
        self.width * self.height
    }

    /// Whether either dimension is zero.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.width <= f64::EPSILON || self.height <= f64::EPSILON
    }

    /// Width divided by height, or 0 for a (near) zero height.
    #[must_use]
    pub fn aspect_ratio(self) -> f64 {
        if self.height > 1e-9 {
            self.width / self.height
        } else {
            0.0
        }
    }

    /// Whether both dimensions are strictly positive.
    #[must_use]
    pub fn is_positive(self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    /// Clamps each dimension into `[min, max]`.
    #[must_use]
    pub fn clamped(self, min: Self, max: Self) -> Self {
        Self::new(
            min.width.max(max.width.min(self.width)),
            min.height.max(max.height.min(self.height)),
        )
    }

    /// Uniform scale.
    #[must_use]
    pub fn scaled(self, factor: f64) -> Self {
        Self::new(self.width * factor, self.height * factor)
    }

    /// Per-axis scale.
    #[must_use]
    pub fn scaled_xy(self, sx: f64, sy: f64) -> Self {
        Self::new(self.width * sx, self.height * sy)
    }

    /// Component-wise comparison within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        (self.width - other.width).abs() <= tolerance && (self.height - other.height).abs() <= tolerance
    }
}

impl fmt::Display for Size2D {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Size2D({:.3} × {:.3})", self.width, self.height)
    }
}
