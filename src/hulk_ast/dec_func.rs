use super::{DecVar, Span};

#[derive(Debug, Clone)]
pub enum DecFunc {
    WithType {
        name: String,
        args: Vec<DecVar>,
        type_v: String,
        span: Span,
    },
    NoType {
        name: String,
        args: Vec<DecVar>,
        span: Span,
    },
}

impl DecFunc {
    pub fn span(&self) -> &Span {
        match self {
            DecFunc::WithType { span, .. } | DecFunc::NoType { span, .. } => span,
        }
    }
}
