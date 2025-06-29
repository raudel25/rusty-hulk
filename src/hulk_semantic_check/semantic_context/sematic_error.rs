use crate::hulk_ast::Span;

#[derive(Debug, Clone)]
pub struct SemanticError {
    pub message: String,
    pub span: Span,
}

impl SemanticError {
    pub fn new(message: String, span: Span) -> Self {
        Self { message, span }
    }
}
