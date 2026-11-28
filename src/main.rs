mod ast;
mod compiler;
mod interpreter;
mod parser;
mod typecheck;

#[cfg(test)]
mod tests;

use ast::{from_parsed_program, print_ast, Stmt};
use typecheck::typecheck;
use compiler::{compile, execute_jit, print_intermediate_code};
use parser::parse_source;
use std::{env, error::Error, ffi::OsString, fs, io, path::PathBuf};

const USE_COMPILER: bool = false;

fn main() -> Result<(), Box<dyn Error>> {
    println!("Simple Calculator parsing example!");

    let source = read_source()?;
    let parsed_source = parse_source(&source).expect("Syntax Error");
    let mut program = from_parsed_program(parsed_source).expect("AST conversion failed");
    println!("{program:#?}");

    typecheck(&mut program)?;

    print_ast(&program);
    
    if !USE_COMPILER {
        interpreter::interpret(&program);
    } else {
        let ast_tree: Vec<_> = program
            .into_iter()
            .filter_map(|statement| match statement {
                Stmt::Expr(expression) => Some(expression),
                Stmt::Function { .. } | Stmt::Return(_) => None,
            })
            .collect();
        let expression_count = ast_tree.len();
        let compiler_context = compiler::new_compiler_context();
        let module = compile(&compiler_context, ast_tree);
        print_intermediate_code(&module);
        execute_jit(module, expression_count);
    }
    Ok(())
}

fn read_source() -> io::Result<String> {
    read_source_from(env::args_os().nth(1))
}

fn read_source_from(filename: Option<OsString>) -> io::Result<String> {
    let filename = filename.map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/testlang.lang")
    });
    fs::read_to_string(filename)
}
