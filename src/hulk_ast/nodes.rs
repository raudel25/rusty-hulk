use super::{DecVar, Expr, Span};

#[derive(Debug, Clone)]
pub enum Node {
    Expression(Expr),
    Function {
        name: String,
        args: Vec<DecVar>,
        body: Box<Expr>,
        span: Span,
    },
}

impl Node {
    pub fn span(&self) -> &Span {
        match self {
            Node::Expression(expr) => expr.span(),
            Node::Function { span, .. } => span,
        }
    }
}
