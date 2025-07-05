use super::{DecFunc, DecProtocol, DecType, DecVar, Error, Expr, Span};

#[derive(Debug, Clone)]
pub enum Node {
    Expression(Expr),
    Function {
        d: DecFunc,
        body: Box<Expr>,
        span: Span,
    },
    Type {
        d: DecType,
        properties: Vec<(DecVar, Expr)>,
        functions: Vec<Node>,
        span: Span,
    },
    Protocol {
        d: DecProtocol,
        functions: Vec<DecFunc>,
        span: Span,
    },
    Error,
}

impl Node {
    pub fn span(self) -> Span {
        match self {
            Node::Expression(expr) => expr.span(),
            Node::Function { span, .. } => span,
            Node::Type { span, .. } => span,
            Node::Protocol { span, .. } => span,
            Node::Error {} => Span::default(),
        }
    }
}

impl Error for Node {
    fn error() -> Self {
        Node::Error
    }
}
