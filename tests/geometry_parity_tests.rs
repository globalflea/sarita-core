// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Geometry API ported from Swift `VectorGeometry` (2026-11-08). Expected values are worked out by hand or from closed
//! forms; the two arc lengths were integrated with mpmath (30 digits).

use sarita_core::geometry::{
    Arc2D, Circle2D, CubicBezier2D, Line2D, Point2D, Polygon2D, QuadraticBezier2D, Rect2D, Size2D, Transform2D,
    Vector2D,
};
use std::f64::consts::{FRAC_PI_2, PI};

const EPS: f64 = 1e-9;

fn p(x: f64, y: f64) -> Point2D {
    Point2D::new(x, y)
}

fn close(a: Point2D, b: Point2D) -> bool {
    a.is_approximately_equal(b, 1e-9)
}

#[test]
fn point_and_vector_math() {
    assert!((p(1.0, 0.0).angle_to(p(0.0, 1.0)) - FRAC_PI_2).abs() < EPS);
    assert!(close(p(1.0, 0.0).rotated(FRAC_PI_2, p(1.0, 1.0)), p(2.0, 1.0)));
    assert_eq!(p(3.0, 4.0).normalized(), p(0.6, 0.8));
    assert_eq!(Point2D::ZERO.normalized(), Point2D::ZERO);
    assert!(p(1.0, 5.0) < p(2.0, 0.0) && p(1.0, 1.0) < p(1.0, 2.0));
    assert_eq!(p(1.0, 2.0).to_string(), "Point2D(1.000, 2.000)");
    let v = Vector2D::new(1.0, 0.0).rotated(FRAC_PI_2);
    assert!(v.is_approximately_equal(Vector2D::new(0.0, 1.0), EPS));
    assert_eq!(Vector2D::new(1e-12, 0.0).normalized_or_zero(), Vector2D::ZERO);
}

#[test]
fn size_and_rect() {
    assert_eq!(Size2D::new(-3.0, 4.0), Size2D::new(0.0, 4.0)); // Swift clamps negatives to 0
    assert_eq!(Size2D::new(4.0, 2.0).aspect_ratio(), 2.0);
    assert_eq!(
        Size2D::new(5.0, 50.0).clamped(Size2D::new(10.0, 10.0), Size2D::new(20.0, 20.0)),
        Size2D::new(10.0, 20.0)
    );
    let r = Rect2D::new(0.0, 0.0, 10.0, 4.0);
    assert_eq!(
        (r.top_right(), r.bottom_left(), r.right_middle()),
        (p(10.0, 0.0), p(0.0, 4.0), p(10.0, 2.0))
    );
    assert_eq!(r.inset_by(1.0, 1.0), Rect2D::new(1.0, 1.0, 8.0, 2.0));
    assert_eq!(r.inset_by(3.0, 3.0), Rect2D::new(3.0, 3.0, 4.0, 0.0));
    assert!(r.contains_rect(Rect2D::new(1.0, 1.0, 2.0, 2.0)) && !r.contains_rect(Rect2D::new(9.0, 1.0, 2.0, 2.0)));
    assert_eq!(
        Rect2D::from_center(p(5.0, 5.0), Size2D::new(2.0, 4.0)),
        Rect2D::new(4.0, 3.0, 2.0, 4.0)
    );
}

#[test]
fn line_intersections() {
    let a = Line2D::from_coords(0.0, 0.0, 2.0, 2.0);
    assert!(close(
        a.intersection(Line2D::from_coords(0.0, 2.0, 2.0, 0.0), true)
            .unwrap_or(Point2D::ZERO),
        p(1.0, 1.0)
    ));
    assert_eq!(a.intersection(Line2D::from_coords(0.0, 1.0, 2.0, 3.0), false), None); // parallel
    let short = Line2D::from_coords(0.0, 0.0, 1.0, 1.0);
    let wall = Line2D::from_coords(3.0, 0.0, 3.0, 1.0);
    assert_eq!(short.intersection(wall, true), None);
    assert!(close(
        short.intersection(wall, false).unwrap_or(Point2D::ZERO),
        p(3.0, 3.0)
    ));
    let hits = Line2D::from_coords(-1.0, 5.0, 11.0, 5.0).intersections_with_rect(Rect2D::new(0.0, 0.0, 10.0, 10.0));
    assert_eq!(hits, vec![p(10.0, 5.0), p(0.0, 5.0)]); // right edge before left edge, as in Swift
    assert!((a.projection_parameter(p(4.0, 4.0)) - 2.0).abs() < EPS);
    assert!(
        a.normal()
            .is_approximately_equal(Vector2D::new(-(0.5f64.sqrt()), 0.5f64.sqrt()), EPS)
    );
}

