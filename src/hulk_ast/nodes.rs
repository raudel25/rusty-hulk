use super::{Expr, Span};

#[derive(Debug, Clone)]
pub enum Node {
    Expression(Expr),
}

impl Node {
    pub fn span(&self) -> &Span {
        match self {
            Node::Expression(expr) => expr.span(),
        }
    }
}
