use crate::{
    ast::{
        builder::{from_parsed_pairs, from_parsed_program},
        model::{Expr, Stmt},
    },
    compiler,
    interpreter,
    parser::parse_source,
};
use std::{ffi::OsString, fs, io::ErrorKind};

#[test]
fn reads_default_example_file() {
    crate::read_source_from(None).expect("default example should be readable");
}

#[test]
fn reads_filename_from_argument() {
    let filename = std::env::temp_dir().join(format!(
        "simple-language-test-input-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after UNIX epoch")
            .as_nanos()
    ));
    let expected = "17+25";
    fs::write(&filename, expected).expect("temporary input file should be created");
    let source = crate::read_source_from(Some(OsString::from(&filename)))
        .expect("argument filename should be readable");
    fs::remove_file(filename).expect("temporary input file should be removed");
    assert_eq!(source, expected);
}

#[test]
fn function_definition_is_converted_to_ast() {
    let parsed = parse_source("fn add(left: int, right: int) -> int { return left + right; }")
        .expect("function definition should parse");
    let program = from_parsed_program(parsed).expect("function AST should be created");

    match &program[0] {
        Stmt::Function { name, params, body, .. } => {
            assert_eq!(name, "add");
            assert_eq!(params, &[("left".to_owned(), crate::ast::model::Type::Int), ("right".to_owned(), crate::ast::model::Type::Int)]);
            match body.as_slice() {
                [Stmt::Return(value)] => {
                    assert!(matches!(&value.expr, Expr::Binary { .. }));
                }
                statements => panic!("expected a single return statement, got {statements:?}"),
            }
        }
        statement => panic!("expected a function statement, got {statement:?}"),
    }
}

#[test]
fn class_definition_is_converted_to_ast() {
    let parsed = parse_source("class Point { x: int; y: int; }")
        .expect("class definition should parse");
    let program = from_parsed_program(parsed).expect("class AST should be created");

    assert!(matches!(
        &program[0],
        Stmt::ClassDef { name, fields }
            if name == "Point" && fields == &[("x".to_owned(), "int".to_owned()), ("y".to_owned(), "int".to_owned())]
    ));
}

#[test]
fn allocates_and_deletes_class_instances_in_both_runtimes() {
    let source = "class Point { x: int; y: int; }; let point = new Point(); delete point; 7";
    let parsed = parse_source(source).expect("class allocation program should parse");
    let mut program = from_parsed_program(parsed).expect("class program AST should be created");
    crate::typecheck::typecheck(&mut program).expect("class allocation should typecheck");

    assert_eq!(interpreter::eval_program(&program), [0, 7]);

    let context = compiler::new_compiler_context();
    let module = compiler::compile(&context, program);
    let results = compiler::execute_jit(module);

    assert_eq!(results.len(), 3);
    assert_eq!(results[1..], [0, 7]);
}

#[test]
fn visitor_builder_matches_expression_ast_builder() {
    for source in [
        "let total: int = 1 + 2 * 3",
        "!(2 < 3) == false",
        "if (true) { add(1, 2) } else { 0 }",
        "while (false) { 1 }; do { 2 } while (false)",
    ] {
        let parsed = parse_source(source).expect("expression source should parse");
        let expected = from_parsed_pairs(parsed).expect("existing AST builder should succeed");
        let parsed = parse_source(source).expect("expression source should parse again");
        let actual = crate::ast::builder::from_parsed_pairs(parsed)
            .expect("visitor AST builder should succeed");

        assert_eq!(
            format!("{actual:#?}"),
            format!("{expected:#?}"),
            "AST builders differ for {source}"
        );
    }
}

#[test]
fn visitor_builder_matches_program_ast_builder() {
    let source = "fn choose(flag: bool, value: int) -> int { return if (flag) { value + 1 } else { value * 2 }; }; choose(true, 4);";
    let parsed = parse_source(source).expect("program source should parse");
    let expected = from_parsed_program(parsed).expect("existing AST builder should succeed");
    let parsed = parse_source(source).expect("program source should parse again");
    let actual = crate::ast::builder::from_parsed_program(parsed)
        .expect("visitor AST builder should succeed");

    assert_eq!(format!("{actual:#?}"), format!("{expected:#?}"));
}

#[test]
fn function_return_type_defaults_to_void_and_accepts_explicit_void() {
    let parsed = parse_source(
        "fn implicit() {}; fn explicit_lower() -> void {}; fn explicit_upper() -> Void {}",
    )
    .expect("void return annotations should parse");
    let mut program = from_parsed_program(parsed).expect("function AST should be created");

    for statement in &program {
        let Stmt::Function { return_type, .. } = statement else {
            panic!("expected a function declaration");
        };
        assert_eq!(*return_type, crate::ast::model::Type::Void);
    }
    crate::typecheck::typecheck(&mut program).expect("void-returning functions should typecheck");
}

