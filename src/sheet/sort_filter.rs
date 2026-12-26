// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-performance algorithmic engine for sorting spreadsheet rows and evaluating filter masks.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::column_vector::ColumnVector;
use super::coordinate::SheetCoordinate;
use super::filter_criterion::FilterCriterion;
use super::sparse_matrix::SparseCellMatrix;
use super::value::SheetValue;

/// Sort direction for spreadsheet columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SortDirection {
    /// Ascending order (A to Z, 0 to 9).
    Ascending,
    /// Descending order (Z to A, 9 to 0).
    Descending,
}

/// Algorithmic engine for natural sorting and row filter mask evaluations.
pub struct SortFilterEngine;

impl SortFilterEngine {
    /// Compares two spreadsheet values according to canonical spreadsheet natural sorting semantics.
    ///
    /// Errors always sort after data and before blanks in both directions.
    #[must_use]
    pub fn compare_values(a: &SheetValue, b: &SheetValue, direction: SortDirection) -> Ordering {
        // Rule 1: Empty cells always sort to the very bottom in both Ascending & Descending
        if a.is_empty() && b.is_empty() {
            return Ordering::Equal;
        }
        if a.is_empty() {
            return Ordering::Greater; // 'a' is empty, so 'b' precedes 'a'
        }
        if b.is_empty() {
            return Ordering::Less; // 'b' is empty, so 'a' precedes 'b'
        }

        // Rule 2: Errors sort after data but before blanks
        if a.is_error() && b.is_error() {
            return Ordering::Equal;
        }
        if a.is_error() {
            return Ordering::Greater; // error always after valid data
        }
        if b.is_error() {
            return Ordering::Less; // valid data always before error
        }

        let is_asc = direction == SortDirection::Ascending;

        // Rule 3: Numeric comparison
        if let (Some(na), Some(nb)) = (a.as_number(), b.as_number()) {
            let ord = na.partial_cmp(&nb).unwrap_or(Ordering::Equal);
            return if is_asc { ord } else { ord.reverse() };
        }

        // Rule 4: Date comparison
        if let (SheetValue::Date(da), SheetValue::Date(db)) = (a, b) {
            let ord = da.cmp(db);
            return if is_asc { ord } else { ord.reverse() };
        }

        // Rule 5: Boolean comparison (FALSE before TRUE)
        if let (SheetValue::Bool(ba), SheetValue::Bool(bb)) = (a, b) {
            let ord = ba.cmp(bb);
            return if is_asc { ord } else { ord.reverse() };
        }

        // Rule 6: Heterogeneous types (numbers precede text in ascending)
        if a.is_number() && !b.is_number() {
            return if is_asc { Ordering::Less } else { Ordering::Greater };
        }
        if !a.is_number() && b.is_number() {
            return if is_asc { Ordering::Greater } else { Ordering::Less };
        }

        // Rule 7: Text comparison (case-insensitive)
        let sa = a.as_string().to_lowercase();
        let sb = b.as_string().to_lowercase();
        let ord = sa.cmp(&sb);
        if is_asc { ord } else { ord.reverse() }
    }

    /// Computes the permuted 1-based row indices resulting from sorting by the specified column.
    #[must_use]
    pub fn compute_sort_permutation(
        matrix: &SparseCellMatrix,
        column: usize,
        direction: SortDirection,
        start_row: usize,
        end_row: usize,
    ) -> Vec<usize> {
        if start_row >= end_row {
            return (start_row..=end_row).collect();
        }

        let mut rows: Vec<usize> = (start_row..=end_row).collect();
        rows.sort_by(|&r1, &r2| {
            let v1 = matrix.value(SheetCoordinate::new(r1, column));
            let v2 = matrix.value(SheetCoordinate::new(r2, column));
            Self::compare_values(&v1, &v2, direction)
        });
        rows
    }

    /// Permutes cells in `SparseCellMatrix` according to the sorted row permutation.
    pub fn permute_sparse_matrix(matrix: &mut SparseCellMatrix, permutation: &[usize], start_row: usize) {
        if permutation.is_empty() {
            return;
        }

        let mut old_to_new = HashMap::with_capacity(permutation.len());
        for (i, &old_row) in permutation.iter().enumerate() {
            let new_row = start_row + i;
            old_to_new.insert(old_row, new_row);
        }

        let coords: Vec<SheetCoordinate> = matrix.populated_coordinates();
        let mut cells_to_move = Vec::new();

        for coord in coords {
            if let Some(&new_row) = old_to_new.get(&coord.row) {
                if let Some(cell) = matrix.get(coord).cloned() {
                    let new_coord = SheetCoordinate::new(new_row, coord.column);
                    cells_to_move.push((coord, new_coord, cell));
                }
            }
        }

        for (old_coord, _, _) in &cells_to_move {
            matrix.remove_cell(*old_coord);
        }

        for (_, new_coord, cell) in cells_to_move {
            matrix.set_cell(new_coord, cell);
        }
    }

    /// Permutes columnar vectors according to the sorted row permutation.
    pub fn permute_column_vector(vector: &mut ColumnVector, permutation: &[usize], start_row: usize) {
        if permutation.is_empty() || start_row == 0 {
            return;
        }

        match vector {
            ColumnVector::Numeric(buf) => {
                let mut new_buf = buf.clone();
                for (i, &old_row) in permutation.iter().enumerate() {
                    let old_idx = old_row.saturating_sub(1);
                    let new_idx = (start_row + i).saturating_sub(1);
                    if old_idx < buf.len() && new_idx < new_buf.len() {
                        new_buf[new_idx] = buf[old_idx];
                    }
                }
                *buf = new_buf;
            }
            ColumnVector::Text(arr) => {
                let mut new_arr = arr.clone();
                for (i, &old_row) in permutation.iter().enumerate() {
                    let old_idx = old_row.saturating_sub(1);
                    let new_idx = (start_row + i).saturating_sub(1);
                    if old_idx < arr.len() && new_idx < new_arr.len() {
                        new_arr[new_idx].clone_from(&arr[old_idx]);
                    }
                }
                *arr = new_arr;
            }
            ColumnVector::Empty => {}
        }
    }

    /// Evaluates active column filter criteria against spreadsheet rows.
    ///
    /// Guarded against `data_start_row > total_row_count`.
    #[must_use]
    pub fn evaluate_filter_mask(
        matrix: &SparseCellMatrix,
        criteria: &[FilterCriterion],
        total_row_count: usize,
        data_start_row: usize,
    ) -> (HashSet<usize>, Vec<usize>) {
        if criteria.is_empty() || total_row_count == 0 {
            let all_rows = (1..=total_row_count.max(1)).collect();
            return (HashSet::new(), all_rows);
        }

        // Guard against invalid range
        if data_start_row > total_row_count {
            let visible = (1..=total_row_count).collect();
            return (HashSet::new(), visible);
        }

        let mut hidden = HashSet::new();
        let mut visible = Vec::new();

        // Preserved header rows (1 .. data_start_row) are always visible
        for r in 1..data_start_row {
            if r <= total_row_count {
                visible.push(r);
            }
        }

        // Evaluate each data row
        for r in data_start_row..=total_row_count {
            let mut matches_all = true;
            for crit in criteria {
                let cell_val = matrix.value(SheetCoordinate::new(r, crit.column));
                if !crit.matches(&cell_val) {
                    matches_all = false;
                    break;
                }
            }

            if matches_all {
                visible.push(r);
            } else {
                hidden.insert(r);
            }
        }

        (hidden, visible)
    }
}
