// Copyright (c) 2026 the Sarita project authors

use sarita_core::geometry::Point2D;
use sarita_core::layout::{
    DAGEdge, DAGLayeringSolver, ForceDirectedConfiguration, ForceDirectedEdge, ForceDirectedNode,
    ForceDirectedSimulator, TidyTreeConfiguration, TidyTreeNode, TidyTreeSolver, TreeOrientation,
};

#[test]
fn test_dag_layering_solver() {
    let nodes = vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()];
    let edges = vec![
        DAGEdge::new("A", "B"),
        DAGEdge::new("B", "C"),
        DAGEdge::new("A", "D"),
        DAGEdge::new("D", "C"),
    ];

    let ranks = DAGLayeringSolver::assign_layers(&nodes, &edges);
    assert_eq!(ranks.get("A"), Some(&0));
    assert_eq!(ranks.get("B"), Some(&1));
    assert_eq!(ranks.get("D"), Some(&1));
    assert_eq!(ranks.get("C"), Some(&2));
}

#[test]
fn test_force_directed_simulator_coincident_separation() {
    // Both nodes start at identical origin
    let nodes = vec![
        ForceDirectedNode::new("n1", Point2D::ZERO, 1.0, false),
        ForceDirectedNode::new("n2", Point2D::ZERO, 1.0, false),
    ];
    let edges = vec![ForceDirectedEdge::new("n1", "n2", 1.0, 50.0)];
    let config = ForceDirectedConfiguration::default();

    let mut sim = ForceDirectedSimulator::new(nodes, edges, config);
    sim.run(20);

    let p1 = sim.nodes.get("n1").unwrap().position;
    let p2 = sim.nodes.get("n2").unwrap().position;
    let dist = p1.distance_to(p2);

    // Coincident nodes must be pushed apart by anti-coincidence jitter and repulsion!
    assert!(dist > 1.0, "Coincident nodes should separate, dist={dist}");
}

#[test]
fn test_tidy_tree_solver() {
    let mut root: TidyTreeNode<()> = TidyTreeNode::new("root", 40.0, 40.0);
    let child1 = TidyTreeNode::new("c1", 40.0, 40.0);
    let child2 = TidyTreeNode::new("c2", 40.0, 40.0);
    root.add_child(child1);
    root.add_child(child2);

    let config = TidyTreeConfiguration {
        orientation: TreeOrientation::LeftToRight,
        sibling_separation: 20.0,
        subtree_separation: 40.0,
        level_separation: 60.0,
    };

    TidyTreeSolver::layout(&mut root, &config);

    assert_eq!(root.x, 0.0);
    assert_eq!(root.children.len(), 2);
    // In LeftToRight, children are at depth 1 (x = 60.0)
    assert_eq!(root.children[0].x, 60.0);
    assert_eq!(root.children[1].x, 60.0);
    // Y coordinates must be separated
    assert!(root.children[1].y > root.children[0].y);
}
