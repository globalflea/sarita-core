// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Strongly typed spreadsheet calculation and syntax errors conforming to Excel / Apple Numbers standards.

use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fmt;

/// Strongly typed spreadsheet calculation and domain errors.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SheetError {
    /// Invalid cell or range reference (`#REF!`).
    Ref,
    /// Division by zero (`#DIV/0!`).
    Div0,
    /// Incompatible operand type or coercion failure (`#VALUE!`).
    Value,
    /// Unrecognized function identifier or named range (`#NAME?`).
    Name,
    /// Invalid numeric value, out-of-range argument, or domain error (`#NUM!`).
    Num,
    /// Value not available in lookup or match operation (`#N/A!`).
    Na,
    /// Circular dependency cycle detected in the formula DAG (`#CIRCULAR!`).
    Circular,
    /// Syntax or grammatical error during formula parsing (`#ERROR!`).
    ParseError(String),
}

impl SheetError {
    /// Canonical spreadsheet display representation.
    #[must_use]
    pub fn display_string(&self) -> &str {
        match self {
            Self::Ref => "#REF!",
            Self::Div0 => "#DIV/0!",
            Self::Value => "#VALUE!",
            Self::Name => "#NAME?",
            Self::Num => "#NUM!",
            Self::Na => "#N/A!",
            Self::Circular => "#CIRCULAR!",
            Self::ParseError(_) => "#ERROR!",
        }
    }
}

impl fmt::Display for SheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display_string())
    }
}

impl Error for SheetError {}
