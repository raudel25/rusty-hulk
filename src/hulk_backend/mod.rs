use crate::hulk_ast::Span;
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
