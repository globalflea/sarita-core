// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Memory-efficient columnar data vector storing homogeneous cell data in contiguous memory.

use super::value::SheetValue;
use serde::{Deserialize, Serialize};

/// Strongly typed columnar data vector storing homogeneous cell data.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub enum ColumnVector {
    /// Zero-length column vector.
    #[default]
    Empty,
    /// Contiguous buffer of 64-bit floating point values.
    Numeric(Vec<f64>),
    /// Contiguous array of UTF-8 string values.
    Text(Vec<String>),
}

impl ColumnVector {
    /// Number of elements stored in this column vector.
    #[must_use]
    pub fn count(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Numeric(v) => v.len(),
            Self::Text(v) => v.len(),
        }
    }

    /// True if the vector contains zero elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Resolves the sheet value at the given 1-based row index.
    #[must_use]
    pub fn value(&self, row: usize) -> SheetValue {
        if row == 0 {
            return SheetValue::Empty;
        }
        let idx = row - 1;
        match self {
            Self::Empty => SheetValue::Empty,
            Self::Numeric(v) => v.get(idx).copied().map_or(SheetValue::Empty, SheetValue::Number),
            Self::Text(v) => v.get(idx).cloned().map_or(SheetValue::Empty, SheetValue::Text),
        }
    }

    /// Resolves a numeric value directly at 1-based row index without enum overhead.
    #[must_use]
    pub fn number(&self, row: usize) -> Option<f64> {
        if row == 0 {
            return None;
        }
        match self {
            Self::Numeric(v) => v.get(row - 1).copied(),
            _ => None,
        }
    }

    /// Resolves a text value at 1-based row index.
    #[must_use]
    pub fn text(&self, row: usize) -> Option<&str> {
        if row == 0 {
            return None;
        }
        match self {
            Self::Text(v) => v.get(row - 1).map(String::as_str),
            _ => None,
        }
    }

    /// Extracts a contiguous slice of numeric values between 1-based row bounds inclusive.
    #[must_use]
    pub fn numeric_slice(&self, min_row: usize, max_row: usize) -> Vec<f64> {
        if min_row == 0 || min_row > max_row {
            return Vec::new();
        }
        match self {
            Self::Numeric(v) => {
                let start = (min_row - 1).min(v.len());
                let end = max_row.min(v.len());
                if start < end {
                    v[start..end].to_vec()
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Sets a numeric value at the 1-based row index, growing with 0.0 if necessary.
    pub fn set_number(&mut self, num: f64, row: usize) {
        if row == 0 {
            return;
        }
        let idx = row - 1;
        match self {
            Self::Numeric(v) => {
                if idx < v.len() {
                    v[idx] = num;
                } else {
                    v.resize(row, 0.0);
                    v[idx] = num;
                }
            }
            Self::Empty | Self::Text(_) => {
                let mut v = vec![0.0; row];
                v[idx] = num;
                *self = Self::Numeric(v);
            }
        }
    }

    /// Sets a text value at the 1-based row index, growing with empty strings if necessary.
    pub fn set_text(&mut self, text: impl Into<String>, row: usize) {
        if row == 0 {
            return;
        }
        let idx = row - 1;
        let s = text.into();
        match self {
            Self::Text(v) => {
                if idx < v.len() {
                    v[idx] = s;
                } else {
                    v.resize(row, String::new());
                    v[idx] = s;
                }
            }
            Self::Empty | Self::Numeric(_) => {
                let mut v = vec![String::new(); row];
                v[idx] = s;
                *self = Self::Text(v);
            }
        }
    }
}
