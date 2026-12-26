// Copyright (c) 2026 the Sarita project authors

//! Memory-efficient 2D chunked block matrix.
//!
//! Divides coordinate space into uniform $N \times N$ tiles (default $64 \times 64$),
//! ensuring CPU L1/L2 cache locality and avoiding large contiguous heap reallocations.

use std::collections::HashMap;

/// 2D chunk key indexing a block tile in the chunked matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkKey2D {
    /// 0-based chunk row index.
    pub chunk_row: i64,
    /// 0-based chunk column index.
    pub chunk_col: i64,
}

#[derive(Debug, Clone)]
struct Chunk<T> {
    elements: HashMap<usize, T>,
}

impl<T> Default for Chunk<T> {
    fn default() -> Self {
        Self {
            elements: HashMap::new(),
        }
    }
}

/// Sparse or dense 2D block-chunked matrix using 1-based coordinates.
#[derive(Debug, Clone)]
pub struct ChunkedMatrix2D<T> {
    chunk_size: usize,
    chunks: HashMap<ChunkKey2D, Chunk<T>>,
    count: usize,
    min_row: Option<i64>,
    max_row: Option<i64>,
    min_col: Option<i64>,
    max_col: Option<i64>,
    bounds_dirty: bool,
}

impl<T> Default for ChunkedMatrix2D<T> {
    fn default() -> Self {
        Self::new(64)
    }
}

impl<T> ChunkedMatrix2D<T> {
    /// Creates an empty `ChunkedMatrix2D` with the given tile edge size.
    #[must_use]
    pub fn new(chunk_size: usize) -> Self {
        Self {
            chunk_size: chunk_size.max(4),
            chunks: HashMap::new(),
            count: 0,
            min_row: None,
            max_row: None,
            min_col: None,
            max_col: None,
            bounds_dirty: false,
        }
    }

    /// Number of populated cells in the matrix.
    #[must_use]
    pub fn count(&self) -> usize {
        self.count
    }

    /// Returns `true` if matrix contains no elements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Retrieves a reference to the element at 1-based (row, column).
    #[must_use]
    pub fn get(&self, row: i64, col: i64) -> Option<&T> {
        if row < 1 || col < 1 {
            return None;
        }
        let (key, local_idx) = self.chunk_coordinate(row, col);
        self.chunks.get(&key)?.elements.get(&local_idx)
    }

    /// Sets or replaces an element at 1-based (row, column).
    pub fn set(&mut self, row: i64, col: i64, value: T) {
        if row < 1 || col < 1 {
            return;
        }
        let (key, local_idx) = self.chunk_coordinate(row, col);
        let chunk = self.chunks.entry(key).or_default();
        let is_new = chunk.elements.insert(local_idx, value).is_none();
        if is_new {
            self.count += 1;
            self.update_bounds_on_insert(row, col);
        }
    }

    /// Removes an element at 1-based (row, column).
    pub fn remove(&mut self, row: i64, col: i64) -> Option<T> {
        if row < 1 || col < 1 {
            return None;
        }
        let (key, local_idx) = self.chunk_coordinate(row, col);
        let chunk = self.chunks.get_mut(&key)?;
        let removed = chunk.elements.remove(&local_idx)?;
        self.count -= 1;
        if chunk.elements.is_empty() {
            self.chunks.remove(&key);
        }
        if Some(row) == self.min_row
            || Some(row) == self.max_row
            || Some(col) == self.min_col
            || Some(col) == self.max_col
        {
            self.bounds_dirty = true;
        }
        Some(removed)
    }

