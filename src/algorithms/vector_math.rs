// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! High-performance numerical vector operations on contiguous slices.

/// Vector math operations on floating-point slices.
pub struct VectorMath;

impl VectorMath {
    /// Computes the arithmetic sum of contiguous 64-bit floats.
    #[must_use]
    pub fn sum(slice: &[f64]) -> f64 {
        slice.iter().sum()
    }

    /// Computes the arithmetic mean of contiguous 64-bit floats.
    #[must_use]
    pub fn mean(slice: &[f64]) -> Option<f64> {
        if slice.is_empty() {
            None
        } else {
            Some(Self::sum(slice) / (slice.len() as f64))
        }
    }

    /// Computes the minimum value within a contiguous slice.
    #[must_use]
    pub fn min(slice: &[f64]) -> Option<f64> {
        slice.iter().copied().reduce(f64::min)
    }

    /// Computes the maximum value within a contiguous slice.
    #[must_use]
    pub fn max(slice: &[f64]) -> Option<f64> {
        slice.iter().copied().reduce(f64::max)
    }

    /// Minimum and maximum in one pass (Swift `minMax`), `None` for an empty slice.
    #[must_use]
    pub fn min_max(slice: &[f64]) -> Option<(f64, f64)> {
        slice.iter().copied().fold(None, |acc, v| match acc {
            None => Some((v, v)),
            Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
        })
    }

    /// Computes the dot product of two equal-length slices.
    #[must_use]
    pub fn dot(a: &[f64], b: &[f64]) -> Option<f64> {
        if a.len() != b.len() {
            return None;
        }
        Some(a.iter().zip(b.iter()).map(|(x, y)| x * y).sum())
    }

    /// Computes sample variance ($N - 1$ denominator).
    #[must_use]
    pub fn variance(slice: &[f64]) -> Option<f64> {
        if slice.len() < 2 {
            return None;
        }
        let mean = Self::mean(slice)?;
        let sum_sq_diff: f64 = slice.iter().map(|&x| (x - mean).powi(2)).sum();
        Some(sum_sq_diff / ((slice.len() - 1) as f64))
    }

    /// Computes sample standard deviation.
    #[must_use]
    pub fn standard_deviation(slice: &[f64]) -> Option<f64> {
        Self::variance(slice).map(f64::sqrt)
    }

    /// Normalizes a vector to have unit $L_2$ norm.
    #[must_use]
    pub fn normalize(slice: &[f64]) -> Option<Vec<f64>> {
        let norm_sq: f64 = slice.iter().map(|&x| x * x).sum();
        let norm = norm_sq.sqrt();
        if norm <= f64::EPSILON {
            return None;
        }
        Some(slice.iter().map(|&x| x / norm).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_math() {
        let data = [1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(VectorMath::sum(&data), 15.0);
        assert_eq!(VectorMath::mean(&data), Some(3.0));
        assert_eq!(VectorMath::min(&data), Some(1.0));
        assert_eq!(VectorMath::max(&data), Some(5.0));
        assert_eq!(VectorMath::variance(&data), Some(2.5));
        assert!((VectorMath::standard_deviation(&data).unwrap() - 1.5811).abs() < 1e-3);

        let dot = VectorMath::dot(&[1.0, 2.0], &[3.0, 4.0]);
        assert_eq!(dot, Some(11.0));
    }
}
