// Copyright (c) 2026 the Sarita project authors
// Licensed under the Apache License, Version 2.0.

//! Formula parsing, AST representation, bytecode compilation, and virtual machine evaluation.

pub mod ast;
pub mod bytecode;
pub mod compiler;
pub mod context;
pub mod lexer;
pub mod parser;
pub mod rewriter;
pub mod token;
pub mod vm;

pub use ast::{ASTReferences, BinaryOp, SheetAST, UnaryOp};
pub use bytecode::{BytecodeProgram, Opcode};
pub use compiler::FormulaCompiler;
pub use context::{EvaluationContext, MapEvaluationContext, MatrixEvaluationContext};
pub use lexer::FormulaLexer;
pub use parser::FormulaParser;
pub use rewriter::FormulaRewriter;
pub use token::Token;
pub use vm::BytecodeVM;
