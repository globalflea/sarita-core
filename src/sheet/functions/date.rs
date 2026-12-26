// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Date and time spreadsheet functions (DATE, YEAR, MONTH, DAY, HOUR, MINUTE, SECOND, DATEDIF, EDATE, EOMONTH).

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

const MILLIS_PER_DAY: i64 = 86_400_000;

fn is_leap_year(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0)
}

fn days_in_month(y: i32, m: i32) -> i32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Computes days from Unix epoch (1970-01-01) for a given Gregorian date.
fn ymd_to_days(mut y: i32, m: i32, d: i32) -> i64 {
    y -= i32::from(m <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u32;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy as u32;
    (era * 146097 + doe as i32 - 719468) as i64
}

/// Converts days from Unix epoch back into (year, month, day).
pub(crate) fn days_to_ymd(days: i64) -> (i32, i32, i32) {
    let z = days + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as i32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as i32;
    (y + i32::from(m <= 2), m, d)
}

pub(crate) fn fn_date(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let y = args[0].as_number().ok_or(SheetError::Value)? as i32;
    let m = args[1].as_number().ok_or(SheetError::Value)? as i32;
    let d = args[2].as_number().ok_or(SheetError::Value)? as i32;

    let days = ymd_to_days(y, m, d);
    let millis = days * MILLIS_PER_DAY;
    Ok(SheetValue::Date(millis))
}

fn extract_date_millis(val: &SheetValue) -> Result<i64, SheetError> {
    match val {
        SheetValue::Date(ms) => Ok(*ms),
        SheetValue::Number(n) => {
            if *n < 1_000_000.0 {
                Ok((*n * (MILLIS_PER_DAY as f64)).round() as i64)
            } else {
                Ok(*n as i64)
            }
        }
        _ => Err(SheetError::Value),
    }
}

pub(crate) fn fn_year(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let millis = extract_date_millis(args.first().ok_or(SheetError::Value)?)?;
    let days = millis.div_euclid(MILLIS_PER_DAY);
    let (y, _, _) = days_to_ymd(days);
    Ok(SheetValue::Number(y as f64))
}

pub(crate) fn fn_month(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let millis = extract_date_millis(args.first().ok_or(SheetError::Value)?)?;
    let days = millis.div_euclid(MILLIS_PER_DAY);
    let (_, m, _) = days_to_ymd(days);
    Ok(SheetValue::Number(m as f64))
}

pub(crate) fn fn_day(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let millis = extract_date_millis(args.first().ok_or(SheetError::Value)?)?;
    let days = millis.div_euclid(MILLIS_PER_DAY);
    let (_, _, d) = days_to_ymd(days);
    Ok(SheetValue::Number(d as f64))
}

pub(crate) fn fn_hour(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let millis = extract_date_millis(args.first().ok_or(SheetError::Value)?)?;
    let rem = millis.rem_euclid(MILLIS_PER_DAY);
    let hour = rem / 3_600_000;
    Ok(SheetValue::Number(hour as f64))
}

pub(crate) fn fn_minute(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let millis = extract_date_millis(args.first().ok_or(SheetError::Value)?)?;
    let rem = millis.rem_euclid(MILLIS_PER_DAY);
    let minute = (rem % 3_600_000) / 60_000;
    Ok(SheetValue::Number(minute as f64))
}

pub(crate) fn fn_second(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    let millis = extract_date_millis(args.first().ok_or(SheetError::Value)?)?;
    let rem = millis.rem_euclid(MILLIS_PER_DAY);
    let second = (rem % 60_000) / 1000;
    Ok(SheetValue::Number(second as f64))
}

pub(crate) fn fn_edate(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 {
        return Err(SheetError::Value);
    }
    let millis = extract_date_millis(&args[0])?;
    let months = args[1].as_number().ok_or(SheetError::Value)? as i32;

    let days = millis.div_euclid(MILLIS_PER_DAY);
    let (mut y, mut m, d) = days_to_ymd(days);

    let total_months = (y * 12 + (m - 1)) + months;
    y = total_months.div_euclid(12);
    m = total_months.rem_euclid(12) + 1;

    let max_d = days_in_month(y, m);
    let final_d = d.min(max_d);
    let new_days = ymd_to_days(y, m, final_d);
    Ok(SheetValue::Date(new_days * MILLIS_PER_DAY))
}

pub(crate) fn fn_eomonth(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 {
        return Err(SheetError::Value);
    }
    let millis = extract_date_millis(&args[0])?;
    let months = args[1].as_number().ok_or(SheetError::Value)? as i32;

    let days = millis.div_euclid(MILLIS_PER_DAY);
    let (mut y, mut m, _) = days_to_ymd(days);

    let total_months = (y * 12 + (m - 1)) + months;
    y = total_months.div_euclid(12);
    m = total_months.rem_euclid(12) + 1;

    let last_d = days_in_month(y, m);
    let new_days = ymd_to_days(y, m, last_d);
    Ok(SheetValue::Date(new_days * MILLIS_PER_DAY))
}
