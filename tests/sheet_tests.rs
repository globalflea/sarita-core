// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

use sarita_core::sheet::{
    ColumnVector, ContentDetector, SheetCoordinate, SheetEngine, SheetError, SheetRange, SheetValue, SparseCellMatrix,
};

#[test]
fn test_coordinate_bijective_base26_and_a1() {
    assert_eq!(SheetCoordinate::to_column_string(1), "A");
    assert_eq!(SheetCoordinate::to_column_string(26), "Z");
    assert_eq!(SheetCoordinate::to_column_string(27), "AA");
    assert_eq!(SheetCoordinate::to_column_string(702), "ZZ");

    assert_eq!(SheetCoordinate::from_column_string("A"), Some(1));
    assert_eq!(SheetCoordinate::from_column_string("z"), Some(26));
    assert_eq!(SheetCoordinate::from_column_string("AA"), Some(27));
    assert_eq!(SheetCoordinate::from_column_string("ZZ"), Some(702));

    let c1 = SheetCoordinate::parse("A1").unwrap();
    assert_eq!(c1.row, 1);
    assert_eq!(c1.column, 1);
    assert_eq!(c1.a1_notation(), "A1");

    let c2 = SheetCoordinate::parse("$C$10").unwrap();
    assert_eq!(c2.row, 10);
    assert_eq!(c2.column, 3);
    assert!(c2.is_row_absolute);
    assert!(c2.is_column_absolute);
    assert_eq!(c2.a1_notation(), "$C$10");

    let off = c1.offset(5, 2).unwrap();
    assert_eq!(off.row, 6);
    assert_eq!(off.column, 3);
    assert_eq!(off.a1_notation(), "C6");
}

#[test]
fn test_range_canonical_a1_and_core_bug_017() {
    // When range is created with inverted coordinates (E10 to A1),
    // it must format canonically as "A1:E10".
    let c_start = SheetCoordinate::new(10, 5); // E10
    let c_end = SheetCoordinate::new(1, 1); // A1
    let range = SheetRange::new(c_start, c_end);

    assert_eq!(range.a1_notation(), "A1:E10");
    assert_eq!(range.row_count(), 10);
    assert_eq!(range.column_count(), 5);
    assert_eq!(range.cell_count(), 50);

    assert!(range.contains(SheetCoordinate::new(5, 3)));
    assert!(!range.contains(SheetCoordinate::new(11, 3)));

    let r2 = SheetRange::parse("B2:D4").unwrap();
    assert!(range.contains_range(&r2));
    assert!(range.intersects(&r2));

    let inter = range.intersection(&r2).unwrap();
    assert_eq!(inter.a1_notation(), "B2:D4");

    // Row major iteration
    let coords: Vec<SheetCoordinate> = r2.into_iter().collect();
    assert_eq!(coords.len(), 9);
    assert_eq!(coords[0], SheetCoordinate::new(2, 2));
    assert_eq!(coords[8], SheetCoordinate::new(4, 4));
}

#[test]
fn test_column_vector_and_sparse_matrix() {
    let mut vec = ColumnVector::default();
    assert!(vec.is_empty());

    vec.set_number(100.5, 3);
    assert_eq!(vec.count(), 3);
    assert_eq!(vec.number(3), Some(100.5));
    assert_eq!(vec.number(1), Some(0.0));

    let slice = vec.numeric_slice(1, 3);
    assert_eq!(slice, vec![0.0, 0.0, 100.5]);

    let mut matrix = SparseCellMatrix::new();
    matrix.set_column_vector(1, vec);

    assert_eq!(matrix.value(SheetCoordinate::new(3, 1)), SheetValue::Number(100.5));
    let bb = matrix.bounding_box().unwrap();
    assert_eq!(bb.a1_notation(), "A1:A3");
}

#[test]
fn test_content_detector_markup() {
    assert!(ContentDetector::contains_rich_content("**Bold Text**"));
    assert!(ContentDetector::contains_rich_content("$\\sum_{i=1}^n x_i$"));
    assert!(ContentDetector::contains_rich_content("[Link](https://example.com)"));
    assert!(!ContentDetector::contains_rich_content("Plain spreadsheet string"));

    let stripped = ContentDetector::strip_markup_tokens("**Formatted** $\\alpha$ [Docs](url)");
    assert_eq!(stripped, "Formatted  Docs");
}

#[test]
fn test_sheet_engine_end_to_end_cascading_calculation() {
    let mut engine = SheetEngine::new();

    // Set A1 = 10, A2 = 20
    engine.set_cell_input(SheetCoordinate::new(1, 1), "10").unwrap();
    engine.set_cell_input(SheetCoordinate::new(2, 1), "20").unwrap();

    // Set A3 = =A1 + A2
    let val_a3 = engine.set_cell_input(SheetCoordinate::new(3, 1), "=A1 + A2").unwrap();
    assert_eq!(val_a3, SheetValue::Number(30.0));

    // Set B1 = =SUM(A1:A3)
    let val_b1 = engine
        .set_cell_input(SheetCoordinate::new(1, 2), "=SUM(A1:A3)")
        .unwrap();
    assert_eq!(val_b1, SheetValue::Number(60.0));

    // Update A1 to 50 -> cascading recalculation updates A3 to 70 and B1 to 140
    engine.set_cell_input(SheetCoordinate::new(1, 1), "50").unwrap();
    assert_eq!(engine.value(SheetCoordinate::new(3, 1)), SheetValue::Number(70.0));
    assert_eq!(engine.value(SheetCoordinate::new(1, 2)), SheetValue::Number(140.0));
}

#[test]
fn test_sheet_engine_circular_reference_detection() {
    let mut engine = SheetEngine::new();

    // Direct cycle: A1 = A1 + 1
    let val1 = engine.set_cell_input(SheetCoordinate::new(1, 1), "=A1 + 1").unwrap();
    assert_eq!(val1, SheetValue::Error(SheetError::Circular));

    // Indirect cycle: A2 = B2, B2 = A2
    engine.set_cell_input(SheetCoordinate::new(2, 1), "=B2").unwrap();
    let val2 = engine.set_cell_input(SheetCoordinate::new(2, 2), "=A2").unwrap();
    assert_eq!(val2, SheetValue::Error(SheetError::Circular));
}
