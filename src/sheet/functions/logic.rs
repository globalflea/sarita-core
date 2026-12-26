// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Logical and conditional spreadsheet functions.

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

pub(crate) fn fn_if(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.is_empty() {
        return Err(SheetError::Value);
    }
    let condition = args[0].is_truthy();
    if condition {
        Ok(args.get(1).cloned().unwrap_or(SheetValue::Bool(true)))
    } else {
        Ok(args.get(2).cloned().unwrap_or(SheetValue::Bool(false)))
    }
}

pub(crate) fn fn_ifs(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 || args.len() % 2 != 0 {
        return Err(SheetError::Value);
    }
    for chunk in args.chunks(2) {
        if chunk[0].is_truthy() {
            return Ok(chunk[1].clone());
        }
    }
    Err(SheetError::Na)
}

pub(crate) fn fn_and(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.is_empty() {
        return Err(SheetError::Value);
    }
    for arg in args {
        for val in arg.flattened_values() {
            if !val.is_truthy() {
                return Ok(SheetValue::Bool(false));
            }
        }
    }
    Ok(SheetValue::Bool(true))
}

pub(crate) fn fn_or(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.is_empty() {
        return Err(SheetError::Value);
    }
    for arg in args {
        for val in arg.flattened_values() {
            if val.is_truthy() {
                return Ok(SheetValue::Bool(true));
            }
        }
    }
    Ok(SheetValue::Bool(false))
}

pub(crate) fn fn_not(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let val = args.first().ok_or(SheetError::Value)?;
    Ok(SheetValue::Bool(!val.is_truthy()))
}

pub(crate) fn fn_xor(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let mut true_count = 0;
    for arg in args {
        for val in arg.flattened_values() {
            if val.is_truthy() {
                true_count += 1;
            }
        }
    }
    Ok(SheetValue::Bool(true_count % 2 == 1))
}

pub(crate) fn fn_switch(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let target = &args[0];
    let mut i = 1;
    while i + 1 < args.len() {
        let case_val = &args[i];
        let result_val = &args[i + 1];
        if target == case_val {
            return Ok(result_val.clone());
        }
        i += 2;
    }
    if i < args.len() {
        Ok(args[i].clone()) // default value
    } else {
        Err(SheetError::Na)
    }
}

pub(crate) fn fn_iferror(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.is_empty() {
        return Err(SheetError::Value);
    }
    let val = &args[0];
    if val.is_error() {
        Ok(args.get(1).cloned().unwrap_or(SheetValue::Empty))
    } else {
        Ok(val.clone())
    }
}

pub(crate) fn fn_ifna(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.is_empty() {
        return Err(SheetError::Value);
    }
    let val = &args[0];
    if matches!(val, SheetValue::Error(SheetError::Na)) {
        Ok(args.get(1).cloned().unwrap_or(SheetValue::Empty))
    } else {
        Ok(val.clone())
    }
}
