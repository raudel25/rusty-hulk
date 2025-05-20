use super::Span;

#[derive(Debug, Clone)]
pub enum DecVar {
    WithType {
        name: String,
        type_v: String,
        span: Span,
    },
    NoType {
        name: String,
        span: Span,
    },
}

impl DecVar {
    pub fn span(&self) -> &Span {
        match self {
            DecVar::WithType { span, .. } | DecVar::NoType { span, .. } => span,
        }
    }
}
