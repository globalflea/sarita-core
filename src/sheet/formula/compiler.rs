// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Compiles `SheetAST` trees into linear stack-based `BytecodeProgram` bytecode sequences.

use super::ast::SheetAST;
use super::bytecode::{BytecodeProgram, Opcode};
use crate::sheet::coordinate::SheetCoordinate;

/// Compiles an AST into bytecode opcodes.
pub struct FormulaCompiler;

impl FormulaCompiler {
    /// Compiles an AST into an executable bytecode program.
    #[must_use]
    pub fn compile(ast: &SheetAST, target: Option<SheetCoordinate>) -> BytecodeProgram {
        let mut instructions = Vec::new();
        Self::compile_node(ast, target, &mut instructions);
        BytecodeProgram::new(instructions)
    }

    fn compile_node(node: &SheetAST, target: Option<SheetCoordinate>, out: &mut Vec<Opcode>) {
        match node {
            SheetAST::Literal(val) => {
                out.push(Opcode::PushLiteral(val.clone()));
            }
            SheetAST::Reference(coord) => {
                if let Some(tgt) = target {
                    if !coord.is_row_absolute && !coord.is_column_absolute {
                        let r_delta = (coord.row as isize) - (tgt.row as isize);
                        let c_delta = (coord.column as isize) - (tgt.column as isize);
                        out.push(Opcode::PushRelativeCell {
                            row_delta: r_delta,
                            col_delta: c_delta,
                        });
                        return;
                    }
                }
                out.push(Opcode::PushCell(*coord));
            }
            SheetAST::RangeReference(range) => {
                if let Some(tgt) = target {
                    if !range.start.is_row_absolute
                        && !range.start.is_column_absolute
                        && !range.end.is_row_absolute
                        && !range.end.is_column_absolute
                    {
                        let sr_delta = (range.start.row as isize) - (tgt.row as isize);
                        let sc_delta = (range.start.column as isize) - (tgt.column as isize);
                        let er_delta = (range.end.row as isize) - (tgt.row as isize);
                        let ec_delta = (range.end.column as isize) - (tgt.column as isize);
                        out.push(Opcode::PushRelativeRange {
                            start_row_delta: sr_delta,
                            start_col_delta: sc_delta,
                            end_row_delta: er_delta,
                            end_col_delta: ec_delta,
                        });
                        return;
                    }
                }
                out.push(Opcode::PushRange(*range));
            }
            SheetAST::Unary { op, child } => {
                Self::compile_node(child, target, out);
                out.push(Opcode::Unary(*op));
            }
            SheetAST::Binary { op, left, right } => {
                Self::compile_node(left, target, out);
                Self::compile_node(right, target, out);
                out.push(Opcode::Binary(*op));
            }
            SheetAST::FunctionCall { name, arguments } => {
                for arg in arguments {
                    Self::compile_node(arg, target, out);
                }
                out.push(Opcode::Call {
                    name: name.clone(),
                    arg_count: arguments.len(),
                });
            }
        }
    }
}
