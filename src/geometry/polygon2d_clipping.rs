// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Sutherland–Hodgman polygon clipping.

use super::point2d::Point2D;
use super::polygon2d::{Polygon2D, signed_area};
use super::rect2d::Rect2D;

impl Polygon2D {
    /// Clips the polygon to an axis-aligned rectangle (left, right, top, bottom in turn). `None` when fewer than 3
    /// vertices remain (Swift returns an empty polygon).
    #[must_use]
    pub fn clipped_to_rect(&self, rect: Rect2D) -> Option<Self> {
        let (min_x, max_x, min_y, max_y) = (rect.min_x(), rect.max_x(), rect.min_y(), rect.max_y());
        let at_x = |x: f64| {
            move |a: Point2D, b: Point2D| {
                let dx = b.x - a.x;
                if dx.abs() <= 1e-12 {
                    Point2D::new(x, a.y)
                } else {
                    Point2D::new(x, a.y + (x - a.x) / dx * (b.y - a.y))
                }
            }
        };
        let at_y = |y: f64| {
            move |a: Point2D, b: Point2D| {
                let dy = b.y - a.y;
                if dy.abs() <= 1e-12 {
                    Point2D::new(a.x, y)
                } else {
                    Point2D::new(a.x + (y - a.y) / dy * (b.x - a.x), y)
                }
            }
        };
        let mut out = clip_edge(&self.vertices, |p| p.x >= min_x, at_x(min_x));
        out = clip_edge(&out, |p| p.x <= max_x, at_x(max_x));
        out = clip_edge(&out, |p| p.y >= min_y, at_y(min_y));
        out = clip_edge(&out, |p| p.y <= max_y, at_y(max_y));
        Self::new(out)
    }

    /// Clips the polygon against a convex clip polygon of either orientation. `None` when the clip polygon is
    /// degenerate or fewer than 3 vertices remain.
    #[must_use]
    pub fn clipped_against(&self, clip: &Self) -> Option<Self> {
        let clip_sign = signed_area(&clip.vertices);
        if clip_sign.abs() <= 1e-12 {
            return None;
        }
        // Counter-clockwise clip polygon, so its interior is always on the left of each edge.
        let mut clip_vertices = clip.vertices.clone();
        if clip_sign < 0.0 {
            clip_vertices.reverse();
        }
        let n = clip_vertices.len();
        let mut out = self.vertices.clone();
        for i in 0..n {
            let (c1, c2) = (clip_vertices[i], clip_vertices[(i + 1) % n]);
            if out.is_empty() {
                break;
            }
            out = clip_edge(
                &out,
                |p| side_of_line(c1, c2, p) >= -1e-12,
                |start, end| crossing_with_line(c1, c2, start, end),
            );
        }
        Self::new(out)
    }
}

/// The determinant of the edge vectors `to − from` and `point − from`: positive when `point` lies to the left of the
/// line through `from` and `to`, negative to the right, zero on it. Its size is twice the area of the triangle.
fn side_of_line(from: Point2D, to: Point2D, point: Point2D) -> f64 {
    (to - from).cross(point - from)
}

/// Where the line through `start` and `end` meets the line through `a` and `b`.
///
/// The point `start + u (end − start)` lies on the other line when the determinant of `b − a` and
/// `start + u (end − start) − a` is zero, which is linear in `u`: `u = det(b − a, a − start) / det(b − a, end − start)`
/// (Cramer's rule for the two parametric equations). When the lines are parallel or the same, or one of them is a
/// single point, the second determinant is zero (here: below 1e-12) and the middle of `start` and `end` is returned.
///
/// Written from the parametric equations on 2026-12-26.
fn crossing_with_line(a: Point2D, b: Point2D, start: Point2D, end: Point2D) -> Point2D {
    let (edge, run) = (b - a, end - start);
    let determinant = edge.cross(run);
    let share = if determinant.abs() < 1e-12 {
        0.5
    } else {
        edge.cross(a - start) / determinant
    };
    start + run * share
}

