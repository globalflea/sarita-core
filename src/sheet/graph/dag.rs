// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Reactive dependency graph tracking formula precedents, dependents, and spatial ranges.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::formula::ASTReferences;
use crate::sheet::range::SheetRange;

/// Reactive Dependency Directed Acyclic Graph (DAG) for spreadsheet calculations.
#[derive(Debug, Clone, Default)]
pub struct SheetDAG {
    precedent_map: HashMap<SheetCoordinate, HashSet<SheetCoordinate>>,
    dependent_map: HashMap<SheetCoordinate, HashSet<SheetCoordinate>>,
    range_precedents: HashMap<SheetCoordinate, Vec<SheetRange>>,
}

impl SheetDAG {
    /// Creates an empty dependency graph.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets or updates dependencies for a target cell from AST references.
    pub fn set_dependencies(&mut self, target: SheetCoordinate, references: &ASTReferences) {
        self.clear_dependencies(target);

        if !references.coordinates.is_empty() {
            self.precedent_map.insert(target, references.coordinates.clone());
            for p in &references.coordinates {
                self.dependent_map.entry(*p).or_default().insert(target);
            }
        }

        if !references.ranges.is_empty() {
            self.range_precedents.insert(target, references.ranges.clone());
        }
    }

    /// Clears dependencies for a target cell.
    pub fn clear_dependencies(&mut self, target: SheetCoordinate) {
        if let Some(old_precedents) = self.precedent_map.remove(&target) {
            for p in old_precedents {
                if let Some(deps) = self.dependent_map.get_mut(&p) {
                    deps.remove(&target);
                    if deps.is_empty() {
                        self.dependent_map.remove(&p);
                    }
                }
            }
        }
        self.range_precedents.remove(&target);
    }

    /// Clears the entire graph.
    pub fn clear(&mut self) {
        self.precedent_map.clear();
        self.dependent_map.clear();
        self.range_precedents.clear();
    }

    /// Direct dependents consuming this coordinate, including 2D range dependents.
    #[must_use]
    pub fn direct_dependents(&self, coord: SheetCoordinate) -> HashSet<SheetCoordinate> {
        let mut deps = self.dependent_map.get(&coord).cloned().unwrap_or_default();
        for (target, ranges) in &self.range_precedents {
            for r in ranges {
                if r.contains(coord) {
                    deps.insert(*target);
                    break;
                }
            }
        }
        deps
    }

    /// Direct precedents that this target coordinate consumes.
    #[must_use]
    pub fn direct_precedents(&self, coord: SheetCoordinate) -> HashSet<SheetCoordinate> {
        let mut precedents = self.precedent_map.get(&coord).cloned().unwrap_or_default();
        if let Some(ranges) = self.range_precedents.get(&coord) {
            for r in ranges {
                for c in *r {
                    precedents.insert(c);
                }
            }
        }
        precedents
    }

    /// Computes all downstream transitive dependents of `root`.
    #[must_use]
    pub fn all_transitive_dependents(&self, root: SheetCoordinate) -> HashSet<SheetCoordinate> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        queue.push_back(root);

        while let Some(curr) = queue.pop_front() {
            for dep in self.direct_dependents(curr) {
                if visited.insert(dep) {
                    queue.push_back(dep);
                }
            }
        }
        visited
    }

    /// All coordinates present as either precedent or dependent in the graph.
    #[must_use]
    pub fn all_nodes(&self) -> HashSet<SheetCoordinate> {
        let mut nodes = HashSet::new();
        nodes.extend(self.precedent_map.keys());
        nodes.extend(self.dependent_map.keys());
        nodes.extend(self.range_precedents.keys());
        nodes
    }
}
