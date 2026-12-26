// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tests for spreadsheet sorting, filtering, move rewriter, and cell formatting.

use std::cmp::Ordering;

use sarita_core::sheet::cell::SheetCell;
use sarita_core::sheet::column_vector::ColumnVector;
use sarita_core::sheet::coordinate::SheetCoordinate;
use sarita_core::sheet::error::SheetError;
use sarita_core::sheet::filter_criterion::{FilterCriterion, FilterOperator};
use sarita_core::sheet::formatting::{FormatterEngine, NumberFormat};
use sarita_core::sheet::formula::{FormulaParser, FormulaRewriter};
use sarita_core::sheet::sort_filter::{SortDirection, SortFilterEngine};
use sarita_core::sheet::sparse_matrix::SparseCellMatrix;
use sarita_core::sheet::value::SheetValue;

#[test]
fn test_natural_sort_ordering() {
    let num_10 = SheetValue::Number(10.0);
    let num_20 = SheetValue::Number(20.0);
    let txt_a = SheetValue::Text("Apple".into());
    let txt_b = SheetValue::Text("banana".into());
    let blank = SheetValue::Empty;
    let err = SheetValue::Error(SheetError::Div0);

    // Ascending numbers
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &num_20, SortDirection::Ascending),
        Ordering::Less
    );
    // Descending numbers
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &num_20, SortDirection::Descending),
        Ordering::Greater
    );

    // Text comparison case-insensitive
    assert_eq!(
        SortFilterEngine::compare_values(&txt_a, &txt_b, SortDirection::Ascending),
        Ordering::Less
    );

    // Numbers precede text in ascending
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &txt_a, SortDirection::Ascending),
        Ordering::Less
    );
    // Text precedes numbers in descending
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &txt_a, SortDirection::Descending),
        Ordering::Greater
    );

    // Blanks ALWAYS sort to the bottom
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &blank, SortDirection::Ascending),
        Ordering::Less
    );
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &blank, SortDirection::Descending),
        Ordering::Less
    );
    assert_eq!(
        SortFilterEngine::compare_values(&blank, &num_10, SortDirection::Ascending),
        Ordering::Greater
    );
    assert_eq!(
        SortFilterEngine::compare_values(&blank, &num_10, SortDirection::Descending),
        Ordering::Greater
    );

    // Errors sort after data and before blanks in both directions
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &err, SortDirection::Ascending),
        Ordering::Less
    );
    assert_eq!(
        SortFilterEngine::compare_values(&num_10, &err, SortDirection::Descending),
        Ordering::Less
    );
    assert_eq!(
        SortFilterEngine::compare_values(&err, &blank, SortDirection::Ascending),
        Ordering::Less
    );
    assert_eq!(
        SortFilterEngine::compare_values(&err, &blank, SortDirection::Descending),
        Ordering::Less
    );
}

#[test]
fn test_sparse_matrix_row_sorting() {
    let mut matrix = SparseCellMatrix::new();
    matrix.set_cell(SheetCoordinate::new(1, 1), SheetCell::number(100.0));
    matrix.set_cell(SheetCoordinate::new(2, 1), SheetCell::number(20.0));
    matrix.set_cell(SheetCoordinate::new(3, 1), SheetCell::number(50.0));

    let perm = SortFilterEngine::compute_sort_permutation(&matrix, 1, SortDirection::Ascending, 1, 3);
    assert_eq!(perm, vec![2, 3, 1]); // rows 2 (20), 3 (50), 1 (100)

    SortFilterEngine::permute_sparse_matrix(&mut matrix, &perm, 1);
    assert_eq!(matrix.value(SheetCoordinate::new(1, 1)), SheetValue::Number(20.0));
    assert_eq!(matrix.value(SheetCoordinate::new(2, 1)), SheetValue::Number(50.0));
    assert_eq!(matrix.value(SheetCoordinate::new(3, 1)), SheetValue::Number(100.0));
}

#[test]
fn test_column_vector_permutation() {
    let mut vec_num = ColumnVector::Numeric(vec![100.0, 20.0, 50.0]);
    let perm = vec![2, 3, 1];
    SortFilterEngine::permute_column_vector(&mut vec_num, &perm, 1);
    if let ColumnVector::Numeric(buf) = vec_num {
        assert_eq!(buf, vec![20.0, 50.0, 100.0]);
    } else {
        panic!("Expected numeric vector");
    }
}

#[test]
fn test_filter_evaluation() {
    let mut matrix = SparseCellMatrix::new();
    matrix.set_cell(SheetCoordinate::new(1, 1), SheetCell::text("Header"));
    matrix.set_cell(SheetCoordinate::new(2, 1), SheetCell::number(150.0));
    matrix.set_cell(SheetCoordinate::new(3, 1), SheetCell::number(40.0));
    matrix.set_cell(SheetCoordinate::new(4, 1), SheetCell::number(200.0));

    let crit = FilterCriterion {
        column: 1,
        operator: FilterOperator::GreaterThan,
        operand: "100".into(),
    };

    let (hidden, visible) = SortFilterEngine::evaluate_filter_mask(&matrix, &[crit], 4, 2);

    // Row 1 (header) is always visible
    assert!(visible.contains(&1));
    // Row 2 (150 > 100) and Row 4 (200 > 100) are visible
    assert!(visible.contains(&2));
    assert!(visible.contains(&4));
    // Row 3 (40 <= 100) is hidden
    assert!(hidden.contains(&3));
}

