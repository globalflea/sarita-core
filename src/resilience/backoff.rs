// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Stateful exponential backoff calculator (formerly named `ConnectionSupervisor`; renamed on 2026-11-08 when
//! the Swift `ConnectionSupervisor` itself was ported). Deterministic: no jitter is applied.

use std::time::Duration;

/// Exponential backoff calculator: `initial × multiplier^attempt`, capped at `max`.
#[derive(Debug, Clone)]
pub struct ExponentialBackoff {
    initial_delay: Duration,
    max_delay: Duration,
    multiplier: f64,
    current_attempt: u32,
}

impl ExponentialBackoff {
    /// Creates a calculator with the given bounds (a multiplier below 1 is treated as 1).
    #[must_use]
    pub fn new(initial_delay: Duration, max_delay: Duration, multiplier: f64) -> Self {
        Self {
            initial_delay,
            max_delay,
            multiplier: multiplier.max(1.0),
            current_attempt: 0,
        }
    }

    /// Records a failed connection attempt and returns next backoff delay.
    pub fn record_failure(&mut self) -> Duration {
        let delay_factor = self.multiplier.powi(self.current_attempt as i32);
        let base_nanos = self.initial_delay.as_nanos() as f64 * delay_factor;
        let clamped_nanos = base_nanos.min(self.max_delay.as_nanos() as f64);

        self.current_attempt = self.current_attempt.saturating_add(1);
        Duration::from_nanos(clamped_nanos as u64)
    }

    /// Records a successful connection and resets attempt counter.
    pub fn record_success(&mut self) {
        self.current_attempt = 0;
    }

    /// Current failed attempt count.
    #[must_use]
    pub const fn attempts(&self) -> u32 {
        self.current_attempt
    }
}
