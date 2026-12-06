use crate::hulk_ast::{DecFunc, DecProtocol, DecType, DecVar, Expr, Node, Span};

pub trait NodeVisitor<R> {
    fn visit_node(&mut self, node: &Node) -> R {
        match node {
            Node::Expression(expr) => self.visit_main(expr),
            Node::Function { d, body, span } => self.visit_function(d, body, span),
            Node::Type {
                d,
                properties,
                functions,
                span,
            } => self.visit_type(d, properties, functions, span),
            Node::Protocol { d, functions, span } => self.visit_protocol(d, functions, span),
            // Macros are expanded before any visitor runs.
            Node::Macro { .. } | Node::Error { .. } => self.visit_error(),
        }
    }

    fn visit_main(&mut self, expr: &Expr) -> R;
    fn visit_function(&mut self, d: &DecFunc, body: &Expr, span: &Span) -> R;
    fn visit_type(
        &mut self,
        d: &DecType,
        properties: &Vec<(DecVar, Expr)>,
        functions: &Vec<Node>,
        span: &Span,
    ) -> R;
    fn visit_protocol(&mut self, d: &DecProtocol, functions: &Vec<DecFunc>, span: &Span) -> R;
    fn visit_error(&mut self) -> R;
}
