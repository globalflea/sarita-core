// Copyright (c) 2026 the Sarita project authors

//! Planar 2D vector geometry primitives, affine transformations, and bounding volumes.

pub mod bezier2d;
pub mod circle2d;
pub mod edge_insets2d;
pub mod ellipse2d;
pub mod grid_slice;
pub mod line2d;
pub mod point2d;
pub mod polygon2d;
mod polygon2d_clipping;
pub mod polyline2d;
pub mod quadratic_bezier2d;
pub mod rect2d;
pub mod size2d;
pub mod transform2d;
pub mod vector2d;

pub use bezier2d::{BezierClosestPointResult, CubicBezier2D};
pub use circle2d::{Arc2D, Circle2D};
pub use edge_insets2d::EdgeInsets2D;
pub use ellipse2d::Ellipse2D;
pub use grid_slice::{GridSliceGeometry, GridSliceResult};
pub use line2d::Line2D;
pub use point2d::Point2D;
pub use polygon2d::Polygon2D;
pub use polyline2d::Polyline2D;
pub use quadratic_bezier2d::QuadraticBezier2D;
pub use rect2d::Rect2D;
pub use size2d::Size2D;
pub use transform2d::{Transform2D, TransformDecomposition};
pub use vector2d::Vector2D;
