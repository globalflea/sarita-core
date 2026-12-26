// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Algorithmic foundations: DAG wavefront scheduler, PRNG, distributions, glob, and vector math.

mod dag_scheduler;
mod distribution;
mod glob;
mod vector_math;
mod xoshiro256;

pub use dag_scheduler::{DagWavefrontScheduler, StratificationResult};
pub use distribution::{Distribution, DistributionError};
pub use glob::{Glob, match_glob};
pub use vector_math::VectorMath;
pub use xoshiro256::Xoshiro256StarStar;
