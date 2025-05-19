use crate::hulk_ast::{BinaryOp, Expr, Span, UnaryOp};

pub fn make_binary_op(l: Expr, op: BinaryOp, r: Expr, start: usize, end: usize) -> Expr {
    Expr::BinaryOp {
        lhs: Box::new(l),
        op,
        rhs: Box::new(r),
        span: Span::new(start, end),
    }
}

pub fn make_unary_op(expr: Expr, op: UnaryOp, start: usize, end: usize) -> Expr {
    Expr::UnaryOp {
        expr: Box::new(expr),
        op,
        span: Span::new(start, end),
    }
}

pub fn make_loop_expr(d: (String, String, Expr), expr: Expr, start: usize, end: usize) -> Expr {
    let (loop_type, variable, iterable) = d;
    match loop_type.as_str() {
        "for" => Expr::For {
            variable: variable,
            iterable: Box::new(iterable),
            expr: Box::new(expr),
            span: Span::new(start, end),
        },
        "while" => Expr::While {
            condition: Box::new(iterable),
            expr: Box::new(expr),
            span: Span::new(start, end),
        },
        _ => unreachable!(),
    }
}

pub fn make_if_else_expr(d: (Expr, Expr), else_branch: Expr, start: usize, end: usize) -> Expr {
    let (condition, then_branch) = d;
    Expr::IfElse {
        condition: Box::new(condition),
        then_branch: Box::new(then_branch),
        else_branch: Box::new(else_branch),
        span: Span::new(start, end),
    }
}

pub fn make_function_call(
    name: String,
    args: Vec<Expr>,
    start: usize,
    end: usize,
) -> Expr {
    Expr::FunctionCall {
        name,
        args,
        span: Span::new(start, end),
    }
}
