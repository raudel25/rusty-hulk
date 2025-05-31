use super::{DecVar, Expr, Span};

#[derive(Debug, Clone)]
pub enum DecType {
    WithInherits {
        name: String,
        args: Vec<DecVar>,
        inherits_name: String,
        inherits_args: Vec<Expr>,
        span: Span,
    },
    NoInherits {
        name: String,
        args: Vec<DecVar>,
        span: Span,
    },
}

impl DecType {
    pub fn span(&self) -> &Span {
        match self {
            DecType::WithInherits { span, .. } | DecType::NoInherits { span, .. } => span,
        }
    }
}
