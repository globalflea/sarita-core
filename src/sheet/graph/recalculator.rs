// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Topological order scheduler for incremental and global formula recalculation.

use std::collections::{HashMap, HashSet, VecDeque};

use super::dag::SheetDAG;
use crate::sheet::coordinate::SheetCoordinate;

/// Recalculation scheduler computing optimal topological evaluation sequences.
pub struct SheetRecalculator;

impl SheetRecalculator {
    /// Computes the topological evaluation sequence for all dirty dependents of the edited roots.
    #[must_use]
    pub fn topological_order(roots: &[SheetCoordinate], dag: &SheetDAG) -> Vec<SheetCoordinate> {
        let mut dirty_set = HashSet::new();
        for root in roots {
            dirty_set.extend(dag.all_transitive_dependents(*root));
        }

        if dirty_set.is_empty() {
            return Vec::new();
        }

        Self::all_topological_order(&dirty_set, dag)
    }

    /// Computes the topological evaluation sequence for an explicit set of coordinates (e.g. all formulas).
    #[must_use]
    pub fn all_topological_order(nodes: &HashSet<SheetCoordinate>, dag: &SheetDAG) -> Vec<SheetCoordinate> {
        if nodes.is_empty() {
            return Vec::new();
        }

        let mut in_degree: HashMap<SheetCoordinate, usize> = HashMap::with_capacity(nodes.len());
        for node in nodes {
            in_degree.insert(*node, 0);
        }

        for u in nodes {
            for v in dag.direct_dependents(*u) {
                if nodes.contains(&v) {
                    *in_degree.entry(v).or_insert(0) += 1;
                }
            }
        }

        let mut queue = VecDeque::new();
        for (node, deg) in &in_degree {
            if *deg == 0 {
                queue.push_back(*node);
            }
        }

        let mut sorted = Vec::with_capacity(nodes.len());
        while let Some(curr) = queue.pop_front() {
            sorted.push(curr);
            for dependent in dag.direct_dependents(curr) {
                if nodes.contains(&dependent) {
                    if let Some(deg) = in_degree.get_mut(&dependent) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(dependent);
                        }
                    }
                }
            }
        }

        sorted
    }
}
