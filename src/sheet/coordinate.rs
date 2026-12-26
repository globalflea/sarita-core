// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! 2D cell coordinate in a spreadsheet grid with A1 notation and bijective base-26 column addressing.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Discrete 2D cell coordinate in a spreadsheet grid.
///
/// Coordinates are 1-based (`row >= 1`, `column >= 1`) to conform to standard spreadsheet conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SheetCoordinate {
    /// 1-based row index (1, 2, ...).
    pub row: usize,
    /// 1-based column index (1 for A, 26 for Z, 27 for AA).
    pub column: usize,
    /// Whether the row index is anchored as absolute (e.g., `$1`).
    pub is_row_absolute: bool,
    /// Whether the column index is anchored as absolute (e.g., `$A`).
    pub is_column_absolute: bool,
}

impl SheetCoordinate {
    /// Creates a new coordinate with 1-based row and column indices.
    #[must_use]
    pub fn new(row: usize, column: usize) -> Self {
        assert!(row >= 1, "Row index must be >= 1");
        assert!(column >= 1, "Column index must be >= 1");
        Self {
            row,
            column,
            is_row_absolute: false,
            is_column_absolute: false,
        }
    }

    /// Creates a coordinate with absolute anchoring flags.
    #[must_use]
    pub fn with_anchors(row: usize, column: usize, is_row_absolute: bool, is_column_absolute: bool) -> Self {
        assert!(row >= 1, "Row index must be >= 1");
        assert!(column >= 1, "Column index must be >= 1");
        Self {
            row,
            column,
            is_row_absolute,
            is_column_absolute,
        }
    }

    /// 0-based row offset for slice or array indexing.
    #[must_use]
    pub fn row_index(&self) -> usize {
        self.row.saturating_sub(1)
    }

    /// 0-based column offset for slice or array indexing.
    #[must_use]
    pub fn column_index(&self) -> usize {
        self.column.saturating_sub(1)
    }

    /// Canonical column letters in uppercase (e.g., "A", "Z", "AA").
    #[must_use]
    pub fn column_string(&self) -> String {
        Self::to_column_string(self.column)
    }

    /// Full A1 notation string representing this coordinate (e.g., "A1", "$B$4").
    #[must_use]
    pub fn a1_notation(&self) -> String {
        let col_prefix = if self.is_column_absolute { "$" } else { "" };
        let row_prefix = if self.is_row_absolute { "$" } else { "" };
        format!("{}{}{}{}", col_prefix, self.column_string(), row_prefix, self.row)
    }

    /// Converts a 1-based column index to an uppercase A1 column string.
    #[must_use]
    pub fn to_column_string(mut column: usize) -> String {
        if column == 0 {
            return String::new();
        }
        let mut result = Vec::new();
        while column > 0 {
            let rem = (column - 1) % 26;
            result.push(b'A' + rem as u8);
            column = (column - 1) / 26;
        }
        result.reverse();
        String::from_utf8(result).unwrap_or_default()
    }

    /// Converts an uppercase A1 column string to its 1-based column index.
    #[must_use]
    pub fn from_column_string(s: &str) -> Option<usize> {
        let upper = s.trim().to_ascii_uppercase();
        if upper.is_empty() {
            return None;
        }
        let mut col: usize = 0;
        for byte in upper.bytes() {
            if !byte.is_ascii_uppercase() {
                return None;
            }
            col = col.checked_mul(26)?.checked_add((byte - b'A' + 1) as usize)?;
        }
        if col > 0 { Some(col) } else { None }
    }

    /// Parses an A1-style reference string (e.g., "A1", "$B$4", "C$10", "$D5").
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }

        let mut chars = trimmed.char_indices().peekable();
        let mut is_col_abs = false;
        let mut is_row_abs = false;

        if let Some(&(_, '$')) = chars.peek() {
            is_col_abs = true;
            chars.next();
        }

        let mut col_str = String::new();
        while let Some(&(_, c)) = chars.peek() {
            if c.is_ascii_alphabetic() {
                col_str.push(c);
                chars.next();
            } else {
                break;
            }
        }
        let col = Self::from_column_string(&col_str)?;

        if let Some(&(_, '$')) = chars.peek() {
            is_row_abs = true;
            chars.next();
        }

        let mut row_str = String::new();
        while let Some(&(_, c)) = chars.peek() {
            if c.is_ascii_digit() {
                row_str.push(c);
                chars.next();
            } else {
                break;
            }
        }

        // Must consume the full string
        if chars.peek().is_some() || row_str.is_empty() {
            return None;
        }

        let row: usize = row_str.parse().ok()?;
        if row == 0 {
            return None;
        }

        Some(Self::with_anchors(row, col, is_row_abs, is_col_abs))
    }

    /// Returns a copy shifted by row and column deltas.
    #[must_use]
    pub fn offset(&self, row_delta: isize, col_delta: isize) -> Option<Self> {
        let new_row = (self.row as isize).checked_add(row_delta)?;
        let new_col = (self.column as isize).checked_add(col_delta)?;
        if new_row >= 1 && new_col >= 1 {
            Some(Self::with_anchors(
                new_row as usize,
                new_col as usize,
                self.is_row_absolute,
                self.is_column_absolute,
            ))
        } else {
            None
        }
    }
}

impl fmt::Display for SheetCoordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.a1_notation())
    }
}
