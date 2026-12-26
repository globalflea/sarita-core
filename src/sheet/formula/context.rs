// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Evaluation context resolving cell coordinates and ranges during formula evaluation.

use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::range::SheetRange;
use crate::sheet::sparse_matrix::SparseCellMatrix;
use crate::sheet::value::SheetValue;
use std::collections::HashMap;

/// Trait providing value and range lookups during formula evaluation.
pub trait EvaluationContext: Send + Sync {
    /// Resolves the value at `coord`.
    fn value(&self, coord: SheetCoordinate) -> SheetValue;

    /// Resolves all values in row-major order across `range`.
    fn values(&self, range: SheetRange) -> Vec<SheetValue> {
        range.into_iter().map(|c| self.value(c)).collect()
    }

    /// Resolves all numeric values across `range`.
    fn numbers(&self, range: SheetRange) -> Vec<f64> {
        let mut nums = Vec::new();
        for coord in range {
            if let Some(n) = self.value(coord).as_number() {
                nums.push(n);
            }
        }
        nums
    }
}

/// Evaluation context backed by a raw `HashMap`.
#[derive(Debug, Clone, Default)]
pub struct MapEvaluationContext {
    cells: HashMap<SheetCoordinate, SheetValue>,
}

impl MapEvaluationContext {
    /// Creates an empty map evaluation context.
    #[must_use]
    pub fn new() -> Self {
        Self { cells: HashMap::new() }
    }

    /// Inserts a cell value into the context.
    pub fn set(&mut self, coord: SheetCoordinate, value: SheetValue) {
        self.cells.insert(coord, value);
    }
}

impl EvaluationContext for MapEvaluationContext {
    fn value(&self, coord: SheetCoordinate) -> SheetValue {
        self.cells.get(&coord).cloned().unwrap_or(SheetValue::Empty)
    }
}

/// Evaluation context backed by a reference to `SparseCellMatrix`.
pub struct MatrixEvaluationContext<'a> {
    matrix: &'a SparseCellMatrix,
}

impl<'a> MatrixEvaluationContext<'a> {
    /// Creates an evaluation context borrowing a `SparseCellMatrix`.
    #[must_use]
    pub fn new(matrix: &'a SparseCellMatrix) -> Self {
        Self { matrix }
    }
}

impl EvaluationContext for MatrixEvaluationContext<'_> {
    fn value(&self, coord: SheetCoordinate) -> SheetValue {
        self.matrix.value(coord)
    }

    fn values(&self, range: SheetRange) -> Vec<SheetValue> {
        self.matrix.values_in_range(range)
    }

    fn numbers(&self, range: SheetRange) -> Vec<f64> {
        self.matrix.numbers_in_range(range)
    }
}
