// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Vector animation, Robert Penner easing equations, and tween interpolation.

mod easing;
mod tween;

pub use easing::{Easing, EasingType};
pub use tween::{Interpolatable, Tween};
