// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Financial and capital allocation functions (NPV, IRR, PMT, PV, FV, RATE, NPER).

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

pub(crate) fn fn_npv(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 2 {
        return Err(SheetError::Value);
    }
    let rate = args[0].as_number().ok_or(SheetError::Value)?;
    if rate <= -1.0 {
        return Err(SheetError::Num);
    }
    // Swift parity: every flattened cash flow must coerce to a number, otherwise #VALUE!.
    let values = args[1..]
        .iter()
        .flat_map(SheetValue::flattened_values)
        .map(|v| v.as_number().ok_or(SheetError::Value))
        .collect::<Result<Vec<f64>, SheetError>>()?;
    let mut npv = 0.0;
    for (i, v) in values.iter().enumerate() {
        npv += v / (1.0 + rate).powi((i + 1) as i32);
    }
    Ok(SheetValue::Number(npv))
}

pub(crate) fn fn_pmt(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let rate = args[0].as_number().ok_or(SheetError::Value)?;
    let nper = args[1].as_number().ok_or(SheetError::Value)?;
    let pv = args[2].as_number().ok_or(SheetError::Value)?;
    let fv = args.get(3).and_then(SheetValue::as_number).unwrap_or(0.0);
    let typ = args.get(4).and_then(SheetValue::as_number).unwrap_or(0.0);

    if nper == 0.0 {
        return Err(SheetError::Div0);
    }
    if rate == 0.0 {
        return Ok(SheetValue::Number(-(pv + fv) / nper));
    }

    let pvif = (1.0 + rate).powf(nper);
    let denom = (1.0 + rate * typ) * (pvif - 1.0);
    if denom == 0.0 {
        return Err(SheetError::Div0);
    }
    let pmt = -(pv * pvif + fv) * rate / denom;
    Ok(SheetValue::Number(pmt))
}

pub(crate) fn fn_pv(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let rate = args[0].as_number().ok_or(SheetError::Value)?;
    let nper = args[1].as_number().ok_or(SheetError::Value)?;
    let pmt = args[2].as_number().ok_or(SheetError::Value)?;
    let fv = args.get(3).and_then(SheetValue::as_number).unwrap_or(0.0);
    let typ = args.get(4).and_then(SheetValue::as_number).unwrap_or(0.0);

    if rate == 0.0 {
        return Ok(SheetValue::Number(-(fv + pmt * nper)));
    }
    let pvif = (1.0 + rate).powf(nper);
    let fvifa = (pvif - 1.0) / rate;
    let pv = -(fv + pmt * (1.0 + rate * typ) * fvifa) / pvif;
    Ok(SheetValue::Number(pv))
}

pub(crate) fn fn_fv(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let rate = args[0].as_number().ok_or(SheetError::Value)?;
    let nper = args[1].as_number().ok_or(SheetError::Value)?;
    let pmt = args[2].as_number().ok_or(SheetError::Value)?;
    let pv = args.get(3).and_then(SheetValue::as_number).unwrap_or(0.0);
    let typ = args.get(4).and_then(SheetValue::as_number).unwrap_or(0.0);

    if rate == 0.0 {
        return Ok(SheetValue::Number(-(pv + pmt * nper)));
    }
    let pvif = (1.0 + rate).powf(nper);
    let fvifa = (pvif - 1.0) / rate;
    let fv = -(pv * pvif + pmt * (1.0 + rate * typ) * fvifa);
    Ok(SheetValue::Number(fv))
}

pub(crate) fn fn_nper(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    if args.len() < 3 {
        return Err(SheetError::Value);
    }
    let rate = args[0].as_number().ok_or(SheetError::Value)?;
    let pmt = args[1].as_number().ok_or(SheetError::Value)?;
    let pv = args[2].as_number().ok_or(SheetError::Value)?;
    let fv = args.get(3).and_then(SheetValue::as_number).unwrap_or(0.0);
    let typ = args.get(4).and_then(SheetValue::as_number).unwrap_or(0.0);

    if rate == 0.0 {
        if pmt == 0.0 {
            return Err(SheetError::Div0);
        }
        return Ok(SheetValue::Number(-(pv + fv) / pmt));
    }

    let num = pmt * (1.0 + rate * typ) - fv * rate;
    let den = pv * rate + pmt * (1.0 + rate * typ);
    if den == 0.0 || num <= 0.0 || den <= 0.0 {
        return Err(SheetError::Num);
    }
    let nper = (num / den).ln() / (1.0 + rate).ln();
    Ok(SheetValue::Number(nper))
}

pub(crate) fn fn_irr(args: &[SheetValue]) -> Result<SheetValue, SheetError> {
    // Swift parity: cash flows come from the first argument only (flattened, each coerced with `as_number`); the
    // optional second argument is the starting guess, not another cash flow.
    fn flatten(v: &SheetValue, out: &mut Vec<f64>) {
        match v {
            SheetValue::Range(items) => items.iter().for_each(|i| flatten(i, out)),
            SheetValue::Numbers(ns) => out.extend_from_slice(ns),
            other => out.extend(other.as_number()),
        }
    }
    let first = args.first().ok_or(SheetError::Value)?;
    let mut values = Vec::new();
    flatten(first, &mut values);
    if values.len() < 2 {
        return Err(SheetError::Num);
    }
    let mut rate = args.get(1).and_then(SheetValue::as_number).unwrap_or(0.1);
    let tolerance = 1e-7;

    for _ in 0..100 {
        let mut npv = 0.0;
        let mut d_npv = 0.0;
        for (t, flow) in values.iter().enumerate() {
            let t = t as f64;
            let discount = (1.0 + rate).powf(t);
            npv += flow / discount;
            if t > 0.0 {
                d_npv -= t * flow / (discount * (1.0 + rate));
            }
        }
        if npv.abs() < tolerance {
            return Ok(SheetValue::Number(rate));
        }
        if d_npv.abs() <= 1e-12 {
            break;
        }
        let new_rate = rate - npv / d_npv;
        if !new_rate.is_finite() || new_rate <= -1.0 {
            return Err(SheetError::Num);
        }
        if (new_rate - rate).abs() < tolerance {
            return Ok(SheetValue::Number(new_rate));
        }
        rate = new_rate;
    }
    Err(SheetError::Num)
}
