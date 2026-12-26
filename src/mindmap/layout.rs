// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Dynamic visual layout engine for organic bilateral mind map branch trees.

use super::node::{MindMapNode, MindMapSide};
use super::tree::MindMapTree;
use std::collections::HashMap;

/// Evaluated 2D layout bounding box for a mind map node.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeLayoutBounds {
    /// Target node ID.
    pub id: String,
    /// Center X coordinate on canvas.
    pub x: f64,
    /// Center Y coordinate on canvas.
    pub y: f64,
    /// Evaluated node width.
    pub width: f64,
    /// Evaluated node height.
    pub height: f64,
    /// Lateral placement side.
    pub side: MindMapSide,
}

/// Hermite-eased branch curve geometry connecting parent and child nodes.
#[derive(Debug, Clone, PartialEq)]
pub struct BranchCurve {
    /// Start coordinate (parent connector).
    pub start: (f64, f64),
    /// End coordinate (child connector).
    pub end: (f64, f64),
    /// First cubic Bézier control point.
    pub control1: (f64, f64),
    /// Second cubic Bézier control point.
    pub control2: (f64, f64),
    /// Stroke line thickness.
    pub stroke_width: f64,
    /// Associated theme color index.
    pub color_index: usize,
}

/// Bilateral mind map layout engine.
pub struct MindMapLayoutEngine {
    /// Horizontal separation gap between successive tree depth tiers.
    pub tier_gap_x: f64,
    /// Minimum vertical spacing between sibling nodes.
    pub sibling_gap_y: f64,
}

impl Default for MindMapLayoutEngine {
    fn default() -> Self {
        Self {
            tier_gap_x: 90.0,
            sibling_gap_y: 20.0,
        }
    }
}

impl MindMapLayoutEngine {
    /// Creates a new layout engine with custom spacing metrics.
    #[must_use]
    pub fn new(tier_gap_x: f64, sibling_gap_y: f64) -> Self {
        Self {
            tier_gap_x,
            sibling_gap_y,
        }
    }

    /// Measures the dynamic bounding dimensions of a node.
    #[must_use]
    pub fn measure_node(node: &MindMapNode) -> (f64, f64) {
        let title_len = node.title.chars().count().max(1);
        let width = (title_len as f64 * 8.5 + 32.0).max(80.0);
        let mut height = 32.0;

        if !node.body_content.is_empty() {
            let line_count = node.body_content.lines().count().max(1);
            height += line_count as f64 * 18.0 + 8.0;
        }

        (width, height)
    }

    /// Evaluates all node bounds and branch curves for the entire tree.
    #[must_use]
    pub fn compute_layout(&self, tree: &MindMapTree) -> (HashMap<String, NodeLayoutBounds>, Vec<BranchCurve>) {
        let mut bounds_map = HashMap::new();
        let mut curves = Vec::new();

        // 1. Layout Central Root
        let (root_w, root_h) = Self::measure_node(&tree.root);
        let (rx, ry) = tree.root_offsets.get(&tree.root.id).copied().unwrap_or((0.0, 0.0));

        bounds_map.insert(
            tree.root.id.clone(),
            NodeLayoutBounds {
                id: tree.root.id.clone(),
                x: rx,
                y: ry,
                width: root_w,
                height: root_h,
                side: MindMapSide::Right,
            },
        );

        // 2. Separate Root Children by Bilateral Side
        let mut left_children = Vec::new();
        let mut right_children = Vec::new();

        for child in &tree.root.children {
            if child.side == MindMapSide::Left {
                left_children.push(child);
            } else {
                right_children.push(child);
            }
        }

        // Layout Right Subtree
        self.layout_subtree_side(
            &right_children,
            rx + root_w / 2.0,
            ry,
            MindMapSide::Right,
            &mut bounds_map,
            &mut curves,
            (rx + root_w / 2.0, ry),
        );

        // Layout Left Subtree
        self.layout_subtree_side(
            &left_children,
            rx - root_w / 2.0,
            ry,
            MindMapSide::Left,
            &mut bounds_map,
            &mut curves,
            (rx - root_w / 2.0, ry),
        );

        // 3. Layout Additional Floating Roots
        for addl in &tree.additional_roots {
            let (aw, ah) = Self::measure_node(addl);
            let (ax, ay) = tree.root_offsets.get(&addl.id).copied().unwrap_or((200.0, 0.0));

            bounds_map.insert(
                addl.id.clone(),
                NodeLayoutBounds {
                    id: addl.id.clone(),
                    x: ax,
                    y: ay,
                    width: aw,
                    height: ah,
                    side: addl.side,
                },
            );

            let children: Vec<&MindMapNode> = addl.children.iter().collect();
            let parent_conn = if addl.side == MindMapSide::Left {
                (ax - aw / 2.0, ay)
            } else {
                (ax + aw / 2.0, ay)
            };

            self.layout_subtree_side(
                &children,
                parent_conn.0,
                ay,
                addl.side,
                &mut bounds_map,
                &mut curves,
                parent_conn,
            );
        }

        (bounds_map, curves)
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_subtree_side(
        &self,
        nodes: &[&MindMapNode],
        parent_x: f64,
        parent_y: f64,
        side: MindMapSide,
        bounds_map: &mut HashMap<String, NodeLayoutBounds>,
        curves: &mut Vec<BranchCurve>,
        parent_connector: (f64, f64),
    ) {
        if nodes.is_empty() {
            return;
        }

        let total_count = nodes.len();
        let total_span_y = (total_count as f64 - 1.0) * (36.0 + self.sibling_gap_y);
        let start_y = parent_y - total_span_y / 2.0;

        for (i, node) in nodes.iter().enumerate() {
            let (w, h) = Self::measure_node(node);
            let child_x = match side {
                MindMapSide::Right => parent_x + self.tier_gap_x + w / 2.0,
                MindMapSide::Left => parent_x - self.tier_gap_x - w / 2.0,
            };
            let child_y = start_y + (i as f64) * (36.0 + self.sibling_gap_y);

            let child_connector = match side {
                MindMapSide::Right => (child_x - w / 2.0, child_y),
                MindMapSide::Left => (child_x + w / 2.0, child_y),
            };

            // Generate Hermite cubic spline curve
            let dx = (child_connector.0 - parent_connector.0) / 2.0;
            let c1 = (parent_connector.0 + dx, parent_connector.1);
            let c2 = (child_connector.0 - dx, child_connector.1);

            curves.push(BranchCurve {
                start: parent_connector,
                end: child_connector,
                control1: c1,
                control2: c2,
                stroke_width: 3.0,
                color_index: node.color_index,
            });

            bounds_map.insert(
                node.id.clone(),
                NodeLayoutBounds {
                    id: node.id.clone(),
                    x: child_x,
                    y: child_y,
                    width: w,
                    height: h,
                    side,
                },
            );

            if !node.is_collapsed && !node.children.is_empty() {
                let grandchildren: Vec<&MindMapNode> = node.children.iter().collect();
                let next_parent_connector = match side {
                    MindMapSide::Right => (child_x + w / 2.0, child_y),
                    MindMapSide::Left => (child_x - w / 2.0, child_y),
                };
                self.layout_subtree_side(
                    &grandchildren,
                    child_x,
                    child_y,
                    side,
                    bounds_map,
                    curves,
                    next_parent_connector,
                );
            }
        }
    }
}
