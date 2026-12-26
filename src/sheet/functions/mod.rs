// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Central extensible spreadsheet function registry and standard library implementations.

#![allow(clippy::unnecessary_wraps)]

pub(crate) mod date;
pub(crate) mod financial;
pub(crate) mod logic;
pub(crate) mod lookup;
pub(crate) mod math;
pub(crate) mod text;

use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

use crate::sheet::error::SheetError;
use crate::sheet::value::SheetValue;

/// Callable spreadsheet function signature.
pub type FunctionHandler = Arc<dyn Fn(&[SheetValue]) -> Result<SheetValue, SheetError> + Send + Sync>;

/// Thread-safe central registry for spreadsheet functions.
pub struct FunctionRegistry {
    handlers: RwLock<HashMap<String, FunctionHandler>>,
}

impl Default for FunctionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl FunctionRegistry {
    /// Initializes an empty function registry without any built-in functions.
    #[must_use]
    pub fn empty() -> Self {
        Self {
            handlers: RwLock::new(HashMap::new()),
        }
    }

    /// Initializes a function registry populated with all standard built-in functions.
    #[must_use]
    pub fn new() -> Self {
        let reg = Self::empty();
        reg.register_standard_functions();
        reg
    }

    /// Initializes a standard function registry populated with built-in functions wrapped in an `Arc`.
    #[must_use]
    pub fn standard() -> Arc<Self> {
        Arc::new(Self::new())
    }

    /// Registers a function handler under the given name (case-insensitive).
    pub fn register(
        &self,
        name: &str,
        handler: impl Fn(&[SheetValue]) -> Result<SheetValue, SheetError> + Send + Sync + 'static,
    ) {
        let key = name.to_ascii_uppercase();
        self.handlers.write().insert(key, Arc::new(handler));
    }

    /// Invokes a registered function by name.
    pub fn call(&self, name: &str, args: &[SheetValue]) -> Result<SheetValue, SheetError> {
        let key = name.to_ascii_uppercase();
        let handler = {
            let guard = self.handlers.read();
            guard.get(&key).cloned()
        };
        match handler {
            Some(h) => h(args),
            None => Err(SheetError::Name),
        }
    }

    /// True if a function with the specified name is registered.
    #[must_use]
    pub fn has_function(&self, name: &str) -> bool {
        let key = name.to_ascii_uppercase();
        self.handlers.read().contains_key(&key)
    }

    /// Sorted list of all registered function names.
    #[must_use]
    pub fn available_function_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.handlers.read().keys().cloned().collect();
        names.sort();
        names
    }

    fn register_standard_functions(&self) {
        // Math
        self.register("SUM", math::fn_sum);
        self.register("AVERAGE", math::fn_average);
        self.register("COUNT", math::fn_count);
        self.register("COUNTA", math::fn_counta);
        self.register("MIN", math::fn_min);
        self.register("MAX", math::fn_max);
        self.register("ABS", math::fn_abs);
        self.register("ROUND", math::fn_round);
        self.register("FLOOR", math::fn_floor);
        self.register("CEILING", math::fn_ceiling);
        self.register("SQRT", math::fn_sqrt);
        self.register("POWER", math::fn_power);
        self.register("PRODUCT", math::fn_product);
        self.register("MOD", math::fn_mod);
        self.register("MEDIAN", math::fn_median);
        self.register("STDEV", math::fn_stdev);
        self.register("VAR", math::fn_var);

        // Logic
        self.register("IF", logic::fn_if);
        self.register("IFS", logic::fn_ifs);
        self.register("AND", logic::fn_and);
        self.register("OR", logic::fn_or);
        self.register("NOT", logic::fn_not);
        self.register("XOR", logic::fn_xor);
        self.register("SWITCH", logic::fn_switch);
        self.register("IFERROR", logic::fn_iferror);
        self.register("IFNA", logic::fn_ifna);

        // Text
        self.register("CONCATENATE", text::fn_concatenate);
        self.register("CONCAT", text::fn_concatenate);
        self.register("LEFT", text::fn_left);
        self.register("RIGHT", text::fn_right);
        self.register("MID", text::fn_mid);
        self.register("LEN", text::fn_len);
        self.register("LOWER", text::fn_lower);
        self.register("UPPER", text::fn_upper);
        self.register("PROPER", text::fn_proper);
        self.register("TRIM", text::fn_trim);
        self.register("REPLACE", text::fn_replace);
        self.register("SUBSTITUTE", text::fn_substitute);
        self.register("EXACT", text::fn_exact);

        // Financial
        self.register("NPV", financial::fn_npv);
        self.register("PMT", financial::fn_pmt);
        self.register("PV", financial::fn_pv);
        self.register("FV", financial::fn_fv);
        self.register("NPER", financial::fn_nper);
        self.register("IRR", financial::fn_irr);

        // Date
        self.register("DATE", date::fn_date);
        self.register("YEAR", date::fn_year);
        self.register("MONTH", date::fn_month);
        self.register("DAY", date::fn_day);
        self.register("HOUR", date::fn_hour);
        self.register("MINUTE", date::fn_minute);
        self.register("SECOND", date::fn_second);
        self.register("EDATE", date::fn_edate);
        self.register("EOMONTH", date::fn_eomonth);

        // Lookup
        self.register("CHOOSE", lookup::fn_choose);
        self.register("MATCH", lookup::fn_match);
        self.register("INDEX", lookup::fn_index);
        self.register("VLOOKUP", lookup::fn_vlookup);
        self.register("HLOOKUP", lookup::fn_hlookup);
        self.register("XLOOKUP", lookup::fn_xlookup);
    }
}
