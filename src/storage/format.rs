// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Serialization format modes for Write-Ahead Log records.

use serde::{Deserialize, Serialize};

/// Serialization wire format for WAL files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WALFormat {
    /// Framed binary format with CRC64-IEEE and 32-byte headers.
    #[default]
    Binary,
    /// Line-delimited UTF-8 JSON streaming format.
    Json,
}
