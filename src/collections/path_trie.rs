// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Trie data structure for hierarchical path matching and token routing.

use std::collections::HashMap;

/// A node in a `PathTrie`.
#[derive(Debug, Clone)]
struct TrieNode<V> {
    value: Option<V>,
    children: HashMap<String, TrieNode<V>>,
}

impl<V> Default for TrieNode<V> {
    fn default() -> Self {
        Self {
            value: None,
            children: HashMap::new(),
        }
    }
}

/// A path-based trie associating segmented string paths with values.
#[derive(Debug, Clone, Default)]
pub struct PathTrie<V> {
    root: TrieNode<V>,
    count: usize,
}

impl<V> PathTrie<V> {
    /// Creates an empty `PathTrie`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            root: TrieNode::default(),
            count: 0,
        }
    }

    /// Number of values stored in the trie.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.count
    }

    /// Whether the trie is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Inserts a value at a segmented path (e.g. `["api", "v1", "users"]`).
    pub fn insert<'a, I>(&mut self, path: I, value: V) -> Option<V>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut node = &mut self.root;
        for segment in path {
            node = node.children.entry(segment.to_string()).or_default();
        }
        let old = node.value.replace(value);
        if old.is_none() {
            self.count += 1;
        }
        old
    }

    /// Retrieves a value by its exact segmented path.
    pub fn get<'a, I>(&self, path: I) -> Option<&V>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut node = &self.root;
        for segment in path {
            node = node.children.get(segment)?;
        }
        node.value.as_ref()
    }

    /// Retrieves a mutable reference to a value by its exact segmented path.
    pub fn get_mut<'a, I>(&mut self, path: I) -> Option<&mut V>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut node = &mut self.root;
        for segment in path {
            node = node.children.get_mut(segment)?;
        }
        node.value.as_mut()
    }

    /// Finds the longest matching prefix value along the given path.
    pub fn longest_prefix<'a, I>(&self, path: I) -> Option<(&V, usize)>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let mut node = &self.root;
        let mut best: Option<(&V, usize)> = None;
        let mut depth = 0;

        if let Some(ref val) = node.value {
            best = Some((val, 0));
        }

        for segment in path {
            if let Some(next) = node.children.get(segment) {
                depth += 1;
                node = next;
                if let Some(ref val) = node.value {
                    best = Some((val, depth));
                }
            } else {
                break;
            }
        }

        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_path_trie_routing() {
        let mut trie = PathTrie::new();
        trie.insert(["api", "v1"], "v1-root");
        trie.insert(["api", "v1", "users"], "users-handler");

        assert_eq!(trie.get(["api", "v1"]), Some(&"v1-root"));
        assert_eq!(trie.get(["api", "v1", "users"]), Some(&"users-handler"));
        assert_eq!(trie.get(["api", "v2"]), None);

        let prefix = trie.longest_prefix(["api", "v1", "users", "123"]);
        assert_eq!(prefix, Some((&"users-handler", 3)));
    }
}
