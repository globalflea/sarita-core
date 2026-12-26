// Copyright (c) 2026 the Sarita project authors

//! Graph and tree auto-layout solvers (topological DAG, force-directed, tidy tree).

pub mod dag_layering;
pub mod force_directed;
pub mod tidy_tree;

pub use dag_layering::{DAGEdge, DAGLayeringSolver};
pub use force_directed::{ForceDirectedConfiguration, ForceDirectedEdge, ForceDirectedNode, ForceDirectedSimulator};
pub use tidy_tree::{TidyTreeConfiguration, TidyTreeNode, TidyTreeSolver, TreeOrientation};
