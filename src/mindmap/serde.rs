// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Canonical serialization and deserialization for `.saritamap` documents.

use super::tree::MindMapTree;
use serde::{Deserialize, Serialize};

/// Canonical `.saritamap` document envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaritaMapDocument {
    /// Schema format version for forward compatibility.
    pub schema_version: u32,
    /// Root and branch tree state.
    pub tree: MindMapTree,
}

impl SaritaMapDocument {
    /// Schema version constant.
    pub const CURRENT_SCHEMA_VERSION: u32 = 1;

    /// Creates a new document wrapping a mind map tree.
    #[must_use]
    pub fn new(tree: MindMapTree) -> Self {
        Self {
            schema_version: Self::CURRENT_SCHEMA_VERSION,
            tree,
        }
    }

    /// Serializes document into canonical JSON string.
    ///
    /// # Errors
    /// Returns error if JSON serialization fails.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Deserializes a document from canonical JSON string.
    ///
    /// # Errors
    /// Returns error if JSON parsing fails.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}
