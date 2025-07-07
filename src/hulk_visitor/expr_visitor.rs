use crate::hulk_ast::{DecVar, Expr};

pub trait ExprVisitor<R> {
    fn visit_expr(&mut self, expr: &Expr) -> R {
        match expr {
            Expr::Number(_, _) => self.visit_number(expr),
            Expr::Variable(_, _) => self.visit_variable(expr),
            Expr::String(_, _) => self.visit_string(expr),
            Expr::Boolean(_, _) => self.visit_boolean(expr),
            Expr::Vector(exprs, _) => self.visit_vector(exprs, expr),
            Expr::BinaryOp { lhs, rhs, .. } => self.visit_binary(lhs, rhs, expr),
            Expr::UnaryOp { expr: inner, .. } => self.visit_unary(inner, expr),
            Expr::FunctionCall { args, .. } => self.visit_function_call(args, expr),
            Expr::VecExpr {
                expr: body,
                iterable,
                ..
            } => self.visit_vec_expr(body, iterable, expr),
            Expr::Assign {
                expr_set,
                expr: val,
                ..
            } => self.visit_assign(expr_set, val, expr),
            Expr::IfElse {
                condition,
                then_branch,
                else_branch,
                ..
            } => self.visit_if_else(condition, then_branch, else_branch, expr),
            Expr::For {
                iterable,
                expr: body,
                ..
            } => self.visit_for(iterable, body, expr),
            Expr::While {
                condition,
                expr: body,
                ..
            } => self.visit_while(condition, body, expr),
            Expr::Block { exprs, .. } => self.visit_block(exprs, expr),
            Expr::Let {
                variables,
                expr: body,
                ..
            } => self.visit_let(variables, body, expr),
            Expr::Property { expr: inner, .. } => self.visit_property(inner, expr),
            Expr::PropertyCall {
                expr: inner, args, ..
            } => self.visit_property_call(inner, args, expr),
            Expr::NewType { args, .. } => self.visit_new_type(args, expr),
            Expr::Index {
                expr_arr,
                expr: index,
                ..
            } => self.visit_index(expr_arr, index, expr),
            Expr::As { expr: inner, .. } => self.visit_as(inner, expr),
            Expr::Is { expr: inner, .. } => self.visit_is(inner, expr),
            Expr::Lambda { args, expr: inner, .. } => self.visit_lambda(args, inner),
            Expr::Error => self.visit_error(),
        }
    }

    fn visit_number(&mut self, expr: &Expr) -> R;
    fn visit_variable(&mut self, expr: &Expr) -> R;
    fn visit_string(&mut self, expr: &Expr) -> R;
    fn visit_boolean(&mut self, expr: &Expr) -> R;
    fn visit_vector(&mut self, elements: &Vec<Expr>, whole: &Expr) -> R;
    fn visit_binary(&mut self, lhs: &Expr, rhs: &Expr, whole: &Expr) -> R;
    fn visit_unary(&mut self, inner: &Expr, whole: &Expr) -> R;
    fn visit_function_call(&mut self, args: &Vec<Expr>, whole: &Expr) -> R;
    fn visit_vec_expr(&mut self, body: &Expr, iterable: &Expr, whole: &Expr) -> R;
    fn visit_assign(&mut self, lhs: &Expr, rhs: &Expr, whole: &Expr) -> R;
    fn visit_if_else(&mut self, cond: &Expr, then: &Expr, els: &Expr, whole: &Expr) -> R;
    fn visit_for(&mut self, iterable: &Expr, body: &Expr, whole: &Expr) -> R;
    fn visit_while(&mut self, cond: &Expr, body: &Expr, whole: &Expr) -> R;
    fn visit_block(&mut self, exprs: &Vec<Expr>, whole: &Expr) -> R;
    fn visit_let(&mut self, vars: &Vec<(DecVar, Expr)>, body: &Expr, whole: &Expr) -> R;
    fn visit_property(&mut self, inner: &Expr, whole: &Expr) -> R;
    fn visit_property_call(&mut self, inner: &Expr, args: &Vec<Expr>, whole: &Expr) -> R;
    fn visit_new_type(&mut self, args: &Vec<Expr>, whole: &Expr) -> R;
    fn visit_index(&mut self, arr: &Expr, idx: &Expr, whole: &Expr) -> R;
    fn visit_as(&mut self, inner: &Expr, whole: &Expr) -> R;
    fn visit_is(&mut self, inner: &Expr, whole: &Expr) -> R;
    fn visit_lambda(&mut self, args: &Vec<DecVar>, inner: &Expr) -> R;
    fn visit_error(&mut self) -> R;
}
