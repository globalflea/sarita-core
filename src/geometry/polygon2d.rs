// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from PNPOLY by W. Randolph Franklin (http://www.ecse.rpi.edu/~wrf/Research/Short_Notes/pnpoly.html),
// Copyright (c) 1970-2003, Wm. Randolph Franklin, the notice in the named file (LICENSES/pnpoly.txt).
// Changed: contains_point was rewritten from C in Swift, and from Swift in Rust; a test of the bounding box comes first.

//! 2D polygon: containment, area, centroid, convexity and convex hull; clipping is
//! in `polygon2d_clipping.rs`.
//!
//! A `Polygon2D` always has at least 3 vertices: constructors that could produce fewer return `None`.

use super::line2d::Line2D;
use super::point2d::Point2D;
use super::rect2d::Rect2D;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::f64::consts::{PI, TAU};

/// A simple polygon with at least 3 vertices and a cached bounding box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Polygon2D {
    /// Vertices in order; the last connects back to the first.
    pub vertices: Vec<Point2D>,
    /// Axis-aligned bounds of `vertices` (computed by [`Polygon2D::new`]).
    pub bounding_box: Rect2D,
}

impl Polygon2D {
    /// Creates a polygon, or `None` for fewer than 3 vertices.
    #[must_use]
    pub fn new(vertices: Vec<Point2D>) -> Option<Self> {
        if vertices.len() < 3 {
            return None;
        }
        let (mut min_x, mut max_x, mut min_y, mut max_y) =
            (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for v in &vertices {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_y = min_y.min(v.y);
            max_y = max_y.max(v.y);
        }
        let bounding_box = Rect2D::new(min_x, min_y, max_x - min_x, max_y - min_y);
        Some(Self { vertices, bounding_box })
    }

    /// Regular polygon with `sides` vertices (≥ 3) on a circle, the first one straight "up" (angle −π/2).
    #[must_use]
    pub fn regular(sides: usize, radius: f64, center: Point2D) -> Option<Self> {
        if sides < 3 {
            return None;
        }
        let step = TAU / sides as f64;
        let verts = (0..sides)
            .map(|i| {
                let (s, c) = (i as f64 * step - PI / 2.0).sin_cos();
                Point2D::new(center.x + radius * c, center.y + radius * s)
            })
            .collect();
        Self::new(verts)
    }

    /// Number of vertices.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Even-odd containment test (Swift `contains`).
    #[must_use]
    pub fn contains_point(&self, p: Point2D) -> bool {
        if !self.bounding_box.contains_point(p) {
            return false;
        }
        let mut inside = false;
        let n = self.vertices.len();
        let mut j = n - 1;
        for i in 0..n {
            let (vi, vj) = (self.vertices[i], self.vertices[j]);
            if ((vi.y > p.y) != (vj.y > p.y)) && (p.x < (vj.x - vi.x) * (p.y - vi.y) / (vj.y - vi.y) + vi.x) {
                inside = !inside;
            }
            j = i;
        }
        inside
    }

    /// Shoelace area, positive for counter-clockwise vertices in a y-up frame.
    #[must_use]
    pub fn signed_area(&self) -> f64 {
        signed_area(&self.vertices)
    }

    /// Unsigned area.
    #[must_use]
    pub fn area(&self) -> f64 {
        self.signed_area().abs()
    }

    /// Sum of edge lengths, including the closing edge.
    #[must_use]
    pub fn perimeter(&self) -> f64 {
        self.edges().iter().map(|e| e.length()).sum()
    }

    /// Area centroid; the vertex average when the area is (near) zero.
    #[must_use]
    pub fn centroid(&self) -> Point2D {
        let n = self.vertices.len();
        let area = self.signed_area();
        if area.abs() <= 1e-9 {
            let sum = self.vertices.iter().fold(Point2D::ZERO, |acc, v| acc + *v);
            return sum / n as f64;
        }
        let (mut cx, mut cy) = (0.0, 0.0);
        for i in 0..n {
            let (a, b) = (self.vertices[i], self.vertices[(i + 1) % n]);
            let f = a.x * b.y - b.x * a.y;
            cx += (a.x + b.x) * f;
            cy += (a.y + b.y) * f;
        }
        Point2D::new(cx / (6.0 * area), cy / (6.0 * area))
    }

    /// Edges in vertex order, including the closing edge.
    #[must_use]
    pub fn edges(&self) -> Vec<Line2D> {
        let n = self.vertices.len();
        (0..n)
            .map(|i| Line2D::new(self.vertices[i], self.vertices[(i + 1) % n]))
            .collect()
    }

    /// Whether the polygon is convex: all turns the same way, no fold-backs, total turning 2π (so not
    /// self-intersecting). Zero-length edges are skipped; a fully collinear polygon is not convex.
    #[must_use]
    pub fn is_convex(&self) -> bool {
        let n = self.vertices.len();
        let mut sign = 0.0;
        let mut turned = false;
        let mut total = 0.0;
        for i in 0..n {
            let (p0, p1, p2) = (self.vertices[i], self.vertices[(i + 1) % n], self.vertices[(i + 2) % n]);
            let (d1, d2) = (p1 - p0, p2 - p1);
            if d1.magnitude_squared() <= 1e-18 || d2.magnitude_squared() <= 1e-18 {
                continue;
            }
            let (cross, dot) = (d1.cross(d2), d1.dot(d2));
            if cross.abs() > 1e-9 {
                turned = true;
                if sign == 0.0 {
                    sign = cross;
                } else if (cross > 0.0) != (sign > 0.0) {
                    return false;
                }
            } else if dot < 0.0 {
                return false; // 180° fold-back
            }
            total += cross.atan2(dot).abs();
        }
        turned && (total - TAU).abs() <= 1e-4
    }

    /// Convex hull (Andrew's monotone chain, collinear points dropped). A polygon of exactly 3 vertices is returned
    /// unchanged, as in Swift; `None` if every point is collinear.
    #[must_use]
    pub fn convex_hull(&self) -> Option<Self> {
        if self.vertices.len() <= 3 {
            return Some(self.clone());
        }
        let mut sorted = self.vertices.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        let turn = |a: Point2D, b: Point2D, p: Point2D| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        let chain = |pts: &mut dyn Iterator<Item = Point2D>| {
            let mut out: Vec<Point2D> = Vec::new();
            for p in pts {
                while out.len() >= 2 && turn(out[out.len() - 2], out[out.len() - 1], p) <= 1e-9 {
                    out.pop();
                }
                out.push(p);
            }
            out.pop();
            out
        };
        let mut hull = chain(&mut sorted.iter().copied());
        hull.extend(chain(&mut sorted.iter().rev().copied()));
        Self::new(hull)
    }

    /// Same vertex count and every vertex equal within `tolerance`.
    #[must_use]
    pub fn is_approximately_equal(&self, other: &Self, tolerance: f64) -> bool {
        self.vertices.len() == other.vertices.len()
            && self
                .vertices
                .iter()
                .zip(&other.vertices)
                .all(|(a, b)| a.is_approximately_equal(*b, tolerance))
    }
}

impl std::fmt::Display for Polygon2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Polygon2D({} vertices)", self.vertices.len())
    }
}

pub(super) fn signed_area(vertices: &[Point2D]) -> f64 {
    let n = vertices.len();
    if n < 3 {
        return 0.0;
    }
    (0..n)
        .map(|i| {
            let (a, b) = (vertices[i], vertices[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum::<f64>()
        * 0.5
}