#[test]
fn function_return_expressions_must_match_the_declared_type() {
    for source in [
        "fn wrong() -> int { return true; }",
        "fn inferred_void() { return 1; }",
        "fn wrong_implicit() -> int { true; }",
        "fn missing_result() -> int {}",
    ] {
        let parsed = parse_source(source).expect("function source should parse");
        let mut program = from_parsed_program(parsed).expect("function AST should be created");
        assert!(
            crate::typecheck::typecheck(&mut program).is_err(),
            "incompatible return should fail for {source}"
        );
    }
}

#[test]
fn function_conditional_branches_must_match_the_declared_type() {
    let parsed = parse_source(
        "fn choose(flag: bool) -> int { if (flag) { 1 } else { 2 }; }",
    )
    .expect("function with matching branches should parse");
    let mut program = from_parsed_program(parsed).expect("function AST should be created");
    crate::typecheck::typecheck(&mut program)
        .expect("matching conditional branches should typecheck");

    let parsed = parse_source(
        "fn choose(flag: bool) -> int { if (flag) { true } else { false }; }",
    )
    .expect("function with mismatched branches should parse");
    let mut program = from_parsed_program(parsed).expect("function AST should be created");
    assert!(crate::typecheck::typecheck(&mut program).is_err());
}

#[test]
fn variable_type_annotations_are_parsed_and_checked() {
    let parsed = parse_source("let count: int=7; let enabled: bool=true")
        .expect("annotated variables should parse");
    let mut program = from_parsed_program(parsed).expect("annotated variable AST should be created");
    crate::typecheck::typecheck(&mut program).expect("matching annotations should typecheck");

    let parsed = parse_source("let count: int=true").expect("annotated variable should parse");
    let mut program = from_parsed_program(parsed).expect("annotated variable AST should be created");
    assert!(crate::typecheck::typecheck(&mut program).is_err());
}

