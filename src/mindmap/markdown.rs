// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Markdown outline import and export.
//!
//! Export: optional `---` frontmatter, each root as `# Title`, descendants as indented `- ` list items, body text
//! indented under its node, and a `## Relationship Links` appendix of `- [From] --> [To] (label) [style, curve]`.
//! Import reads that back, and also plain heading outlines (`#`, `##`, … as levels) when there are no list items.

use super::link::{MindMapLinkCurve, MindMapLinkStyle};
use super::node::{MindMapNode, MindMapSide};
use super::tree::{MindMapTree, new_node_id};

fn style_name(s: MindMapLinkStyle) -> &'static str {
    match s {
        MindMapLinkStyle::Dashed => "dashed",
        MindMapLinkStyle::Solid => "solid",
    }
}

fn curve_name(c: MindMapLinkCurve) -> &'static str {
    match c {
        MindMapLinkCurve::Bezier => "bezier",
        MindMapLinkCurve::Straight => "straight",
    }
}

impl MindMapTree {
    /// Markdown outline of the whole map.
    #[must_use]
    pub fn to_markdown(&self) -> String {
        fn subtree(node: &MindMapNode, level: usize, out: &mut Vec<String>) {
            let title = sanitize_node_title(&node.title);
            if level == 1 {
                out.push(format!("# {title}"));
            } else {
                out.push(format!("{}- {title}", "  ".repeat(level - 2)));
            }
            if !node.body_content.is_empty() {
                let indent = "  ".repeat((level - 1).max(1));
                out.extend(node.body_content.split('\n').map(|l| format!("{indent}{l}")));
            }
            for child in &node.children {
                subtree(child, level + 1, out);
            }
        }
        let mut out = Vec::new();
        if let Some(fm) = self.frontmatter.as_deref().filter(|f| !f.is_empty()) {
            out.extend([
                "---".to_string(),
                fm.trim().to_string(),
                "---".to_string(),
                String::new(),
            ]);
        }
        subtree(&self.root, 1, &mut out);
        for r in &self.additional_roots {
            out.push(String::new());
            subtree(r, 1, &mut out);
        }
        if !self.relationship_links.is_empty() {
            out.extend([String::new(), "## Relationship Links".to_string()]);
            for link in &self.relationship_links {
                let title = |id: &str| self.find_node(id).map_or("Unknown", |n| n.title.as_str()).to_string();
                let label = link.label.as_ref().map_or(String::new(), |l| format!(" ({l})"));
                let arrow = if link.has_arrow { "-->" } else { "---" };
                out.push(format!(
                    "- [{}] {arrow} [{}]{label} [{}, {}]",
                    title(&link.from_node_id),
                    title(&link.to_node_id),
                    style_name(link.style),
                    curve_name(link.curve)
                ));
            }
        }
        out.join("\n")
    }

    /// Parses a Markdown outline (see the module docs). Unknown link endpoints are skipped.
    #[must_use]
    pub fn from_markdown(markdown: &str) -> Self {
        let raw: Vec<&str> = markdown.split('\n').collect();
        let mut front = Vec::new();
        let mut body = Vec::new();
        let mut in_front = false;
        for (i, line) in raw.iter().enumerate() {
            if i == 0 && line.trim() == "---" {
                in_front = true;
            } else if in_front {
                if line.trim() == "---" {
                    in_front = false;
                } else {
                    front.push(*line);
                }
            } else {
                body.push(*line);
            }
        }
        let (mut content, mut links) = (Vec::new(), Vec::new());
        let mut in_links = false;
        for line in body {
            let lower = line.trim().to_lowercase();
            if lower == "## relationship links" || lower == "## relationship link" {
                in_links = true;
            } else if in_links {
                links.push(line);
            } else {
                content.push(line);
            }
        }
        let has_lists = content.iter().any(|l| is_list_item(l.trim()));
        let roots = if has_lists {
            roots_from_lists(&content)
        } else {
            roots_from_headings(&content)
        };
        let mut tree = build_tree(roots, &front.join("\n"));
        parse_links(&links, &mut tree);
        tree
    }
}

