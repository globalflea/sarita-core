// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Mind map tree with multiple roots: lookup, insertion, extraction and re-parenting;
//! further operations are in `tree_ops.rs`.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use super::link::MindMapRelationshipLink;
use super::node::{MindMapNode, MindMapSide};

/// Number of branch colours in Swift `MindMapTheme.branchColors`; colour indices cycle through it.
pub const BRANCH_COLOR_COUNT: usize = 6;

/// A mind map: a main root, optional free-floating roots with canvas offsets, and cross-links.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MindMapTree {
    /// Main root.
    pub root: MindMapNode,
    /// Additional roots (detached branches or new topics).
    pub additional_roots: Vec<MindMapNode>,
    /// Canvas position of each additional root, by id.
    pub root_offsets: HashMap<String, (f64, f64)>,
    /// Markdown frontmatter carried through import/export.
    pub frontmatter: Option<String>,
    /// Cross-branch relationship links.
    pub relationship_links: Vec<MindMapRelationshipLink>,
}

impl MindMapTree {
    /// Creates a tree around `root` and normalises branch colours and sides (Swift `init`).
    #[must_use]
    pub fn new(root: MindMapNode) -> Self {
        let mut tree = Self {
            root,
            additional_roots: Vec::new(),
            root_offsets: HashMap::new(),
            frontmatter: None,
            relationship_links: Vec::new(),
        };
        tree.propagate_colors_and_sides();
        tree
    }

    /// Main root followed by the additional roots.
    #[must_use]
    pub fn all_roots(&self) -> Vec<&MindMapNode> {
        std::iter::once(&self.root).chain(&self.additional_roots).collect()
    }

    /// Main root's children on the right.
    #[must_use]
    pub fn right_branches(&self) -> Vec<&MindMapNode> {
        self.root
            .children
            .iter()
            .filter(|c| c.side == MindMapSide::Right)
            .collect()
    }

    /// Main root's children on the left.
    #[must_use]
    pub fn left_branches(&self) -> Vec<&MindMapNode> {
        self.root
            .children
            .iter()
            .filter(|c| c.side == MindMapSide::Left)
            .collect()
    }

    /// Node with `target_id` under any root.
    #[must_use]
    pub fn find_node(&self, target_id: &str) -> Option<&MindMapNode> {
        self.all_roots().into_iter().find_map(|r| r.find_node(target_id))
    }

    pub(crate) fn find_node_mut(&mut self, target_id: &str) -> Option<&mut MindMapNode> {
        std::iter::once(&mut self.root)
            .chain(self.additional_roots.iter_mut())
            .find_map(|r| r.find_node_mut(target_id))
    }

    /// First node whose trimmed title matches.
    #[must_use]
    pub fn find_node_by_title(&self, title: &str) -> Option<&MindMapNode> {
        self.all_roots().into_iter().find_map(|r| r.find_node_by_title(title))
    }

    /// Parent of `child_id` (`None` for a root or an unknown id).
    #[must_use]
    pub fn find_parent(&self, child_id: &str) -> Option<&MindMapNode> {
        self.all_roots().into_iter().find_map(|r| r.find_parent(child_id))
    }

    /// Depth of `target_id` below its root (0 for a root).
    #[must_use]
    pub fn depth(&self, target_id: &str) -> Option<usize> {
        fn go(n: &MindMapNode, id: &str, d: usize) -> Option<usize> {
            if n.id == id {
                return Some(d);
            }
            n.children.iter().find_map(|c| go(c, id, d + 1))
        }
        self.all_roots().into_iter().find_map(|r| go(r, target_id, 0))
    }

    /// Renames a node.
    pub fn update_title(&mut self, node_id: &str, title: impl Into<String>) {
        if let Some(n) = self.find_node_mut(node_id) {
            n.title = title.into();
        }
    }

    /// Adds a child titled `title` at the end of `parent_id`'s children; returns its id.
    pub fn add_child(&mut self, parent_id: &str, title: impl Into<String>) -> String {
        self.add_child_with(parent_id, title, None, None, None)
    }

    /// Adds a child with an optional position, side and colour (Swift `addChild`). Under the main root the side
    /// defaults to the lighter side (right on a tie); elsewhere side and colour default to the parent's. An unknown
    /// parent adds nothing but still returns a fresh id, as in Swift.
    pub fn add_child_with(
        &mut self,
        parent_id: &str,
        title: impl Into<String>,
        at_index: Option<usize>,
        side: Option<MindMapSide>,
        color_index: Option<usize>,
    ) -> String {
        let id = new_node_id();
        let title = title.into();
        if self.root.id == parent_id {
            let side = side.unwrap_or_else(|| {
                if self.right_branches().len() <= self.left_branches().len() {
                    MindMapSide::Right
                } else {
                    MindMapSide::Left
                }
            });
            let color = color_index.unwrap_or(self.root.children.len() % BRANCH_COLOR_COUNT);
            self.root
                .insert_child_at(MindMapNode::new(id.clone(), title, side, color), at_index);
        } else if let Some(r) = self.additional_roots.iter_mut().find(|r| r.id == parent_id) {
            let color = color_index.unwrap_or(r.color_index);
            r.insert_child_at(
                MindMapNode::new(id.clone(), title, side.unwrap_or(MindMapSide::Right), color),
                at_index,
            );
        } else if let Some(parent) = self.find_node_mut(parent_id) {
            let node = MindMapNode::new(
                id.clone(),
                title,
                side.unwrap_or(parent.side),
                color_index.unwrap_or(parent.color_index),
            );
            parent.insert_child_at(node, at_index);
        }
        self.propagate_colors_and_sides();
        id
    }

