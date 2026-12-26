// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Bounded 2D rectangular spreadsheet cell range with set-theoretic spatial operations.

use super::coordinate::SheetCoordinate;
use serde::{Deserialize, Serialize};
use std::fmt;

/// Bounded 2D rectangular cell range in a spreadsheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SheetRange {
    /// Starting anchor coordinate.
    pub start: SheetCoordinate,
    /// Ending anchor coordinate.
    pub end: SheetCoordinate,
    /// Smallest row index in the normalized bounding box.
    pub min_row: usize,
    /// Largest row index in the normalized bounding box.
    pub max_row: usize,
    /// Smallest column index in the normalized bounding box.
    pub min_column: usize,
    /// Largest column index in the normalized bounding box.
    pub max_column: usize,
}

impl SheetRange {
    /// Creates a range bounded by two anchor coordinates.
    #[must_use]
    pub fn new(start: SheetCoordinate, end: SheetCoordinate) -> Self {
        Self {
            start,
            end,
            min_row: start.row.min(end.row),
            max_row: start.row.max(end.row),
            min_column: start.column.min(end.column),
            max_column: start.column.max(end.column),
        }
    }

    /// Creates a single-cell range.
    #[must_use]
    pub fn single(coord: SheetCoordinate) -> Self {
        Self::new(coord, coord)
    }

    /// Total rows spanned by this range.
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.max_row - self.min_row + 1
    }

    /// Total columns spanned by this range.
    #[must_use]
    pub fn column_count(&self) -> usize {
        self.max_column - self.min_column + 1
    }

    /// Total cell count in this range.
    #[must_use]
    pub fn cell_count(&self) -> usize {
        self.row_count() * self.column_count()
    }

    /// Normalized top-left coordinate.
    #[must_use]
    pub fn top_left(&self) -> SheetCoordinate {
        let is_row_abs = if self.start.row <= self.end.row {
            self.start.is_row_absolute
        } else {
            self.end.is_row_absolute
        };
        let is_col_abs = if self.start.column <= self.end.column {
            self.start.is_column_absolute
        } else {
            self.end.is_column_absolute
        };
        SheetCoordinate::with_anchors(self.min_row, self.min_column, is_row_abs, is_col_abs)
    }

    /// Normalized bottom-right coordinate.
    #[must_use]
    pub fn bottom_right(&self) -> SheetCoordinate {
        let is_row_abs = if self.start.row > self.end.row {
            self.start.is_row_absolute
        } else {
            self.end.is_row_absolute
        };
        let is_col_abs = if self.start.column > self.end.column {
            self.start.is_column_absolute
        } else {
            self.end.is_column_absolute
        };
        SheetCoordinate::with_anchors(self.max_row, self.max_column, is_row_abs, is_col_abs)
    }

    /// Canonical A1 notation string (e.g., "A1:C10" or "A1" for single cell).
    ///
    /// Always outputs in canonical top-left to bottom-right order.
    #[must_use]
    pub fn a1_notation(&self) -> String {
        let tl = self.top_left();
        let br = self.bottom_right();
        if tl.row == br.row && tl.column == br.column {
            tl.a1_notation()
        } else {
            format!("{}:{}", tl.a1_notation(), br.a1_notation())
        }
    }

    /// Determines whether the given coordinate falls within this bounding range.
    #[must_use]
    pub fn contains(&self, coord: SheetCoordinate) -> bool {
        coord.row >= self.min_row
            && coord.row <= self.max_row
            && coord.column >= self.min_column
            && coord.column <= self.max_column
    }

    /// Determines whether another range is completely enclosed.
    #[must_use]
    pub fn contains_range(&self, other: &Self) -> bool {
        other.min_row >= self.min_row
            && other.max_row <= self.max_row
            && other.min_column >= self.min_column
            && other.max_column <= self.max_column
    }

    /// Determines whether this range intersects with another range.
    #[must_use]
    pub fn intersects(&self, other: &Self) -> bool {
        let row_overlap = self.min_row.max(other.min_row) <= self.max_row.min(other.max_row);
        let col_overlap = self.min_column.max(other.min_column) <= self.max_column.min(other.max_column);
        row_overlap && col_overlap
    }

    /// Returns the intersecting range, or `None` if disjoint.
    #[must_use]
    pub fn intersection(&self, other: &Self) -> Option<Self> {
        if !self.intersects(other) {
            return None;
        }
        let inter_min_row = self.min_row.max(other.min_row);
        let inter_max_row = self.max_row.min(other.max_row);
        let inter_min_col = self.min_column.max(other.min_column);
        let inter_max_col = self.max_column.min(other.max_column);
        Some(Self::new(
            SheetCoordinate::new(inter_min_row, inter_min_col),
            SheetCoordinate::new(inter_max_row, inter_max_col),
        ))
    }

    /// Returns the minimal bounding range enclosing both ranges.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        Self::new(
            SheetCoordinate::new(self.min_row.min(other.min_row), self.min_column.min(other.min_column)),
            SheetCoordinate::new(self.max_row.max(other.max_row), self.max_column.max(other.max_column)),
        )
    }

    /// Parses an A1 range string (e.g., "A1" or "A1:C10").
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some((start_str, end_str)) = trimmed.split_once(':') {
            let start = SheetCoordinate::parse(start_str)?;
            let end = SheetCoordinate::parse(end_str)?;
            Some(Self::new(start, end))
        } else {
            let coord = SheetCoordinate::parse(trimmed)?;
            Some(Self::single(coord))
        }
    }
}

impl fmt::Display for SheetRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.a1_notation())
    }
}

impl IntoIterator for SheetRange {
    type Item = SheetCoordinate;
    type IntoIter = SheetRangeIterator;

    fn into_iter(self) -> Self::IntoIter {
        SheetRangeIterator {
            range: self,
            current_row: self.min_row,
            current_col: self.min_column,
        }
    }
}

/// Row-major iterator over a `SheetRange`.
pub struct SheetRangeIterator {
    range: SheetRange,
    current_row: usize,
    current_col: usize,
}

impl Iterator for SheetRangeIterator {
    type Item = SheetCoordinate;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current_row > self.range.max_row {
            return None;
        }
        let coord = SheetCoordinate::new(self.current_row, self.current_col);
        self.current_col += 1;
        if self.current_col > self.range.max_column {
            self.current_col = self.range.min_column;
            self.current_row += 1;
        }
        Some(coord)
    }
}
