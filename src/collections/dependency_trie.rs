// Copyright (c) 2026 the Sarita project authors

//! Hierarchical symbol and variable property-path dependency prefix trie.

use std::collections::{HashMap, HashSet};

/// An internal node representing a segment in a hierarchical property path trie.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependencyTrieNode {
    /// Rules that depend directly on this path segment.
    pub rule_names: HashSet<String>,
    /// Child path segments mapped by token identifier.
    pub children: HashMap<String, Self>,
}

/// A prefix trie data structure optimized for fast variable-path dependency lookups.
///
/// Decomposes paths into segment tokens and queries them in $O(K + D)$ time, resolving:
/// 1. Exact match rules registered at the target node.
/// 2. Parent/ancestor rules registered along the traversal path.
/// 3. Child/descendant rules registered in the subtree below the target node.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DependencyTrie {
    root: DependencyTrieNode,
    count: usize,
}

impl DependencyTrie {
    /// Creates a new, empty `DependencyTrie`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Pre-populates a trie from a dependency mapping of paths to rule name sets.
    #[must_use]
    pub fn from_index(index: &HashMap<String, HashSet<String>>) -> Self {
        let mut trie = Self::new();
        for (path, rules) in index {
            for rule in rules {
                trie.insert(path, rule);
            }
        }
        trie
    }

    /// Inserts a variable path dependency for a designated rule.
    pub fn insert(&mut self, path: &str, rule_name: &str) {
        let tokens = Self::tokenize_path(path);
        if tokens.is_empty() {
            return;
        }

        let mut current = &mut self.root;
        for token in tokens {
            current = current.children.entry(token).or_default();
        }

        if current.rule_names.insert(rule_name.to_string()) {
            self.count += 1;
        }
    }

    /// Removes a rule dependency for a specific path.
    pub fn remove(&mut self, path: &str, rule_name: &str) -> bool {
        let tokens = Self::tokenize_path(path);
        if tokens.is_empty() {
            return false;
        }

        let removed = Self::remove_recursive(&mut self.root, &tokens, 0, rule_name);
        if removed {
            self.count = self.count.saturating_sub(1);
        }
        removed
    }

    fn remove_recursive(node: &mut DependencyTrieNode, tokens: &[String], depth: usize, rule_name: &str) -> bool {
        if depth == tokens.len() {
            return node.rule_names.remove(rule_name);
        }

        let token = &tokens[depth];
        let mut should_prune_child = false;
        let mut removed = false;

        if let Some(child) = node.children.get_mut(token) {
            removed = Self::remove_recursive(child, tokens, depth + 1, rule_name);
            if child.rule_names.is_empty() && child.children.is_empty() {
                should_prune_child = true;
            }
        }

        if should_prune_child {
            node.children.remove(token);
        }

        removed
    }

    /// Queries all rules that could be affected by a change at the given path.
    #[must_use]
    pub fn query_dependencies(&self, path: &str) -> HashSet<String> {
        let tokens = Self::tokenize_path(path);
        if tokens.is_empty() {
            return HashSet::new();
        }

        let mut matched_rules = HashSet::new();
        let mut current = &self.root;

        for token in &tokens {
            if let Some(child) = current.children.get(token) {
                current = child;
                matched_rules.extend(current.rule_names.iter().cloned());
            } else {
                return matched_rules;
            }
        }

        Self::collect_subtree_rules(current, &mut matched_rules);
        matched_rules
    }

    fn collect_subtree_rules(node: &DependencyTrieNode, out: &mut HashSet<String>) {
        for child in node.children.values() {
            out.extend(child.rule_names.iter().cloned());
            Self::collect_subtree_rules(child, out);
        }
    }

    /// Number of distinct path-to-rule registrations in the trie.
    #[must_use]
    pub fn len(&self) -> usize {
        self.count
    }

    /// Total count of path-rule dependency associations in the trie.
    #[must_use]
    pub const fn count(&self) -> usize {
        self.count
    }

    /// Whether the trie currently contains zero registrations.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Clears all registered dependencies and resets the trie.
    pub fn clear(&mut self) {
        self.root = DependencyTrieNode::default();
        self.count = 0;
    }

    /// Finds all rule identifiers invalidated by a mutation at `modified_path`.
    #[must_use]
    pub fn find_invalidated_rules(&self, modified_path: &str) -> HashSet<String> {
        self.query_dependencies(modified_path)
    }

    /// Splits a property path into tokens, as Swift `PathTrie.tokenizePath`: `.` separates segments outside brackets
    /// and parentheses; a top-level `[...]` group is its own token; nesting depth is counted, so `f(x[1].y)` and
    /// `a[b[c]]` stay intact.
    #[must_use]
    pub fn tokenize_path(path: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let mut current = String::new();
        let (mut bracket, mut paren) = (0usize, 0usize);
        for ch in path.chars() {
            match ch {
                '[' => {
                    if paren == 0 && bracket == 0 && !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                    current.push(ch);
                    bracket += 1;
                }
                ']' => {
                    current.push(ch);
                    bracket = bracket.saturating_sub(1);
                    if paren == 0 && bracket == 0 {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                '(' => {
                    current.push(ch);
                    paren += 1;
                }
                ')' => {
                    current.push(ch);
                    paren = paren.saturating_sub(1);
                }
                '.' if bracket == 0 && paren == 0 => {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                }
                _ => current.push(ch),
            }
        }
        if !current.is_empty() {
            tokens.push(current);
        }
        tokens
    }

    /// Removes every rule registered at exactly `path` and returns them (Swift `remove(path:)`); `None` if there were
    /// none. Empty branches are pruned.
    pub fn remove_path(&mut self, path: &str) -> Option<HashSet<String>> {
        fn go(node: &mut DependencyTrieNode, tokens: &[String]) -> Option<HashSet<String>> {
            let Some((head, rest)) = tokens.split_first() else {
                return (!node.rule_names.is_empty()).then(|| std::mem::take(&mut node.rule_names));
            };
            let child = node.children.get_mut(head)?;
            let removed = go(child, rest);
            if child.rule_names.is_empty() && child.children.is_empty() {
                node.children.remove(head);
            }
            removed
        }
        let tokens = Self::tokenize_path(path);
        if tokens.is_empty() {
            return None;
        }
        let removed = go(&mut self.root, &tokens)?;
        self.count = self.count.saturating_sub(removed.len());
        Some(removed)
    }
}