#[test]
fn circle_and_arc() {
    let c = Circle2D::new(Point2D::ZERO, 5.0);
    assert_eq!(
        c.intersection_points(Line2D::from_coords(-10.0, 0.0, 10.0, 0.0)),
        vec![p(-5.0, 0.0), p(5.0, 0.0)]
    );
    let tangent = c.intersection_points(Line2D::from_coords(-10.0, 5.0, 10.0, 5.0));
    assert_eq!(tangent.len(), 1);
    assert!(close(tangent[0], p(0.0, 5.0)));
    assert!(
        c.intersects_rect(Rect2D::new(4.0, 0.0, 10.0, 10.0)) && !c.intersects_rect(Rect2D::new(4.0, 4.0, 1.0, 1.0))
    );
    assert!(c.intersects_circle(Circle2D::new(p(10.0, 0.0), 5.0)));
    assert_eq!(Circle2D::new(Point2D::ZERO, -1.0).radius, 0.0);
    let ccw = Arc2D::new(Point2D::ZERO, 2.0, 0.0, FRAC_PI_2, false);
    let cw = Arc2D::new(Point2D::ZERO, 2.0, 0.0, FRAC_PI_2, true);
    assert!((ccw.sweep_angle() - FRAC_PI_2).abs() < EPS && (cw.sweep_angle() - 1.5 * PI).abs() < EPS);
    assert!((ccw.arc_length() - PI).abs() < EPS);
    assert!(close(ccw.end_point(), p(0.0, 2.0)));
}

fn square(x: f64, y: f64, s: f64) -> Polygon2D {
    Polygon2D::new(vec![p(x, y), p(x + s, y), p(x + s, y + s), p(x, y + s)]).expect("square")
}

#[test]
fn polygon_measures_convexity_and_hull() {
    let sq = square(0.0, 0.0, 2.0);
    assert_eq!((sq.signed_area(), sq.perimeter()), (4.0, 8.0));
    assert!(close(sq.centroid(), p(1.0, 1.0)));
    assert!(sq.is_convex());
    let l_shape = Polygon2D::new(vec![
        p(0.0, 0.0),
        p(2.0, 0.0),
        p(2.0, 1.0),
        p(1.0, 1.0),
        p(1.0, 2.0),
        p(0.0, 2.0),
    ])
    .expect("L");
    assert!(!l_shape.is_convex());
    let hull = l_shape.convex_hull().expect("hull");
    assert_eq!(hull.vertex_count(), 5);
    assert!((hull.area() - 3.5).abs() < EPS);
    let hex = Polygon2D::regular(6, 1.0, Point2D::ZERO).expect("hexagon");
    assert!(hex.is_convex());
    assert!((hex.area() - 1.5 * 3f64.sqrt()).abs() < EPS); // 3√3/2 for unit radius
    assert!(close(hex.vertices[0], p(0.0, -1.0)));
    assert_eq!(Polygon2D::regular(2, 1.0, Point2D::ZERO), None);
}

#[test]
fn polygon_clipping() {
    let clipped = square(0.0, 0.0, 4.0)
        .clipped_to_rect(Rect2D::new(2.0, 2.0, 4.0, 4.0))
        .expect("overlap");
    assert!((clipped.area() - 4.0).abs() < EPS);
    assert_eq!(
        square(0.0, 0.0, 1.0).clipped_to_rect(Rect2D::new(5.0, 5.0, 1.0, 1.0)),
        None
    );
    let tri = Polygon2D::new(vec![p(0.0, 0.0), p(4.0, 0.0), p(0.0, 4.0)]).expect("triangle");
    let mut cw_square = square(0.0, 0.0, 2.0);
    cw_square.vertices.reverse(); // orientation of the clip polygon must not matter
    let both = tri.clipped_against(&cw_square).expect("clip");
    assert!((both.area() - 4.0).abs() < EPS); // the triangle's hypotenuse x+y=4 only touches the square's corner
    let small = Polygon2D::new(vec![p(1.0, 1.0), p(3.0, 1.0), p(1.0, 3.0)]).expect("small");
    assert!((small.clipped_against(&cw_square).expect("clip").area() - 1.0).abs() < EPS); // the unit square [1,2]²
}

