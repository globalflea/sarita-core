// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Cross-branch relationship links and styles for mind maps.

use serde::{Deserialize, Serialize};

/// Curve geometry for cross-branch relationship links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MindMapLinkCurve {
    /// Direct linear connection.
    Straight,
    /// Smooth cubic Bézier connection.
    Bezier,
}

/// Stroke styling for cross-branch relationship links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MindMapLinkStyle {
    /// Continuous solid stroke.
    Solid,
    /// Dashed stroke.
    Dashed,
}

/// Cross-branch relationship link connecting two nodes in the mind map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MindMapRelationshipLink {
    /// Unique identifier for this relationship link.
    pub id: String,
    /// Source node identifier.
    pub from_node_id: String,
    /// Target node identifier.
    pub to_node_id: String,
    /// Optional annotation label.
    pub label: Option<String>,
    /// Curve trajectory geometry.
    pub curve: MindMapLinkCurve,
    /// Stroke style.
    pub style: MindMapLinkStyle,
    /// Directional arrow flag.
    pub has_arrow: bool,
}

impl MindMapRelationshipLink {
    /// Creates a new relationship link with default curve and style.
    #[must_use]
    pub fn new(id: impl Into<String>, from_node_id: impl Into<String>, to_node_id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            from_node_id: from_node_id.into(),
            to_node_id: to_node_id.into(),
            label: None,
            curve: MindMapLinkCurve::Bezier,
            style: MindMapLinkStyle::Solid,
            has_arrow: true,
        }
    }
}
