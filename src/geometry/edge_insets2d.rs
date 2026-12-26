// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D edge insets (margins/paddings) for layout and rendering.

use serde::{Deserialize, Serialize};

/// 2D edge insets representing top, leading, bottom, and trailing margins.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EdgeInsets2D {
    /// Top inset.
    pub top: f64,
    /// Left / leading inset.
    pub left: f64,
    /// Bottom inset.
    pub bottom: f64,
    /// Right / trailing inset.
    pub right: f64,
}

impl EdgeInsets2D {
    /// Zero insets.
    pub const ZERO: Self = Self {
        top: 0.0,
        left: 0.0,
        bottom: 0.0,
        right: 0.0,
    };

    /// Uniform insets on all 4 sides.
    #[must_use]
    pub const fn all(value: f64) -> Self {
        Self {
            top: value,
            left: value,
            bottom: value,
            right: value,
        }
    }

    /// Symmetric horizontal and vertical insets.
    #[must_use]
    pub const fn symmetric(horizontal: f64, vertical: f64) -> Self {
        Self {
            top: vertical,
            left: horizontal,
            bottom: vertical,
            right: horizontal,
        }
    }

    /// Explicit 4-sided insets.
    #[must_use]
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    /// Total horizontal insets (`left + right`).
    #[must_use]
    pub fn horizontal(self) -> f64 {
        self.left + self.right
    }

    /// Total vertical insets (`top + bottom`).
    #[must_use]
    pub fn vertical(self) -> f64 {
        self.top + self.bottom
    }
}

impl std::fmt::Display for EdgeInsets2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "EdgeInsets2D(top: {}, left: {}, bottom: {}, right: {})",
            self.top, self.left, self.bottom, self.right
        )
    }
}
