use crate::hulk_ast::Span;

#[derive(Debug, Clone)]
pub struct CustomParseError {
    pub span: Span,
    pub message: String,
}