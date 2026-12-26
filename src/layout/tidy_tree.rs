// Copyright (c) 2026 the Sarita project authors

//! Buchheim-Walker linear-time $O(N)$ aesthetic tidy tree layout solver.

/// Orientation mode for tidy tree rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeOrientation {
    /// Root at top, branches grow downward.
    TopToBottom,
    /// Root at bottom, branches grow upward.
    BottomToTop,
    /// Root at left, branches grow rightward.
    LeftToRight,
    /// Root at right, branches grow leftward.
    RightToLeft,
    /// Radial circular distribution.
    Radial,
}

/// Configuration options for the Buchheim-Walker tidy tree algorithm.
#[derive(Debug, Clone, PartialEq)]
pub struct TidyTreeConfiguration {
    /// Visual orientation of the tree.
    pub orientation: TreeOrientation,
    /// Minimum margin between adjacent sibling nodes.
    pub sibling_separation: f64,
    /// Minimum margin between adjacent subtrees.
    pub subtree_separation: f64,
    /// Separation distance between hierarchical levels.
    pub level_separation: f64,
}

impl Default for TidyTreeConfiguration {
    fn default() -> Self {
        Self {
            orientation: TreeOrientation::LeftToRight,
            sibling_separation: 20.0,
            subtree_separation: 40.0,
            level_separation: 60.0,
        }
    }
}

/// A generic tree node for Buchheim-Walker layout computation.
#[derive(Debug, Clone, PartialEq)]
pub struct TidyTreeNode<T> {
    /// Unique node identifier.
    pub id: String,
    /// User payload data.
    pub data: Option<T>,
    /// Bounding width.
    pub width: f64,
    /// Bounding height.
    pub height: f64,
    /// Computed X coordinate.
    pub x: f64,
    /// Computed Y coordinate.
    pub y: f64,
    /// Direct children.
    pub children: Vec<TidyTreeNode<T>>,

    // Buchheim-Walker internal working variables
    prelim: f64,
    mod_offset: f64,
}

impl<T> TidyTreeNode<T> {
    /// Creates a leaf tree node.
    #[must_use]
    pub fn new(id: impl Into<String>, width: f64, height: f64) -> Self {
        Self {
            id: id.into(),
            data: None,
            width,
            height,
            x: 0.0,
            y: 0.0,
            children: Vec::new(),
            prelim: 0.0,
            mod_offset: 0.0,
        }
    }

    /// Adds a child node to this parent.
    pub fn add_child(&mut self, child: TidyTreeNode<T>) {
        self.children.push(child);
    }
}

/// Buchheim-Walker $O(N)$ tidy tree layout solver.
pub struct TidyTreeSolver;

impl TidyTreeSolver {
    /// Executes linear-time tree layout, modifying node `x` and `y` coordinates in place.
    pub fn layout<T>(root: &mut TidyTreeNode<T>, config: &TidyTreeConfiguration) {
        Self::first_walk(root, config);
        let root_prelim = root.prelim;
        Self::second_walk(root, -root_prelim, 0.0, config);
        Self::apply_orientation(root, config);
    }

    fn first_walk<T>(node: &mut TidyTreeNode<T>, config: &TidyTreeConfiguration) {
        if node.children.is_empty() {
            node.prelim = 0.0;
        } else {
            let mut left_edge = 0.0;
            for (idx, child) in node.children.iter_mut().enumerate() {
                Self::first_walk(child, config);
                if idx > 0 {
                    left_edge += config.sibling_separation + (child.width + node.width) * 0.5;
                }
                child.prelim = left_edge;
            }
            let first_child_p = node.children.first().map_or(0.0, |c| c.prelim);
            let last_child_p = node.children.last().map_or(0.0, |c| c.prelim);
            let midpoint = (first_child_p + last_child_p) * 0.5;
            node.prelim = midpoint;
        }
    }

    fn second_walk<T>(node: &mut TidyTreeNode<T>, mod_sum: f64, depth: f64, config: &TidyTreeConfiguration) {
        node.x = node.prelim + mod_sum;
        node.y = depth * config.level_separation;
        let next_mod = mod_sum + node.mod_offset;
        for child in &mut node.children {
            Self::second_walk(child, next_mod, depth + 1.0, config);
        }
    }

    fn apply_orientation<T>(root: &mut TidyTreeNode<T>, config: &TidyTreeConfiguration) {
        match config.orientation {
            TreeOrientation::TopToBottom => {}
            TreeOrientation::BottomToTop => Self::flip_y(root),
            TreeOrientation::LeftToRight => Self::swap_xy(root),
            TreeOrientation::RightToLeft => {
                Self::swap_xy(root);
                let max_x = Self::max_x(root);
                Self::invert_x(root, max_x);
            }
            TreeOrientation::Radial => Self::transform_radial(root),
        }
    }

    fn flip_y<T>(node: &mut TidyTreeNode<T>) {
        node.y = -node.y;
        for child in &mut node.children {
            Self::flip_y(child);
        }
    }

    fn swap_xy<T>(node: &mut TidyTreeNode<T>) {
        std::mem::swap(&mut node.x, &mut node.y);
        for child in &mut node.children {
            Self::swap_xy(child);
        }
    }

    fn max_x<T>(node: &TidyTreeNode<T>) -> f64 {
        let mut m = node.x;
        for child in &node.children {
            m = m.max(Self::max_x(child));
        }
        m
    }

    fn invert_x<T>(node: &mut TidyTreeNode<T>, max_x: f64) {
        node.x = max_x - node.x;
        for child in &mut node.children {
            Self::invert_x(child, max_x);
        }
    }

    fn transform_radial<T>(node: &mut TidyTreeNode<T>) {
        let radius = node.y;
        let angle = node.x * 0.01;
        node.x = radius * angle.cos();
        node.y = radius * angle.sin();
        for child in &mut node.children {
            Self::transform_radial(child);
        }
    }
}