    /// Clears all elements from the matrix.
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.count = 0;
        self.min_row = None;
        self.max_row = None;
        self.min_col = None;
        self.max_col = None;
        self.bounds_dirty = false;
    }

    /// Returns the minimal enclosing bounds `(min_row, max_row, min_col, max_col)`.
    pub fn effective_bounds(&mut self) -> Option<(i64, i64, i64, i64)> {
        if self.count == 0 {
            return None;
        }
        if self.bounds_dirty {
            self.recompute_bounds();
        }
        Some((self.min_row?, self.max_row?, self.min_col?, self.max_col?))
    }

    /// Extracts populated elements along a single column in ascending row order.
    pub fn column_slice(&self, col: i64, min_row: i64, max_row: i64) -> Vec<(i64, &T)> {
        if self.count == 0 || col < 1 || min_row > max_row {
            return Vec::new();
        }
        let mut results = Vec::new();
        let c_col = (col - 1) / (self.chunk_size as i64);
        let local_c = (col - 1) % (self.chunk_size as i64);
        let min_r = min_row.max(1);
        let max_r = max_row.max(1);
        let min_chunk_r = (min_r - 1) / (self.chunk_size as i64);
        let max_chunk_r = (max_r - 1) / (self.chunk_size as i64);

        for c_row in min_chunk_r..=max_chunk_r {
            let key = ChunkKey2D {
                chunk_row: c_row,
                chunk_col: c_col,
            };
            let Some(chunk) = self.chunks.get(&key) else { continue };

            for local_r in 0..self.chunk_size {
                let actual_r = c_row * (self.chunk_size as i64) + (local_r as i64) + 1;
                if actual_r >= min_r && actual_r <= max_r {
                    let local_idx = local_r * self.chunk_size + (local_c as usize);
                    if let Some(elem) = chunk.elements.get(&local_idx) {
                        results.push((actual_r, elem));
                    }
                }
            }
        }
        results
    }

    /// Extracts populated elements along a single row in ascending column order.
    pub fn row_slice(&self, row: i64, min_col: i64, max_col: i64) -> Vec<(i64, &T)> {
        if self.count == 0 || row < 1 || min_col > max_col {
            return Vec::new();
        }
        let mut results = Vec::new();
        let c_row = (row - 1) / (self.chunk_size as i64);
        let local_r = (row - 1) % (self.chunk_size as i64);
        let min_c = min_col.max(1);
        let max_c = max_col.max(1);
        let min_chunk_c = (min_c - 1) / (self.chunk_size as i64);
        let max_chunk_c = (max_c - 1) / (self.chunk_size as i64);

        for c_col in min_chunk_c..=max_chunk_c {
            let key = ChunkKey2D {
                chunk_row: c_row,
                chunk_col: c_col,
            };
            let Some(chunk) = self.chunks.get(&key) else { continue };

            for local_c in 0..self.chunk_size {
                let actual_c = c_col * (self.chunk_size as i64) + (local_c as i64) + 1;
                if actual_c >= min_c && actual_c <= max_c {
                    let local_idx = (local_r as usize) * self.chunk_size + local_c;
                    if let Some(elem) = chunk.elements.get(&local_idx) {
                        results.push((actual_c, elem));
                    }
                }
            }
        }
        results
    }

    fn update_bounds_on_insert(&mut self, row: i64, col: i64) {
        if !self.bounds_dirty {
            self.min_row = Some(self.min_row.map_or(row, |v| v.min(row)));
            self.max_row = Some(self.max_row.map_or(row, |v| v.max(row)));
            self.min_col = Some(self.min_col.map_or(col, |v| v.min(col)));
            self.max_col = Some(self.max_col.map_or(col, |v| v.max(col)));
        }
    }

    fn recompute_bounds(&mut self) {
        if self.count == 0 {
            self.min_row = None;
            self.max_row = None;
            self.min_col = None;
            self.max_col = None;
            self.bounds_dirty = false;
            return;
        }

        let mut min_r = i64::MAX;
        let mut max_r = i64::MIN;
        let mut min_c = i64::MAX;
        let mut max_c = i64::MIN;

        for (&key, chunk) in &self.chunks {
            for &local_idx in chunk.elements.keys() {
                let local_r = (local_idx / self.chunk_size) as i64;
                let local_c = (local_idx % self.chunk_size) as i64;
                let actual_r = key.chunk_row * (self.chunk_size as i64) + local_r + 1;
                let actual_c = key.chunk_col * (self.chunk_size as i64) + local_c + 1;
                min_r = min_r.min(actual_r);
                max_r = max_r.max(actual_r);
                min_c = min_c.min(actual_c);
                max_c = max_c.max(actual_c);
            }
        }

        self.min_row = Some(min_r);
        self.max_row = Some(max_r);
        self.min_col = Some(min_c);
        self.max_col = Some(max_c);
        self.bounds_dirty = false;
    }

    fn chunk_coordinate(&self, row: i64, col: i64) -> (ChunkKey2D, usize) {
        let r0 = row - 1;
        let c0 = col - 1;
        let c_row = r0 / (self.chunk_size as i64);
        let c_col = c0 / (self.chunk_size as i64);
        let local_r = (r0 % (self.chunk_size as i64)) as usize;
        let local_c = (c0 % (self.chunk_size as i64)) as usize;
        let local_idx = local_r * self.chunk_size + local_c;
        (
            ChunkKey2D {
                chunk_row: c_row,
                chunk_col: c_col,
            },
            local_idx,
        )
    }
}

impl<T> ChunkedMatrix2D<T> {
    /// 1-based `(row, column)` of every populated cell, sorted by row then column.
    #[must_use]
    pub fn populated_coordinates(&self) -> Vec<(i64, i64)> {
        let cs = self.chunk_size;
        let mut coords: Vec<(i64, i64)> = self
            .chunks
            .iter()
            .flat_map(|(key, chunk)| {
                chunk.elements.keys().map(move |&i| {
                    (
                        (key.chunk_row * cs as i64) + (i / cs) as i64 + 1,
                        (key.chunk_col * cs as i64) + (i % cs) as i64 + 1,
                    )
                })
            })
            .collect();
        coords.sort_unstable();
        coords
    }

    /// Populated cells inside the inclusive row and column ranges, as `(row, column, element)` sorted by position.
    /// Only chunks overlapping the ranges are visited.
    #[must_use]
    pub fn elements_in(
        &self,
        rows: std::ops::RangeInclusive<i64>,
        cols: std::ops::RangeInclusive<i64>,
    ) -> Vec<(i64, i64, &T)> {
        let cs = self.chunk_size as i64;
        let chunk_of = |v: i64| (v.max(1) - 1) / cs;
        let (r0, r1, c0, c1) = (
            chunk_of(*rows.start()),
            chunk_of(*rows.end()),
            chunk_of(*cols.start()),
            chunk_of(*cols.end()),
        );
        let mut out: Vec<(i64, i64, &T)> = self
            .chunks
            .iter()
            .filter(|(k, _)| (r0..=r1).contains(&k.chunk_row) && (c0..=c1).contains(&k.chunk_col))
            .flat_map(|(k, chunk)| {
                chunk.elements.iter().map(move |(&i, e)| {
                    (
                        k.chunk_row * cs + (i as i64 / cs) + 1,
                        k.chunk_col * cs + (i as i64 % cs) + 1,
                        e,
                    )
                })
            })
            .filter(|(r, c, _)| rows.contains(r) && cols.contains(c))
            .collect();
        out.sort_unstable_by_key(|(r, c, _)| (*r, *c));
        out
    }
}
