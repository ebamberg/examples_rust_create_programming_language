mod ast;
mod compiler;
mod interpreter;
mod parser;
mod typecheck;

#[cfg(test)]
mod tests;

use ast::builder::from_parsed_program;
use typecheck::typecheck;
use compiler::{compile, execute_jit, print_intermediate_code};
use parser::parse_source;
use std::{env, error::Error, ffi::OsString, fs, path::PathBuf};

const USE_COMPILER: bool = true;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    println!("Simple Calculator parsing example!");

    let filename = input_path(env::args_os().nth(1));
    let source = fs::read_to_string(&filename)?;
    let filename = filename.to_string_lossy();
    let parsed_source = parse_source(&source).map_err(|error| error.with_path(&filename))?;
    let mut program = from_parsed_program(parsed_source)
        .map_err(|error| error.with_path(&filename))?;
    println!("{program:#?}");

    typecheck(&mut program)?;

    ast::printer::print_ast(&program);
    
    if !USE_COMPILER {
        interpreter::interpret(&program);
    } else {
        let compiler_context = compiler::new_compiler_context();
        let module = compile(&compiler_context, program);
        print_intermediate_code(&module);
        execute_jit(module);
    }
    Ok(())
}

#[cfg(test)]
fn read_source_from(filename: Option<OsString>) -> std::io::Result<String> {
    fs::read_to_string(input_path(filename))
}

fn input_path(filename: Option<OsString>) -> PathBuf {
    filename.map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/testlang.lang")
    })
}
