// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Parity with the Swift implementation's aggregate functions. Expected values were produced by
//! running the Swift implementation's standard registry on 2026-11-07.

use sarita_core::sheet::functions::FunctionRegistry;
use sarita_core::sheet::value::SheetValue;

fn mixed_range() -> SheetValue {
    SheetValue::Range(vec![
        SheetValue::Number(1.0),
        SheetValue::Text("5".to_string()),
        SheetValue::Bool(true),
    ])
}

fn mixed_args() -> Vec<SheetValue> {
    vec![
        SheetValue::Number(1.0),
        SheetValue::Text("5".to_string()),
        SheetValue::Bool(true),
    ]
}

#[test]
fn sum_and_count_ignore_text_and_booleans_in_ranges_like_swift() {
    let reg = FunctionRegistry::new();
    assert_eq!(reg.call("SUM", &[mixed_range()]), Ok(SheetValue::Number(1.0)));
    assert_eq!(reg.call("COUNT", &[mixed_range()]), Ok(SheetValue::Number(1.0)));
}

#[test]
fn sum_and_count_ignore_text_and_booleans_as_direct_args_like_swift() {
    let reg = FunctionRegistry::new();
    assert_eq!(reg.call("SUM", &mixed_args()), Ok(SheetValue::Number(1.0)));
    assert_eq!(reg.call("COUNT", &mixed_args()), Ok(SheetValue::Number(1.0)));
}

#[test]
fn round_half_away_from_zero_like_swift() {
    let reg = FunctionRegistry::new();
    assert_eq!(
        reg.call("ROUND", &[SheetValue::Number(2.5)]),
        Ok(SheetValue::Number(3.0))
    );
    assert_eq!(
        reg.call("ROUND", &[SheetValue::Number(-2.5)]),
        Ok(SheetValue::Number(-3.0))
    );
}
