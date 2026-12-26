// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Mathematical, trigonometric, and statistical spreadsheet functions.

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

/// Extracts the numeric values from a slice of arguments, flattening nested ranges and vectors.
///
/// Only `Number` and
/// `Numbers` contribute; text (even numeric text), booleans, empty cells, dates and errors are
/// ignored, both inside ranges and as direct arguments. Used by SUM, AVERAGE, COUNT, MIN, MAX,
/// PRODUCT, MEDIAN, STDEV and VAR.
pub(crate) fn extract_numbers(args: &[SheetValue]) -> Vec<f64> {
    let mut nums = Vec::new();
    for arg in args {
        match arg {
            SheetValue::Number(n) => nums.push(*n),
            SheetValue::Numbers(ns) => nums.extend_from_slice(ns),
            SheetValue::Range(items) => nums.extend(extract_numbers(items)),
            _ => {}
        }
    }
    nums
}

pub(crate) fn fn_sum(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    Ok(SheetValue::Number(nums.iter().sum()))
}

pub(crate) fn fn_average(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    if nums.is_empty() {
        return Err(SheetError::Div0);
    }
    let sum: f64 = nums.iter().sum();
    Ok(SheetValue::Number(sum / nums.len() as f64))
}

pub(crate) fn fn_count(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    Ok(SheetValue::Number(nums.len() as f64))
}

pub(crate) fn fn_counta(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let mut count = 0;
    for arg in args {
        for val in arg.flattened_values() {
            if !val.is_empty() {
                count += 1;
            }
        }
    }
    Ok(SheetValue::Number(count as f64))
}

pub(crate) fn fn_min(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    if nums.is_empty() {
        return Ok(SheetValue::Number(0.0));
    }
    let min = nums.into_iter().fold(f64::INFINITY, f64::min);
    Ok(SheetValue::Number(min))
}

pub(crate) fn fn_max(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    if nums.is_empty() {
        return Ok(SheetValue::Number(0.0));
    }
    let max = nums.into_iter().fold(f64::NEG_INFINITY, f64::max);
    Ok(SheetValue::Number(max))
}

pub(crate) fn fn_abs(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let val = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    Ok(SheetValue::Number(val.abs()))
}

pub(crate) fn fn_round(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let val = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    let digits = args.get(1).and_then(SheetValue::as_number).unwrap_or(0.0) as i32;
    let factor = 10f64.powi(digits);
    Ok(SheetValue::Number((val * factor).round() / factor))
}

pub(crate) fn fn_floor(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let val = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    let significance = args.get(1).and_then(SheetValue::as_number).unwrap_or(1.0);
    if significance == 0.0 {
        return Err(SheetError::Div0);
    }
    Ok(SheetValue::Number((val / significance).floor() * significance))
}

pub(crate) fn fn_ceiling(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let val = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    let significance = args.get(1).and_then(SheetValue::as_number).unwrap_or(1.0);
    if significance == 0.0 {
        return Err(SheetError::Div0);
    }
    Ok(SheetValue::Number((val / significance).ceil() * significance))
}

pub(crate) fn fn_sqrt(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let val = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    if val < 0.0 {
        return Err(SheetError::Num);
    }
    Ok(SheetValue::Number(val.sqrt()))
}

pub(crate) fn fn_power(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let base = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    let exp = args.get(1).and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    Ok(SheetValue::Number(base.powf(exp)))
}

pub(crate) fn fn_product(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    if nums.is_empty() {
        return Ok(SheetValue::Number(0.0));
    }
    let prod = nums.into_iter().product();
    Ok(SheetValue::Number(prod))
}

pub(crate) fn fn_mod(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let n = args.first().and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    let d = args.get(1).and_then(SheetValue::as_number).ok_or(SheetError::Value)?;
    if d == 0.0 {
        return Err(SheetError::Div0);
    }
    Ok(SheetValue::Number(n - d * (n / d).floor()))
}

pub(crate) fn fn_median(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let mut nums = extract_numbers(args);
    if nums.is_empty() {
        return Err(SheetError::Num);
    }
    nums.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mid = nums.len() / 2;
    if nums.len() % 2 == 0 {
        Ok(SheetValue::Number((nums[mid - 1] + nums[mid]) / 2.0))
    } else {
        Ok(SheetValue::Number(nums[mid]))
    }
}

pub(crate) fn fn_stdev(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    if nums.len() < 2 {
        return Err(SheetError::Div0);
    }
    let mean = nums.iter().sum::<f64>() / nums.len() as f64;
    let variance = nums.iter().map(|n| (n - mean).powi(2)).sum::<f64>() / (nums.len() - 1) as f64;
    Ok(SheetValue::Number(variance.sqrt()))
}

pub(crate) fn fn_var(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let nums = extract_numbers(args);
    if nums.len() < 2 {
        return Err(SheetError::Div0);
    }
    let mean = nums.iter().sum::<f64>() / nums.len() as f64;
    let variance = nums.iter().map(|n| (n - mean).powi(2)).sum::<f64>() / (nums.len() - 1) as f64;
    Ok(SheetValue::Number(variance))
}
