use crate::hulk_ast::{Node, Span};
use std::path::{Path, PathBuf};
use crate::hulk_backend::Backend;
use crate::hulk_cil::CilBackend;
use crate::hulk_interpreter::Interpreter;
use crate::hulk_mips::MipsBackend;
use crate::hulk_native::{NativeBackend, Target};
use crate::hulk_fmt::{FormatError, Indent};
use crate::hulk_semantic_check::CheckedProgram;
use crate::{hulk_cil, hulk_fmt, hulk_parser, hulk_semantic_check};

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

/// An error as the CLI shows it: the message and the line of the source with
/// the span underlined.
///
/// ```text
/// Runtime error at line 2, column 11: Cannot cast Number to String
///   |
/// 2 |     print(x as String);
///   |           ^^^^^^^^^^^
/// ```
pub fn display_error_in_source(kind: &str, message: &str, span: &Span, program_str: &str) -> String {
    format!(
        "{}\n{}",
        display_error(kind, message, span, program_str),
        source_context(program_str, span)
    )
}

fn source_context(source: &str, span: &Span) -> String {
    let (line, column) = get_line_col_from_offset(source, span.start);
    let text = source.lines().nth(line - 1).unwrap_or("");

    // The same whitespace as the line before the span, so tabs line up.
    let indent: String = text
        .chars()
        .take(column - 1)
        .map(|c| if c == '\t' { '\t' } else { ' ' })
        .collect();
    let start = span.start.min(source.len());
    let end = span.end.clamp(start, source.len());
    let length = source[start..end].chars().take_while(|c| *c != '\n').count();
    let available = text.chars().count().saturating_sub(column - 1);
    let width = length.min(available).max(1);

    let gutter = " ".repeat(line.to_string().len());
    format!(
        "{} |\n{} | {}\n{} | {}{}",
        gutter,
        line,
        text,
        gutter,
        indent,
        "^".repeat(width)
    )
}

/// The backends `hulk run` can use; the first one is the default. Native
/// compiles the program for this machine, or falls back to the CIL when it
/// cannot; the CIL compiles it and runs it in its virtual machine; the
/// interpreter, the reference of the tests, walks the AST; MIPS compiles it
/// to assembly and runs it with SPIM.
pub const BACKENDS: [&str; 6] = ["native", "cil", "interpreter", "mips", "arm64", "x86-64"];

fn backend(name: &str) -> Option<Box<dyn Backend>> {
    match name {
        "native" => match Target::host().filter(|target| target.available()) {
            Some(target) => Some(Box::new(NativeBackend::new(target))),
            None => Some(Box::new(CilBackend::default())),
        },
        "cil" => Some(Box::new(CilBackend::default())),
        "interpreter" => Some(Box::new(Interpreter)),
        "mips" => Some(Box::new(MipsBackend::default())),
        "arm64" => Some(Box::new(NativeBackend::new(Target::Arm64MacOs))),
        "x86-64" => Some(Box::new(NativeBackend::new(Target::x86_64()?))),
        _ => None,
    }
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
                error_msg.push_str(&format!("\n{}", display_error_in_source("Parser", &error.message, &error.span, &program_str)));
            }
            error_msg
        })?;

    Ok((program_str, program_ast))
}

/// Type checks a parsed program.
fn check(program_str: &str, program_ast: &Vec<Node>) -> Result<CheckedProgram, String> {
    hulk_semantic_check::check(program_ast)
        .map_err(|semantic_errors| {
            let mut error_msg = String::from("Compilation failed: semantic errors found");
            for error in semantic_errors {
                error_msg.push_str(&format!("\n{}", display_error_in_source("Semantic", &error.message, &error.span, program_str)));
            }
            error_msg
        })
}

