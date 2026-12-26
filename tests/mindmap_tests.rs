// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Tests for Organic MindMap Tree, Bilateral Auto-Layout, and Document Serialization.

use sarita_core::mindmap::{
    MindMapLayoutEngine, MindMapNode, MindMapRelationshipLink, MindMapSide, MindMapTree, SaritaMapDocument,
};

#[test]
fn test_tree_construction_and_bilateral_balancing() {
    let root = MindMapNode::new("root-1", "Central Subject", MindMapSide::Right, 0);
    let mut tree = MindMapTree::new(root);

    // Root children auto-balance laterally: Right -> Left -> Right ...
    let c1_id = tree.add_child("root-1", "Branch Right 1");
    let c2_id = tree.add_child("root-1", "Branch Left 1");
    let c3_id = tree.add_child("root-1", "Branch Right 2");

    assert_eq!(tree.find_node(&c1_id).unwrap().side, MindMapSide::Right);
    assert_eq!(tree.find_node(&c2_id).unwrap().side, MindMapSide::Left);
    assert_eq!(tree.find_node(&c3_id).unwrap().side, MindMapSide::Right);

    let c1_color = tree.find_node(&c1_id).unwrap().color_index;

    // Child of c1 inherits parent side (Right)
    let sub_id = tree.add_child(&c1_id, "Sub-branch 1A");
    let sub = tree.find_node(&sub_id).unwrap();
    assert_eq!(sub.side, MindMapSide::Right);
    assert_eq!(sub.color_index, c1_color);
}

#[test]
fn test_core_bug_025_reparent_and_detach_link_preservation() {
    let root = MindMapNode::new("root", "Project Goal", MindMapSide::Right, 0);
    let mut tree = MindMapTree::new(root);

    let a_id = tree.add_child("root", "Branch A");
    let b_id = tree.add_child(&a_id, "Branch B");
    let c_id = tree.add_child("root", "Branch C");

    // Add cross-branch relationship link B -> C
    let link = MindMapRelationshipLink::new("link-b-c", &b_id, &c_id);
    tree.relationship_links.push(link);
    assert_eq!(tree.relationship_links.len(), 1);

    // Reparent B to C (link must NOT be wiped out)
    let reparented = tree.reparent(&b_id, &c_id);
    assert!(reparented);
    assert_eq!(tree.relationship_links.len(), 1);
    assert_eq!(tree.relationship_links[0].id, "link-b-c");

    // Verify tree hierarchy: C now has B as a child
    let node_c = tree.find_node(&c_id).unwrap();
    assert!(node_c.children.iter().any(|c| c.id == b_id));

    // Detach C into a floating root (link must still survive)
    let detached = tree.detach_branch(&c_id, (400.0, 300.0));
    assert!(detached);
    assert_eq!(tree.additional_roots.len(), 1);
    assert_eq!(tree.relationship_links.len(), 1);

    // Only explicit deletion should purge connected relationship links
    tree.delete_node(&c_id);
    assert_eq!(tree.additional_roots.len(), 0);
    assert_eq!(tree.relationship_links.len(), 0);
}

#[test]
fn test_reparent_cycle_prevention() {
    let root = MindMapNode::new("root", "Root", MindMapSide::Right, 0);
    let mut tree = MindMapTree::new(root);

    let a_id = tree.add_child("root", "Node A");
    let b_id = tree.add_child(&a_id, "Node B");
    let c_id = tree.add_child(&b_id, "Node C");

    // Attempting to reparent A into C (its grandchild) must be rejected
    assert!(!tree.reparent(&a_id, &c_id));

    // Attempting to reparent root must be rejected
    assert!(!tree.reparent("root", &a_id));

    // Reparent to self must be rejected
    assert!(!tree.reparent(&a_id, &a_id));
}

#[test]
fn test_bilateral_layout_engine_bounds_and_curves() {
    let root = MindMapNode::new("root", "System Architecture", MindMapSide::Right, 0);
    let mut tree = MindMapTree::new(root);

    let r_id = tree.add_child("root", "Backend");
    let l_id = tree.add_child("root", "Frontend");
    let sub_r = tree.add_child(&r_id, "Database");

    let engine = MindMapLayoutEngine::default();
    let (bounds, curves) = engine.compute_layout(&tree);

    // Bounds evaluated for all 4 nodes
    assert_eq!(bounds.len(), 4);
    let root_bound = bounds.get("root").unwrap();
    let r_bound = bounds.get(&r_id).unwrap();
    let l_bound = bounds.get(&l_id).unwrap();
    let sub_bound = bounds.get(&sub_r).unwrap();

    // Geometric lateral placement assertions
    assert!(r_bound.x > root_bound.x); // Right subtree placed to the right
    assert!(l_bound.x < root_bound.x); // Left subtree placed to the left
    assert!(sub_bound.x > r_bound.x); // Grandchild further to the right

    // Curves generated for parent-child links: root->r, root->l, r->sub_r
    assert_eq!(curves.len(), 3);
    for curve in &curves {
        // Control points should form continuous Hermite spline
        assert!((curve.control1.0 - curve.start.0).abs() > 0.0);
        assert!((curve.control2.0 - curve.end.0).abs() > 0.0);
        assert!(curve.stroke_width > 0.0);
    }
}

#[test]
fn test_document_json_roundtrip_persistence() {
    let root = MindMapNode::new("root", "Master Plan", MindMapSide::Right, 0);
    let mut tree = MindMapTree::new(root);
    let n1 = tree.add_child("root", "Milestone 1");
    let n2 = tree.add_child("root", "Milestone 2");

    let link = MindMapRelationshipLink::new("rel-1", &n1, &n2);
    tree.relationship_links.push(link);

    let doc = SaritaMapDocument::new(tree);
    let json_str = doc.to_json().expect("Serialization failed");
    assert!(json_str.contains("Master Plan"));
    assert!(json_str.contains("Milestone 1"));
    assert!(json_str.contains("rel-1"));

    let restored = SaritaMapDocument::from_json(&json_str).expect("Deserialization failed");
    assert_eq!(restored.schema_version, SaritaMapDocument::CURRENT_SCHEMA_VERSION);
    assert_eq!(restored.tree.root.title, "Master Plan");
    assert_eq!(restored.tree.relationship_links.len(), 1);
    assert_eq!(restored.tree.relationship_links[0].id, "rel-1");
}
