// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Organic 2D mind map tree data structures, bilateral auto-layout, and persistence.

pub mod layout;
pub mod link;
pub mod markdown;
pub mod node;
pub mod serde;
pub mod tree;
mod tree_ops;

pub use layout::{BranchCurve, MindMapLayoutEngine, NodeLayoutBounds};
pub use link::{MindMapLinkCurve, MindMapLinkStyle, MindMapRelationshipLink};
pub use node::{MindMapNode, MindMapSide};
pub use serde::SaritaMapDocument;
pub use tree::{BRANCH_COLOR_COUNT, MindMapTree};
pub use tree_ops::LinkUpdate;
