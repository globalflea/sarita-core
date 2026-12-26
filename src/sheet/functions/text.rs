// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Text manipulation and string spreadsheet functions.

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

pub(crate) fn fn_concatenate(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let mut result = String::new();
    for arg in args {
        for val in arg.flattened_values() {
            result.push_str(&val.as_string());
        }
    }
    Ok(SheetValue::Text(result))
}

pub(crate) fn fn_left(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let count = args.get(1).and_then(SheetValue::as_number).unwrap_or(1.0) as usize;
    let s: String = text.chars().take(count).collect();
    Ok(SheetValue::Text(s))
}

pub(crate) fn fn_right(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let count = args.get(1).and_then(SheetValue::as_number).unwrap_or(1.0) as usize;
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(count);
    let s: String = chars[start..].iter().collect();
    Ok(SheetValue::Text(s))
}

pub(crate) fn fn_mid(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let start = args.get(1).and_then(SheetValue::as_number).ok_or(SheetError::Value)? as usize;
    let count = args.get(2).and_then(SheetValue::as_number).ok_or(SheetError::Value)? as usize;
    if start == 0 {
        return Err(SheetError::Value);
    }
    let chars: Vec<char> = text.chars().collect();
    let idx = start - 1;
    let s: String = chars.into_iter().skip(idx).take(count).collect();
    Ok(SheetValue::Text(s))
}

pub(crate) fn fn_len(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    Ok(SheetValue::Number(text.chars().count() as f64))
}

pub(crate) fn fn_lower(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    Ok(SheetValue::Text(text.to_lowercase()))
}

pub(crate) fn fn_upper(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    Ok(SheetValue::Text(text.to_uppercase()))
}

pub(crate) fn fn_proper(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let mut result = String::with_capacity(text.len());
    let mut capitalize_next = true;
    for c in text.chars() {
        if c.is_alphabetic() {
            if capitalize_next {
                result.extend(c.to_uppercase());
                capitalize_next = false;
            } else {
                result.extend(c.to_lowercase());
            }
        } else {
            result.push(c);
            capitalize_next = true;
        }
    }
    Ok(SheetValue::Text(result))
}

pub(crate) fn fn_trim(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let words: Vec<&str> = text.split_whitespace().collect();
    Ok(SheetValue::Text(words.join(" ")))
}

pub(crate) fn fn_replace(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let start = args.get(1).and_then(SheetValue::as_number).ok_or(SheetError::Value)? as usize;
    let count = args.get(2).and_then(SheetValue::as_number).ok_or(SheetError::Value)? as usize;
    let new_text = args.get(3).map(SheetValue::as_string).ok_or(SheetError::Value)?;
    if start == 0 {
        return Err(SheetError::Value);
    }
    let chars: Vec<char> = text.chars().collect();
    let idx = start - 1;
    let mut res = String::new();
    res.extend(chars.iter().take(idx));
    res.push_str(&new_text);
    res.extend(chars.iter().skip(idx + count));
    Ok(SheetValue::Text(res))
}

pub(crate) fn fn_substitute(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let text = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let old_text = args.get(1).map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let new_text = args.get(2).map(SheetValue::as_string).ok_or(SheetError::Value)?;
    if let Some(instance) = args.get(3).and_then(SheetValue::as_number) {
        let inst = instance as usize;
        if inst == 0 {
            return Err(SheetError::Value);
        }
        let mut cur = 0;
        let mut result = String::new();
        let last_end = 0;
        for (i, _) in text.match_indices(&old_text) {
            cur += 1;
            if cur == inst {
                result.push_str(&text[last_end..i]);
                result.push_str(&new_text);
                result.push_str(&text[i + old_text.len()..]);
                return Ok(SheetValue::Text(result));
            }
        }
        Ok(SheetValue::Text(text))
    } else {
        Ok(SheetValue::Text(text.replace(&old_text, &new_text)))
    }
}

pub(crate) fn fn_exact(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let a = args.first().map(SheetValue::as_string).ok_or(SheetError::Value)?;
    let b = args.get(1).map(SheetValue::as_string).ok_or(SheetError::Value)?;
    Ok(SheetValue::Bool(a == b))
}
