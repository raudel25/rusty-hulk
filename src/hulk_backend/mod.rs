use crate::hulk_ast::{ImpType, Span};
use crate::hulk_semantic_check::CheckedProgram;
use std::io::Write;

/// An error raised while executing a program.
#[derive(Debug, Clone)]
pub struct RuntimeError {
    pub message: String,
    pub span: Span,
}

impl RuntimeError {
    pub fn new(message: String, span: Span) -> Self {
        Self { message, span }
    }
}

/// Executes programs that passed the semantic check. The CLI only depends on
/// this trait, so the interpreter can be replaced by a compiler that generates
/// code, runs it and forwards its output to `out`.
pub trait Backend {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError>;
}

/// Integers are shown without decimals: `3`, not `3.0`.
pub fn format_number(n: f64) -> String {
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{}", n)
    }
}

/// Removes the quotes of a string literal and resolves its escapes.
pub fn unescape(literal: &str) -> String {
    let inner = &literal[1..literal.len() - 1];
    let mut result = String::with_capacity(inner.len());
    let mut chars = inner.chars();

    while let Some(c) = chars.next() {
        if c != '\\' {
            result.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => result.push('\n'),
            Some('t') => result.push('\t'),
            Some('r') => result.push('\r'),
            Some(other) => result.push(other),
            None => result.push('\\'),
        }
    }

    result
}

/// The name of an annotated type, as the semantic check names it.
pub fn imp_type_name(imp_type: &ImpType) -> String {
    match imp_type {
        ImpType::Literal { name, .. } => name.clone(),
        ImpType::WithVec { imp_type, .. } => format!("{}[]", imp_type_name(imp_type)),
        ImpType::WithIter { imp_type, .. } => format!("{}*", imp_type_name(imp_type)),
        ImpType::WithFunc {
            args, return_type, ..
        } => format!(
            "({}) -> {}",
            args.iter().map(imp_type_name).collect::<Vec<_>>().join(", "),
            imp_type_name(return_type)
        ),
        ImpType::Error => "Error".to_string(),
    }
}