#[test]
fn test_core_bug_023_empty_sheet_filter_safety() {
    let matrix = SparseCellMatrix::new();
    let crit = FilterCriterion {
        column: 1,
        operator: FilterOperator::Equals,
        operand: "X".into(),
    };

    // When total_row_count is 0 or data_start_row > total_row_count
    let (hidden, visible) = SortFilterEngine::evaluate_filter_mask(&matrix, std::slice::from_ref(&crit), 0, 2);
    assert!(hidden.is_empty());
    assert_eq!(visible, vec![1]);

    let (hidden2, visible2) = SortFilterEngine::evaluate_filter_mask(&matrix, &[crit], 5, 10);
    assert!(hidden2.is_empty());
    assert_eq!(visible2, vec![1, 2, 3, 4, 5]);
}

#[test]
fn test_formula_rewriter_for_moved_columns_and_rows() {
    // Formula "=A1 + C1" where column B (col 2) moves to after column D (col 4)
    // Relative positions: A stays at col 1, C (col 3) shifts left to col 2 (B).
    let ast_col = FormulaParser::parse("=A1 + C1").unwrap();
    let rewritten_col = FormulaRewriter::rewritten_for_moved_column(&ast_col, 2, 4);
    assert_eq!(rewritten_col.formula_string(), "=(A1 + B1)");

    // Formula "=A10 + A20" where row 15 moves to after row 25
    // Row 10 unaffected, Row 20 shifts up to 19
    let ast_row = FormulaParser::parse("=A10 + A20").unwrap();
    let rewritten_row = FormulaRewriter::rewritten_for_moved_row(&ast_row, 15, 25);
    assert_eq!(rewritten_row.formula_string(), "=(A10 + A19)");
}

#[test]
fn test_formatter_engine() {
    // Currency
    let cur_fmt = NumberFormat::Currency {
        symbol: "$".into(),
        decimals: 2,
    };
    assert_eq!(
        FormatterEngine::format_value(&SheetValue::Number(1234.56), &cur_fmt),
        "$1,234.56"
    );
    assert_eq!(
        FormatterEngine::format_value(&SheetValue::Number(-50.0), &cur_fmt),
        "-$50.00"
    );

    // Percentage
    let pct_fmt = NumberFormat::Percentage { decimals: 1 };
    assert_eq!(
        FormatterEngine::format_value(&SheetValue::Number(0.125), &pct_fmt),
        "12.5%"
    );

    // Accounting
    let acc_fmt = NumberFormat::Accounting {
        symbol: "$".into(),
        decimals: 2,
    };
    assert_eq!(
        FormatterEngine::format_value(&SheetValue::Number(-1000.0), &acc_fmt),
        "($1,000.00)"
    );
    assert_eq!(
        FormatterEngine::format_value(&SheetValue::Number(1000.0), &acc_fmt),
        "$1,000.00"
    );
}

fn formatted_date(epoch_ms: i64) -> String {
    let format = NumberFormat::Date {
        pattern: "YYYY-MM-DD".into(),
    };
    FormatterEngine::format_value(&SheetValue::Date(epoch_ms), &format)
}

#[test]
fn formatted_dates_are_calendar_dates() {
    // Seconds since 1970 of well-known moments, as `date -u -r` prints them.
    for (seconds, expected) in [
        (0, "1970-01-01 00:00:00"),
        (-1, "1969-12-31 23:59:59"),
        (951_782_400, "2000-02-29 00:00:00"),
        (1_000_000_000, "2001-09-09 01:46:40"),
        (1_735_603_200, "2024-12-31 00:00:00"),
        (1_735_689_599, "2024-12-31 23:59:59"),
        (1_767_225_599, "2025-12-31 23:59:59"),
        (-2_208_988_800, "1900-01-01 00:00:00"),
    ] {
        assert_eq!(formatted_date(seconds * 1000), expected, "{seconds} s");
    }
    // Milliseconds are cut off towards the past, also before 1970.
    assert_eq!(formatted_date(999), "1970-01-01 00:00:00");
    assert_eq!(formatted_date(-1), "1969-12-31 23:59:59");
    // A number is a count of days since 1970.
    let format = NumberFormat::Date {
        pattern: "YYYY-MM-DD".into(),
    };
    assert_eq!(
        FormatterEngine::format_value(&SheetValue::Number(364.5), &format),
        "1970-12-31 12:00:00"
    );
}

/// Every day from 1970 to the end of 2100, counted on by the lengths of the months.
#[test]
fn formatted_dates_follow_the_calendar_day_by_day() {
    let (mut year, mut month, mut day) = (1970, 1, 1);
    let mut days = 0;
    while year <= 2100 {
        let expected = format!("{year}-{month:02}-{day:02} 00:00:00");
        assert_eq!(formatted_date(days * 86_400_000), expected, "day {days}");
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let length = match month {
            2 => 28 + i32::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        days += 1;
        day += 1;
        if day > length {
            (month, day) = (month + 1, 1);
        }
        if month > 12 {
            (year, month) = (year + 1, 1);
        }
    }
    assert_eq!(days, 47_847);
}
