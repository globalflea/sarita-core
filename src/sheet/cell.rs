// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Value-type spreadsheet cell encapsulating raw user input, evaluated result, and styling metadata.

use super::value::SheetValue;
use serde::{Deserialize, Serialize};

/// Spreadsheet cell holding raw user input, computed result, and style metadata.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SheetCell {
    /// Raw textual input typed by the user (e.g., `"=SUM(A1:B2)"`, `"123.45"`).
    pub raw_input: String,
    /// Latest evaluated or coerced value of this cell.
    pub evaluated_value: SheetValue,
    /// Optional interned style identifier referencing a palette.
    pub style_id: Option<u16>,
    /// CSS class identifiers applied to this cell.
    pub classes: Vec<String>,
}

impl Default for SheetCell {
    fn default() -> Self {
        Self::new("")
    }
}

impl SheetCell {
    /// Creates a new cell with raw input and empty evaluated value.
    #[must_use]
    pub fn new(raw_input: impl Into<String>) -> Self {
        let input = raw_input.into();
        let eval = if input.starts_with('=') {
            SheetValue::Empty
        } else {
            SheetValue::coerce(&input)
        };
        Self {
            raw_input: input,
            evaluated_value: eval,
            style_id: None,
            classes: Vec::new(),
        }
    }

    /// Creates a cell holding a static numeric literal.
    #[must_use]
    pub fn number(num: f64) -> Self {
        Self {
            raw_input: num.to_string(),
            evaluated_value: SheetValue::Number(num),
            style_id: None,
            classes: Vec::new(),
        }
    }

    /// Creates a cell holding static text.
    #[must_use]
    pub fn text(txt: impl Into<String>) -> Self {
        let s = txt.into();
        Self {
            raw_input: s.clone(),
            evaluated_value: SheetValue::Text(s),
            style_id: None,
            classes: Vec::new(),
        }
    }

    /// Creates a cell holding a boolean flag.
    #[must_use]
    pub fn boolean(val: bool) -> Self {
        Self {
            raw_input: if val { "TRUE".into() } else { "FALSE".into() },
            evaluated_value: SheetValue::Bool(val),
            style_id: None,
            classes: Vec::new(),
        }
    }

    /// Creates a cell initialized with a formula string.
    #[must_use]
    pub fn formula(expr: impl Into<String>) -> Self {
        let mut s = expr.into();
        if !s.starts_with('=') {
            s.insert(0, '=');
        }
        Self {
            raw_input: s,
            evaluated_value: SheetValue::Empty,
            style_id: None,
            classes: Vec::new(),
        }
    }

    /// Indicates whether the raw input represents a formula starting with `=`.
    #[must_use]
    pub fn is_formula(&self) -> bool {
        self.raw_input.starts_with('=')
    }

    /// Returns the formatted presentation text for display.
    #[must_use]
    pub fn display_text(&self) -> String {
        self.evaluated_value.as_string()
    }
}
