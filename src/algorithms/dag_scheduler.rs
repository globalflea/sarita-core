// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Topological wavefront stratification scheduler for directed acyclic graphs.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Result of a DAG wavefront stratification pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StratificationResult<T: Eq + Hash> {
    /// Ordered execution tiers; nodes within each tier are mutually independent.
    pub tiers: Vec<Vec<T>>,
    /// Nodes participating in dependency cycles that could not be scheduled.
    pub circular_nodes: HashSet<T>,
}

/// Linear-time topological stratification scheduler using Kahn's algorithm.
pub struct DagWavefrontScheduler;

impl DagWavefrontScheduler {
    /// Stratifies nodes into independent execution wavefront tiers.
    pub fn stratify<T, FPrec, FDep>(
        nodes: &HashSet<T>,
        mut precedents: FPrec,
        mut dependents: FDep,
    ) -> StratificationResult<T>
    where
        T: Clone + Eq + Hash,
        FPrec: FnMut(&T) -> HashSet<T>,
        FDep: FnMut(&T) -> HashSet<T>,
    {
        if nodes.is_empty() {
            return StratificationResult {
                tiers: Vec::new(),
                circular_nodes: HashSet::new(),
            };
        }

        let mut in_degree: HashMap<T, usize> = HashMap::with_capacity(nodes.len());
        for node in nodes {
            let internal_precedents = precedents(node).iter().filter(|p| nodes.contains(p)).count();
            in_degree.insert(node.clone(), internal_precedents);
        }

        let mut current_wave: Vec<T> = Vec::new();
        for node in nodes {
            if in_degree.get(node) == Some(&0) {
                current_wave.push(node.clone());
            }
        }

        let mut tiers: Vec<Vec<T>> = Vec::new();
        let mut visited_count = 0;

        while !current_wave.is_empty() {
            visited_count += current_wave.len();
            let mut next_wave: Vec<T> = Vec::new();

            for current in &current_wave {
                for dep in dependents(current) {
                    if !nodes.contains(&dep) {
                        continue;
                    }
                    if let Some(deg) = in_degree.get_mut(&dep) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            next_wave.push(dep);
                        }
                    }
                }
            }

            tiers.push(current_wave);
            current_wave = next_wave;
        }

        let mut circular_nodes: HashSet<T> = HashSet::new();
        if visited_count < nodes.len() {
            for node in nodes {
                if in_degree.get(node).copied().unwrap_or(0) > 0 {
                    circular_nodes.insert(node.clone());
                }
            }
        }

        StratificationResult { tiers, circular_nodes }
    }
}

impl<T: Eq + Hash> StratificationResult<T> {
    /// Number of nodes placed in a tier (Swift `scheduledCount`).
    #[must_use]
    pub fn scheduled_count(&self) -> usize {
        self.tiers.iter().map(Vec::len).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dag_scheduler_linear_tiers() {
        let mut nodes = HashSet::new();
        nodes.insert(1);
        nodes.insert(2);
        nodes.insert(3);

        // 1 -> 2 -> 3
        let res = DagWavefrontScheduler::stratify(
            &nodes,
            |&n| match n {
                2 => [1].into(),
                3 => [2].into(),
                _ => [].into(),
            },
            |&n| match n {
                1 => [2].into(),
                2 => [3].into(),
                _ => [].into(),
            },
        );

        assert_eq!(res.tiers, vec![vec![1], vec![2], vec![3]]);
        assert!(res.circular_nodes.is_empty());
    }
}
