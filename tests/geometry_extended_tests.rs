// Copyright (c) 2026 the Sarita project authors

use sarita_core::geometry::{Ellipse2D, Point2D, Polyline2D};

#[test]
fn test_ellipse2d() {
    let ellipse = Ellipse2D::new(Point2D::new(10.0, 10.0), 5.0, 3.0);
    assert!((ellipse.area() - (std::f64::consts::PI * 15.0)).abs() < 1e-6);
    assert!(ellipse.circumference() > 0.0);

    assert!(ellipse.contains_point(Point2D::new(10.0, 10.0)));
    assert!(ellipse.contains_point(Point2D::new(15.0, 10.0)));
    assert!(!ellipse.contains_point(Point2D::new(20.0, 20.0)));

    let bb = ellipse.bounding_box();
    assert_eq!(bb.origin.x, 5.0);
    assert_eq!(bb.origin.y, 7.0);
    assert_eq!(bb.size.width, 10.0);
    assert_eq!(bb.size.height, 6.0);
}

#[test]
fn test_polyline2d() {
    let poly = Polyline2D::new(vec![
        Point2D::new(0.0, 0.0),
        Point2D::new(10.0, 0.0),
        Point2D::new(10.0, 10.0),
    ]);

    assert_eq!(poly.length(), 20.0);

    let mid = poly.point_at(0.5);
    assert!((mid.x - 10.0).abs() < 1e-6);
    assert!((mid.y - 0.0).abs() < 1e-6);

    let quarter = poly.point_at(0.25);
    assert!((quarter.x - 5.0).abs() < 1e-6);
    assert!((quarter.y - 0.0).abs() < 1e-6);

    let three_quarter = poly.point_at(0.75);
    assert!((three_quarter.x - 10.0).abs() < 1e-6);
    assert!((three_quarter.y - 5.0).abs() < 1e-6);

    let cp = poly.closest_point(Point2D::new(5.0, 5.0));
    assert!((cp.x - 5.0).abs() < 1e-6);
    assert!((cp.y - 0.0).abs() < 1e-6);

    let simplified = poly.simplified(1.0);
    assert_eq!(simplified.len(), 3);
}
