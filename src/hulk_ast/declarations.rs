use super::{Error, Expr, Span};

#[derive(Debug, Clone)]
pub enum DecVar {
    WithType {
        name: String,
        type_v: ImpType,
        span: Span,
    },
    NoType {
        name: String,
        span: Span,
    },
    Error,
}

impl DecVar {
    pub fn span(&self) -> Span {
        match self {
            DecVar::WithType { span, .. } | DecVar::NoType { span, .. } => span.clone(),
            _ => Span::default(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            DecVar::WithType { name, .. } | DecVar::NoType { name, .. } => name.clone(),
            _ => "".to_string(),
        }
    }
}

impl Error for DecVar {
    fn error() -> Self {
        DecVar::Error
    }
}

#[derive(Debug, Clone)]
pub enum ImpType {
    WithVec {
        imp_type: Box<ImpType>,
        span: Span,
    },
    WithIter {
        imp_type: Box<ImpType>,
        span: Span,
    },
    Literal {
        name: String,
        span: Span,
    },
    WithFunc {
        args: Vec<ImpType>,
        return_type: Box<ImpType>,
        span: Span,
    },
    Error,
}

impl ImpType {
    pub fn span(&self) -> Span {
        match self {
            ImpType::WithIter { span, .. }
            | ImpType::WithVec { span, .. }
            | ImpType::WithFunc { span, .. }
            | ImpType::Literal { span, .. } => span.clone(),
            _ => Span::default(),
        }
    }
}

impl Error for ImpType {
    fn error() -> Self {
        ImpType::Error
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

    pub fn name(&self) -> &String {
        match self {
            DecType::WithInherits { name, .. } | DecType::NoInherits { name, .. } => name,
        }
    }

    pub fn agrs(&self) -> &Vec<DecVar> {
        match self {
            DecType::WithInherits { args, .. } | DecType::NoInherits { args, .. } => args,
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

    pub fn name(&self) -> &String {
        match self {
            DecProtocol::WithExtends { name, .. } | DecProtocol::NoExtends { name, .. } => name,
        }
    }
}

#[derive(Debug, Clone)]
pub enum DecFunc {
    WithType {
        name: String,
        args: Vec<DecVar>,
        type_v: ImpType,
        span: Span,
    },
    NoType {
        name: String,
        args: Vec<DecVar>,
        span: Span,
    },
    Error,
}

impl DecFunc {
    pub fn span(&self) -> Span {
        match self {
            DecFunc::WithType { span, .. } | DecFunc::NoType { span, .. } => span.clone(),
            _ => Span::default(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            DecFunc::WithType { name, .. } | DecFunc::NoType { name, .. } => name.clone(),
            _ => String::from(""),
        }
    }

    pub fn args(&self) -> Vec<DecVar> {
        match self {
            DecFunc::WithType { args, .. } | DecFunc::NoType { args, .. } => args.clone(),
            _ => vec![],
        }
    }
}

impl Error for DecFunc {
    fn error() -> Self {
        DecFunc::Error
    }
}
