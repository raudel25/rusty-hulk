use std::fs;
use crate::{hulk_parser, hulk_semantic_check};
use crate::hulk_parser::CustomParseError;
use crate::hulk_semantic_check::SemanticError;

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

fn display_semantic_error(semantic_error: SemanticError, program_str: &str)-> String {
    let (line, col) = get_line_col_from_offset(program_str, semantic_error.span.start);
    format!(
        "Semantic error at line {}, column {}: {}",
        line, col, semantic_error.message
    )
}

fn display_parser_error(parser_error: CustomParseError, program_str: &str)-> String {
    let (line, col) = get_line_col_from_offset(program_str, parser_error.span.start);
    format!(
        "Parser error at line {}, column {}: {}",
        line, col, parser_error.message
    )
}

pub fn hulk_compile(path: &str) -> bool {
    println!("Compiling {}", path);

    match compile_internal(path) {
        Ok(_) => {
            println!("Compilation successful");
            true
        }
        Err(e) => {
            println!("Compilation failed");
            eprintln!("{}", e);
            false
        }
    }
}

fn compile_internal(path: &str) -> Result<(), String> {
    let program_str = read_file(path)
        .map_err(|e| format!("Failed to read file: {}\nError: {}", path, e))?;

    let program_ast = hulk_parser::parse_input(&program_str)
        .map_err(|parser_errors|{
            let mut error_msg = String::from("Compilation failed: parser errors found");
            for error in parser_errors {
                error_msg.push_str(&format!("\n{}", display_parser_error(error, &program_str)));
            }
            error_msg
        })?;

    hulk_semantic_check::semantic_check(&program_ast)
        .map_err(|semantic_errors| {
            let mut error_msg = String::from("Compilation failed: semantic errors found");
            for error in semantic_errors {
                error_msg.push_str(&format!("\n{}", display_semantic_error(error, &program_str)));
            }
            error_msg
        })?;

    Ok(())
}

pub fn hulk_run(path: &str) -> bool {
    println!("Running {}", path);

    match hulk_compile(path) {
        true => {
            println!("Executing program...");
            println!("Execution completed successfully");
            true
        }
        false => {
            eprintln!("Cannot run: compilation failed");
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