/// Flattens a multi-line title to one line; a line starting with `#` becomes bold so it cannot become a heading.
#[must_use]
pub fn sanitize_node_title(title: &str) -> String {
    title
        .split('\n')
        .map(|line| {
            let t = line.trim_matches([' ', '\t']);
            if t.starts_with('#') {
                format!("**{}**", t.trim_matches('#').trim_matches([' ', '\t']))
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_list_item(t: &str) -> bool {
    t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ")
}

fn node(title: &str) -> MindMapNode {
    MindMapNode::new(new_node_id(), title, MindMapSide::Right, 0)
}

fn append_body(n: &mut MindMapNode, text: &str) {
    if !n.body_content.is_empty() {
        n.body_content.push('\n');
    }
    n.body_content.push_str(text);
}

fn balance_root_sides(root: &mut MindMapNode) {
    for (i, child) in root.children.iter_mut().enumerate() {
        child.set_side_recursively(if i % 2 == 0 {
            MindMapSide::Right
        } else {
            MindMapSide::Left
        });
    }
}

/// Folds an indentation/level stack into its first entry and returns that root.
fn collapse(stack: &mut Vec<(i64, MindMapNode)>) -> Option<MindMapNode> {
    while stack.len() > 1 {
        let (_, popped) = stack.pop()?;
        stack.last_mut()?.1.children.push(popped);
    }
    stack.pop().map(|(_, n)| n)
}

fn roots_from_lists(lines: &[&str]) -> Vec<MindMapNode> {
    let mut roots = Vec::new();
    let mut stack: Vec<(i64, MindMapNode)> = Vec::new();
    let finish = |stack: &mut Vec<(i64, MindMapNode)>, roots: &mut Vec<MindMapNode>| {
        if let Some(mut r) = collapse(stack) {
            balance_root_sides(&mut r);
            roots.push(r);
        }
    };
    for line in lines {
        let t = line.trim_matches([' ', '\t']);
        if t.starts_with('#') {
            let level = t.chars().take_while(|&c| c == '#').count();
            let title = t[level..].trim();
            if level == 1 && !title.is_empty() {
                finish(&mut stack, &mut roots);
                stack.push((-1, node(title)));
            }
            continue;
        }
        if !is_list_item(t) {
            if let (Some((_, top)), false) = (stack.last_mut(), t.is_empty()) {
                append_body(top, t);
            }
            continue;
        }
        let indent = line.chars().take_while(|&c| c == ' ' || c == '\t').count() as i64;
        let item = node(t[2..].trim());
        if stack.is_empty() {
            stack.push((indent, item));
            continue;
        }
        while stack.len() > 1 && stack.last().is_some_and(|(i, _)| *i >= indent) {
            if let Some((_, popped)) = stack.pop() {
                if let Some((_, parent)) = stack.last_mut() {
                    parent.children.push(popped);
                }
            }
        }
        if stack.len() == 1 && stack[0].0 >= indent {
            // A list item at or left of the root's own indent becomes another child of that root.
            stack[0].1.children.push(item);
            continue;
        }
        stack.push((indent, item));
    }
    finish(&mut stack, &mut roots);
    roots
}

fn roots_from_headings(lines: &[&str]) -> Vec<MindMapNode> {
    let mut roots = Vec::new();
    let mut stack: Vec<(i64, MindMapNode)> = Vec::new();
    let mut finish = |stack: &mut Vec<(i64, MindMapNode)>| {
        if let Some(mut r) = collapse(stack) {
            balance_root_sides(&mut r);
            roots.push(r);
        }
    };
    for line in lines {
        let t = line.trim_matches([' ', '\t']);
        if !t.starts_with('#') {
            if let (Some((_, top)), false) = (stack.last_mut(), t.is_empty()) {
                append_body(top, t);
            }
            continue;
        }
        let level = t.chars().take_while(|&c| c == '#').count() as i64;
        let item = node(t[level as usize..].trim());
        if level == 1 {
            finish(&mut stack);
        } else {
            while stack.last().is_some_and(|(l, _)| *l >= level) {
                if stack.len() == 1 {
                    finish(&mut stack);
                } else if let Some((_, popped)) = stack.pop() {
                    if let Some((_, parent)) = stack.last_mut() {
                        parent.children.push(popped);
                    }
                }
            }
        }
        stack.push((level, item));
    }
    finish(&mut stack);
    roots
}

fn build_tree(mut roots: Vec<MindMapNode>, frontmatter: &str) -> MindMapTree {
    let primary = if roots.is_empty() {
        node("Main Idea")
    } else {
        roots.remove(0)
    };
    let mut tree = MindMapTree::new(primary);
    for (i, r) in roots.into_iter().enumerate() {
        tree.root_offsets.insert(r.id.clone(), (320.0, 160.0 * (i + 1) as f64));
        tree.additional_roots.push(r);
    }
    tree.frontmatter = (!frontmatter.is_empty()).then(|| frontmatter.to_string());
    tree.propagate_colors_and_sides();
    tree
}

fn parse_links(lines: &[&str], tree: &mut MindMapTree) {
    for raw in lines {
        let t = raw.trim_matches([' ', '\t']);
        if !(t.starts_with("- ") || t.starts_with("* ")) {
            continue;
        }
        let mut body = t[2..].trim().to_string();
        let (mut style, mut curve) = (MindMapLinkStyle::Dashed, MindMapLinkCurve::Bezier);
        if let (true, Some(open)) = (body.ends_with(']'), body.rfind('[')) {
            let parts: Vec<String> = body[open + 1..body.len() - 1]
                .split(',')
                .map(|p| p.trim().to_string())
                .collect();
            let parsed_style = match parts.first().map(String::as_str) {
                Some("dashed") => Some(MindMapLinkStyle::Dashed),
                Some("solid") => Some(MindMapLinkStyle::Solid),
                _ => None,
            };
            let parsed_curve = match parts.get(1).map(String::as_str) {
                Some("bezier") => Some(MindMapLinkCurve::Bezier),
                Some("straight") => Some(MindMapLinkCurve::Straight),
                _ => None,
            };
            if let (2, Some(s), Some(c)) = (parts.len(), parsed_style, parsed_curve) {
                (style, curve) = (s, c);
                body = body[..open].trim().to_string();
            }
        }
        let Some((token, has_arrow)) = [("-->", true), ("---", false), ("->", true)]
            .into_iter()
            .find(|(tok, _)| body.contains(tok))
        else {
            continue;
        };
        let Some(pos) = body.find(token) else { continue };
        let mut left = body[..pos].trim().to_string();
        let mut right = body[pos + token.len()..].trim().to_string();
        if left.starts_with('[') && left.ends_with(']') && left.len() >= 2 {
            left = left[1..left.len() - 1].to_string();
        }
        let mut label = None;
        if let (true, Some(close)) = (right.starts_with('['), right.find(']')) {
            let rest = right[close + 1..].trim().to_string();
            if rest.starts_with('(') && rest.ends_with(')') && rest.len() >= 2 {
                label = Some(rest[1..rest.len() - 1].trim().to_string());
            } else if let Some(stripped) = rest.strip_prefix(':') {
                label = Some(stripped.trim().to_string());
            }
            right = right[1..close].to_string();
        } else if let Some(colon) = right.find(':') {
            label = Some(right[colon + 1..].trim().to_string());
            right = right[..colon].trim().to_string();
        }
        let ids = (
            tree.find_node_by_title(&left).map(|n| n.id.clone()),
            tree.find_node_by_title(&right).map(|n| n.id.clone()),
        );
        if let (Some(from), Some(to)) = ids {
            let id = tree.add_relationship_link(&from, &to, label);
            if let Some(link) = tree.relationship_links.iter_mut().find(|l| l.id == id) {
                (link.style, link.curve, link.has_arrow) = (style, curve, has_arrow);
            }
        }
    }
}
