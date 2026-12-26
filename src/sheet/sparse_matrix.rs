// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Memory-efficient 2D sparse cell storage matrix with O(1) lookups and bounding box tracking.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::cell::SheetCell;
use super::column_vector::ColumnVector;
use super::coordinate::SheetCoordinate;
use super::range::SheetRange;
use super::value::SheetValue;

/// Memory-efficient 2D sparse cell storage matrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SparseCellMatrix {
    storage: HashMap<SheetCoordinate, SheetCell>,
    column_store: HashMap<usize, ColumnVector>,
    min_row: Option<usize>,
    max_row: Option<usize>,
    min_col: Option<usize>,
    max_col: Option<usize>,
    bounds_dirty: bool,
}

impl Default for SparseCellMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl SparseCellMatrix {
    /// Creates an empty sparse matrix.
    #[must_use]
    pub fn new() -> Self {
        Self {
            storage: HashMap::new(),
            column_store: HashMap::new(),
            min_row: None,
            max_row: None,
            min_col: None,
            max_col: None,
            bounds_dirty: false,
        }
    }

    /// Number of populated sparse cells.
    #[must_use]
    pub fn count(&self) -> usize {
        self.storage.len()
    }

    /// Returns true if both sparse storage and column stores are empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.storage.is_empty() && self.column_store.values().all(ColumnVector::is_empty)
    }

    /// Looks up a cell reference if explicitly populated.
    #[must_use]
    pub fn get(&self, coord: SheetCoordinate) -> Option<&SheetCell> {
        self.storage.get(&coord)
    }

    /// Looks up a mutable cell reference.
    pub fn get_mut(&mut self, coord: SheetCoordinate) -> Option<&mut SheetCell> {
        self.bounds_dirty = true;
        self.storage.get_mut(&coord)
    }

    /// Resolves the cell at `coord`, falling back to columnar store or default empty cell.
    #[must_use]
    pub fn cell(&self, coord: SheetCoordinate) -> SheetCell {
        if let Some(c) = self.storage.get(&coord) {
            return c.clone();
        }
        if let Some(col) = self.column_store.get(&coord.column) {
            let val = col.value(coord.row);
            if !val.is_empty() {
                return SheetCell {
                    raw_input: val.as_string(),
                    evaluated_value: val,
                    style_id: None,
                    classes: Vec::new(),
                };
            }
        }
        SheetCell::default()
    }

    /// Resolves the evaluated value at `coord`.
    #[must_use]
    pub fn value(&self, coord: SheetCoordinate) -> SheetValue {
        if let Some(c) = self.storage.get(&coord) {
            return c.evaluated_value.clone();
        }
        if let Some(col) = self.column_store.get(&coord.column) {
            let v = col.value(coord.row);
            if !v.is_empty() {
                return v;
            }
        }
        SheetValue::Empty
    }

    /// Sets or replaces a cell at `coord`.
    pub fn set_cell(&mut self, coord: SheetCoordinate, cell: SheetCell) {
        if cell.raw_input.is_empty() && cell.evaluated_value.is_empty() {
            self.remove_cell(coord);
            return;
        }

        if !self.bounds_dirty {
            self.min_row = Some(self.min_row.map_or(coord.row, |r| r.min(coord.row)));
            self.max_row = Some(self.max_row.map_or(coord.row, |r| r.max(coord.row)));
            self.min_col = Some(self.min_col.map_or(coord.column, |c| c.min(coord.column)));
            self.max_col = Some(self.max_col.map_or(coord.column, |c| c.max(coord.column)));
        }

        self.storage.insert(coord, cell);
    }

    /// Removes a cell at `coord`.
    pub fn remove_cell(&mut self, coord: SheetCoordinate) -> Option<SheetCell> {
        let removed = self.storage.remove(&coord);
        if removed.is_some() {
            self.bounds_dirty = true;
        }
        removed
    }

    /// Sets a columnar vector for a 1-based column index.
    pub fn set_column_vector(&mut self, column: usize, vector: ColumnVector) {
        if vector.is_empty() {
            self.column_store.remove(&column);
        } else {
            self.column_store.insert(column, vector);
        }
        self.bounds_dirty = true;
    }

    /// Clears all cells and columnar data.
    pub fn clear(&mut self) {
        self.storage.clear();
        self.column_store.clear();
        self.min_row = None;
        self.max_row = None;
        self.min_col = None;
        self.max_col = None;
        self.bounds_dirty = false;
    }

    /// Dynamic minimal bounding range enclosing all non-empty cells.
    pub fn bounding_box(&mut self) -> Option<SheetRange> {
        if self.is_empty() {
            return None;
        }
        if self.bounds_dirty || self.min_row.is_none() {
            self.recompute_bounds();
        }
        let min_r = self.min_row?;
        let max_r = self.max_row?;
        let min_c = self.min_col?;
        let max_c = self.max_col?;
        Some(SheetRange::new(
            SheetCoordinate::new(min_r, min_c),
            SheetCoordinate::new(max_r, max_c),
        ))
    }

    /// Returns a list of all populated coordinates in the sparse matrix.
    #[must_use]
    pub fn populated_coordinates(&self) -> Vec<SheetCoordinate> {
        self.storage.keys().copied().collect()
    }

    /// Extracts all cell values in row-major order across a range.
    #[must_use]
    pub fn values_in_range(&self, range: SheetRange) -> Vec<SheetValue> {
        range.into_iter().map(|coord| self.value(coord)).collect()
    }

    /// Extracts all numeric values across a range.
    #[must_use]
    pub fn numbers_in_range(&self, range: SheetRange) -> Vec<f64> {
        let mut nums = Vec::new();
        for coord in range {
            if let Some(n) = self.value(coord).as_number() {
                nums.push(n);
            }
        }
        nums
    }

    fn recompute_bounds(&mut self) {
        let mut min_r = usize::MAX;
        let mut max_r = 0;
        let mut min_c = usize::MAX;
        let mut max_c = 0;
        let mut has_any = false;

        for coord in self.storage.keys() {
            min_r = min_r.min(coord.row);
            max_r = max_r.max(coord.row);
            min_c = min_c.min(coord.column);
            max_c = max_c.max(coord.column);
            has_any = true;
        }

        for (&col_idx, vector) in &self.column_store {
            let cnt = vector.count();
            if cnt > 0 {
                min_c = min_c.min(col_idx);
                max_c = max_c.max(col_idx);
                min_r = min_r.min(1);
                max_r = max_r.max(cnt);
                has_any = true;
            }
        }

        if has_any {
            self.min_row = Some(min_r);
            self.max_row = Some(max_r);
            self.min_col = Some(min_c);
            self.max_col = Some(max_c);
        } else {
            self.min_row = None;
            self.max_row = None;
            self.min_col = None;
            self.max_col = None;
        }
        self.bounds_dirty = false;
    }
}
