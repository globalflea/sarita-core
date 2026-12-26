// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Cell formatting engine providing numeric, financial, currency, date, and accounting presentations.

use super::functions::date::days_to_ymd;
use super::value::SheetValue;
use serde::{Deserialize, Serialize};

/// Number formatting categories for spreadsheet cells.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub enum NumberFormat {
    /// General unformatted display.
    #[default]
    General,
    /// Standard decimal with optional thousands separators.
    Number {
        /// Number of fractional decimal places.
        decimals: usize,
        /// True if grouping commas should be used.
        use_thousands: bool,
    },
    /// Currency presentation with symbol.
    Currency {
        /// Currency symbol (e.g. "$", "€", "¥").
        symbol: String,
        /// Number of decimal places.
        decimals: usize,
    },
    /// Percentage display ($0.05 \to 5.00\%$).
    Percentage {
        /// Number of decimal places.
        decimals: usize,
    },
    /// Financial accounting format: `(1,234.56)` for negative values.
    Accounting {
        /// Currency symbol.
        symbol: String,
        /// Number of decimal places.
        decimals: usize,
    },
    /// Date and time in UTC, always written as `YYYY-MM-DD HH:MM:SS`.
    Date {
        /// Pattern string (e.g. "YYYY-MM-DD"). It is kept with the format but not applied yet.
        pattern: String,
    },
    /// Scientific notation (e.g. `1.23E+04`).
    Scientific {
        /// Number of decimal places.
        decimals: usize,
    },
}

/// Rich cell styling presentation format.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CellFormat {
    /// Number formatting style.
    pub number_format: NumberFormat,
    /// Bold text weight.
    pub bold: bool,
    /// Italic text slant.
    pub italic: bool,
    /// Text underline.
    pub underline: bool,
    /// Custom text color hex code (e.g. "#FF0000").
    pub text_color: Option<String>,
    /// Custom cell background color hex code.
    pub bg_color: Option<String>,
}

/// Formatting engine converting values to localized formatted representations.
pub struct FormatterEngine;

impl FormatterEngine {
    /// Formats a `SheetValue` according to the specified `NumberFormat`.
    #[must_use]
    pub fn format_value(value: &SheetValue, format: &NumberFormat) -> String {
        match value {
            SheetValue::Empty => String::new(),
            SheetValue::Text(s) => s.clone(),
            SheetValue::Bool(b) => {
                if *b {
                    "TRUE".into()
                } else {
                    "FALSE".into()
                }
            }
            SheetValue::Error(e) => e.display_string().to_string(),
            SheetValue::Date(ts) => match format {
                NumberFormat::Date { pattern } => Self::format_date(*ts, pattern),
                _ => format!("DATE({ts})"),
            },
            SheetValue::Number(n) => Self::format_number(*n, format),
            SheetValue::Numbers(nums) => {
                let inner = nums
                    .iter()
                    .map(|n| Self::format_number(*n, format))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{inner}]")
            }
            SheetValue::Range(items) => {
                let inner = items
                    .iter()
                    .map(|v| Self::format_value(v, format))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("[{inner}]")
            }
        }
    }

    /// Formats an `f64` value with the given `NumberFormat`.
    #[must_use]
    pub fn format_number(val: f64, format: &NumberFormat) -> String {
        if val.is_nan() {
            return "#NUM!".into();
        }
        if val.is_infinite() {
            return if val > 0.0 {
                "Infinity".into()
            } else {
                "-Infinity".into()
            };
        }

        match format {
            NumberFormat::General => {
                if val.fract() == 0.0 && val.abs() < 1e15 {
                    format!("{}", val as i64)
                } else {
                    format!("{val}")
                }
            }
            NumberFormat::Number {
                decimals,
                use_thousands,
            } => Self::format_decimal(val, *decimals, *use_thousands),
            NumberFormat::Currency { symbol, decimals } => {
                let formatted = Self::format_decimal(val.abs(), *decimals, true);
                if val < 0.0 {
                    format!("-{symbol}{formatted}")
                } else {
                    format!("{symbol}{formatted}")
                }
            }
            NumberFormat::Percentage { decimals } => {
                let pct = val * 100.0;
                let formatted = Self::format_decimal(pct, *decimals, false);
                format!("{formatted}%")
            }
            NumberFormat::Accounting { symbol, decimals } => {
                let formatted = Self::format_decimal(val.abs(), *decimals, true);
                if val < 0.0 {
                    format!("({symbol}{formatted})")
                } else {
                    format!("{symbol}{formatted}")
                }
            }
            NumberFormat::Scientific { decimals } => {
                format!("{val:.decimals$e}")
            }
            NumberFormat::Date { pattern } => {
                let epoch_ms = (val * 86_400_000.0) as i64;
                Self::format_date(epoch_ms, pattern)
            }
        }
    }

    fn format_decimal(val: f64, decimals: usize, use_thousands: bool) -> String {
        let is_neg = val < 0.0;
        let abs_val = val.abs();
        let formatted = format!("{abs_val:.decimals$}");

        let parts: Vec<&str> = formatted.split('.').collect();
        let int_part = parts[0];
        let frac_part = if parts.len() > 1 { Some(parts[1]) } else { None };

        let int_with_commas = if use_thousands && int_part.len() > 3 {
            let mut res = String::new();
            let chars: Vec<char> = int_part.chars().collect();
            let len = chars.len();
            for (i, &c) in chars.iter().enumerate() {
                if i > 0 && (len - i) % 3 == 0 {
                    res.push(',');
                }
                res.push(c);
            }
            res
        } else {
            int_part.to_string()
        };

        let result = if let Some(frac) = frac_part {
            if decimals > 0 {
                format!("{int_with_commas}.{frac}")
            } else {
                int_with_commas
            }
        } else {
            int_with_commas
        };

        if is_neg && val != 0.0 {
            format!("-{result}")
        } else {
            result
        }
    }

    /// `YYYY-MM-DD HH:MM:SS` in UTC, whatever the pattern; milliseconds are cut off towards the past.
    fn format_date(epoch_ms: i64, _pattern: &str) -> String {
        let total_seconds = epoch_ms.div_euclid(1000);
        let (year, month, day) = days_to_ymd(total_seconds.div_euclid(86_400));
        let second_of_day = total_seconds.rem_euclid(86_400);
        let (hours, minutes, seconds) = (second_of_day / 3600, second_of_day % 3600 / 60, second_of_day % 60);
        format!("{year:04}-{month:02}-{day:02} {hours:02}:{minutes:02}:{seconds:02}")
    }
}
