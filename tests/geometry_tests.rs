// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

use sarita_core::geometry::{Circle2D, CubicBezier2D, Line2D, Point2D, Polygon2D, Transform2D, Vector2D};

#[test]
fn test_geometry_primitives_and_transforms() {
    let p = Point2D::new(10.0, 20.0);
    let v = Vector2D::new(5.0, -5.0);
    assert_eq!(p + v, Point2D::new(15.0, 15.0));

    let t = Transform2D::translation(5.0, 10.0);
    let p_trans = t.transform_point(p);
    assert_eq!(p_trans, Point2D::new(15.0, 30.0));

    let scale = Transform2D::scale(2.0, 3.0);
    assert_eq!(scale.transform_point(Point2D::new(2.0, 3.0)), Point2D::new(4.0, 9.0));

    let line = Line2D::new(Point2D::new(0.0, 0.0), Point2D::new(10.0, 0.0));
    assert_eq!(line.length(), 10.0);
    assert_eq!(line.distance_to_point(Point2D::new(5.0, 5.0)), 5.0);

    let circle = Circle2D::new(Point2D::new(0.0, 0.0), 10.0);
    assert!(circle.contains_point(Point2D::new(5.0, 5.0)));
    assert!(!circle.contains_point(Point2D::new(10.0, 10.0)));

    let poly = Polygon2D::new(vec![
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 0.0),
        Point2D::new(10.0, 10.0),
        Point2D::new(0.0, 10.0),
    ])
    .expect("valid polygon");

    assert!(poly.contains_point(Point2D::new(5.0, 5.0)));
    assert!(!poly.contains_point(Point2D::new(15.0, 5.0)));
    assert_eq!(poly.area(), 100.0);

    let bezier = CubicBezier2D::new(
        Point2D::new(0.0, 0.0),
        Point2D::new(0.0, 10.0),
        Point2D::new(10.0, 10.0),
        Point2D::new(10.0, 0.0),
    );
    let bbox = bezier.bounding_box();
    assert!(bbox.contains_point(Point2D::new(5.0, 7.0)));
}
