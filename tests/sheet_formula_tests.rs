// Copyright (c) 2026 the Sarita project authors
// Sarita Core - Sheet Formula, VM, and Function Library Tests

use std::collections::HashMap;
use std::sync::Arc;

use sarita_core::sheet::coordinate::SheetCoordinate;
use sarita_core::sheet::formula::ast::{BinaryOp, SheetAST, UnaryOp};
use sarita_core::sheet::formula::compiler::FormulaCompiler;
use sarita_core::sheet::formula::context::MapEvaluationContext;
use sarita_core::sheet::formula::lexer::FormulaLexer;
use sarita_core::sheet::formula::parser::FormulaParser;
use sarita_core::sheet::formula::rewriter::FormulaRewriter;
use sarita_core::sheet::formula::token::Token;
use sarita_core::sheet::formula::vm::BytecodeVM;
use sarita_core::sheet::functions::FunctionRegistry;
use sarita_core::sheet::value::SheetValue;

#[test]
fn test_formula_lexer_and_precedence_parsing() {
    let tokens = FormulaLexer::tokenize("10 + 20 * 3 ^ 2").expect("valid token stream");
    assert!(!tokens.is_empty());
    assert!(tokens.contains(&Token::Plus));
    assert!(tokens.contains(&Token::Star));
    assert!(tokens.contains(&Token::Caret));

    let ast = FormulaParser::parse("10 + 20 * 3 ^ 2").expect("valid AST");

    // AST should be (+ 10 (* 20 (^ 3 2)))
    match ast {
        SheetAST::Binary { op, left, right } => {
            assert_eq!(op, BinaryOp::Add);
            assert_eq!(*left, SheetAST::Literal(SheetValue::Number(10.0)));
            match *right {
                SheetAST::Binary {
                    op: op2,
                    left: l2,
                    right: r2,
                } => {
                    assert_eq!(op2, BinaryOp::Multiply);
                    assert_eq!(*l2, SheetAST::Literal(SheetValue::Number(20.0)));
                    assert!(matches!(
                        *r2,
                        SheetAST::Binary {
                            op: BinaryOp::Power,
                            ..
                        }
                    ));
                }
                _ => panic!("Expected multiplication subtree"),
            }
        }
        _ => panic!("Expected top-level addition"),
    }
}

#[test]
fn test_formula_unary_and_string_concatenation() {
    let ast = FormulaParser::parse("-\"Hello\" & \" \" & \"World\"").expect("parsed");

    match ast {
        SheetAST::Binary { op, left, right } => {
            assert_eq!(op, BinaryOp::Concat);
            assert_eq!(*right, SheetAST::Literal(SheetValue::Text("World".into())));
            match *left {
                SheetAST::Binary { op: op2, left: l2, .. } => {
                    assert_eq!(op2, BinaryOp::Concat);
                    match *l2 {
                        SheetAST::Unary { op: uop, child } => {
                            assert_eq!(uop, UnaryOp::Minus);
                            assert_eq!(*child, SheetAST::Literal(SheetValue::Text("Hello".into())));
                        }
                        _ => panic!("Expected unary negation"),
                    }
                }
                _ => panic!("Expected concat"),
            }
        }
        _ => panic!("Expected binary concat"),
    }
}

#[test]
fn test_formula_rewriter_shifts_relative_and_locks_absolute() {
    let ast = SheetAST::Binary {
        op: BinaryOp::Add,
        left: Box::new(SheetAST::Reference(SheetCoordinate::parse("A1").unwrap())),
        right: Box::new(SheetAST::Reference(SheetCoordinate::parse("$B$2").unwrap())),
    };

    let shifted = FormulaRewriter::shifted_for_relative_offset(&ast, 3, 2);

    match shifted {
        SheetAST::Binary { left, right, .. } => {
            assert_eq!(*left, SheetAST::Reference(SheetCoordinate::parse("C4").unwrap()));
            assert_eq!(*right, SheetAST::Reference(SheetCoordinate::parse("$B$2").unwrap()));
        }
        _ => panic!("Expected binary addition"),
    }
}

#[test]
fn test_bytecode_vm_arithmetic_execution() {
    let ast = FormulaParser::parse("(5 + 3) * 2 - 4 / 2").unwrap();
    let bytecode = FormulaCompiler::compile(&ast, None);

    let ctx = MapEvaluationContext::new();
    let registry = Arc::new(FunctionRegistry::default());
    let vm = BytecodeVM::new(registry);

    let res = vm.execute(&bytecode, &ctx, None).expect("successful eval");
    assert_eq!(res, SheetValue::Number(14.0));
}

