use super::Span;

#[derive(Debug, Clone)]
pub enum Args {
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

impl Args {
    pub fn span(&self) -> &Span {
        match self {
            Args::WithType { span, .. } | Args::NoType { span, .. } => span,
        }
    }
}
