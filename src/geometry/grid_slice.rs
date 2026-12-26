// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Constant-time prefix-sum 2D grid slice geometry engine for viewport virtualization.

use std::ops::Range;

/// Result of a 2D viewport grid slice evaluation.
#[derive(Debug, Clone, PartialEq)]
pub struct GridSliceResult {
    /// Range of visible rows (0-based, half-open).
    pub visible_row_range: Range<usize>,
    /// Height of top spacer conserving offscreen upward rows.
    pub top_spacer_height: f64,
    /// Height of bottom spacer conserving offscreen downward rows.
    pub bottom_spacer_height: f64,
    /// Range of visible unpinned columns (0-based, half-open).
    pub visible_col_range: Range<usize>,
    /// Width of leading spacer conserving scrolled horizontal columns.
    pub leading_spacer_width: f64,
    /// Width of trailing spacer conserving offscreen trailing columns.
    pub trailing_spacer_width: f64,
}

/// Constant-time prefix-sum geometry engine computing visible 2D grid slices.
#[derive(Debug, Clone)]
pub struct GridSliceGeometry {
    /// Fixed uniform height of each row in points/pixels.
    pub row_height: f64,
    /// Array of individual column widths.
    pub column_widths: Vec<f64>,
    /// Total row count in the table/sheet.
    pub row_count: usize,
    /// Number of leading columns pinned horizontally.
    pub pinned_column_count: usize,
    /// Number of vertical buffer rows rendered beyond visible edge.
    pub overscan_rows: usize,
    /// Number of horizontal buffer columns rendered beyond visible edge.
    pub overscan_columns: usize,
    /// Prefix sums of column widths: index 0 is 0.0, index i is sum(widths[0..i]).
    pub column_prefix_sums: Vec<f64>,
}

impl GridSliceGeometry {
    /// Creates a new prefix-sum geometry engine.
    #[must_use]
    pub fn new(
        row_height: f64,
        column_widths: Vec<f64>,
        row_count: usize,
        pinned_column_count: usize,
        overscan_rows: usize,
        overscan_columns: usize,
    ) -> Self {
        let r_height = row_height.max(1.0);
        let pinned = pinned_column_count.min(column_widths.len());
        let mut sums = Vec::with_capacity(column_widths.len() + 1);
        sums.push(0.0);
        let mut running = 0.0;
        for &w in &column_widths {
            running += w;
            sums.push(running);
        }

        Self {
            row_height: r_height,
            column_widths,
            row_count,
            pinned_column_count: pinned,
            overscan_rows,
            overscan_columns,
            column_prefix_sums: sums,
        }
    }

    /// Total width of all pinned leading columns.
    #[must_use]
    pub fn pinned_width(&self) -> f64 {
        if self.pinned_column_count == 0 {
            0.0
        } else {
            self.column_prefix_sums[self.pinned_column_count]
        }
    }

    /// Total width of all columns (pinned + unpinned).
    #[must_use]
    pub fn total_width(&self) -> f64 {
        self.column_prefix_sums.last().copied().unwrap_or(0.0)
    }

    /// Total width of scrollable unpinned columns.
    #[must_use]
    pub fn scrollable_width(&self) -> f64 {
        (self.total_width() - self.pinned_width()).max(0.0)
    }

    /// Total height of all rows.
    #[must_use]
    pub fn total_height(&self) -> f64 {
        self.row_count as f64 * self.row_height
    }

    /// Resolves the X offset of a column index relative to start of table.
    #[must_use]
    pub fn x_offset(&self, col_index: usize) -> f64 {
        if self.column_prefix_sums.is_empty() {
            0.0
        } else {
            let clamped = col_index.min(self.column_prefix_sums.len() - 1);
            self.column_prefix_sums[clamped]
        }
    }

    /// Evaluates the visible 2D grid slice for a given viewport rectangle.
    ///
    /// Always returns valid half-open ranges.
    #[must_use]
    pub fn slice(&self, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> GridSliceResult {
        if self.row_count == 0 || self.column_widths.is_empty() {
            return GridSliceResult {
                visible_row_range: 0..0,
                top_spacer_height: 0.0,
                bottom_spacer_height: 0.0,
                visible_col_range: 0..0,
                leading_spacer_width: 0.0,
                trailing_spacer_width: 0.0,
            };
        }

        // 1. Row Slicing (uniform rowHeight)
        let y0 = min_y.max(0.0);
        let y1 = max_y.max(y0);

        let scrolled_rows = (y0 / self.row_height).floor() as usize;
        let visible_rows_count = ((y1 - y0) / self.row_height).ceil().max(1.0) as usize;
        let first_row = scrolled_rows.saturating_sub(self.overscan_rows);
        let last_row = (scrolled_rows + visible_rows_count + self.overscan_rows).min(self.row_count);
        let last_row = last_row.max(first_row);

        let top_spacer = first_row as f64 * self.row_height;
        let bottom_spacer = (self.row_count.saturating_sub(last_row) as f64) * self.row_height;

        // 2. Column Slicing (unpinned scrollable columns)
        let unpinned_count = self.column_widths.len() - self.pinned_column_count;
        if unpinned_count == 0 {
            return GridSliceResult {
                visible_row_range: first_row..last_row,
                top_spacer_height: top_spacer,
                bottom_spacer_height: bottom_spacer,
                visible_col_range: 0..0,
                leading_spacer_width: 0.0,
                trailing_spacer_width: 0.0,
            };
        }

        let p_width = self.pinned_width();
        let x0 = min_x.max(0.0);
        let x1 = max_x.max(x0);

        let target_start = x0 + p_width;
        let target_end = x1 + p_width;

        let bs_start = self.binary_search_column(target_start);
        let bs_end = self.binary_search_column(target_end);

        let first_col = self
            .pinned_column_count
            .max(bs_start.saturating_sub(self.overscan_columns));
        let last_col = (bs_end + 1 + self.overscan_columns).min(self.column_widths.len());
        // Guarantee last_col >= first_col
        let last_col = last_col.max(first_col);

        let start_offset = self.x_offset(first_col);
        let end_offset = self.x_offset(last_col);

        let leading_spacer = (start_offset - p_width).max(0.0);
        let trailing_spacer = (self.total_width() - end_offset).max(0.0);

        GridSliceResult {
            visible_row_range: first_row..last_row,
            top_spacer_height: top_spacer,
            bottom_spacer_height: bottom_spacer,
            visible_col_range: first_col..last_col,
            leading_spacer_width: leading_spacer,
            trailing_spacer_width: trailing_spacer,
        }
    }

    /// Binary search finding the column index whose range encloses target X.
    fn binary_search_column(&self, target_x: f64) -> usize {
        if target_x <= 0.0 {
            return 0;
        }
        let mut low = 0;
        let mut high = self.column_widths.len().saturating_sub(1);

        while low <= high {
            let mid = (low + high) / 2;
            let start_x = self.column_prefix_sums[mid];
            let end_x = self.column_prefix_sums[mid + 1];

            if target_x < start_x {
                if mid == 0 {
                    break;
                }
                high = mid - 1;
            } else if target_x >= end_x {
                low = mid + 1;
            } else {
                return mid;
            }
        }
        low.min(self.column_widths.len().saturating_sub(1))
    }
}
