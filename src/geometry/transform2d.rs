// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D affine transformation matrix (3x3 homogeneous coordinates).

use super::line2d::Line2D;
use super::point2d::Point2D;
use super::polygon2d::Polygon2D;
use super::rect2d::Rect2D;
use super::vector2d::Vector2D;
use serde::{Deserialize, Serialize};
use std::ops::Mul;

/// 2D affine transformation matrix:
/// ```text
/// [ a  c  tx ]
/// [ b  d  ty ]
/// [ 0  0  1  ]
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform2D {
    /// Scale X.
    pub a: f64,
    /// Shear Y.
    pub b: f64,
    /// Shear X.
    pub c: f64,
    /// Scale Y.
    pub d: f64,
    /// Translation X.
    pub tx: f64,
    /// Translation Y.
    pub ty: f64,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform2D {
    /// Identity transformation.
    pub const IDENTITY: Self = Self {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    /// Translation transformation.
    #[must_use]
    pub const fn translation(tx: f64, ty: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx,
            ty,
        }
    }

    /// Scaling transformation.
    #[must_use]
    pub const fn scale(sx: f64, sy: f64) -> Self {
        Self {
            a: sx,
            b: 0.0,
            c: 0.0,
            d: sy,
            tx: 0.0,
            ty: 0.0,
        }
    }

    /// Rotation transformation in radians.
    #[must_use]
    pub fn rotation(angle_rad: f64) -> Self {
        let cos = angle_rad.cos();
        let sin = angle_rad.sin();
        Self {
            a: cos,
            b: sin,
            c: -sin,
            d: cos,
            tx: 0.0,
            ty: 0.0,
        }
    }

    /// Matrix product `self × other`: applies `other` first, then `self`. Note the order is the reverse of Swift's
    /// `concatenating`; see [`Self::concatenating`].
    #[must_use]
    pub fn concatenate(self, other: Self) -> Self {
        Self {
            a: self.a * other.a + self.c * other.b,
            b: self.b * other.a + self.d * other.b,
            c: self.a * other.c + self.c * other.d,
            d: self.b * other.c + self.d * other.d,
            tx: self.a * other.tx + self.c * other.ty + self.tx,
            ty: self.b * other.tx + self.d * other.ty + self.ty,
        }
    }

    /// Applies transformation to a 2D point.
    #[must_use]
    pub fn transform_point(self, p: Point2D) -> Point2D {
        Point2D::new(
            self.a * p.x + self.c * p.y + self.tx,
            self.b * p.x + self.d * p.y + self.ty,
        )
    }

    /// Applies transformation to a 2D vector (translation ignored).
    #[must_use]
    pub fn transform_vector(self, v: Vector2D) -> Vector2D {
        Vector2D::new(self.a * v.dx + self.c * v.dy, self.b * v.dx + self.d * v.dy)
    }
}

/// Components of an affine transform from [`Transform2D::decompose`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransformDecomposition {
    /// `(tx, ty)`.
    pub translation: Vector2D,
    /// `(|(a, b)|, ±|(c, d)|)`; the y scale is negative when the transform mirrors.
    pub scale: Vector2D,
    /// `atan2(b, a)` in radians.
    pub rotation: f64,
    /// `atan2(a·c + b·d, sx²)` in radians.
    pub skew: f64,
}

impl Transform2D {
    /// Creates a transform from its six coefficients.
    #[must_use]
    pub const fn new(a: f64, b: f64, c: f64, d: f64, tx: f64, ty: f64) -> Self {
        Self { a, b, c, d, tx, ty }
    }

    /// Scale about `pivot`.
    #[must_use]
    pub fn scale_around(sx: f64, sy: f64, pivot: Point2D) -> Self {
        Self::translation(-pivot.x, -pivot.y)
            .concatenating(Self::scale(sx, sy))
            .concatenating(Self::translation(pivot.x, pivot.y))
    }

    /// Rotation by `radians` about `pivot`.
    #[must_use]
    pub fn rotation_around(radians: f64, pivot: Point2D) -> Self {
        Self::translation(-pivot.x, -pivot.y)
            .concatenating(Self::rotation(radians))
            .concatenating(Self::translation(pivot.x, pivot.y))
    }

