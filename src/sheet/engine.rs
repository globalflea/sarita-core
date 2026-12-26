// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-level reactive spreadsheet computation engine coordinating storage, DAG, and VM evaluation.

use std::collections::HashSet;
use std::sync::Arc;

use super::cell::SheetCell;
use super::coordinate::SheetCoordinate;
use super::error::SheetError;
use super::formula::{BytecodeVM, FormulaCompiler, FormulaParser, MatrixEvaluationContext};
use super::functions::FunctionRegistry;
use super::graph::{CycleDetector, SheetDAG, SheetRecalculator};
use super::range::SheetRange;
use super::sparse_matrix::SparseCellMatrix;
use super::value::SheetValue;

/// Spreadsheet computation and evaluation engine.
pub struct SheetEngine {
    matrix: SparseCellMatrix,
    dag: SheetDAG,
    vm: BytecodeVM,
}

impl Default for SheetEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SheetEngine {
    /// Creates a new spreadsheet computation engine with standard functions.
    #[must_use]
    pub fn new() -> Self {
        Self {
            matrix: SparseCellMatrix::new(),
            dag: SheetDAG::new(),
            vm: BytecodeVM::new(FunctionRegistry::standard()),
        }
    }

    /// Creates an engine with a custom function registry.
    #[must_use]
    pub fn with_registry(registry: Arc<FunctionRegistry>) -> Self {
        Self {
            matrix: SparseCellMatrix::new(),
            dag: SheetDAG::new(),
            vm: BytecodeVM::new(registry),
        }
    }

    /// Accesses the underlying sparse matrix immutably.
    #[must_use]
    pub fn matrix(&self) -> &SparseCellMatrix {
        &self.matrix
    }

    /// Accesses the underlying sparse matrix mutably.
    pub fn matrix_mut(&mut self) -> &mut SparseCellMatrix {
        &mut self.matrix
    }

    /// Accesses the dependency DAG immutably.
    #[must_use]
    pub fn dag(&self) -> &SheetDAG {
        &self.dag
    }

    /// Resolves the cell at `coord`.
    #[must_use]
    pub fn cell(&self, coord: SheetCoordinate) -> SheetCell {
        self.matrix.cell(coord)
    }

    /// Resolves the evaluated value at `coord`.
    #[must_use]
    pub fn value(&self, coord: SheetCoordinate) -> SheetValue {
        self.matrix.value(coord)
    }

    /// Sets or updates the raw input of a cell and recalculates affected dependents.
    pub fn set_cell_input(
        &mut self,
        coord: SheetCoordinate,
        input: impl Into<String>,
    ) -> Result<SheetValue, SheetError> {
        let text = input.into();
        let is_formula = text.starts_with('=');

        if is_formula {
            let ast = FormulaParser::parse(&text)?;
            let refs = ast.extract_references();
            self.dag.set_dependencies(coord, &refs);

            let cycles = CycleDetector::detect_cycles(&self.dag, Some(coord));
            if cycles.contains(&coord) {
                let mut cell = SheetCell::new(&text);
                cell.evaluated_value = SheetValue::Error(SheetError::Circular);
                self.matrix.set_cell(coord, cell);
                return Ok(SheetValue::Error(SheetError::Circular));
            }

            let cell = SheetCell::formula(&text);
            self.matrix.set_cell(coord, cell);
        } else {
            self.dag.clear_dependencies(coord);
            let cell = SheetCell::new(&text);
            self.matrix.set_cell(coord, cell);
        }

        self.recalculate_roots(&[coord])?;
        Ok(self.matrix.value(coord))
    }

    /// Evaluates a single formula cell.
    pub fn evaluate_cell(&mut self, coord: SheetCoordinate) -> Result<SheetValue, SheetError> {
        let cell = self.matrix.cell(coord);
        if !cell.is_formula() {
            return Ok(cell.evaluated_value);
        }

        let ast = FormulaParser::parse(&cell.raw_input)?;
        let program = FormulaCompiler::compile(&ast, Some(coord));
        let ctx = MatrixEvaluationContext::new(&self.matrix);
        let result = self.vm.execute(&program, &ctx, Some(coord));

        let final_val = match result {
            Ok(v) => v,
            Err(e) => SheetValue::Error(e),
        };

        if let Some(c) = self.matrix.get_mut(coord) {
            c.evaluated_value = final_val.clone();
        }

        Ok(final_val)
    }

    /// Recalculates all dependent cells downstream of the provided root coordinates.
    pub fn recalculate_roots(&mut self, roots: &[SheetCoordinate]) -> Result<usize, SheetError> {
        // Evaluate the roots themselves first if they are formulas
        for &root in roots {
            let cell = self.matrix.cell(root);
            if cell.is_formula() {
                self.evaluate_cell(root)?;
            }
        }

        let order = SheetRecalculator::topological_order(roots, &self.dag);
        let mut evaluated_count = 0;

        for coord in order {
            self.evaluate_cell(coord)?;
            evaluated_count += 1;
        }

        Ok(evaluated_count)
    }

    /// Performs a full recalculation of all formula cells across the sheet.
    pub fn recalculate_all(&mut self) -> Result<usize, SheetError> {
        let formula_nodes: HashSet<SheetCoordinate> = self
            .matrix
            .populated_coordinates()
            .into_iter()
            .filter(|c| self.matrix.cell(*c).is_formula())
            .collect();

        let cycles = CycleDetector::detect_cycles(&self.dag, None);
        for &c in &cycles {
            if let Some(cell) = self.matrix.get_mut(c) {
                cell.evaluated_value = SheetValue::Error(SheetError::Circular);
            }
        }

        let non_cyclic: HashSet<SheetCoordinate> = formula_nodes.into_iter().filter(|c| !cycles.contains(c)).collect();

        let order = SheetRecalculator::all_topological_order(&non_cyclic, &self.dag);
        let mut count = 0;
        for coord in order {
            self.evaluate_cell(coord)?;
            count += 1;
        }
        Ok(count)
    }

    /// Minimal bounding range enclosing all populated cells.
    pub fn bounding_box(&mut self) -> Option<SheetRange> {
        self.matrix.bounding_box()
    }
}
