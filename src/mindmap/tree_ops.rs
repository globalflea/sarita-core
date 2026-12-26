// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Sibling insertion, multiple roots, starter content and relationship links.

use super::link::{MindMapLinkCurve, MindMapLinkStyle, MindMapRelationshipLink};
use super::node::{MindMapNode, MindMapSide};
use super::tree::{BRANCH_COLOR_COUNT, MindMapTree, new_node_id};

/// Optional changes for [`MindMapTree::update_relationship_link`]; `None` leaves a field as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkUpdate {
    /// New label; an empty string clears it.
    pub label: Option<String>,
    /// New curve.
    pub curve: Option<MindMapLinkCurve>,
    /// New style.
    pub style: Option<MindMapLinkStyle>,
    /// New arrow flag.
    pub has_arrow: Option<bool>,
}

impl MindMapTree {
    /// Adds a node right after `target_id` under the same parent, with its side and colour. For a root, or an
    /// unknown id, it adds a child instead (Swift `addSibling`).
    pub fn add_sibling(&mut self, target_id: &str, title: impl Into<String>) -> String {
        if self.root.id == target_id || self.additional_roots.iter().any(|r| r.id == target_id) {
            return self.add_child(target_id, title);
        }
        let placement = self.find_node(target_id).and_then(|t| {
            let parent = self.find_parent(target_id)?;
            let index = parent.children.iter().position(|c| c.id == target_id)?;
            Some((parent.id.clone(), index + 1, t.side, t.color_index))
        });
        if let Some((parent, index, side, color)) = placement {
            return self.add_child_with(&parent, title, Some(index), Some(side), Some(color));
        }
        let root = self.root.id.clone();
        self.add_child(&root, title)
    }

    /// Adds an empty additional root at canvas `point`; returns its id.
    pub fn create_new_root(&mut self, title: impl Into<String>, point: (f64, f64)) -> String {
        let id = new_node_id();
        let color = (self.additional_roots.len() + 1) % BRANCH_COLOR_COUNT;
        self.additional_roots
            .push(MindMapNode::new(id.clone(), title, MindMapSide::Right, color));
        self.root_offsets.insert(id.clone(), point);
        id
    }

    /// Detaches a branch into an additional root at `point`, keeping its relationship links. An
    /// existing additional root is just moved. Returns `false` for the main root or an unknown id.
    pub fn detach_branch(&mut self, node_id: &str, point: (f64, f64)) -> bool {
        if node_id == self.root.id {
            return false;
        }
        if self.additional_roots.iter().any(|r| r.id == node_id) {
            self.root_offsets.insert(node_id.to_string(), point);
            return true;
        }
        let Some(mut node) = self.extract_node(node_id) else {
            return false;
        };
        node.set_color_index_recursively((self.additional_roots.len() + 1) % BRANCH_COLOR_COUNT);
        self.additional_roots.push(node);
        self.root_offsets.insert(node_id.to_string(), point);
        self.propagate_colors_and_sides();
        true
    }

    /// Replaces everything with a single root titled `title`.
    pub fn reset_to_blank_root(&mut self, title: impl Into<String>) {
        self.root = MindMapNode::new(new_node_id(), title, MindMapSide::Right, 0);
        self.additional_roots.clear();
        self.root_offsets.clear();
        self.relationship_links.clear();
    }

    /// Swift's starter map: "Main Idea" with two right and two left branches of two children each.
    #[must_use]
    pub fn starter() -> Self {
        let branch = |title: &str, side, color, kids: [&str; 2]| {
            let mut b = MindMapNode::new(new_node_id(), title, side, color);
            b.children = kids
                .iter()
                .map(|k| MindMapNode::new(new_node_id(), *k, side, color))
                .collect();
            b
        };
        let mut root = MindMapNode::new(new_node_id(), "Main Idea", MindMapSide::Right, 0);
        root.children = vec![
            branch(
                "Research & Design",
                MindMapSide::Right,
                0,
                ["User Interviews", "Bézier Splines"],
            ),
            branch(
                "Architecture",
                MindMapSide::Right,
                1,
                ["TreeLayout Engine", "Markdown AST"],
            ),
            branch(
                "Interactions",
                MindMapSide::Left,
                2,
                ["Detach Tether", "Attach Proximity HUD"],
            ),
            branch("Milestones", MindMapSide::Left, 3, ["V1 Prototype", "Beta Workstation"]),
        ];
        Self::new(root)
    }

    /// Adds a link (Swift defaults: Bézier, dashed, with arrow); returns its id.
    pub fn add_relationship_link(&mut self, from: &str, to: &str, label: Option<String>) -> String {
        let mut link = MindMapRelationshipLink::new(new_node_id().replacen("node-", "link-", 1), from, to);
        link.label = label;
        link.style = MindMapLinkStyle::Dashed;
        let id = link.id.clone();
        self.relationship_links.push(link);
        id
    }

    /// Removes a link.
    pub fn remove_relationship_link(&mut self, link_id: &str) {
        self.relationship_links.retain(|l| l.id != link_id);
    }

    /// Changes a link's fields.
    pub fn update_relationship_link(&mut self, link_id: &str, update: LinkUpdate) {
        let Some(link) = self.relationship_links.iter_mut().find(|l| l.id == link_id) else {
            return;
        };
        if let Some(label) = update.label {
            link.label = (!label.is_empty()).then_some(label);
        }
        if let Some(curve) = update.curve {
            link.curve = curve;
        }
        if let Some(style) = update.style {
            link.style = style;
        }
        if let Some(arrow) = update.has_arrow {
            link.has_arrow = arrow;
        }
    }

    /// Links that start or end at `node_id`.
    #[must_use]
    pub fn relationship_links_for_node(&self, node_id: &str) -> Vec<&MindMapRelationshipLink> {
        self.relationship_links
            .iter()
            .filter(|l| l.from_node_id == node_id || l.to_node_id == node_id)
            .collect()
    }
}
