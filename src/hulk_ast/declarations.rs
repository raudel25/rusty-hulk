use super::{Expr, Span};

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

#[derive(Debug, Clone)]
pub enum DecProtocol {
    WithExtends {
        name: String,
        extends_name: String,
        span: Span,
    },
    NoExtends {
        name: String,
        span: Span,
    },
}

impl DecProtocol {
    pub fn span(&self) -> &Span {
        match self {
            DecProtocol::WithExtends { span, .. } | DecProtocol::NoExtends { span, .. } => span,
        }
    }
}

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
