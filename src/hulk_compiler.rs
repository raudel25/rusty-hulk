use std::fs;
use crate::hulk_ast::{Node, Span};
use crate::hulk_backend::Backend;
use crate::hulk_interpreter::Interpreter;
use crate::hulk_semantic_check::CheckedProgram;
use crate::{hulk_parser, hulk_semantic_check};

fn read_file(path: &str) -> Result<String, std::io::Error> {
    std::fs::read_to_string(path)
}

fn get_line_col_from_offset(content: &str, offset: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;

    for (i, ch) in content.char_indices() {
        if i >= offset {
            break;
        }

        if ch == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }

    (line, col)
}

/// Formats an error with its position, as the CLI shows it.
pub fn display_error(kind: &str, message: &str, span: &Span, program_str: &str) -> String {
    let (line, col) = get_line_col_from_offset(program_str, span.start);
    format!("{} error at line {}, column {}: {}", kind, line, col, message)
}

/// The backend that executes programs. Replacing the interpreter with a
/// compiler only needs changing this function.
fn backend() -> Box<dyn Backend> {
    Box::new(Interpreter)
}

pub fn hulk_compile(path: &str) -> bool {
    println!("Compiling {}", path);

    let result = parse(path).and_then(|(program_str, program_ast)| {
        check(&program_str, &program_ast).map(|_| ())
    });

    match result {
        Ok(()) => {
            println!("Compilation successful");
            true
        }
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

/// Reads and parses a program, returning its source and AST.
fn parse(path: &str) -> Result<(String, Vec<Node>), String> {
    let program_str = read_file(path)
        .map_err(|e| format!("Failed to read file: {}\nError: {}", path, e))?;

    let program_ast = hulk_parser::parse_input(&program_str)
        .map_err(|parser_errors|{
            let mut error_msg = String::from("Compilation failed: parser errors found");
            for error in parser_errors {
                error_msg.push_str(&format!("\n{}", display_error("Parser", &error.message, &error.span, &program_str)));
            }
            error_msg
        })?;

    Ok((program_str, program_ast))
}

/// Type checks a parsed program.
fn check<'a>(program_str: &str, program_ast: &'a Vec<Node>) -> Result<CheckedProgram<'a>, String> {
    hulk_semantic_check::check(program_ast)
        .map_err(|semantic_errors| {
            let mut error_msg = String::from("Compilation failed: semantic errors found");
            for error in semantic_errors {
                error_msg.push_str(&format!("\n{}", display_error("Semantic", &error.message, &error.span, program_str)));
            }
            error_msg
        })
}

pub fn hulk_run(path: &str) -> bool {
    let result = parse(path).and_then(|(program_str, program_ast)| {
        let checked = check(&program_str, &program_ast)?;

        backend()
            .execute(&checked, &mut std::io::stdout())
            .map_err(|error| display_error("Runtime", &error.message, &error.span, &program_str))
    });

    match result {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

pub fn hulk_help() {
    match read_help_file("help/main.txt") {
        Ok(content) => print!("{}", content),
        Err(_) => {
            // Fallback en caso de que no se pueda leer el archivo
            println!("HULK Language Compiler and Interpreter");
            println!("Use 'hulk --help <command>' for specific command help");
        }
    }
}

pub fn hulk_help_command(command: &str) -> bool {
    let help_file = format!("help/{}.txt", command);

    match read_help_file(&help_file) {
        Ok(content) => {
            print!("{}", content);
            true
        }
        Err(_) => {
            eprintln!("Unknown command: {}", command);
            eprintln!("Use 'hulk --help' to see all available commands");
            false
        }
    }
}

fn read_help_file(path: &str) -> Result<String, std::io::Error> {
    fs::read_to_string(path)
}

pub fn hulk_help_embedded() {
    const MAIN_HELP: &str = include_str!("../help/main.txt");
    print!("{}", MAIN_HELP);
}

pub fn hulk_help_command_embedded(command: &str) -> bool {
    let content = match command {
        "compile" => include_str!("../help/compile.txt"),
        "run" => include_str!("../help/run.txt"),
        _ => {
            eprintln!("Unknown command: {}", command);
            eprintln!("Use 'hulk --help' to see all available commands");
            return false;
        }
    };

    print!("{}", content);
    true
}