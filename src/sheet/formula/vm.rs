// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Linear stack-based Virtual Machine executing compiled formula bytecode without recursion.

use std::sync::Arc;

use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::error::SheetError;
use crate::sheet::functions::FunctionRegistry;
use crate::sheet::range::SheetRange;
use crate::sheet::value::SheetValue;

use super::ast::{BinaryOp, UnaryOp};
use super::bytecode::{BytecodeProgram, Opcode};
use super::context::EvaluationContext;

/// Stack-based virtual machine executing bytecode formulas.
pub struct BytecodeVM {
    registry: Arc<FunctionRegistry>,
}

impl Default for BytecodeVM {
    fn default() -> Self {
        Self::new(FunctionRegistry::standard())
    }
}

impl BytecodeVM {
    /// Creates a VM with the given function registry.
    #[must_use]
    pub fn new(registry: Arc<FunctionRegistry>) -> Self {
        Self { registry }
    }

    /// Executes a compiled bytecode program within an evaluation context.
    pub fn execute(
        &self,
        program: &BytecodeProgram,
        context: &dyn EvaluationContext,
        target: Option<SheetCoordinate>,
    ) -> Result<SheetValue, SheetError> {
        let mut stack = Vec::with_capacity(32);

        for instruction in &program.instructions {
            match instruction {
                Opcode::PushLiteral(val) => {
                    stack.push(val.clone());
                }
                Opcode::PushCell(coord) => {
                    stack.push(context.value(*coord));
                }
                Opcode::PushRelativeCell { row_delta, col_delta } => {
                    let tgt = target.ok_or(SheetError::Ref)?;
                    let r = ((tgt.row as isize) + row_delta).max(1) as usize;
                    let c = ((tgt.column as isize) + col_delta).max(1) as usize;
                    stack.push(context.value(SheetCoordinate::new(r, c)));
                }
                Opcode::PushRange(range) => {
                    let mut rows = Vec::with_capacity(range.row_count());
                    for r in range.min_row..=range.max_row {
                        let mut row_vals = Vec::with_capacity(range.column_count());
                        for c in range.min_column..=range.max_column {
                            row_vals.push(context.value(SheetCoordinate::new(r, c)));
                        }
                        rows.push(SheetValue::Range(row_vals));
                    }
                    stack.push(SheetValue::Range(rows));
                }
                Opcode::PushRelativeRange {
                    start_row_delta,
                    start_col_delta,
                    end_row_delta,
                    end_col_delta,
                } => {
                    let tgt = target.ok_or(SheetError::Ref)?;
                    let sr = ((tgt.row as isize) + start_row_delta).max(1) as usize;
                    let sc = ((tgt.column as isize) + start_col_delta).max(1) as usize;
                    let er = ((tgt.row as isize) + end_row_delta).max(1) as usize;
                    let ec = ((tgt.column as isize) + end_col_delta).max(1) as usize;
                    let range = SheetRange::new(SheetCoordinate::new(sr, sc), SheetCoordinate::new(er, ec));
                    let mut rows = Vec::with_capacity(range.row_count());
                    for r in range.min_row..=range.max_row {
                        let mut row_vals = Vec::with_capacity(range.column_count());
                        for c in range.min_column..=range.max_column {
                            row_vals.push(context.value(SheetCoordinate::new(r, c)));
                        }
                        rows.push(SheetValue::Range(row_vals));
                    }
                    stack.push(SheetValue::Range(rows));
                }
                Opcode::Unary(op) => {
                    let top = stack.pop().ok_or(SheetError::Value)?;
                    stack.push(Self::eval_unary(*op, &top));
                }
                Opcode::Binary(op) => {
                    let right = stack.pop().ok_or(SheetError::Value)?;
                    let left = stack.pop().ok_or(SheetError::Value)?;
                    stack.push(Self::eval_binary(*op, &left, &right));
                }
                Opcode::Call { name, arg_count } => {
                    if stack.len() < *arg_count {
                        return Err(SheetError::Value);
                    }
                    let split_idx = stack.len() - arg_count;
                    let args: Vec<SheetValue> = stack.drain(split_idx..).collect();
                    let res = self.registry.call(name, &args)?;
                    stack.push(res);
                }
            }
        }

        Ok(stack.pop().unwrap_or(SheetValue::Empty))
    }

    fn eval_unary(op: UnaryOp, val: &SheetValue) -> SheetValue {
        if val.is_error() {
            return val.clone();
        }
        let Some(n) = val.as_number() else {
            return SheetValue::Error(SheetError::Value);
        };
        match op {
            UnaryOp::Plus => SheetValue::Number(n),
            UnaryOp::Minus => SheetValue::Number(-n),
            UnaryOp::Percent => SheetValue::Number(n / 100.0),
        }
    }

    fn eval_binary(op: BinaryOp, left: &SheetValue, right: &SheetValue) -> SheetValue {
        if left.is_error() {
            return left.clone();
        }
        if right.is_error() {
            return right.clone();
        }
        match op {
            BinaryOp::Add => {
                let Some(a) = left.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                let Some(b) = right.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                SheetValue::Number(a + b)
            }
            BinaryOp::Subtract => {
                let Some(a) = left.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                let Some(b) = right.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                SheetValue::Number(a - b)
            }
            BinaryOp::Multiply => {
                let Some(a) = left.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                let Some(b) = right.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                SheetValue::Number(a * b)
            }
            BinaryOp::Divide => {
                let Some(a) = left.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                let Some(b) = right.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                if b == 0.0 {
                    return SheetValue::Error(SheetError::Div0);
                }
                SheetValue::Number(a / b)
            }
            BinaryOp::Power => {
                let Some(a) = left.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                let Some(b) = right.as_number() else {
                    return SheetValue::Error(SheetError::Value);
                };
                SheetValue::Number(a.powf(b))
            }
            BinaryOp::Concat => {
                let a = left.as_string();
                let b = right.as_string();
                SheetValue::Text(format!("{a}{b}"))
            }
            BinaryOp::Equal => SheetValue::Bool(Self::compare_equal(left, right)),
            BinaryOp::NotEqual => SheetValue::Bool(!Self::compare_equal(left, right)),
            BinaryOp::LessThan => SheetValue::Bool(Self::compare_order(left, right) < 0),
            BinaryOp::LessThanOrEqual => SheetValue::Bool(Self::compare_order(left, right) <= 0),
            BinaryOp::GreaterThan => SheetValue::Bool(Self::compare_order(left, right) > 0),
            BinaryOp::GreaterThanOrEqual => SheetValue::Bool(Self::compare_order(left, right) >= 0),
        }
    }

    fn compare_equal(a: &SheetValue, b: &SheetValue) -> bool {
        if let (Some(na), Some(nb)) = (a.as_number(), b.as_number()) {
            return na == nb;
        }
        if let (Some(ba), Some(bb)) = (a.as_bool(), b.as_bool()) {
            return ba == bb;
        }
        a.as_string().eq_ignore_ascii_case(&b.as_string())
    }

    fn compare_order(a: &SheetValue, b: &SheetValue) -> i8 {
        if let (Some(na), Some(nb)) = (a.as_number(), b.as_number()) {
            if na < nb {
                return -1;
            }
            if na > nb {
                return 1;
            }
            return 0;
        }
        let sa = a.as_string().to_ascii_uppercase();
        let sb = b.as_string().to_ascii_uppercase();
        match sa.cmp(&sb) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }
}