    /// Skew: `b = tan(y_radians)`, `c = tan(x_radians)`.
    #[must_use]
    pub fn skew(x_radians: f64, y_radians: f64) -> Self {
        Self::new(1.0, y_radians.tan(), x_radians.tan(), 1.0, 0.0, 0.0)
    }

    /// Swift `concatenating`: applies `self` first, then `other` (equals `other.concatenate(self)`).
    #[must_use]
    pub fn concatenating(self, other: Self) -> Self {
        other.concatenate(self)
    }

    /// Appends a translation (applied after `self`).
    #[must_use]
    pub fn translated_by(self, x: f64, y: f64) -> Self {
        self.concatenating(Self::translation(x, y))
    }

    /// Appends a scale (applied after `self`).
    #[must_use]
    pub fn scaled_by(self, sx: f64, sy: f64) -> Self {
        self.concatenating(Self::scale(sx, sy))
    }

    /// Appends a rotation (applied after `self`).
    #[must_use]
    pub fn rotated_by(self, radians: f64) -> Self {
        self.concatenating(Self::rotation(radians))
    }

    /// `a·d − b·c`.
    #[must_use]
    pub fn determinant(self) -> f64 {
        self.a * self.d - self.b * self.c
    }

    /// Whether `|determinant| > 1e-9`.
    #[must_use]
    pub fn is_invertible(self) -> bool {
        self.determinant().abs() > 1e-9
    }

    /// Inverse transform, or `None` when not invertible.
    #[must_use]
    pub fn inverted(self) -> Option<Self> {
        let det = self.determinant();
        if det.abs() <= 1e-9 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Self::new(
            self.d * inv,
            -self.b * inv,
            -self.c * inv,
            self.a * inv,
            (self.c * self.ty - self.d * self.tx) * inv,
            (self.b * self.tx - self.a * self.ty) * inv,
        ))
    }

    /// Transforms both endpoints of a segment.
    #[must_use]
    pub fn transform_line(self, line: Line2D) -> Line2D {
        Line2D::new(self.transform_point(line.start), self.transform_point(line.end))
    }

    /// Transforms every vertex (bounding box recomputed).
    #[must_use]
    pub fn transform_polygon(self, polygon: &Polygon2D) -> Option<Polygon2D> {
        Polygon2D::new(polygon.vertices.iter().map(|&v| self.transform_point(v)).collect())
    }

    /// Axis-aligned bounds of the transformed rectangle's corners.
    #[must_use]
    pub fn transform_rect(self, rect: Rect2D) -> Rect2D {
        let corners = [
            rect.top_left(),
            rect.top_right(),
            rect.bottom_left(),
            rect.bottom_right(),
        ]
        .map(|p| self.transform_point(p));
        let (mut min_x, mut max_x, mut min_y, mut max_y) =
            (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for p in corners {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        Rect2D::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Splits the transform into translation, scale, rotation and skew (Swift `decompose`).
    #[must_use]
    pub fn decompose(self) -> TransformDecomposition {
        let sx = self.a.hypot(self.b);
        let sy = self.c.hypot(self.d);
        let sy = if self.determinant() < 0.0 { -sy } else { sy };
        TransformDecomposition {
            translation: Vector2D::new(self.tx, self.ty),
            scale: Vector2D::new(sx, sy),
            rotation: self.b.atan2(self.a),
            skew: (self.a * self.c + self.b * self.d).atan2(sx * sx),
        }
    }

    /// All six coefficients equal within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(self, other: Self, tolerance: f64) -> bool {
        [
            (self.a, other.a),
            (self.b, other.b),
            (self.c, other.c),
            (self.d, other.d),
            (self.tx, other.tx),
            (self.ty, other.ty),
        ]
        .iter()
        .all(|(x, y)| (x - y).abs() <= tolerance)
    }
}

/// Swift `lhs * rhs`: applies `rhs` first, then `lhs` (`lhs.concatenate(rhs)`).
impl Mul for Transform2D {
    type Output = Self;
    fn mul(self, rhs: Self) -> Self {
        self.concatenate(rhs)
    }
}

impl std::fmt::Display for Transform2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Transform2D([{:.2}, {:.2}, {:.2}], [{:.2}, {:.2}, {:.2}])",
            self.a, self.c, self.tx, self.b, self.d, self.ty
        )
    }
}
