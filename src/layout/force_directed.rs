// Copyright (c) 2026 the Sarita project authors

//! High-performance force-directed particle graph simulator.

use crate::geometry::{Point2D, Vector2D};
use std::collections::HashMap;

/// A particle node in the force-directed graph simulation.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceDirectedNode {
    /// Unique node identifier.
    pub id: String,
    /// Spatial position in 2D coordinates.
    pub position: Point2D,
    /// Kinematic velocity vector.
    pub velocity: Vector2D,
    /// Cumulative instantaneous force vector.
    pub force: Vector2D,
    /// Physical mass of particle.
    pub mass: f64,
    /// Whether this node's position is pinned.
    pub is_fixed: bool,
}

impl ForceDirectedNode {
    /// Creates a new force-directed particle node.
    #[must_use]
    pub fn new(id: impl Into<String>, position: Point2D, mass: f64, is_fixed: bool) -> Self {
        Self {
            id: id.into(),
            position,
            velocity: Vector2D::ZERO,
            force: Vector2D::ZERO,
            mass: mass.max(0.1),
            is_fixed,
        }
    }
}

/// An elastic link connecting two nodes in the force-directed graph.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceDirectedEdge {
    /// Source node ID.
    pub source_id: String,
    /// Target node ID.
    pub target_id: String,
    /// Elastic spring stiffness weight.
    pub weight: f64,
    /// Target equilibrium resting distance.
    pub target_distance: f64,
}

impl ForceDirectedEdge {
    /// Constructs an elastic graph link.
    #[must_use]
    pub fn new(source_id: impl Into<String>, target_id: impl Into<String>, weight: f64, target_distance: f64) -> Self {
        Self {
            source_id: source_id.into(),
            target_id: target_id.into(),
            weight: weight.max(0.01),
            target_distance: target_distance.max(1.0),
        }
    }
}

/// Configuration parameters governing force-directed physics dynamics.
#[derive(Debug, Clone, PartialEq)]
pub struct ForceDirectedConfiguration {
    /// Hooke spring stiffness coefficient.
    pub spring_strength: f64,
    /// Coulomb electrostatic repulsion strength.
    pub repulsion_strength: f64,
    /// Center gravitational attraction coefficient.
    pub center_gravity: f64,
    /// Velocity damping factor (0.0 to 1.0).
    pub damping: f64,
    /// Discrete integration time step $\Delta t$.
    pub time_step: f64,
    /// Minimum clamping distance.
    pub min_distance: f64,
    /// Maximum cutoff distance.
    pub max_distance: f64,
    /// Center of gravitational attractor.
    pub center: Point2D,
}

impl Default for ForceDirectedConfiguration {
    fn default() -> Self {
        Self {
            spring_strength: 0.05,
            repulsion_strength: 1000.0,
            center_gravity: 0.01,
            damping: 0.85,
            time_step: 0.5,
            min_distance: 5.0,
            max_distance: 500.0,
            center: Point2D::ZERO,
        }
    }
}

/// Simulator implementing Hooke-Coulomb graph relaxation.
#[derive(Debug, Clone)]
pub struct ForceDirectedSimulator {
    /// Map of active nodes by ID.
    pub nodes: HashMap<String, ForceDirectedNode>,
    /// List of elastic edges.
    pub edges: Vec<ForceDirectedEdge>,
    /// Active physics configuration.
    pub configuration: ForceDirectedConfiguration,
}

impl ForceDirectedSimulator {
    /// Creates a simulator from nodes and edges.
    #[must_use]
    pub fn new(
        nodes: Vec<ForceDirectedNode>,
        edges: Vec<ForceDirectedEdge>,
        config: ForceDirectedConfiguration,
    ) -> Self {
        let mut map = HashMap::new();
        for n in nodes {
            map.insert(n.id.clone(), n);
        }
        Self {
            nodes: map,
            edges,
            configuration: config,
        }
    }

    /// Advances the simulation by a single discrete time-step $\Delta t$.
    pub fn step(&mut self) {
        let node_keys: Vec<String> = self.nodes.keys().cloned().collect();
        let n = node_keys.len();
        if n <= 1 {
            return;
        }

        // Apply center gravity
        for key in &node_keys {
            if let Some(node) = self.nodes.get_mut(key) {
                let d_center = Vector2D::new(
                    self.configuration.center.x - node.position.x,
                    self.configuration.center.y - node.position.y,
                );
                node.force = d_center * (self.configuration.center_gravity * node.mass);
            }
        }

        // Coulomb Repulsion (all pairs) with anti-coincidence perturbation
        for i in 0..n {
            for j in (i + 1)..n {
                let id_a = &node_keys[i];
                let id_b = &node_keys[j];
                let (pos_a, fixed_a) = {
                    let a = &self.nodes[id_a];
                    (a.position, a.is_fixed)
                };
                let (pos_b, fixed_b) = {
                    let b = &self.nodes[id_b];
                    (b.position, b.is_fixed)
                };

                let mut delta = Vector2D::new(pos_a.x - pos_b.x, pos_a.y - pos_b.y);
                if delta.magnitude_squared() < 1e-9 {
                    // Anti-coincidence jitter: give pseudo-random angular offset
                    let angle = (i as f64) * 2.399_963_229_728_653; // golden ratio angle
                    delta = Vector2D::new(angle.cos() * 0.1, angle.sin() * 0.1);
                }

                let raw_dist = delta.magnitude();
                let dist = raw_dist.clamp(self.configuration.min_distance, self.configuration.max_distance);
                let force_mag = self.configuration.repulsion_strength / (dist * dist);
                let norm = delta.normalized().unwrap_or(Vector2D::ZERO);
                let force_vec = norm * force_mag;

                if !fixed_a {
                    self.nodes.get_mut(id_a).unwrap().force += force_vec;
                }
                if !fixed_b {
                    self.nodes.get_mut(id_b).unwrap().force -= force_vec;
                }
            }
        }

        // Hooke Spring Attraction
        for edge in &self.edges {
            let Some(source) = self.nodes.get(&edge.source_id) else {
                continue;
            };
            let Some(target) = self.nodes.get(&edge.target_id) else {
                continue;
            };
            let delta = Vector2D::new(
                target.position.x - source.position.x,
                target.position.y - source.position.y,
            );
            let dist = delta.magnitude().max(1e-4);
            let displacement = dist - edge.target_distance;
            let force_mag = displacement * self.configuration.spring_strength * edge.weight;
            let norm = delta.normalized().unwrap_or(Vector2D::ZERO);
            let force_vec = norm * force_mag;

            let source_fixed = source.is_fixed;
            let target_fixed = target.is_fixed;

            if !source_fixed {
                self.nodes.get_mut(&edge.source_id).unwrap().force += force_vec;
            }
            if !target_fixed {
                self.nodes.get_mut(&edge.target_id).unwrap().force -= force_vec;
            }
        }

        // Euler-Cromer Integration
        for node in self.nodes.values_mut() {
            if node.is_fixed {
                node.velocity = Vector2D::ZERO;
                node.force = Vector2D::ZERO;
                continue;
            }
            let acc = node.force / node.mass;
            node.velocity = (node.velocity + acc * self.configuration.time_step) * self.configuration.damping;
            node.position.x += node.velocity.dx * self.configuration.time_step;
            node.position.y += node.velocity.dy * self.configuration.time_step;
            node.force = Vector2D::ZERO;
        }
    }

    /// Runs the simulation for `iterations` discrete steps.
    pub fn run(&mut self, iterations: usize) {
        for _ in 0..iterations {
            self.step();
        }
    }
}
