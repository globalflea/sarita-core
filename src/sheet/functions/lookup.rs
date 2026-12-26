// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Lookup and reference spreadsheet functions (VLOOKUP, HLOOKUP, INDEX, MATCH, XLOOKUP, CHOOSE).

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

pub(crate) fn fn_choose(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 {
        return Err(SheetError::Value);
    }
    let index = args[0].as_number().ok_or(SheetError::Value)? as usize;
    if index == 0 || index >= args.len() {
        return Err(SheetError::Value);
    }
    Ok(args[index].clone())
}

pub(crate) fn fn_match(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 {
        return Err(SheetError::Value);
    }
    let target = &args[0];
    let items = args[1].flattened_values();
    let exact = args.get(2).and_then(SheetValue::as_number).is_none_or(|n| n == 0.0);

    for (i, val) in items.iter().enumerate() {
        if exact && values_equal(target, val) {
            return Ok(SheetValue::Number((i + 1) as f64));
        } else if !exact {
            if let (Some(t), Some(v)) = (target.as_number(), val.as_number()) {
                if t == v {
                    return Ok(SheetValue::Number((i + 1) as f64));
                }
            }
        }
    }
    Err(SheetError::Na)
}

pub(crate) fn fn_index(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 {
        return Err(SheetError::Value);
    }
    let items = args[0].flattened_values();
    let row = args[1].as_number().ok_or(SheetError::Value)? as usize;
    if row == 0 || row > items.len() {
        return Err(SheetError::Ref);
    }
    Ok(items[row - 1].clone())
}

pub(crate) fn fn_vlookup(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let target = &args[0];
    let col_index = args[2].as_number().ok_or(SheetError::Value)? as usize;
    if col_index == 0 {
        return Err(SheetError::Value);
    }

    match &args[1] {
        SheetValue::Range(rows) => {
            for row_val in rows {
                let cols = row_val.flattened_values();
                if let Some(first) = cols.first() {
                    if values_equal(target, first) {
                        if col_index <= cols.len() {
                            return Ok(cols[col_index - 1].clone());
                        }
                        return Err(SheetError::Ref);
                    }
                }
            }
            Err(SheetError::Na)
        }
        _ => Err(SheetError::Value),
    }
}

pub(crate) fn fn_hlookup(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let target = &args[0];
    let row_index = args[2].as_number().ok_or(SheetError::Value)? as usize;
    if row_index == 0 {
        return Err(SheetError::Value);
    }

    match &args[1] {
        SheetValue::Range(rows) => {
            if rows.is_empty() {
                return Err(SheetError::Na);
            }
            let first_row = rows[0].flattened_values();
            for (col_idx, candidate) in first_row.iter().enumerate() {
                if values_equal(target, candidate) {
                    if row_index <= rows.len() {
                        let target_row = rows[row_index - 1].flattened_values();
                        if col_idx < target_row.len() {
                            return Ok(target_row[col_idx].clone());
                        }
                    }
                    return Err(SheetError::Ref);
                }
            }
            Err(SheetError::Na)
        }
        _ => Err(SheetError::Value),
    }
}

pub(crate) fn fn_xlookup(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let target = &args[0];
    let lookup_vec = args[1].flattened_values();
    let return_vec = args[2].flattened_values();
    let not_found = args.get(3).cloned().unwrap_or(SheetValue::Error(SheetError::Na));

    for (i, val) in lookup_vec.iter().enumerate() {
        if values_equal(target, val) && i < return_vec.len() {
            return Ok(return_vec[i].clone());
        }
    }
    if let SheetValue::Error(e) = not_found {
        Err(e)
    } else {
        Ok(not_found)
    }
}

fn values_equal(a: &SheetValue, b: &SheetValue) -> bool {
    if let (Some(na), Some(nb)) = (a.as_number(), b.as_number()) {
        return na == nb;
    }
    let sa = a.as_string().to_ascii_uppercase();
    let sb = b.as_string().to_ascii_uppercase();
    sa == sb
}
