// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Pratt top-down operator precedence formula parser.

use super::ast::{BinaryOp, SheetAST, UnaryOp};
use super::lexer::FormulaLexer;
use super::token::Token;
use crate::sheet::error::SheetError;
use crate::sheet::range::SheetRange;
use crate::sheet::value::SheetValue;

const PREC_COMPARISON: usize = 10;
const PREC_CONCAT: usize = 20;
const PREC_ADDITIVE: usize = 30;
const PREC_MULTIPLICATIVE: usize = 40;
const PREC_EXPONENTIATION: usize = 50;
const PREC_PREFIX: usize = 60;

/// Formula parser producing a `SheetAST`.
pub struct FormulaParser;

impl FormulaParser {
    /// Parses a formula string into a `SheetAST`.
    pub fn parse(formula: &str) -> Result<SheetAST, SheetError> {
        let tokens = FormulaLexer::tokenize(formula)?;
        let mut cursor = 0;
        let ast = Self::parse_expression(&tokens, &mut cursor, 0)?;
        if cursor < tokens.len() && tokens[cursor] != Token::Eof {
            return Err(SheetError::ParseError(format!(
                "Unexpected token '{}' after formula expression",
                tokens[cursor]
            )));
        }
        Ok(ast)
    }

    fn parse_expression(tokens: &[Token], cursor: &mut usize, min_prec: usize) -> Result<SheetAST, SheetError> {
        if *cursor >= tokens.len() {
            return Err(SheetError::ParseError("Unexpected end of formula".into()));
        }

        let mut left = Self::parse_prefix(tokens, cursor)?;

        while *cursor < tokens.len() {
            let token = &tokens[*cursor];
            if *token == Token::Percent {
                *cursor += 1;
                left = SheetAST::Unary {
                    op: UnaryOp::Percent,
                    child: Box::new(left),
                };
                continue;
            }

            let Some(infix_prec) = Self::infix_precedence(token) else {
                break;
            };
            if infix_prec < min_prec {
                break;
            }

            let op_token = tokens[*cursor].clone();
            *cursor += 1;
            left = Self::parse_infix(left, &op_token, tokens, cursor, infix_prec)?;
        }

        Ok(left)
    }

    fn parse_prefix(tokens: &[Token], cursor: &mut usize) -> Result<SheetAST, SheetError> {
        let token = &tokens[*cursor];
        *cursor += 1;

        match token {
            Token::Number(n) => Ok(SheetAST::Literal(SheetValue::Number(*n))),
            Token::String(s) => Ok(SheetAST::Literal(SheetValue::Text(s.clone()))),
            Token::Boolean(b) => Ok(SheetAST::Literal(SheetValue::Bool(*b))),
            Token::Coordinate(c) => {
                if *cursor < tokens.len() && tokens[*cursor] == Token::Colon {
                    *cursor += 1;
                    if *cursor < tokens.len() {
                        if let Token::Coordinate(end_c) = tokens[*cursor] {
                            *cursor += 1;
                            return Ok(SheetAST::RangeReference(SheetRange::new(*c, end_c)));
                        }
                    }
                    return Err(SheetError::ParseError(
                        "Expected coordinate after ':' in range reference".into(),
                    ));
                }
                Ok(SheetAST::Reference(*c))
            }
            Token::Range(r) => Ok(SheetAST::RangeReference(*r)),
            Token::Identifier(name) => {
                if *cursor < tokens.len() && tokens[*cursor] == Token::LeftParen {
                    *cursor += 1;
                    let args = Self::parse_argument_list(tokens, cursor)?;
                    return Ok(SheetAST::FunctionCall {
                        name: name.clone(),
                        arguments: args,
                    });
                }
                Err(SheetError::Name)
            }
            Token::Plus => {
                let child = Self::parse_expression(tokens, cursor, PREC_PREFIX)?;
                Ok(SheetAST::Unary {
                    op: UnaryOp::Plus,
                    child: Box::new(child),
                })
            }
            Token::Minus => {
                let child = Self::parse_expression(tokens, cursor, PREC_PREFIX)?;
                Ok(SheetAST::Unary {
                    op: UnaryOp::Minus,
                    child: Box::new(child),
                })
            }
            Token::LeftParen => {
                let expr = Self::parse_expression(tokens, cursor, 0)?;
                if *cursor < tokens.len() && tokens[*cursor] == Token::RightParen {
                    *cursor += 1;
                    Ok(expr)
                } else {
                    Err(SheetError::ParseError("Unmatched '(' in formula".into()))
                }
            }
            other => Err(SheetError::ParseError(format!(
                "Unexpected token '{other}' at start of expression"
            ))),
        }
    }

    fn parse_infix(
        left: SheetAST,
        op_token: &Token,
        tokens: &[Token],
        cursor: &mut usize,
        prec: usize,
    ) -> Result<SheetAST, SheetError> {
        let next_min = if *op_token == Token::Caret { prec } else { prec + 1 };
        let right = Self::parse_expression(tokens, cursor, next_min)?;
        let bin_op = Self::binary_op(op_token)
            .ok_or_else(|| SheetError::ParseError(format!("Unsupported infix operator '{op_token}'")))?;
        Ok(SheetAST::Binary {
            op: bin_op,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn parse_argument_list(tokens: &[Token], cursor: &mut usize) -> Result<Vec<SheetAST>, SheetError> {
        let mut args = Vec::new();
        if *cursor < tokens.len() && tokens[*cursor] == Token::RightParen {
            *cursor += 1;
            return Ok(args);
        }

        while *cursor < tokens.len() {
            let arg = Self::parse_expression(tokens, cursor, 0)?;
            args.push(arg);

            if *cursor < tokens.len() && tokens[*cursor] == Token::Comma {
                *cursor += 1;
            } else if *cursor < tokens.len() && tokens[*cursor] == Token::RightParen {
                *cursor += 1;
                break;
            } else {
                return Err(SheetError::ParseError("Expected ',' or ')' in argument list".into()));
            }
        }
        Ok(args)
    }

    fn infix_precedence(token: &Token) -> Option<usize> {
        match token {
            Token::Equal
            | Token::NotEqual
            | Token::LessThan
            | Token::LessThanOrEqual
            | Token::GreaterThan
            | Token::GreaterThanOrEqual => Some(PREC_COMPARISON),
            Token::Ampersand => Some(PREC_CONCAT),
            Token::Plus | Token::Minus => Some(PREC_ADDITIVE),
            Token::Star | Token::Slash => Some(PREC_MULTIPLICATIVE),
            Token::Caret => Some(PREC_EXPONENTIATION),
            _ => None,
        }
    }

    fn binary_op(token: &Token) -> Option<BinaryOp> {
        match token {
            Token::Plus => Some(BinaryOp::Add),
            Token::Minus => Some(BinaryOp::Subtract),
            Token::Star => Some(BinaryOp::Multiply),
            Token::Slash => Some(BinaryOp::Divide),
            Token::Caret => Some(BinaryOp::Power),
            Token::Ampersand => Some(BinaryOp::Concat),
            Token::Equal => Some(BinaryOp::Equal),
            Token::NotEqual => Some(BinaryOp::NotEqual),
            Token::LessThan => Some(BinaryOp::LessThan),
            Token::LessThanOrEqual => Some(BinaryOp::LessThanOrEqual),
            Token::GreaterThan => Some(BinaryOp::GreaterThan),
            Token::GreaterThanOrEqual => Some(BinaryOp::GreaterThanOrEqual),
            _ => None,
        }
    }
}
