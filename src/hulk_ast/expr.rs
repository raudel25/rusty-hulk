use super::{span::Span, BinaryOp, DecVar, Error, ImpType, MatchCase, UnaryOp};

#[derive(Debug, Clone)]
pub enum Expr {
    Number(String, Span),
    Variable(String, Span),
    String(String, Span),
    Boolean(bool, Span),
    Vector(Vec<Expr>, Span),
    BinaryOp {
        lhs: Box<Expr>,
        op: BinaryOp,
        rhs: Box<Expr>,
        span: Span,
    },
    UnaryOp {
        op: UnaryOp,
        expr: Box<Expr>,
        span: Span,
    },
    FunctionCall {
        invoke: Box<Expr>,
        args: Vec<Expr>,
        span: Span,
    },
    VecExpr {
        expr: Box<Expr>,
        variable: DecVar,
        iterable: Box<Expr>,
        span: Span,
    },
    Assign {
        expr_set: Box<Expr>,
        expr: Box<Expr>,
        span: Span,
    },
    IfElse {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
        span: Span,
    },
    For {
        d: DecVar,
        iterable: Box<Expr>,
        expr: Box<Expr>,
        span: Span,
    },
    While {
        condition: Box<Expr>,
        expr: Box<Expr>,
        span: Span,
    },
    Block {
        exprs: Vec<Expr>,
        span: Span,
    },
    Let {
        variables: Vec<(DecVar, Expr)>,
        expr: Box<Expr>,
        span: Span,
    },
    Property {
        expr: Box<Expr>,
        name: String,
        span: Span,
    },
    NewType {
        name: String,
        args: Vec<Expr>,
        span: Span,
    },
    Index {
        expr_arr: Box<Expr>,
        expr: Box<Expr>,
        span: Span,
    },
    As {
        expr: Box<Expr>,
        imp_type: ImpType,
        span: Span,
    },
    Is {
        expr: Box<Expr>,
        imp_type: ImpType,
        span: Span,
    },
    Lambda {
        args: Vec<DecVar>,
        return_type: Option<ImpType>,
        expr: Box<Expr>,
        span: Span,
    },
    /// `m(args) { body }`: only for macros, which take the block as their
    /// body argument.
    BlockCall {
        invoke: Box<Expr>,
        args: Vec<Expr>,
        body: Box<Expr>,
        span: Span,
    },
    /// `@x`, a symbolic argument of a macro.
    Symbol(String, Span),
    /// `match (e) { case ... }`, only inside macros.
    Match {
        expr: Box<Expr>,
        cases: Vec<MatchCase>,
        span: Span,
    },
    Error,
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Expr::BinaryOp { span, .. }
            | Expr::UnaryOp { span, .. }
            | Expr::FunctionCall { span, .. }
            | Expr::IfElse { span, .. }
            | Expr::Number(_, span)
            | Expr::Variable(_, span)
            | Expr::String(_, span)
            | Expr::Boolean(_, span)
            | Expr::Vector(_, span)
            | Expr::VecExpr { span, .. }
            | Expr::Assign { span, .. }
            | Expr::For { span, .. }
            | Expr::While { span, .. }
            | Expr::Block { span, .. }
            | Expr::Let { span, .. }
            | Expr::Property { span, .. }
            | Expr::NewType { span, .. }
            | Expr::Index { span, .. }
            | Expr::Is { span, .. }
            | Expr::As { span, .. }
            | Expr::Lambda { span, .. }
            | Expr::BlockCall { span, .. }
            | Expr::Symbol(_, span)
            | Expr::Match { span, .. } => span.clone(),
            _ => Span::default(),
        }
    }
}

impl Error for Expr {
    fn error() -> Self {
        Expr::Error
    }
}
