use super::{span::Span, BinaryOp, UnaryOp};

#[derive(Debug, Clone)]
pub enum Expr {
    Number(String, Span),
    Variable(String, Span),
    String(String, Span),
    Boolean(bool, Span),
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
        name: String,
        args: Vec<Expr>,
        span: Span,
    },
    Assign {
        variable: String,
        expr: Box<Expr>,
        span: Span,
    },
    If {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
        span: Span,
    },
    ElIf {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        span: Span,
    },
    For {
        variable: String,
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
        variables: Vec<(String, Expr)>,
        expr: Box<Expr>,
        span: Span,
    },
}

impl Expr {
    pub fn span(&self) -> &Span {
        match self {
            Expr::BinaryOp { span, .. }
            | Expr::UnaryOp { span, .. }
            | Expr::FunctionCall { span, .. }
            | Expr::If { span, .. }
            | Expr::ElIf { span, .. }
            | Expr::Number(_, span)
            | Expr::Variable(_, span)
            | Expr::String(_, span)
            | Expr::Boolean(_, span)
            | Expr::Assign { span, .. }
            | Expr::For { span, .. }
            | Expr::While { span, .. }
            | Expr::Block { span, .. }
            | Expr::Let { span, .. } => span,
        }
    }
}