fn clip_edge(
    points: &[Point2D],
    inside: impl Fn(Point2D) -> bool,
    intersect: impl Fn(Point2D, Point2D) -> Point2D,
) -> Vec<Point2D> {
    let Some(&last) = points.last() else { return Vec::new() };
    let mut out = Vec::with_capacity(points.len() + 4);
    let mut previous = last;
    for &current in points {
        match (inside(current), inside(previous)) {
            (true, true) => out.push(current),
            (true, false) => {
                out.push(intersect(previous, current));
                out.push(current);
            }
            (false, true) => out.push(intersect(previous, current)),
            (false, false) => {}
        }
        previous = current;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: fn(f64, f64) -> Point2D = Point2D::new;

    #[test]
    fn side_of_line_is_twice_the_signed_area() {
        assert_eq!(side_of_line(P(0.0, 0.0), P(4.0, 0.0), P(1.0, 3.0)), 12.0);
        assert_eq!(side_of_line(P(0.0, 0.0), P(4.0, 0.0), P(1.0, -3.0)), -12.0);
        assert_eq!(side_of_line(P(1.0, 1.0), P(3.0, 3.0), P(7.0, 7.0)), 0.0);
    }

    /// Lines given by their equations: `y = x` and `x + y = 2` meet in (1, 1); `y = 2x + 1` and `y = -x + 4` in (1, 3).
    #[test]
    fn crossing_of_lines_with_known_equations() {
        assert_eq!(
            crossing_with_line(P(0.0, 0.0), P(2.0, 2.0), P(0.0, 2.0), P(2.0, 0.0)),
            P(1.0, 1.0)
        );
        assert_eq!(
            crossing_with_line(P(0.0, 1.0), P(2.0, 5.0), P(0.0, 4.0), P(4.0, 0.0)),
            P(1.0, 3.0)
        );
        // Horizontal and vertical, with the crossing outside both pairs of points.
        assert_eq!(
            crossing_with_line(P(0.0, 0.0), P(1.0, 0.0), P(3.0, -1.0), P(3.0, -2.0)),
            P(3.0, 0.0)
        );
    }

    #[test]
    fn parallel_equal_and_pointlike_lines_give_the_middle() {
        let (start, end, middle) = (P(2.0, 3.0), P(5.0, 3.0), P(3.5, 3.0));
        assert_eq!(crossing_with_line(P(0.0, 0.0), P(1.0, 0.0), start, end), middle);
        assert_eq!(crossing_with_line(P(9.0, 3.0), P(7.0, 3.0), start, end), middle);
        assert_eq!(crossing_with_line(P(1.0, 1.0), P(1.0, 1.0), start, end), middle);
        assert_eq!(crossing_with_line(P(0.0, 0.0), P(1.0, 0.0), start, start), start);
    }

    /// The crossing lies on both lines, and does not depend on the direction or the order of the points.
    #[test]
    fn crossing_lies_on_both_lines() {
        for i in 0..60 {
            let t = f64::from(i);
            let (a, b) = (P(t.sin(), 2.0 * t.cos()), P(3.0 + (2.0 * t).cos(), 1.0 + t.sin()));
            let (c, d) = (P(1.0 + (3.0 * t).sin(), 5.0), P(2.0 - t.cos(), -4.0));
            let x = crossing_with_line(a, b, c, d);
            assert!(side_of_line(a, b, x).abs() < 1e-11 && side_of_line(c, d, x).abs() < 1e-11);
            for y in [
                crossing_with_line(b, a, c, d),
                crossing_with_line(a, b, d, c),
                crossing_with_line(c, d, a, b),
            ] {
                assert!((x - y).cross(b - a).abs() < 1e-11 && (x - y).cross(d - c).abs() < 1e-11);
            }
        }
    }
}
