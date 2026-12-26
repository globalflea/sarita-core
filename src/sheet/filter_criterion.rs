// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Filter operators and criteria predicates for spreadsheet rows.

use super::value::SheetValue;
use serde::{Deserialize, Serialize};

/// Comparison operators for spreadsheet row filtering.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterOperator {
    /// Exact text or numeric equality.
    Equals,
    /// Inverted equality.
    NotEquals,
    /// Substring inclusion (case-insensitive).
    Contains,
    /// Prefix match (case-insensitive).
    StartsWith,
    /// Suffix match (case-insensitive).
    EndsWith,
    /// Numeric greater than.
    GreaterThan,
    /// Numeric less than.
    LessThan,
    /// Matches empty or blank cells.
    IsEmpty,
    /// Matches non-empty cells.
    IsNotEmpty,
}

/// Criterion predicate applied to a specific column.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterCriterion {
    /// 1-based column index.
    pub column: usize,
    /// Filter operator.
    pub operator: FilterOperator,
    /// Optional operand string.
    pub operand: String,
}

impl FilterCriterion {
    /// Evaluates whether a sheet value satisfies this criterion.
    #[must_use]
    pub fn matches(&self, val: &SheetValue) -> bool {
        match self.operator {
            FilterOperator::IsEmpty => val.is_empty(),
            FilterOperator::IsNotEmpty => !val.is_empty(),
            FilterOperator::Equals => {
                if let Ok(target_num) = self.operand.trim().parse::<f64>() {
                    val.as_number().is_some_and(|n| (n - target_num).abs() < f64::EPSILON)
                } else {
                    val.as_string().eq_ignore_ascii_case(self.operand.trim())
                }
            }
            FilterOperator::NotEquals => !self.matches_equals(val),
            FilterOperator::Contains => {
                let s = val.as_string().to_lowercase();
                s.contains(&self.operand.trim().to_lowercase())
            }
            FilterOperator::StartsWith => {
                let s = val.as_string().to_lowercase();
                s.starts_with(&self.operand.trim().to_lowercase())
            }
            FilterOperator::EndsWith => {
                let s = val.as_string().to_lowercase();
                s.ends_with(&self.operand.trim().to_lowercase())
            }
            FilterOperator::GreaterThan => {
                if let (Some(n), Ok(target)) = (val.as_number(), self.operand.trim().parse::<f64>()) {
                    n > target
                } else {
                    false
                }
            }
            FilterOperator::LessThan => {
                if let (Some(n), Ok(target)) = (val.as_number(), self.operand.trim().parse::<f64>()) {
                    n < target
                } else {
                    false
                }
            }
        }
    }

    fn matches_equals(&self, val: &SheetValue) -> bool {
        if let Ok(target_num) = self.operand.trim().parse::<f64>() {
            val.as_number().is_some_and(|n| (n - target_num).abs() < f64::EPSILON)
        } else {
            val.as_string().eq_ignore_ascii_case(self.operand.trim())
        }
    }
}
