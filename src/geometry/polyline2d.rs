// Copyright (c) 2026 the Sarita project authors

//! Open 2D path composed of contiguous linear segments with arc-length evaluation.

use super::{Line2D, Point2D, Rect2D};

/// An open 2D path composed of contiguous linear vertices.
#[derive(Debug, Clone, PartialEq)]
pub struct Polyline2D {
    /// Ordered vertices of the polyline.
    pub points: Vec<Point2D>,
}

impl Polyline2D {
    /// Creates a polyline from a vector of vertices.
    #[must_use]
    pub fn new(points: Vec<Point2D>) -> Self {
        Self { points }
    }

    /// Number of vertices in the polyline.
    #[inline]
    #[must_use]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Returns `true` if polyline contains no vertices.
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Total cumulative arc-length of the polyline.
    #[must_use]
    pub fn length(&self) -> f64 {
        if self.points.len() < 2 {
            return 0.0;
        }
        let mut total = 0.0;
        for i in 0..(self.points.len() - 1) {
            total += self.points[i].distance_to(self.points[i + 1]);
        }
        total
    }

    /// Axis-aligned bounding box tightly enclosing all vertices.
    #[must_use]
    pub fn bounding_box(&self) -> Rect2D {
        if self.points.is_empty() {
            return Rect2D::ZERO;
        }
        let mut min_x = self.points[0].x;
        let mut max_x = self.points[0].x;
        let mut min_y = self.points[0].y;
        let mut max_y = self.points[0].y;

        for p in &self.points[1..] {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        Rect2D::new(min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Evaluates point along polyline at normalized progress `t` in [0, 1].
    ///
    /// Allocation-free $O(N)$ traversal fixing the quadratic array copy storm.
    #[must_use]
    pub fn point_at(&self, t: f64) -> Point2D {
        if self.points.is_empty() {
            return Point2D::ZERO;
        }
        if self.points.len() == 1 {
            return self.points[0];
        }
        let clamped_t = t.clamp(0.0, 1.0);
        let total_len = self.length();
        if total_len <= 1e-9 {
            return self.points[0];
        }

        let target_dist = clamped_t * total_len;
        let mut accumulated = 0.0;

        for i in 0..(self.points.len() - 1) {
            let p1 = self.points[i];
            let p2 = self.points[i + 1];
            let seg_len = p1.distance_to(p2);
            let is_last = i == self.points.len() - 2;

            if accumulated + seg_len >= target_dist || is_last {
                let remaining = target_dist - accumulated;
                let local_t = if seg_len > 1e-9 {
                    (remaining / seg_len).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                return Line2D::new(p1, p2).point_at(local_t);
            }
            accumulated += seg_len;
        }

        *self.points.last().unwrap_or(&Point2D::ZERO)
    }

    /// Finds the closest point on any segment of the polyline to `point`.
    #[must_use]
    pub fn closest_point(&self, point: Point2D) -> Point2D {
        if self.points.is_empty() {
            return Point2D::ZERO;
        }
        if self.points.len() == 1 {
            return self.points[0];
        }

        let mut best_pt = self.points[0];
        let mut best_dist = f64::INFINITY;

        for i in 0..(self.points.len() - 1) {
            let line = Line2D::new(self.points[i], self.points[i + 1]);
            let cp = line.closest_point(point);
            let d = cp.distance_to(point);
            if d < best_dist {
                best_dist = d;
                best_pt = cp;
            }
        }
        best_pt
    }

    /// Computes the shortest distance from the given point to this polyline.
    #[inline]
    #[must_use]
    pub fn distance_to_point(&self, point: Point2D) -> f64 {
        self.closest_point(point).distance_to(point)
    }

    /// Tests whether `point` lies within `tolerance` distance of polyline.
    #[inline]
    #[must_use]
    pub fn contains_point(&self, point: Point2D, tolerance: f64) -> bool {
        self.distance_to_point(point) <= tolerance
    }

    /// Simplifies the polyline using the Ramer-Douglas-Peucker algorithm.
    #[must_use]
    pub fn simplified(&self, tolerance: f64) -> Self {
        if self.points.len() <= 2 {
            return self.clone();
        }
        let kept = Self::rdp(&self.points, tolerance);
        Self::new(kept)
    }

    fn rdp(points: &[Point2D], tolerance: f64) -> Vec<Point2D> {
        if points.len() <= 2 {
            return points.to_vec();
        }

        let line = Line2D::new(points[0], points[points.len() - 1]);
        let mut max_dist = 0.0;
        let mut idx = 0;

        for (i, &p) in points.iter().enumerate().skip(1).take(points.len() - 2) {
            let d = line.distance_to_point(p);
            if d > max_dist {
                max_dist = d;
                idx = i;
            }
        }

        if max_dist > tolerance {
            let mut left = Self::rdp(&points[..=idx], tolerance);
            let right = Self::rdp(&points[idx..], tolerance);
            left.pop();
            left.extend(right);
            left
        } else {
            vec![points[0], points[points.len() - 1]]
        }
    }
}
impl Polyline2D {
    /// Consecutive segments (empty for fewer than 2 points).
    #[must_use]
    pub fn segments(&self) -> Vec<super::line2d::Line2D> {
        self.points
            .windows(2)
            .map(|w| super::line2d::Line2D::new(w[0], w[1]))
            .collect()
    }
}

impl std::fmt::Display for Polyline2D {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Polyline2D({} vertices, len: {:.2})",
            self.points.len(),
            self.length()
        )
    }
}