#[test]
fn interpreter_executes_a_parsed_function_call() {
    let parsed = parse_source(
        "fn add(left: int, right: int) -> int { return left + right; }; add(5, 3);",
    )
    .expect("function program should parse");
    let mut program = from_parsed_program(parsed).expect("function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("function program should typecheck");

    assert_eq!(interpreter::eval_program(&program), [8]);
}

#[test]
fn interpreter_executes_a_nested_local_function() {
    let source = "fn outer(value: int) -> int { fn add_local(amount: int) -> int { return value + amount; }; return add_local(4); }; outer(3);";
    let parsed = parse_source(source).expect("nested function program should parse");
    let mut program = from_parsed_program(parsed).expect("nested function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("nested function program should typecheck");

    assert_eq!(interpreter::eval_program(&program), [7]);
}

#[test]
fn local_function_can_call_a_later_declared_local_function() {
    let source = "fn outer(value: int) -> int { fn first(input: int) -> int { return second(input); }; fn second(input: int) -> int { return input + 1; }; return first(value); }; outer(4);";
    let parsed = parse_source(source).expect("nested function program should parse");
    let mut program = from_parsed_program(parsed).expect("nested function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("nested function program should typecheck");

    assert_eq!(interpreter::eval_program(&program), [5]);
}

#[test]
fn local_function_can_call_itself_recursively() {
    let source = "fn outer(value: int) -> int { fn factorial(n: int) -> int { if (n == 0) { 1 } else { n * factorial(n - 1) }; }; return factorial(value); }; outer(5);";
    let parsed = parse_source(source).expect("recursive function program should parse");
    let mut program = from_parsed_program(parsed).expect("recursive function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("recursive function program should typecheck");

    assert_eq!(interpreter::eval_program(&program), [120]);
}

#[test]
fn compiler_executes_a_capturing_local_function() {
    let source = "fn outer(value: int) -> int { fn add_local(amount: int) -> int { return value + amount; }; return add_local(4); }; outer(3);";
    let parsed = parse_source(source).expect("nested function program should parse");
    let mut program = from_parsed_program(parsed).expect("nested function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("nested function program should typecheck");
    let context = compiler::new_compiler_context();
    let module = compiler::compile(&context, program);

    assert_eq!(compiler::execute_jit(module), [7]);
}

#[test]
fn compiler_mangles_same_named_functions_by_scope() {
    let source = "fn left(value: int) -> int { fn helper(amount: int) -> int { return value + amount; }; return helper(2); }; fn right(value: int) -> int { fn helper(amount: int) -> int { return value * amount; }; return helper(3); }; left(5) + right(4);";
    let parsed = parse_source(source).expect("function program should parse");
    let mut program = from_parsed_program(parsed).expect("function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("function program should typecheck");
    let context = compiler::new_compiler_context();
    let module = compiler::compile(&context, program);
    let ir = module.print_to_string().to_string();

    assert!(ir.contains("@left.helper"));
    assert!(ir.contains("@right.helper"));
    assert_eq!(compiler::execute_jit(module), [19]);
}

#[test]
fn compiler_executes_a_local_call_to_a_later_declaration() {
    let source = "fn outer(value: int) -> int { fn first(input: int) -> int { return second(input); }; fn second(input: int) -> int { return input + 1; }; return first(value); }; outer(4);";
    let parsed = parse_source(source).expect("nested function program should parse");
    let mut program = from_parsed_program(parsed).expect("nested function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("nested function program should typecheck");
    let context = compiler::new_compiler_context();
    let module = compiler::compile(&context, program);

    assert_eq!(compiler::execute_jit(module), [5]);
}

#[test]
fn compiler_executes_recursive_local_function_calls() {
    let source = "fn outer(value: int) -> int { fn factorial(n: int) -> int { if (n == 0) { 1 } else { n * factorial(n - 1) }; }; return factorial(value); }; outer(5);";
    let parsed = parse_source(source).expect("recursive function program should parse");
    let mut program = from_parsed_program(parsed).expect("recursive function AST should be created");
    crate::typecheck::typecheck(&mut program).expect("recursive function program should typecheck");
    let context = compiler::new_compiler_context();
    let module = compiler::compile(&context, program);

    assert_eq!(compiler::execute_jit(module), [120]);
}

#[test]
fn default_program_executes_every_expression() {
    let source = "3*4+6/3;\n10-4*2";
    let parsed = parse_source(&source).expect("default example should parse");
    let ast = from_parsed_pairs(parsed).expect("default example should convert to an AST");
    let context = compiler::new_compiler_context();
    let program = ast.into_iter().map(Stmt::Expr).collect();
    let module = compiler::compile(&context, program);

    let results = compiler::execute_jit(module);

    assert_eq!(results, [14, 2]);
}

#[test]
fn missing_filename_returns_not_found() {
    let filename = std::env::temp_dir().join(format!(
        "simple-language-test-missing-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after UNIX epoch")
            .as_nanos()
    ));
    let error = crate::read_source_from(Some(filename.into_os_string()))
        .expect_err("missing filename should return an error");
    assert_eq!(error.kind(), ErrorKind::NotFound);
}

#[cfg(unix)]
#[test]
fn unreadable_file_returns_permission_denied() {
    use std::os::unix::fs::PermissionsExt;

    let filename = std::env::temp_dir().join(format!(
        "simple-language-test-unreadable-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock should be after UNIX epoch")
            .as_nanos()
    ));
    fs::write(&filename, "1").expect("temporary file should be created");
    fs::set_permissions(&filename, fs::Permissions::from_mode(0o000))
        .expect("temporary file should become unreadable");

    let result = crate::read_source_from(Some(OsString::from(&filename)));
    fs::set_permissions(&filename, fs::Permissions::from_mode(0o600))
        .expect("temporary file permissions should be restored");
    fs::remove_file(filename).expect("temporary file should be removed");

    match result {
        Err(error) => assert_eq!(error.kind(), ErrorKind::PermissionDenied),
        Ok(_) => eprintln!("Permission check skipped: this process can read mode-000 files"),
    }
}

fn eval(source: &str) -> i32 {
    let parsed = parse_source(source).expect("source should parse");
    let ast = from_parsed_pairs(parsed).expect("AST conversion should succeed");
    assert_eq!(ast.len(), 1, "expected one expression");
    let mut scope = interpreter::Scope::default();
    interpreter::eval_expressions(&ast[0], &mut scope)
}

fn eval_program(source: &str) -> Vec<i32> {
    let parsed = parse_source(source).expect("source should parse");
    let ast = from_parsed_pairs(parsed).expect("AST conversion should succeed");
    let mut scope = interpreter::Scope::default();
    ast.iter()
        .map(|node| interpreter::eval_expressions(node, &mut scope))
        .collect()
}

#[test]
fn test_addition() {
    assert_eq!(eval("1 + 2"), 3);
}

#[test]
fn test_subtraction() {
    assert_eq!(eval("5 - 3"), 2);
}

#[test]
fn test_combined() {
    assert_eq!(eval("1 + 2 - 3"), 0);
}

#[test]
fn test_multiplication_precedence() {
    assert_eq!(eval("2+3*4"), 14);
}

#[test]
fn parses_assignment_into_ast() {
    let parsed = parse_source("let a=1").expect("assignment should parse");
    let ast = from_parsed_pairs(parsed).expect("assignment should convert to an AST");

    assert_eq!(ast.len(), 1);
    match &ast[0].expr {
        crate::ast::model::Expr::Assignment { name, value } => {
            assert_eq!(name, "a");
            assert!(matches!(&value.expr, crate::ast::model::Expr::Int(1)));
        }
        node => panic!("expected assignment node, got {node:?}"),
    }
}

#[test]
fn interpreter_resolves_variables_in_expressions_and_assignments() {
    assert_eq!(eval_program("let a=3; let b=a*2; b+a"), [3, 6, 9]);
}

#[test]
fn interpreter_executes_variable_assignment_program() {
    let source = "let a=1;\nlet b=a*2;\nb;";

    assert_eq!(eval_program(source), [1, 2, 2]);
}

#[test]
fn comparison_result_can_be_assigned_to_a_variable() {
    assert_eq!(eval_program("let a=3; let below=a<10; below"), [3, 1, 1]);
}

#[test]
fn boolean_literal_can_be_assigned_to_a_variable() {
    assert_eq!(eval_program("let enabled=true; enabled; let disabled=false; disabled"), [1, 1, 0, 0]);
}

#[test]
fn conditional_executes_the_matching_block_with_or_without_else() {
    let with_else = eval_program(
        "let a=3; if (a<10) { let result=7; result; } else { 4; }",
    );
    let without_else = eval_program("let a=3; if (a>10) { 8; }");

    assert_eq!(with_else, [3, 7]);
    assert_eq!(without_else, [3, 0]);
}

#[test]
fn while_and_do_while_execute_in_interpreter_and_jit() {
    let programs = [
        "let x=0; while (x<5) { let x=x+1; }; x",
        "let x=0; do { let x=x+1; } while (x<5); x",
    ];

    for source in programs {
        let parsed = parse_source(source).expect("loop program should parse");
        let mut program = from_parsed_program(parsed).expect("loop AST should be created");
        crate::typecheck::typecheck(&mut program).expect("loop program should typecheck");
        let Stmt::Expr(loop_expression) = &program[1] else {
            panic!("expected a loop expression");
        };
        assert_eq!(loop_expression.ty, crate::ast::model::Type::Void);
        assert_eq!(interpreter::eval_program(&program), [0, 0, 5]);

        let context = compiler::new_compiler_context();
        let module = compiler::compile(&context, program);
        assert_eq!(compiler::execute_jit(module), [0, 0, 5]);
    }
}

#[test]
fn conditional_compares_boolean_variables_with_true() {
    let equal_true = eval_program(
        "let a=true;\nif (a==true) {\n    let b=2;\n} else {\n    let b=4;\n};\nb;",
    );
    let not_equal_true = eval_program(
        "let a=true;\nif (a!=true) {\n    let b=2;\n} else {\n    let b=4;\n};\nb;",
    );

    assert_eq!(equal_true, [1, 2, 2]);
    assert_eq!(not_equal_true, [1, 4, 4]);
}

#[test]
fn conditional_accepts_truthy_and_negated_variables() {
    let truthy = eval_program("let a=true; if (a) { 2; } else { 4; }");
    let negated_false = eval_program("let a=false; if (!a) { 2; } else { 4; }");

    assert_eq!(truthy, [1, 2]);
    assert_eq!(negated_false, [0, 2]);
}

#[test]
fn conditional_compares_negated_variable_to_integer() {
    let source = "let a=20;\nif (!a<10) {\n    let b=2;\n} else {\n    let b=4;\n};\nb;";
    let interpreter_results = eval_program(source);

    let parsed = parse_source(source).expect("program should parse");
    let ast = from_parsed_pairs(parsed).expect("program should convert to an AST");
    let context = compiler::new_compiler_context();
    let program = ast.into_iter().map(Stmt::Expr).collect();
    let module = compiler::compile(&context, program);
    let jit_results = compiler::execute_jit(module);

    assert_eq!(interpreter_results, [20, 2, 2]);
    assert_eq!(jit_results, [20, 2, 2]);
}

#[test]
fn jit_evaluates_comparison_assignment() {
    let parsed = parse_source("let a=3; let below=a<10; below")
        .expect("program should parse");
    let ast = from_parsed_pairs(parsed).expect("program should convert to an AST");
    let context = compiler::new_compiler_context();
    let program = ast.into_iter().map(Stmt::Expr).collect();
    let module = compiler::compile(&context, program);

    assert_eq!(compiler::execute_jit(module), [3, 1, 1]);
}

#[test]
fn jit_executes_conditional_block() {
    let parsed = parse_source("let a=3; if (a<10) { 7; } else { 4; }")
        .expect("program should parse");
    let ast = from_parsed_pairs(parsed).expect("program should convert to an AST");
    let context = compiler::new_compiler_context();
    let program = ast.into_iter().map(Stmt::Expr).collect();
    let module = compiler::compile(&context, program);

    assert_eq!(compiler::execute_jit(module), [3, 7]);
}

#[test]
fn jit_executes_truthy_and_negated_conditions() {
    let parsed = parse_source("let a=false; if (!a) { 2; } else { 4; }")
        .expect("program should parse");
    let ast = from_parsed_pairs(parsed).expect("program should convert to an AST");
    let context = compiler::new_compiler_context();
    let program = ast.into_iter().map(Stmt::Expr).collect();
    let module = compiler::compile(&context, program);

    assert_eq!(compiler::execute_jit(module), [0, 2]);
}

#[test]
fn jit_resolves_variables_across_statements() {
    let parsed = parse_source("let a=3; let b=a*2; b+a").expect("program should parse");
    let ast = from_parsed_pairs(parsed).expect("program should convert to an AST");
    let context = compiler::new_compiler_context();
    let program = ast.into_iter().map(Stmt::Expr).collect();
    let module = compiler::compile(&context, program);

    let results = compiler::execute_jit(module);

    assert_eq!(results, [3, 6, 9]);
}

#[test]
fn parsed_integer_and_boolean_expressions_have_concrete_types() {
    let integer = parse_source("42").expect("integer should parse");
    let integer_ast = from_parsed_pairs(integer).expect("integer AST should be created");

    assert_eq!(integer_ast.len(), 1);
    assert!(matches!(integer_ast[0].ty, crate::ast::model::Type::Int));
    assert!(matches!(integer_ast[0].expr, crate::ast::model::Expr::Int(42)));

    let boolean = parse_source("true").expect("boolean should parse");
    let boolean_ast = from_parsed_pairs(boolean).expect("boolean AST should be created");

    assert_eq!(boolean_ast.len(), 1);
    assert!(matches!(boolean_ast[0].ty, crate::ast::model::Type::Bool));
    assert!(matches!(boolean_ast[0].expr, crate::ast::model::Expr::Bool(true)));
}

#[test]
fn parsed_composite_expressions_are_unknown() {
    let parsed = parse_source("1+2").expect("binary expression should parse");
    let ast = from_parsed_pairs(parsed).expect("binary expression AST should be created");

    assert_eq!(ast.len(), 1);
    assert!(matches!(ast[0].ty, crate::ast::model::Type::Unknown));

    match &ast[0].expr {
        crate::ast::model::Expr::Binary { left, right, .. } => {
            assert!(matches!(left.ty, crate::ast::model::Type::Int));
            assert!(matches!(right.ty, crate::ast::model::Type::Int));
        }
        expr => panic!("expected binary expression, got {expr:?}"),
    }
}

#[test]
fn parsed_assignment_and_variable_expressions_are_unknown() {
    let assignment = parse_source("let a=1")
        .expect("assignment should parse");
    let assignment_ast = from_parsed_pairs(assignment)
        .expect("assignment AST should be created");

    assert_eq!(assignment_ast.len(), 1);
    assert!(matches!(assignment_ast[0].ty, crate::ast::model::Type::Unknown));

    match &assignment_ast[0].expr {
        crate::ast::model::Expr::Assignment { value, .. } => {
            assert!(matches!(value.ty, crate::ast::model::Type::Int));
            assert!(matches!(value.expr, crate::ast::model::Expr::Int(1)));
        }
        expr => panic!("expected assignment expression, got {expr:?}"),
    }

    let variable = parse_source("a").expect("variable should parse");
    let variable_ast = from_parsed_pairs(variable)
        .expect("variable AST should be created");

    assert_eq!(variable_ast.len(), 1);
    assert!(matches!(variable_ast[0].ty, crate::ast::model::Type::Unknown));
    assert!(matches!(
        variable_ast[0].expr,
        crate::ast::model::Expr::Variable(ref name) if name == "a"
    ));
}