/// Prints the CIL of a program.
pub fn hulk_cil(path: &str) -> bool {
    let result = parse(path).and_then(|(program_str, program_ast)| {
        let checked = check(&program_str, &program_ast)?;
        print!("{}", hulk_cil::compile(&checked));
        Ok(())
    });

    match result {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

/// Prints the MIPS assembly of a program.
pub fn hulk_mips(path: &str) -> bool {
    let result = parse(path).and_then(|(program_str, program_ast)| {
        let checked = check(&program_str, &program_ast)?;
        print!("{}", crate::hulk_mips::generate(&checked));
        Ok(())
    });

    match result {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

/// The native target called `name` (`arm64` or `x86-64`), or the machine's.
fn native_target(name: Option<&str>) -> Result<Target, String> {
    match name {
        Some("arm64") => Ok(Target::Arm64MacOs),
        Some("x86-64") => Target::x86_64().ok_or_else(|| "x86-64 is not supported on this system".to_string()),
        Some(other) => Err(format!("Unknown target '{}'. Available targets: arm64, x86-64", other)),
        None => Target::host().ok_or_else(|| "This machine has no native target".to_string()),
    }
}

/// Compiles a program into a native executable at `output`, or the name of
/// the file without its extension.
pub fn hulk_build(path: &str, output: Option<&str>) -> bool {
    let result = native_target(None).and_then(|target| {
        let (program_str, program_ast) = parse(path)?;
        let checked = check(&program_str, &program_ast)?;
        let output = output.map(PathBuf::from).unwrap_or_else(|| Path::new(path).with_extension(""));
        NativeBackend::new(target).build(&checked, Some(&program_str), &output)?;
        println!("Built {}", output.display());
        Ok(())
    });

    match result {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

/// Prints the native assembly of a program for `target`, or the machine's.
pub fn hulk_asm(path: &str, target: Option<&str>) -> bool {
    let result = native_target(target).and_then(|target| {
        let (program_str, program_ast) = parse(path)?;
        let checked = check(&program_str, &program_ast)?;
        print!("{}", NativeBackend::new(target).generate(&checked, Some(&program_str)));
        Ok(())
    });

    match result {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

/// Formats programs in place, or with `check` only reports the ones that are
/// not formatted.
pub fn hulk_fmt(paths: &[&str], check: bool, indent: &Indent) -> bool {
    let mut ok = true;

    for path in paths {
        let result = read_file(path)
            .map_err(|e| format!("Failed to read file: {}\nError: {}", path, e))
            .and_then(|source| {
                let formatted = hulk_fmt::format_with(&source, indent).map_err(|error| match error {
                    FormatError::Parse(errors) => {
                        let mut error_msg = format!("Cannot format {}: parser errors found", path);
                        for error in errors {
                            error_msg.push_str(&format!("\n{}", display_error_in_source("Parser", &error.message, &error.span, &source)));
                        }
                        error_msg
                    }
                    FormatError::Internal(message) => format!("Cannot format {}: {}", path, message),
                })?;
                if formatted == source {
                    Ok(true)
                } else if check {
                    println!("{} is not formatted", path);
                    Ok(false)
                } else {
                    std::fs::write(path, formatted)
                        .map(|_| true)
                        .map_err(|e| format!("Failed to write file: {}\nError: {}", path, e))
                }
            });

        match result {
            Ok(formatted) => ok &= formatted,
            Err(e) => {
                eprintln!("{}", e);
                ok = false;
            }
        }
    }

    ok
}

/// Runs a program with the backend called `backend_name`.
pub fn hulk_run(path: &str, backend_name: &str) -> bool {
    let Some(backend) = backend(backend_name) else {
        eprintln!("Error: Unknown backend '{}'", backend_name);
        eprintln!("Available backends: {}", BACKENDS.join(", "));
        return false;
    };

    let result = parse(path).and_then(|(program_str, program_ast)| {
        let checked = check(&program_str, &program_ast)?;

        backend
            .execute(&checked, &mut std::io::stdout())
            .map_err(|error| display_error_in_source("Runtime", &error.message, &error.span, &program_str))
    });

    match result {
        Ok(()) => true,
        Err(e) => {
            eprintln!("{}", e);
            false
        }
    }
}

/// The help texts are embedded, so they work from any directory.
pub const MAIN_HELP: &str = include_str!("../help/main.txt");

pub fn hulk_help() {
    print!("{}", MAIN_HELP);
}

pub fn hulk_help_command(command: &str) -> bool {
    let content = match command {
        "compile" => include_str!("../help/compile.txt"),
        "run" => include_str!("../help/run.txt"),
        "cil" => include_str!("../help/cil.txt"),
        "mips" => include_str!("../help/mips.txt"),
        "build" => include_str!("../help/build.txt"),
        "asm" => include_str!("../help/asm.txt"),
        "lsp" => include_str!("../help/lsp.txt"),
        "fmt" => include_str!("../help/fmt.txt"),
        _ => {
            eprintln!("Unknown command: {}", command);
            eprintln!("Use 'hulk --help' to see all available commands");
            return false;
        }
    };

    print!("{}", content);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_underline_their_span() {
        let source = "let x: Object = 1 in\n    print(x as String);\n";
        let span = Span::new(31, 42);

        assert_eq!(
            display_error_in_source("Runtime", "Cannot cast Number to String", &span, source),
            "Runtime error at line 2, column 11: Cannot cast Number to String\n  |\n2 |     print(x as String);\n  |           ^^^^^^^^^^^"
        );
    }

    #[test]
    fn spans_over_several_lines_underline_the_first() {
        let source = "{\n\tprint(1 +\n  2);\n};";
        let span = Span::new(3, 18);

        assert_eq!(source_context(source, &span), "  |\n2 | \tprint(1 +\n  | \t^^^^^^^^^");
    }
}
