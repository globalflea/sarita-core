// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tests for 2D Grid Viewport Virtualization (`GridSliceGeometry`).

use sarita_core::geometry::grid_slice::GridSliceGeometry;

#[test]
fn test_uniform_grid_slice() {
    let col_widths = vec![100.0; 50]; // 5000px total
    let row_count = 200; // row_height 25.0 -> 5000px total

    let geom = GridSliceGeometry::new(25.0, col_widths, row_count, 0, 0, 0);

    // Visible viewport: X: [250, 650], Y: [100, 300]
    let slice = geom.slice(250.0, 650.0, 100.0, 300.0);

    // Cols: 250 is in col 2 (200..300), 650 is in col 6 (600..700)
    assert!(slice.visible_col_range.start <= 2);
    assert!(slice.visible_col_range.end >= 7);

    // Rows: 100 is in row 4 (100..125), 300 is in row 12 (300..325)
    assert!(slice.visible_row_range.start <= 4);
    assert!(slice.visible_row_range.end >= 12);

    // Total spacer + sliced items conservation
    let sliced_col_width: f64 = (slice.visible_col_range.start..slice.visible_col_range.end)
        .map(|i| geom.column_widths[i])
        .sum();
    let total_w = slice.leading_spacer_width + sliced_col_width + slice.trailing_spacer_width;
    assert!((total_w - 5000.0).abs() < 1e-4);

    let sliced_row_height = (slice.visible_row_range.end - slice.visible_row_range.start) as f64 * geom.row_height;
    let total_h = slice.top_spacer_height + sliced_row_height + slice.bottom_spacer_height;
    assert!((total_h - 5000.0).abs() < 1e-4);
}

#[test]
fn test_pinned_headers() {
    let col_widths = vec![80.0; 20];
    let row_count = 50;

    // 2 pinned columns, row_height 30.0
    let geom = GridSliceGeometry::new(30.0, col_widths, row_count, 2, 0, 0);
    assert_eq!(geom.pinned_width(), 160.0);

    let slice = geom.slice(500.0, 800.0, 300.0, 600.0);

    // Unpinned visible range starts at or after pinned count
    assert!(slice.visible_col_range.start >= 2);
}

#[test]
fn test_overscan_padding() {
    let col_widths = vec![100.0; 20];
    let row_count = 40;

    let no_overscan_geom = GridSliceGeometry::new(25.0, col_widths.clone(), row_count, 0, 0, 0);
    let with_overscan_geom = GridSliceGeometry::new(25.0, col_widths, row_count, 0, 2, 2);

    let no_overscan = no_overscan_geom.slice(300.0, 500.0, 200.0, 300.0);
    let with_overscan = with_overscan_geom.slice(300.0, 500.0, 200.0, 300.0);

    // Overscan expands index range
    assert!(with_overscan.visible_col_range.start <= no_overscan.visible_col_range.start);
    assert!(with_overscan.visible_col_range.end >= no_overscan.visible_col_range.end);
    assert!(with_overscan.visible_row_range.start <= no_overscan.visible_row_range.start);
    assert!(with_overscan.visible_row_range.end >= no_overscan.visible_row_range.end);
}

#[test]
fn test_core_bug_026_regression_inverted_range_safety() {
    // Empty / zero dimension grid must never invert first_col > last_col
    let geom = GridSliceGeometry::new(25.0, vec![], 0, 0, 0, 0);
    let slice = geom.slice(100.0, 500.0, 100.0, 500.0);

    assert_eq!(slice.visible_col_range, 0..0);
    assert_eq!(slice.visible_row_range, 0..0);
    assert_eq!(slice.leading_spacer_width, 0.0);
    assert_eq!(slice.trailing_spacer_width, 0.0);
    assert_eq!(slice.top_spacer_height, 0.0);
    assert_eq!(slice.bottom_spacer_height, 0.0);
}
