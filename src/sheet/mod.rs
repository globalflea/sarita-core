// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Native non-UI spreadsheet computation engine.
//!
//! Provides:
//! - 2D grid coordinates, ranges with canonical A1 formatting, and spatial operations (`SheetCoordinate`, `SheetRange`).
//! - Primitive values, vectors, type coercions, and standard errors (`SheetValue`, `SheetError`).
//! - Sparse cell storage matrix and columnar memory layout (`SparseCellMatrix`, `ColumnVector`).
//! - Rich Markdown and LaTeX syntax detection (`ContentDetector`).
//! - Formula Lexer, Pratt Parser, AST, and reference rewriter (`FormulaLexer`, `FormulaParser`, `SheetAST`).
//! - Linear stack-based bytecode compiler and virtual machine (`FormulaCompiler`, `BytecodeVM`).
//! - Extensible standard function library (Math, Logic, Text, Financial, Date, Lookup).
//! - Reactive dependency DAG, Tarjan cycle detection, and topological recalculator (`SheetDAG`, `CycleDetector`, `SheetRecalculator`).
//! - High-level computation engine coordinating cell edits and cascading recalculation (`SheetEngine`).

pub mod cell;
pub mod column_vector;
pub mod content_detector;
pub mod coordinate;
pub mod engine;
pub mod error;
pub mod filter_criterion;
pub mod formatting;
pub mod formula;
pub mod functions;
pub mod graph;
pub mod range;
pub mod sort_filter;
pub mod sparse_matrix;
pub mod value;

pub use cell::SheetCell;
pub use column_vector::ColumnVector;
pub use content_detector::ContentDetector;
pub use coordinate::SheetCoordinate;
pub use engine::SheetEngine;
pub use error::SheetError;
pub use filter_criterion::{FilterCriterion, FilterOperator};
pub use formatting::{CellFormat, FormatterEngine, NumberFormat};
pub use formula::{
    ASTReferences, BinaryOp, BytecodeProgram, BytecodeVM, EvaluationContext, FormulaCompiler, FormulaLexer,
    FormulaParser, FormulaRewriter, MapEvaluationContext, MatrixEvaluationContext, Opcode, SheetAST, Token, UnaryOp,
};
pub use functions::FunctionRegistry;
pub use graph::{CycleDetector, SheetDAG, SheetRecalculator};
pub use range::{SheetRange, SheetRangeIterator};
pub use sort_filter::{SortDirection, SortFilterEngine};
pub use sparse_matrix::SparseCellMatrix;
pub use value::SheetValue;
