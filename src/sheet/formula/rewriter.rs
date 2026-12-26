// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! AST transformation and reference rewriter for copy-paste and fill-handle operations.

use super::ast::SheetAST;
use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::range::SheetRange;

/// Helper for transforming AST reference nodes.
pub struct FormulaRewriter;

impl FormulaRewriter {
    /// Recursively transforms coordinates and ranges within an AST.
    pub fn rewrite<FC, FR>(ast: &SheetAST, coord_tf: &FC, range_tf: &FR) -> Option<SheetAST>
    where
        FC: Fn(SheetCoordinate) -> Option<SheetCoordinate>,
        FR: Fn(SheetRange) -> Option<SheetRange>,
    {
        match ast {
            SheetAST::Literal(_) => Some(ast.clone()),
            SheetAST::Reference(coord) => coord_tf(*coord).map(SheetAST::Reference),
            SheetAST::RangeReference(range) => range_tf(*range).map(SheetAST::RangeReference),
            SheetAST::Unary { op, child } => {
                let rewritten_child = Self::rewrite(child, coord_tf, range_tf)?;
                Some(SheetAST::Unary {
                    op: *op,
                    child: Box::new(rewritten_child),
                })
            }
            SheetAST::Binary { op, left, right } => {
                let rewritten_left = Self::rewrite(left, coord_tf, range_tf)?;
                let rewritten_right = Self::rewrite(right, coord_tf, range_tf)?;
                Some(SheetAST::Binary {
                    op: *op,
                    left: Box::new(rewritten_left),
                    right: Box::new(rewritten_right),
                })
            }
            SheetAST::FunctionCall { name, arguments } => {
                let mut new_args = Vec::with_capacity(arguments.len());
                for arg in arguments {
                    new_args.push(Self::rewrite(arg, coord_tf, range_tf)?);
                }
                Some(SheetAST::FunctionCall {
                    name: name.clone(),
                    arguments: new_args,
                })
            }
        }
    }

    /// Shifts relative cell coordinates within this AST by row and column deltas, respecting anchors.
    #[must_use]
    pub fn shifted_for_relative_offset(ast: &SheetAST, row_delta: isize, col_delta: isize) -> SheetAST {
        let coord_tf = |coord: SheetCoordinate| {
            let r = if coord.is_row_absolute {
                coord.row
            } else {
                ((coord.row as isize) + row_delta).max(1) as usize
            };
            let c = if coord.is_column_absolute {
                coord.column
            } else {
                ((coord.column as isize) + col_delta).max(1) as usize
            };
            Some(SheetCoordinate::with_anchors(
                r,
                c,
                coord.is_row_absolute,
                coord.is_column_absolute,
            ))
        };

        let range_tf = |range: SheetRange| {
            let start = coord_tf(range.start)?;
            let end = coord_tf(range.end)?;
            Some(SheetRange::new(start, end))
        };

        Self::rewrite(ast, &coord_tf, &range_tf).unwrap_or_else(|| ast.clone())
    }

    /// Rewrites cell and range references after a column is moved from `source` to `destination`.
    #[must_use]
    pub fn rewritten_for_moved_column(ast: &SheetAST, source: usize, destination: usize) -> SheetAST {
        if source == destination || source == 0 || destination == 0 {
            return ast.clone();
        }

        let coord_tf = |coord: SheetCoordinate| {
            let new_col = reordered_index(coord.column, source, destination);
            Some(SheetCoordinate::with_anchors(
                coord.row,
                new_col,
                coord.is_row_absolute,
                coord.is_column_absolute,
            ))
        };

        let range_tf = |range: SheetRange| {
            let c1 = reordered_index(range.start.column, source, destination);
            let c2 = reordered_index(range.end.column, source, destination);
            let min_c = c1.min(c2);
            let max_c = c1.max(c2);
            let start = SheetCoordinate::with_anchors(
                range.start.row,
                min_c,
                range.start.is_row_absolute,
                range.start.is_column_absolute,
            );
            let end = SheetCoordinate::with_anchors(
                range.end.row,
                max_c,
                range.end.is_row_absolute,
                range.end.is_column_absolute,
            );
            Some(SheetRange::new(start, end))
        };

        Self::rewrite(ast, &coord_tf, &range_tf).unwrap_or_else(|| ast.clone())
    }

    /// Rewrites cell and range references after a row is moved from `source` to `destination`.
    #[must_use]
    pub fn rewritten_for_moved_row(ast: &SheetAST, source: usize, destination: usize) -> SheetAST {
        if source == destination || source == 0 || destination == 0 {
            return ast.clone();
        }

        let coord_tf = |coord: SheetCoordinate| {
            let new_row = reordered_index(coord.row, source, destination);
            Some(SheetCoordinate::with_anchors(
                new_row,
                coord.column,
                coord.is_row_absolute,
                coord.is_column_absolute,
            ))
        };

        let range_tf = |range: SheetRange| {
            let r1 = reordered_index(range.start.row, source, destination);
            let r2 = reordered_index(range.end.row, source, destination);
            let min_r = r1.min(r2);
            let max_r = r1.max(r2);
            let start = SheetCoordinate::with_anchors(
                min_r,
                range.start.column,
                range.start.is_row_absolute,
                range.start.is_column_absolute,
            );
            let end = SheetCoordinate::with_anchors(
                max_r,
                range.end.column,
                range.end.is_row_absolute,
                range.end.is_column_absolute,
            );
            Some(SheetRange::new(start, end))
        };

        Self::rewrite(ast, &coord_tf, &range_tf).unwrap_or_else(|| ast.clone())
    }
}

fn reordered_index(index: usize, source: usize, destination: usize) -> usize {
    if index == source {
        destination
    } else if source < destination {
        if index > source && index <= destination {
            index - 1
        } else {
            index
        }
    } else if index >= destination && index < source {
        index + 1
    } else {
        index
    }
}
