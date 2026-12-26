// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tarjan's Strongly Connected Components (SCC) cycle detector for spreadsheet DAGs.

use std::collections::{HashMap, HashSet, VecDeque};

use super::dag::SheetDAG;
use crate::sheet::coordinate::SheetCoordinate;

/// Tarjan's SCC cycle detector for spreadsheet formulas.
pub struct CycleDetector;

impl CycleDetector {
    /// Detects all coordinates participating in circular dependency cycles within the DAG.
    #[must_use]
    pub fn detect_cycles(dag: &SheetDAG, start_node: Option<SheetCoordinate>) -> HashSet<SheetCoordinate> {
        let mut index_map = HashMap::new();
        let mut lowlink_map = HashMap::new();
        let mut on_stack = HashSet::new();
        let mut stack = Vec::new();
        let mut current_index = 0;
        let mut circular_nodes = HashSet::new();

        let nodes_to_check: Vec<SheetCoordinate> = if let Some(start) = start_node {
            let mut reachable = HashSet::new();
            let mut queue = VecDeque::new();
            queue.push_back(start);
            while let Some(n) = queue.pop_front() {
                if reachable.insert(n) {
                    for p in dag.direct_precedents(n) {
                        if !reachable.contains(&p) {
                            queue.push_back(p);
                        }
                    }
                }
            }
            reachable.into_iter().collect()
        } else {
            dag.all_nodes().into_iter().collect()
        };

        for node in nodes_to_check {
            if !index_map.contains_key(&node) {
                Self::strong_connect(
                    node,
                    dag,
                    &mut current_index,
                    &mut index_map,
                    &mut lowlink_map,
                    &mut stack,
                    &mut on_stack,
                    &mut circular_nodes,
                );
            }
        }

        circular_nodes
    }

    #[allow(clippy::too_many_arguments)]
    fn strong_connect(
        v: SheetCoordinate,
        dag: &SheetDAG,
        current_index: &mut usize,
        index_map: &mut HashMap<SheetCoordinate, usize>,
        lowlink_map: &mut HashMap<SheetCoordinate, usize>,
        stack: &mut Vec<SheetCoordinate>,
        on_stack: &mut HashSet<SheetCoordinate>,
        circular_nodes: &mut HashSet<SheetCoordinate>,
    ) {
        let idx = *current_index;
        index_map.insert(v, idx);
        lowlink_map.insert(v, idx);
        *current_index += 1;
        stack.push(v);
        on_stack.insert(v);

        for p in dag.direct_precedents(v) {
            if !index_map.contains_key(&p) {
                Self::strong_connect(
                    p,
                    dag,
                    current_index,
                    index_map,
                    lowlink_map,
                    stack,
                    on_stack,
                    circular_nodes,
                );
                let p_low = lowlink_map[&p];
                let v_low = lowlink_map.get_mut(&v).unwrap();
                *v_low = (*v_low).min(p_low);
            } else if on_stack.contains(&p) {
                let p_idx = index_map[&p];
                let v_low = lowlink_map.get_mut(&v).unwrap();
                *v_low = (*v_low).min(p_idx);
            }
        }

        if lowlink_map[&v] == index_map[&v] {
            let mut component = Vec::new();
            while let Some(w) = stack.pop() {
                on_stack.remove(&w);
                component.push(w);
                if w == v {
                    break;
                }
            }

            if component.len() > 1 {
                circular_nodes.extend(component);
            } else if component.len() == 1 {
                let single = component[0];
                if dag.direct_precedents(single).contains(&single) {
                    circular_nodes.insert(single);
                }
            }
        }
    }
}
