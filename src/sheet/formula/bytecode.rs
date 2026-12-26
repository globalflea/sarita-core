// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Linear bytecode instructions and compiled programs for fast formula evaluation.

use super::ast::{BinaryOp, UnaryOp};
use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::range::SheetRange;
use crate::sheet::value::SheetValue;
use serde::{Deserialize, Serialize};

/// Bytecode instruction executed by the linear stack-based VM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Opcode {
    /// Pushes a literal value onto the evaluation stack.
    PushLiteral(SheetValue),
    /// Pushes a cell's evaluated value by absolute coordinate.
    PushCell(SheetCoordinate),
    /// Pushes a cell's evaluated value relative to the evaluating cell.
    PushRelativeCell {
        /// Row delta from current cell.
        row_delta: isize,
        /// Column delta from current cell.
        col_delta: isize,
    },
    /// Pushes a multi-cell range value by absolute range bounds.
    PushRange(SheetRange),
    /// Pushes a relative range shifted from evaluating cell.
    PushRelativeRange {
        /// Start row delta from current cell.
        start_row_delta: isize,
        /// Start column delta from current cell.
        start_col_delta: isize,
        /// End row delta from current cell.
        end_row_delta: isize,
        /// End column delta from current cell.
        end_col_delta: isize,
    },
    /// Evaluates a unary operator against top-of-stack.
    Unary(UnaryOp),
    /// Evaluates a binary operator against two top stack elements.
    Binary(BinaryOp),
    /// Invokes a named function popping `arg_count` arguments from the stack.
    Call {
        /// Target function name.
        name: String,
        /// Number of arguments to pop from the stack.
        arg_count: usize,
    },
}

/// Compiled linear bytecode program representing an executable formula expression.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BytecodeProgram {
    /// Ordered sequence of bytecode opcodes executed sequentially.
    pub instructions: Vec<Opcode>,
}

impl BytecodeProgram {
    /// Initializes a program with instruction opcodes.
    #[must_use]
    pub fn new(instructions: Vec<Opcode>) -> Self {
        Self { instructions }
    }

    /// Number of opcodes in the compiled program.
    #[must_use]
    pub fn len(&self) -> usize {
        self.instructions.len()
    }

    /// True if the program has zero instructions.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.instructions.is_empty()
    }
}
