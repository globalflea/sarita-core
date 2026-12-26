// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Mind-map tree operations and Markdown outline import/export ported from Swift (2026-11-08).

use sarita_core::mindmap::markdown::sanitize_node_title;
use sarita_core::mindmap::{LinkUpdate, MindMapLinkCurve, MindMapLinkStyle, MindMapNode, MindMapSide, MindMapTree};

fn tree() -> MindMapTree {
    MindMapTree::new(MindMapNode::new("root", "Root", MindMapSide::Right, 0))
}

#[test]
fn reparent_into_an_additional_root_keeps_the_node() {
    let mut t = tree();
    let a = t.add_child("root", "A");
    let b = t.add_child("root", "B");
    let other = t.create_new_root("Other", (500.0, 0.0));
    let x = t.add_child(&other, "X");
    assert!(t.reparent(&a, &x)); // previously the node was extracted and then dropped
    assert_eq!(t.find_parent(&a).map(|p| p.id.clone()), Some(x.clone()));
    assert_eq!(t.depth(&a), Some(2));
    assert!(!t.reparent(&b, "missing")); // unknown target: refused before anything is moved
    assert!(t.find_node(&b).is_some());
}

#[test]
fn ids_are_unique_and_colours_follow_branch_order() {
    let mut t = tree();
    let ids: std::collections::HashSet<_> = (0..500).map(|i| t.add_child("root", format!("n{i}"))).collect();
    assert_eq!(ids.len(), 500);
    let colours: Vec<usize> = t.root.children.iter().take(7).map(|c| c.color_index).collect();
    assert_eq!(colours, vec![0, 1, 2, 3, 4, 5, 0]);
    // Sides alternate right/left as children are added to the root.
    assert_eq!(t.right_branches().len(), 250);
}

#[test]
fn siblings_roots_and_links() {
    let mut t = tree();
    let a = t.add_child("root", "A");
    let a1 = t.add_child(&a, "A1");
    let a3 = t.add_child(&a, "A3");
    let a2 = t.add_sibling(&a1, "A2");
    let order: Vec<_> = t
        .find_node(&a)
        .map(|n| n.children.iter().map(|c| c.id.clone()).collect())
        .unwrap_or_default();
    assert_eq!(order, vec![a1.clone(), a2, a3.clone()]);

    let link = t.add_relationship_link(&a1, &a3, Some("depends".into()));
    assert_eq!(t.relationship_links[0].style, MindMapLinkStyle::Dashed);
    t.update_relationship_link(
        &link,
        LinkUpdate {
            label: Some(String::new()),
            has_arrow: Some(false),
            ..LinkUpdate::default()
        },
    );
    assert_eq!(
        (t.relationship_links[0].label.clone(), t.relationship_links[0].has_arrow),
        (None, false)
    );
    assert!(t.detach_branch(&a1, (10.0, 20.0)));
    assert_eq!(t.relationship_links_for_node(&a1).len(), 1); // detaching keeps links
    t.delete_node(&a1);
    assert!(t.relationship_links.is_empty());
    t.update_title(&a3, "Renamed");
    assert!(t.find_node_by_title(" Renamed ").is_some());
}

#[test]
fn markdown_round_trip() {
    let mut t = MindMapTree::starter();
    t.frontmatter = Some("title: Plan".into());
    let interviews = t
        .find_node_by_title("User Interviews")
        .map(|n| n.id.clone())
        .unwrap_or_default();
    let milestones = t
        .find_node_by_title("Milestones")
        .map(|n| n.id.clone())
        .unwrap_or_default();
    if let Some(n) = t.root.children.first_mut() {
        n.body_content = "first note\nsecond note".into();
    }
    let link = t.add_relationship_link(&interviews, &milestones, Some("feeds".into()));
    t.update_relationship_link(
        &link,
        LinkUpdate {
            curve: Some(MindMapLinkCurve::Straight),
            ..LinkUpdate::default()
        },
    );
    t.create_new_root("Side Topic", (0.0, 0.0));

    let md = t.to_markdown();
    assert!(md.starts_with(
        "---\ntitle: Plan\n---\n\n# Main Idea\n- Research & Design\n  first note\n  second note\n  - User Interviews"
    ));
    assert!(md.contains("\n\n# Side Topic\n"));
    assert!(md.ends_with("## Relationship Links\n- [User Interviews] --> [Milestones] (feeds) [dashed, straight]"));

    let back = MindMapTree::from_markdown(&md);
    assert_eq!(back.to_markdown(), md);
    assert_eq!(back.additional_roots.len(), 1);
    assert_eq!(back.root.children[1].side, MindMapSide::Left); // import balances sides right/left/right/left
    assert_eq!(back.relationship_links[0].curve, MindMapLinkCurve::Straight);
}

#[test]
fn markdown_heading_outline_and_title_sanitising() {
    let back = MindMapTree::from_markdown("# Topic\nintro\n## A\n### A1\n## B\n# Second");
    assert_eq!(back.root.title, "Topic");
    assert_eq!(back.root.body_content, "intro");
    let kids: Vec<_> = back.root.children.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(kids, vec!["A", "B"]);
    assert_eq!(back.root.children[0].children[0].title, "A1");
    assert_eq!(back.additional_roots[0].title, "Second");
    assert_eq!(sanitize_node_title("## Big\nsmall"), "**Big** small");
}
