// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Abstract Syntax Tree (AST) definitions for spreadsheet formulas.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt;

use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::range::SheetRange;
use crate::sheet::value::SheetValue;

/// Binary operators supported in spreadsheet formulas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BinaryOp {
    /// Addition (`+`).
    Add,
    /// Subtraction (`-`).
    Subtract,
    /// Multiplication (`*`).
    Multiply,
    /// Division (`/`).
    Divide,
    /// Exponentiation (`^`).
    Power,
    /// Concatenation (`&`).
    Concat,
    /// Equality (`=`).
    Equal,
    /// Inequality (`<>`).
    NotEqual,
    /// Less than (`<`).
    LessThan,
    /// Less than or equal (`<=`).
    LessThanOrEqual,
    /// Greater than (`>`).
    GreaterThan,
    /// Greater than or equal (`>=`).
    GreaterThanOrEqual,
}

impl BinaryOp {
    /// String representation of the operator symbol.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Power => "^",
            Self::Concat => "&",
            Self::Equal => "=",
            Self::NotEqual => "<>",
            Self::LessThan => "<",
            Self::LessThanOrEqual => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanOrEqual => ">=",
        }
    }
}

/// Unary operators supported in spreadsheet formulas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UnaryOp {
    /// Unary positive (`+`).
    Plus,
    /// Unary negation (`-`).
    Minus,
    /// Postfix percent (`%`).
    Percent,
}

impl UnaryOp {
    /// String representation of the operator symbol.
    #[must_use]
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Percent => "%",
        }
    }
}

/// References extracted from an AST, distinguishing single coordinates from 2D continuous ranges.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ASTReferences {
    /// Discrete individual cell coordinates.
    pub coordinates: HashSet<SheetCoordinate>,
    /// Continuous 2D ranges.
    pub ranges: Vec<SheetRange>,
}

/// Abstract Syntax Tree node for spreadsheet formula expressions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SheetAST {
    /// Literal constant value.
    Literal(SheetValue),
    /// Single-cell coordinate reference.
    Reference(SheetCoordinate),
    /// 2D cell range reference.
    RangeReference(SheetRange),
    /// Unary operator expression.
    Unary {
        /// The unary operator.
        op: UnaryOp,
        /// The operand sub-expression.
        child: Box<SheetAST>,
    },
    /// Binary operator expression.
    Binary {
        /// The binary operator.
        op: BinaryOp,
        /// Left-hand sub-expression.
        left: Box<SheetAST>,
        /// Right-hand sub-expression.
        right: Box<SheetAST>,
    },
    /// Function invocation.
    FunctionCall {
        /// Function identifier name.
        name: String,
        /// Positional arguments.
        arguments: Vec<SheetAST>,
    },
}

impl SheetAST {
    /// Extracts references preserving 2D ranges without unrolling into cells.
    #[must_use]
    pub fn extract_references(&self) -> ASTReferences {
        let mut refs = ASTReferences::default();
        self.collect_references(&mut refs.coordinates, &mut refs.ranges);
        refs
    }

    fn collect_references(&self, coords: &mut HashSet<SheetCoordinate>, ranges: &mut Vec<SheetRange>) {
        match self {
            Self::Literal(_) => {}
            Self::Reference(c) => {
                coords.insert(*c);
            }
            Self::RangeReference(r) => {
                ranges.push(*r);
            }
            Self::Unary { child, .. } => child.collect_references(coords, ranges),
            Self::Binary { left, right, .. } => {
                left.collect_references(coords, ranges);
                right.collect_references(coords, ranges);
            }
            Self::FunctionCall { arguments, .. } => {
                for arg in arguments {
                    arg.collect_references(coords, ranges);
                }
            }
        }
    }

    /// Recursively extracts all individual cell coordinates referenced by the AST.
    #[must_use]
    pub fn extract_referenced_coordinates(&self) -> HashSet<SheetCoordinate> {
        let mut set = HashSet::new();
        self.collect_all_coordinates(&mut set);
        set
    }

    fn collect_all_coordinates(&self, set: &mut HashSet<SheetCoordinate>) {
        match self {
            Self::Literal(_) => {}
            Self::Reference(c) => {
                set.insert(*c);
            }
            Self::RangeReference(r) => {
                for coord in *r {
                    set.insert(coord);
                }
            }
            Self::Unary { child, .. } => child.collect_all_coordinates(set),
            Self::Binary { left, right, .. } => {
                left.collect_all_coordinates(set);
                right.collect_all_coordinates(set);
            }
            Self::FunctionCall { arguments, .. } => {
                for arg in arguments {
                    arg.collect_all_coordinates(set);
                }
            }
        }
    }

    /// Serializes this AST back into a standard spreadsheet formula string starting with `=`.
    #[must_use]
    pub fn formula_string(&self) -> String {
        format!("={self}")
    }
}

impl fmt::Display for SheetAST {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Literal(val) => write!(f, "{val}"),
            Self::Reference(c) => write!(f, "{}", c.a1_notation()),
            Self::RangeReference(r) => write!(f, "{}", r.a1_notation()),
            Self::Unary { op, child } => {
                if *op == UnaryOp::Percent {
                    write!(f, "({child}%)")
                } else {
                    write!(f, "({}{child})", op.as_str())
                }
            }
            Self::Binary { op, left, right } => {
                write!(f, "({left} {} {right})", op.as_str())
            }
            Self::FunctionCall { name, arguments } => {
                let args = arguments.iter().map(|a| a.to_string()).collect::<Vec<_>>().join(", ");
                write!(f, "{name}({args})")
            }
        }
    }
}
