// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.
//
// Derived from Redis 7.0, the function stringmatchlen in src/util.c (https://github.com/redis/redis/blob/7.0/src/util.c),
// Copyright (c) 2009-2012, Salvatore Sanfilippo, BSD-3-Clause (LICENSES/redis.txt).
// Changed: rewritten in Rust; `!` and unclosed brackets are handled in another way, and case is never ignored.

//! Unix-style glob pattern matcher supporting `*`, `?`, and `[...]` character classes.

/// A compiled or zero-copy glob pattern matcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glob<'a> {
    pattern: &'a str,
}

impl<'a> Glob<'a> {
    /// Creates a new `Glob` matcher wrapping the given pattern.
    #[must_use]
    pub const fn new(pattern: &'a str) -> Self {
        Self { pattern }
    }

    /// Evaluates if the candidate string matches this glob pattern.
    #[must_use]
    pub fn matches(&self, candidate: &str) -> bool {
        match_glob(self.pattern.as_bytes(), candidate.as_bytes())
    }
}

/// Recursive glob pattern matching engine.
#[must_use]
pub fn match_glob(pattern: &[u8], text: &[u8]) -> bool {
    let mut p_idx = 0;
    let mut t_idx = 0;

    while p_idx < pattern.len() {
        match pattern[p_idx] {
            b'*' => {
                // Collapse consecutive stars
                while p_idx + 1 < pattern.len() && pattern[p_idx + 1] == b'*' {
                    p_idx += 1;
                }
                // If trailing star, matches all remaining text
                if p_idx + 1 == pattern.len() {
                    return true;
                }
                // Try matching the remainder against all suffixes of text
                while t_idx <= text.len() {
                    if match_glob(&pattern[p_idx + 1..], &text[t_idx..]) {
                        return true;
                    }
                    t_idx += 1;
                }
                return false;
            }
            b'?' => {
                if t_idx >= text.len() {
                    return false;
                }
                p_idx += 1;
                t_idx += 1;
            }
            b'[' => {
                if t_idx >= text.len() {
                    return false;
                }
                let (matches_class, next_p) = match_bracket(&pattern[p_idx..], text[t_idx]);
                if !matches_class {
                    return false;
                }
                p_idx += next_p;
                t_idx += 1;
            }
            b'\\' => {
                p_idx += 1;
                if p_idx >= pattern.len() || t_idx >= text.len() || pattern[p_idx] != text[t_idx] {
                    return false;
                }
                p_idx += 1;
                t_idx += 1;
            }
            c => {
                if t_idx >= text.len() || text[t_idx] != c {
                    return false;
                }
                p_idx += 1;
                t_idx += 1;
            }
        }
    }

    t_idx == text.len()
}

fn match_bracket(slice: &[u8], target: u8) -> (bool, usize) {
    if slice.len() < 3 || slice[0] != b'[' {
        return (false, 1);
    }
    let mut idx = 1;
    let inverted = slice[idx] == b'!' || slice[idx] == b'^';
    if inverted {
        idx += 1;
    }

    let mut matched = false;
    let mut closed = false;

    while idx < slice.len() {
        if slice[idx] == b']' {
            closed = true;
            idx += 1;
            break;
        }
        if idx + 2 < slice.len() && slice[idx + 1] == b'-' && slice[idx + 2] != b']' {
            let start = slice[idx];
            let end = slice[idx + 2];
            if target >= start && target <= end {
                matched = true;
            }
            idx += 3;
        } else {
            if slice[idx] == target {
                matched = true;
            }
            idx += 1;
        }
    }

    if !closed {
        return (false, 1);
    }

    let final_match = if inverted { !matched } else { matched };
    (final_match, idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_glob_matching() {
        assert!(Glob::new("*").matches("anything"));
        assert!(Glob::new("fleet:*").matches("fleet:truck1"));
        assert!(!Glob::new("fleet:*").matches("user:truck1"));
        assert!(Glob::new("h?llo").matches("hello"));
        assert!(Glob::new("h[a-e]llo").matches("hello"));
        assert!(!Glob::new("h[!e]llo").matches("hello"));
        assert!(Glob::new("a*b*c").matches("a_middle_b_middle_c"));
    }
}
