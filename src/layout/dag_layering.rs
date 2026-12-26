// Copyright (c) 2026 the Sarita project authors

//! Topological layering and rank assignment solver for Directed Acyclic Graphs.

use std::collections::{HashMap, HashSet, VecDeque};

/// Directed edge between two nodes in a graph.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DAGEdge {
    /// Source node ID.
    pub from: String,
    /// Target node ID.
    pub to: String,
}

impl DAGEdge {
    /// Constructs a directed edge from `from` to `to`.
    #[must_use]
    pub fn new(from: impl Into<String>, to: impl Into<String>) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
        }
    }
}

/// Topological layering solver for DAG visualization and scheduling.
pub struct DAGLayeringSolver;

impl DAGLayeringSolver {
    /// Computes discrete topological layer ranks $[0, 1, 2, \dots]$ for all nodes.
    ///
    /// Handles cyclic dependencies gracefully via DFS back-edge detection, reversing
    /// feedback arcs to produce a strictly acyclic DAG before calculating longest-path ranks.
    /// Uses [`VecDeque`] for true linear $O(|V| + |E|)$ complexity.
    #[must_use]
    pub fn assign_layers(node_ids: &[String], edges: &[DAGEdge]) -> HashMap<String, usize> {
        if node_ids.is_empty() {
            return HashMap::new();
        }

        let mut outgoing: HashMap<String, HashSet<String>> = HashMap::new();
        let mut incoming: HashMap<String, HashSet<String>> = HashMap::new();
        for id in node_ids {
            outgoing.insert(id.clone(), HashSet::new());
            incoming.insert(id.clone(), HashSet::new());
        }
        for edge in edges {
            if outgoing.contains_key(&edge.from) && incoming.contains_key(&edge.to) {
                outgoing.get_mut(&edge.from).unwrap().insert(edge.to.clone());
                incoming.get_mut(&edge.to).unwrap().insert(edge.from.clone());
            }
        }

        // Cycle breaking via DFS
        let mut visited: HashMap<String, u8> = HashMap::new(); // 0: unvisited, 1: visiting, 2: visited
        let mut acyclic_outgoing = outgoing.clone();
        let mut acyclic_incoming = incoming.clone();

        for id in node_ids {
            if visited.get(id).copied().unwrap_or(0) == 0 {
                Self::dfs_cycle_break(
                    id,
                    &outgoing,
                    &mut visited,
                    &mut acyclic_outgoing,
                    &mut acyclic_incoming,
                );
            }
        }

        // Longest path layering via Kahn's algorithm
        let mut ranks: HashMap<String, usize> = HashMap::new();
        let mut in_degree: HashMap<String, usize> = HashMap::new();
        let mut queue: VecDeque<String> = VecDeque::new();

        for id in node_ids {
            let deg = acyclic_incoming.get(id).map_or(0, HashSet::len);
            in_degree.insert(id.clone(), deg);
            ranks.insert(id.clone(), 0);
            if deg == 0 {
                queue.push_back(id.clone());
            }
        }

        while let Some(u) = queue.pop_front() {
            let current_rank = ranks.get(&u).copied().unwrap_or(0);
            if let Some(neighbors) = acyclic_outgoing.get(&u) {
                for v in neighbors {
                    let prev_rank = ranks.get(v).copied().unwrap_or(0);
                    ranks.insert(v.clone(), prev_rank.max(current_rank + 1));
                    if let Some(deg) = in_degree.get_mut(v) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            queue.push_back(v.clone());
                        }
                    }
                }
            }
        }

        ranks
    }

    fn dfs_cycle_break(
        u: &str,
        outgoing: &HashMap<String, HashSet<String>>,
        visited: &mut HashMap<String, u8>,
        acyclic_outgoing: &mut HashMap<String, HashSet<String>>,
        acyclic_incoming: &mut HashMap<String, HashSet<String>>,
    ) {
        visited.insert(u.to_string(), 1);
        if let Some(neighbors) = outgoing.get(u) {
            for v in neighbors {
                let v_state = visited.get(v).copied().unwrap_or(0);
                if v_state == 1 {
                    // Back-edge detected: reverse it
                    if let Some(set) = acyclic_outgoing.get_mut(u) {
                        set.remove(v);
                    }
                    if let Some(set) = acyclic_incoming.get_mut(v) {
                        set.remove(u);
                    }
                    if let Some(set) = acyclic_outgoing.get_mut(v) {
                        set.insert(u.to_string());
                    }
                    if let Some(set) = acyclic_incoming.get_mut(u) {
                        set.insert(v.clone());
                    }
                } else if v_state == 0 {
                    Self::dfs_cycle_break(v, outgoing, visited, acyclic_outgoing, acyclic_incoming);
                }
            }
        }
        visited.insert(u.to_string(), 2);
    }
}
