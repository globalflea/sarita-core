// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Streaming lexical tokenizer converting formula strings into a sequence of tokens.

use super::token::Token;
use crate::sheet::coordinate::SheetCoordinate;
use crate::sheet::error::SheetError;

/// Fast formula tokenizer.
pub struct FormulaLexer;

impl FormulaLexer {
    /// Tokenizes a formula string into a sequence of tokens ending with `Token::Eof`.
    #[rustfmt::skip] // keeps the dense table layout; reflowing pushes it past clippy::too_many_lines
    pub fn tokenize(formula: &str) -> Result<Vec<Token>, SheetError> {
        let mut input = formula.trim();
        if let Some(stripped) = input.strip_prefix('=') {
            input = stripped.trim();
        }

        let mut tokens = Vec::new();
        let chars: Vec<char> = input.chars().collect();
        let len = chars.len();
        let mut i = 0;

        while i < len {
            let c = chars[i];

            if c.is_whitespace() {
                i += 1;
                continue;
            }

            if c == '"' {
                let (tok, next_i) = Self::scan_string(&chars, i)?;
                tokens.push(tok);
                i = next_i;
                continue;
            }

            if c.is_ascii_digit() || (c == '.' && i + 1 < len && chars[i + 1].is_ascii_digit()) {
                let (tok, next_i) = Self::scan_number(&chars, i)?;
                tokens.push(tok);
                i = next_i;
                continue;
            }

            if c == '<' {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(Token::LessThanOrEqual);
                    i += 2;
                    continue;
                }
                if i + 1 < len && chars[i + 1] == '>' {
                    tokens.push(Token::NotEqual);
                    i += 2;
                    continue;
                }
                tokens.push(Token::LessThan);
                i += 1;
                continue;
            }

            if c == '>' {
                if i + 1 < len && chars[i + 1] == '=' {
                    tokens.push(Token::GreaterThanOrEqual);
                    i += 2;
                    continue;
                }
                tokens.push(Token::GreaterThan);
                i += 1;
                continue;
            }

            if c == '!' && i + 1 < len && chars[i + 1] == '=' {
                tokens.push(Token::NotEqual);
                i += 2;
                continue;
            }

            match c {
                '+' => { tokens.push(Token::Plus); i += 1; continue; }
                '-' => { tokens.push(Token::Minus); i += 1; continue; }
                '*' => { tokens.push(Token::Star); i += 1; continue; }
                '/' => { tokens.push(Token::Slash); i += 1; continue; }
                '^' => { tokens.push(Token::Caret); i += 1; continue; }
                '&' => { tokens.push(Token::Ampersand); i += 1; continue; }
                '%' => { tokens.push(Token::Percent); i += 1; continue; }
                '=' => { tokens.push(Token::Equal); i += 1; continue; }
                '(' => { tokens.push(Token::LeftParen); i += 1; continue; }
                ')' => { tokens.push(Token::RightParen); i += 1; continue; }
                ',' => { tokens.push(Token::Comma); i += 1; continue; }
                ':' => { tokens.push(Token::Colon); i += 1; continue; }
                _ => {}
            }

            if c.is_alphabetic() || c == '_' || c == '$' {
                let (tok, next_i) = Self::scan_word(&chars, i);
                tokens.push(tok);
                i = next_i;
                continue;
            }

            return Err(SheetError::ParseError(format!("Unexpected character '{c}' in formula")));
        }

        tokens.push(Token::Eof);
        Ok(tokens)
    }

    fn scan_string(chars: &[char], start: usize) -> Result<(Token, usize), SheetError> {
        let mut i = start + 1;
        let mut s = String::new();
        while i < chars.len() {
            if chars[i] == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    s.push('"');
                    i += 2;
                } else {
                    return Ok((Token::String(s), i + 1));
                }
            } else {
                s.push(chars[i]);
                i += 1;
            }
        }
        Err(SheetError::ParseError("Unclosed string literal in formula".into()))
    }

    fn scan_number(chars: &[char], start: usize) -> Result<(Token, usize), SheetError> {
        let mut i = start;
        let mut has_dot = false;
        let mut s = String::new();

        while i < chars.len() {
            let c = chars[i];
            if c.is_ascii_digit() {
                s.push(c);
                i += 1;
            } else if c == '.' && !has_dot {
                has_dot = true;
                s.push(c);
                i += 1;
            } else {
                break;
            }
        }

        let val: f64 = s
            .parse()
            .map_err(|_| SheetError::ParseError(format!("Invalid number '{s}'")))?;
        Ok((Token::Number(val), i))
    }

    fn scan_word(chars: &[char], start: usize) -> (Token, usize) {
        let mut i = start;
        let mut s = String::new();
        while i < chars.len() {
            let c = chars[i];
            if c.is_alphanumeric() || c == '_' || c == '$' {
                s.push(c);
                i += 1;
            } else {
                break;
            }
        }

        let upper = s.to_ascii_uppercase();
        if upper == "TRUE" {
            return (Token::Boolean(true), i);
        }
        if upper == "FALSE" {
            return (Token::Boolean(false), i);
        }

        if let Some(coord) = SheetCoordinate::parse(&s) {
            return (Token::Coordinate(coord), i);
        }

        (Token::Identifier(upper), i)
    }
}
