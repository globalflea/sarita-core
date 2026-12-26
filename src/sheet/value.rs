// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Strongly typed spreadsheet cell value supporting numbers, text, booleans, dates, ranges, and errors.

use super::error::SheetError;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::hash::{Hash, Hasher};

/// Algebraic value held by a spreadsheet cell or returned by formula evaluations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SheetValue {
    /// Blank or unassigned cell.
    Empty,
    /// 64-bit floating point number.
    Number(f64),
    /// Plain UTF-8 text string.
    Text(String),
    /// Boolean flag.
    Bool(bool),
    /// Epoch timestamp in milliseconds.
    Date(i64),
    /// General multi-cell range vector.
    Range(Vec<SheetValue>),
    /// Fast contiguous numeric buffer for SIMD/vectorized evaluations.
    Numbers(Vec<f64>),
    /// Spreadsheet calculation error.
    Error(SheetError),
}

impl PartialEq for SheetValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty) => true,
            (Self::Number(a), Self::Number(b)) => {
                if a.is_nan() && b.is_nan() {
                    true
                } else {
                    a.to_bits() == b.to_bits()
                }
            }
            (Self::Text(a), Self::Text(b)) => a == b,
            (Self::Bool(a), Self::Bool(b)) => a == b,
            (Self::Date(a), Self::Date(b)) => a == b,
            (Self::Range(a), Self::Range(b)) => a == b,
            (Self::Numbers(a), Self::Numbers(b)) => {
                a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
            }
            (Self::Error(a), Self::Error(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for SheetValue {}

impl Hash for SheetValue {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            Self::Empty => 0u8.hash(state),
            Self::Number(n) => {
                1u8.hash(state);
                n.to_bits().hash(state);
            }
            Self::Text(s) => {
                2u8.hash(state);
                s.hash(state);
            }
            Self::Bool(b) => {
                3u8.hash(state);
                b.hash(state);
            }
            Self::Date(d) => {
                4u8.hash(state);
                d.hash(state);
            }
            Self::Range(r) => {
                5u8.hash(state);
                r.hash(state);
            }
            Self::Numbers(nums) => {
                6u8.hash(state);
                nums.len().hash(state);
                for n in nums {
                    n.to_bits().hash(state);
                }
            }
            Self::Error(e) => {
                7u8.hash(state);
                e.hash(state);
            }
        }
    }
}

impl SheetValue {
    /// Returns true if this value is an error.
    #[must_use]
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error(_))
    }

    /// Returns true if this value is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    /// Returns true if this value is numeric.
    #[must_use]
    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_) | Self::Numbers(_))
    }

    /// Returns true if this value is text.
    #[must_use]
    pub fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    /// Returns the underlying error if present.
    #[must_use]
    pub fn error_value(&self) -> Option<&SheetError> {
        if let Self::Error(e) = self { Some(e) } else { None }
    }

    /// Coerces the value to a floating point number if possible.
    #[must_use]
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Empty => Some(0.0),
            Self::Number(n) => Some(*n),
            Self::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Self::Text(s) => s.trim().parse::<f64>().ok(),
            Self::Date(d) => Some(*d as f64 / 86_400_000.0), // serial days
            Self::Range(_) | Self::Numbers(_) | Self::Error(_) => None,
        }
    }

    /// Coerces the value to a boolean flag if possible.
    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Empty => Some(false),
            Self::Bool(b) => Some(*b),
            Self::Number(n) => Some(*n != 0.0),
            Self::Text(s) => {
                let trimmed = s.trim().to_ascii_uppercase();
                if trimmed == "TRUE" {
                    Some(true)
                } else if trimmed == "FALSE" {
                    Some(false)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Tests truthiness according to spreadsheet conventions.
    #[must_use]
    pub fn is_truthy(&self) -> bool {
        self.as_bool().unwrap_or(false)
    }

    /// Coerces the value to a formatted display string.
    #[must_use]
    pub fn as_string(&self) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Number(n) => {
                if n.fract() == 0.0 && !n.is_infinite() && !n.is_nan() && n.abs() < 1e15 {
                    format!("{}", *n as i64)
                } else {
                    format!("{n}")
                }
            }
            Self::Text(s) => s.clone(),
            Self::Bool(b) => {
                if *b {
                    "TRUE".into()
                } else {
                    "FALSE".into()
                }
            }
            Self::Date(ts) => format!("DATE({ts})"),
            Self::Range(items) => {
                let inner = items.iter().map(Self::as_string).collect::<Vec<_>>().join(", ");
                format!("[{inner}]")
            }
            Self::Numbers(nums) => {
                let inner = nums.iter().map(|n| format!("{n}")).collect::<Vec<_>>().join(", ");
                format!("[{inner}]")
            }
            Self::Error(e) => e.display_string().to_string(),
        }
    }

    /// Coerces a raw literal string into a strongly typed `SheetValue`.
    #[must_use]
    pub fn coerce(text: &str) -> Self {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Self::Empty;
        }
        if let Ok(num) = trimmed.parse::<f64>() {
            return Self::Number(num);
        }
        let upper = trimmed.to_ascii_uppercase();
        if upper == "TRUE" {
            return Self::Bool(true);
        }
        if upper == "FALSE" {
            return Self::Bool(false);
        }
        Self::Text(trimmed.to_string())
    }

    /// Flattens range and nested values into a linear slice of leaf values.
    #[must_use]
    pub fn flattened_values(&self) -> Vec<SheetValue> {
        match self {
            Self::Range(items) => items.iter().flat_map(Self::flattened_values).collect(),
            Self::Numbers(nums) => nums.iter().map(|&n| Self::Number(n)).collect(),
            _ => vec![self.clone()],
        }
    }
}

impl fmt::Display for SheetValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_string())
    }
}
