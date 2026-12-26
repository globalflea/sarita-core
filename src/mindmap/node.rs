// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Mind map node hierarchy, lateral orientation, and recursive subtree operations.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Lateral branch side relative to root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MindMapSide {
    /// Placed on the left quadrant.
    Left,
    /// Placed on the right quadrant.
    Right,
}

impl MindMapSide {
    /// Inverts the side orientation.
    #[must_use]
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// Individual node in the mind map hierarchy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MindMapNode {
    /// Unique node identifier.
    pub id: String,
    /// Primary title / note label.
    pub title: String,
    /// Lateral branch orientation.
    pub side: MindMapSide,
    /// Palette color index.
    pub color_index: usize,
    /// Collapsed subtree state.
    pub is_collapsed: bool,
    /// Rich Markdown / LaTeX note content.
    pub body_content: String,
    /// Ordered child branch nodes.
    pub children: Vec<MindMapNode>,
}

impl MindMapNode {
    /// Creates a new leaf mind map node.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>, side: MindMapSide, color_index: usize) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            side,
            color_index,
            is_collapsed: false,
            body_content: String::new(),
            children: Vec::new(),
        }
    }

    /// Recursively searches for a node by identifier.
    #[must_use]
    pub fn find_node(&self, target_id: &str) -> Option<&MindMapNode> {
        if self.id == target_id {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find_node(target_id) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively collects all descendant node IDs.
    #[must_use]
    pub fn all_descendant_ids(&self) -> HashSet<String> {
        let mut ids = HashSet::new();
        self.collect_descendant_ids(&mut ids);
        ids
    }

    fn collect_descendant_ids(&self, acc: &mut HashSet<String>) {
        for child in &self.children {
            acc.insert(child.id.clone());
            child.collect_descendant_ids(acc);
        }
    }

    /// Sets the side orientation recursively across all descendants.
    pub fn set_side_recursively(&mut self, side: MindMapSide) {
        self.side = side;
        for child in &mut self.children {
            child.set_side_recursively(side);
        }
    }

    /// Sets the color index recursively across all descendants.
    pub fn set_color_index_recursively(&mut self, color_index: usize) {
        self.color_index = color_index;
        for child in &mut self.children {
            child.set_color_index_recursively(color_index);
        }
    }
}

impl MindMapNode {
    /// Mutable reference to the node with `target_id` in this subtree.
    pub fn find_node_mut(&mut self, target_id: &str) -> Option<&mut MindMapNode> {
        if self.id == target_id {
            return Some(self);
        }
        self.children.iter_mut().find_map(|c| c.find_node_mut(target_id))
    }

    /// First node in this subtree whose trimmed title equals the trimmed `title` (Swift `findNode(byTitle:)`).
    #[must_use]
    pub fn find_node_by_title(&self, title: &str) -> Option<&MindMapNode> {
        if self.title.trim() == title.trim() {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find_node_by_title(title))
    }

    /// Immediate parent of `target_id` within this subtree.
    #[must_use]
    pub fn find_parent(&self, target_id: &str) -> Option<&MindMapNode> {
        if self.children.iter().any(|c| c.id == target_id) {
            return Some(self);
        }
        self.children.iter().find_map(|c| c.find_parent(target_id))
    }

    /// Removes and returns the descendant `target_id`.
    pub fn extract_descendant(&mut self, target_id: &str) -> Option<MindMapNode> {
        if let Some(pos) = self.children.iter().position(|c| c.id == target_id) {
            return Some(self.children.remove(pos));
        }
        self.children.iter_mut().find_map(|c| c.extract_descendant(target_id))
    }

    pub(crate) fn insert_child_at(&mut self, child: MindMapNode, index: Option<usize>) {
        match index {
            Some(i) if i <= self.children.len() => self.children.insert(i, child),
            _ => self.children.push(child),
        }
    }
}