#[test]
fn quadratic_bezier() {
    let q = QuadraticBezier2D::new(p(0.0, 0.0), p(1.0, 2.0), p(2.0, 0.0));
    assert!(close(q.evaluate(0.5), p(1.0, 1.0)));
    assert_eq!(q.bounding_box(), Rect2D::new(0.0, 0.0, 2.0, 1.0));
    assert!((q.approximate_length(1e-9) - 2.957_885_715_089_195).abs() < 1e-6);
    let c = q.elevate_to_cubic();
    for t in [0.0, 0.2, 0.5, 0.9, 1.0] {
        assert!(close(c.evaluate(t), q.evaluate(t)));
    }
    let hit = q.closest_point(p(1.0, 3.0), 20);
    assert!((hit.t - 0.5).abs() < 1e-6 && (hit.distance - 2.0).abs() < 1e-6);
    let (l, r) = q.split(0.3);
    assert!(close(l.p2, q.evaluate(0.3)) && close(r.p0, q.evaluate(0.3)));
}

#[test]
fn cubic_bezier() {
    let c = CubicBezier2D::new(p(0.0, 0.0), p(0.0, 1.0), p(1.0, 1.0), p(1.0, 0.0));
    assert!((c.bounding_box().height() - 0.75).abs() < EPS);
    assert!((c.approximate_length(1e-9) - 2.0).abs() < 1e-6); // speed is 3(u²+t²), so the length is exactly 2
    let hit = c.closest_point(p(0.5, 5.0), 30);
    assert!((hit.t - 0.5).abs() < 1e-6 && close(hit.point, p(0.5, 0.75)));
    assert!(c.tangent(0.5).is_approximately_equal(Vector2D::new(1.0, 0.0), EPS));
    assert!(c.normal(0.0).is_approximately_equal(Vector2D::new(-1.0, 0.0), EPS));
    let (l, r) = c.split(0.5);
    assert!(close(l.p3, p(0.5, 0.75)) && close(r.p0, l.p3));
    assert!(
        c.second_derivative(0.0)
            .is_approximately_equal(Vector2D::new(6.0, -6.0), EPS)
    );
    // Degenerate curve: zero derivative and zero chord fall back to (1, 0)
    let point = CubicBezier2D::new(p(1.0, 1.0), p(1.0, 1.0), p(1.0, 1.0), p(1.0, 1.0));
    assert_eq!(point.tangent(0.3), Vector2D::new(1.0, 0.0));
}

#[test]
fn transforms() {
    // Swift order: translate first, then scale.
    let t = Transform2D::translation(1.0, 0.0).concatenating(Transform2D::scale(2.0, 2.0));
    assert_eq!(t.transform_point(p(1.0, 0.0)), p(4.0, 0.0));
    assert_eq!(Transform2D::scale(2.0, 2.0) * Transform2D::translation(1.0, 0.0), t); // Swift `lhs * rhs`
    assert!(close(
        Transform2D::rotation_around(FRAC_PI_2, p(1.0, 1.0)).transform_point(p(2.0, 1.0)),
        p(1.0, 2.0)
    ));
    let m = Transform2D::rotation(0.3)
        .concatenating(Transform2D::translation(5.0, -2.0))
        .scaled_by(2.0, 3.0);
    let inv = m.inverted().expect("invertible");
    assert!(
        m.concatenating(inv)
            .is_approximately_equal(Transform2D::IDENTITY, 1e-12)
    );
    assert_eq!(Transform2D::scale(1.0, 0.0).inverted(), None);
    let d = Transform2D::scale(2.0, 3.0)
        .rotated_by(0.4)
        .translated_by(7.0, 8.0)
        .decompose();
    assert!((d.rotation - 0.4).abs() < EPS && (d.scale.dx - 2.0).abs() < EPS);
    assert_eq!(d.translation, Vector2D::new(7.0, 8.0));
    assert!(Transform2D::scale(-1.0, 1.0).decompose().scale.dy < 0.0); // mirror shows up in the y scale
    let bounds = Transform2D::rotation(FRAC_PI_2).transform_rect(Rect2D::new(0.0, 0.0, 2.0, 1.0));
    assert!(bounds.is_approximately_equal(Rect2D::new(-1.0, 0.0, 1.0, 2.0), EPS));
}