#[test]
fn test_standard_math_functions() {
    let registry = Arc::new(FunctionRegistry::default());
    let ctx = MapEvaluationContext::new();
    let vm = BytecodeVM::new(registry);

    // SUM
    let ast = FormulaParser::parse("SUM(1, 2, 3, 4, 5)").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Number(15.0));

    // AVERAGE & SQRT & MOD
    let ast = FormulaParser::parse("AVERAGE(10, 20, 30) + SQRT(16) + MOD(10, 3)").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(
        vm.execute(&bc, &ctx, None).unwrap(),
        SheetValue::Number(20.0 + 4.0 + 1.0)
    );
}

#[test]
fn test_standard_logic_functions() {
    let registry = Arc::new(FunctionRegistry::default());
    let ctx = MapEvaluationContext::new();
    let vm = BytecodeVM::new(registry);

    // IF true branch
    let ast = FormulaParser::parse("IF(10 > 5, \"Greater\", \"Lesser\")").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Text("Greater".into()));

    // IFERROR handling
    let ast = FormulaParser::parse("IFERROR(10 / 0, \"Divided by zero\")").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(
        vm.execute(&bc, &ctx, None).unwrap(),
        SheetValue::Text("Divided by zero".into())
    );
}

#[test]
fn test_standard_text_functions() {
    let registry = Arc::new(FunctionRegistry::default());
    let ctx = MapEvaluationContext::new();
    let vm = BytecodeVM::new(registry);

    let ast = FormulaParser::parse("CONCATENATE(UPPER(\"hello\"), \" \", LOWER(\"WORLD\"))").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(
        vm.execute(&bc, &ctx, None).unwrap(),
        SheetValue::Text("HELLO world".into())
    );

    let ast = FormulaParser::parse("MID(\"SaritaTrade\", 7, 5)").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Text("Trade".into()));
}

#[test]
fn test_financial_npv_and_irr() {
    let registry = Arc::new(FunctionRegistry::default());
    let ctx = MapEvaluationContext::new();
    let vm = BytecodeVM::new(registry);

    // NPV(0.1, -100, 60, 60)
    let ast = FormulaParser::parse("NPV(0.1, -100, 60, 60)").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    let npv_val = vm.execute(&bc, &ctx, None).unwrap().as_number().unwrap();
    // -100/1.1 + 60/1.21 + 60/1.331 = -90.909 + 49.5867 + 45.0788 ~ 3.7565
    assert!((npv_val - 3.7565).abs() < 1e-3);

    // IRR takes its cash flows from the first argument only; the second is the guess. So IRR(-100, 110) has one
    // cash flow and is #NUM! (Swift and Excel agree). Cash-flow ranges are covered in resilience_replication_tests.
    let ast = FormulaParser::parse("IRR(-100, 110)").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert!(vm.execute(&bc, &ctx, None).is_err());
}

#[test]
fn test_date_functions() {
    let registry = Arc::new(FunctionRegistry::default());
    let ctx = MapEvaluationContext::new();
    let vm = BytecodeVM::new(registry);

    let ast = FormulaParser::parse("YEAR(DATE(2026, 9, 24))").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Number(2026.0));

    let ast = FormulaParser::parse("MONTH(DATE(2026, 9, 24))").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Number(9.0));
}

#[test]
fn test_lookup_functions() {
    let registry = Arc::new(FunctionRegistry::default());
    let mut values = HashMap::new();
    values.insert(SheetCoordinate::parse("A1").unwrap(), SheetValue::Number(100.0));
    values.insert(SheetCoordinate::parse("A2").unwrap(), SheetValue::Number(200.0));
    values.insert(SheetCoordinate::parse("A3").unwrap(), SheetValue::Number(300.0));
    values.insert(SheetCoordinate::parse("B1").unwrap(), SheetValue::Text("First".into()));
    values.insert(SheetCoordinate::parse("B2").unwrap(), SheetValue::Text("Second".into()));
    values.insert(SheetCoordinate::parse("B3").unwrap(), SheetValue::Text("Third".into()));

    let mut ctx = MapEvaluationContext::new();
    for (k, v) in values {
        ctx.set(k, v);
    }

    let vm = BytecodeVM::new(registry);

    // CHOOSE
    let ast = FormulaParser::parse("CHOOSE(2, \"Alpha\", \"Beta\", \"Gamma\")").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Text("Beta".into()));

    // VLOOKUP 200 in A1:B3 -> col 2 is "Second"
    let ast = FormulaParser::parse("VLOOKUP(200, A1:B3, 2, FALSE)").unwrap();
    let bc = FormulaCompiler::compile(&ast, None);
    assert_eq!(vm.execute(&bc, &ctx, None).unwrap(), SheetValue::Text("Second".into()));
}
