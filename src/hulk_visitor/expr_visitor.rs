use crate::hulk_ast::{BinaryOp, DecVar, Expr, ImpType, Span, UnaryOp};

pub trait ExprVisitor<R> {
    fn visit_expr(&mut self, expr: &Expr) -> R {
        dispatch_expr(self, expr)
    }

    fn visit_number(&mut self, value: &String) -> R;
    fn visit_variable(&mut self, name: &String, span: &Span) -> R;
    fn visit_string(&mut self, value: &String) -> R;
    fn visit_boolean(&mut self, value: &bool) -> R;
    fn visit_vector(&mut self, elements: &Vec<Expr>, span: &Span) -> R;
    fn visit_binary(&mut self, lhs: &Expr, rhs: &Expr, op: &BinaryOp, span: &Span) -> R;
    fn visit_unary(&mut self, inner: &Expr, op: &UnaryOp, span: &Span) -> R;
    fn visit_function_call(&mut self, invoke: &Expr, args: &Vec<Expr>, span: &Span) -> R;
    fn visit_vec_expr(&mut self, var: &DecVar, body: &Expr, iterable: &Expr, span: &Span) -> R;
    fn visit_assign(&mut self, expr_set: &Expr, expr: &Expr, span: &Span) -> R;
    fn visit_if_else(&mut self, cond: &Expr, then: &Expr, els: &Expr, span: &Span) -> R;
    fn visit_for(&mut self, d: &DecVar, iterable: &Expr, body: &Expr, span: &Span) -> R;
    fn visit_while(&mut self, cond: &Expr, body: &Expr, span: &Span) -> R;
    fn visit_block(&mut self, exprs: &Vec<Expr>, span: &Span) -> R;
    fn visit_let(&mut self, vars: &Vec<(DecVar, Expr)>, body: &Expr, span: &Span) -> R;
    fn visit_property(&mut self, name: &String, inner: &Expr, span: &Span) -> R;
    fn visit_new_type(&mut self, name: &String, args: &Vec<Expr>, span: &Span) -> R;
    fn visit_index(&mut self, arr: &Expr, idx: &Expr, span: &Span) -> R;
    fn visit_as(&mut self, inner: &Expr, imp_type: &ImpType, span: &Span) -> R;
    fn visit_is(&mut self, inner: &Expr, imp_type: &ImpType, span: &Span) -> R;
    fn visit_lambda(&mut self, args: &Vec<DecVar>, return_type: &Option<ImpType>, inner: &Expr) -> R;
    fn visit_error(&mut self) -> R;
}

/// Calls the `visit_*` method of the expression's variant. It is the default
/// `visit_expr`, so visitors that override it can still dispatch.
pub fn dispatch_expr<R, V: ExprVisitor<R> + ?Sized>(v: &mut V, expr: &Expr) -> R {
    match expr {
        Expr::Number(value, _) => v.visit_number(value),
        Expr::Variable(name, span) => v.visit_variable(name, span),
        Expr::String(value, _) => v.visit_string(value),
        Expr::Boolean(value, _) => v.visit_boolean(value),
        Expr::Vector(exprs, span) => v.visit_vector(exprs, span),
        Expr::BinaryOp { lhs, rhs, op, span } => v.visit_binary(lhs, rhs, op, span),
        Expr::UnaryOp {
            expr: inner,
            op,
            span,
            ..
        } => v.visit_unary(inner, op, span),
        Expr::FunctionCall { invoke, args, span } => {
            v.visit_function_call(invoke, args, span)
        }
        Expr::VecExpr {
            variable,
            expr: body,
            iterable,
            span,
            ..
        } => v.visit_vec_expr(variable, body, iterable, span),
        Expr::Assign {
            expr_set,
            expr,
            span,
        } => v.visit_assign(expr_set, expr, span),
        Expr::IfElse {
            condition,
            then_branch,
            else_branch,
            span,
        } => v.visit_if_else(condition, then_branch, else_branch, span),
        Expr::For {
            d,
            iterable,
            expr: body,
            span,
            ..
        } => v.visit_for(d, iterable, body, span),
        Expr::While {
            condition,
            expr: body,
            span,
        } => v.visit_while(condition, body, span),
        Expr::Block { exprs, span } => v.visit_block(exprs, span),
        Expr::Let {
            variables,
            expr: body,
            span,
        } => v.visit_let(variables, body, span),
        Expr::Property {
            expr: inner,
            name,
            span,
        } => v.visit_property(name, inner, span),
        Expr::NewType { args, name, span } => v.visit_new_type(name, args, span),
        Expr::Index {
            expr_arr,
            expr: index,
            span,
        } => v.visit_index(expr_arr, index, span),
        Expr::As {
            expr: inner,
            imp_type,
            span,
        } => v.visit_as(inner, imp_type, span),
        Expr::Is {
            expr: inner,
            imp_type,
            span,
        } => v.visit_is(inner, imp_type, span),
        Expr::Lambda {
            args,
            return_type,
            expr: inner,
            ..
        } => v.visit_lambda(args, return_type, inner),
        // Macros are expanded before any visitor runs.
        Expr::BlockCall { .. } | Expr::Symbol(..) | Expr::Match { .. } | Expr::Error => v.visit_error(),
    }
}