    /// Removes a node (with its subtree) from wherever it is, keeping relationship links; `None` for the main
    /// root or an unknown id. An extracted additional root also loses its canvas offset.
    pub fn extract_node(&mut self, target_id: &str) -> Option<MindMapNode> {
        if self.root.id == target_id {
            return None;
        }
        let extracted = if let Some(pos) = self.additional_roots.iter().position(|r| r.id == target_id) {
            self.root_offsets.remove(target_id);
            Some(self.additional_roots.remove(pos))
        } else {
            std::iter::once(&mut self.root)
                .chain(self.additional_roots.iter_mut())
                .find_map(|r| r.extract_descendant(target_id))
        };
        if extracted.is_some() {
            self.propagate_colors_and_sides();
        }
        extracted
    }

    /// Deletes a node and its subtree, and every relationship link touching them.
    pub fn delete_node(&mut self, target_id: &str) {
        let Some(extracted) = self.extract_node(target_id) else {
            return;
        };
        let mut removed: HashSet<String> = extracted.all_descendant_ids();
        removed.insert(target_id.to_string());
        self.relationship_links
            .retain(|l| !removed.contains(&l.from_node_id) && !removed.contains(&l.to_node_id));
    }

    /// Moves `node_id` under `target_parent_id` at the end of its children.
    pub fn reparent(&mut self, node_id: &str, target_parent_id: &str) -> bool {
        self.reparent_at(node_id, target_parent_id, None)
    }

    /// Moves `node_id` under `target_parent_id` (any root), keeping relationship links. Refuses the
    /// main root, moving a node under itself or its own descendant, and unknown ids. Under the main root the branch
    /// keeps its side; elsewhere it takes the new parent's side and colour.
    pub fn reparent_at(&mut self, node_id: &str, target_parent_id: &str, at_index: Option<usize>) -> bool {
        if node_id == self.root.id || node_id == target_parent_id {
            return false;
        }
        match self.find_node(node_id) {
            Some(moving) if !moving.all_descendant_ids().contains(target_parent_id) => {}
            _ => return false,
        }
        if self.find_node(target_parent_id).is_none() {
            return false; // checked before extracting, so a failed move never loses the node
        }
        let Some(mut moving) = self.extract_node(node_id) else {
            return false;
        };
        if target_parent_id == self.root.id {
            let side = moving.side;
            moving.set_side_recursively(side);
            self.root.insert_child_at(moving, at_index);
        } else if let Some(parent) = self.find_node_mut(target_parent_id) {
            moving.set_color_index_recursively(parent.color_index);
            moving.set_side_recursively(parent.side);
            parent.insert_child_at(moving, at_index);
        }
        self.propagate_colors_and_sides();
        true
    }

    /// Moves a main-root branch (or an additional root's direct child) to `side`, with its subtree.
    pub fn update_branch_side(&mut self, node_id: &str, side: MindMapSide) {
        let branch = std::iter::once(&mut self.root)
            .chain(self.additional_roots.iter_mut())
            .find_map(|r| r.children.iter_mut().find(|c| c.id == node_id));
        if let Some(b) = branch {
            b.set_side_recursively(side);
            self.propagate_colors_and_sides();
        }
    }

    /// Re-colours main-root branches by position (`i % 6`) with their subtrees, makes each subtree share its
    /// branch's side, and colours additional root `i` with `(i + 1) % 6` (Swift `propagateColorsAndSides`).
    pub fn propagate_colors_and_sides(&mut self) {
        for (i, child) in self.root.children.iter_mut().enumerate() {
            child.set_color_index_recursively(i % BRANCH_COLOR_COUNT);
            let side = child.side;
            child.set_side_recursively(side);
        }
        for (i, r) in self.additional_roots.iter_mut().enumerate() {
            r.set_color_index_recursively((i + 1) % BRANCH_COLOR_COUNT);
        }
    }
}

/// Process-unique node id: wall-clock nanoseconds plus a counter, so rapid inserts never collide (the previous
/// time-only id could repeat on clocks with microsecond resolution).
pub(crate) fn new_node_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    format!("node-{nanos:x}-{:x}", COUNTER.fetch_add(1, Ordering::Relaxed))
}
