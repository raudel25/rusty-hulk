//! Which variables lambdas capture. A variable that is captured and assigned
//! somewhere lives in a cell, so the lambda and its scope share it; the others
//! are copied into the lambda, since their value never changes.

use crate::hulk_ast::{DecFunc, DecType, DecVar, Expr, Node};
use crate::hulk_semantic_check::builtins::{BASE_FUNCTION, SELF_VARIABLE};
use std::collections::HashSet;

/// Identifies a variable by the address of its declaration.
pub fn var_id(d: &DecVar) -> usize {
    d as *const DecVar as usize
}

pub fn dec_name(d: &DecVar) -> &str {
    match d {
        DecVar::WithType { name, .. } | DecVar::NoType { name, .. } => name,
        DecVar::Error => "",
    }
}

pub fn dec_func_args(d: &DecFunc) -> &[DecVar] {
    match d {
        DecFunc::WithType { args, .. } | DecFunc::NoType { args, .. } => args,
        DecFunc::Error => &[],
    }
}

/// The variables of the program that must live in a cell.
pub fn cells(program: &Vec<Node>) -> HashSet<usize> {
    let mut analysis = Analysis::default();

    for node in program {
        match node {
            Node::Expression(e) => analysis.expr(e),
            Node::Function { d, body, .. } => analysis.scoped(dec_func_args(d), false, |a| a.expr(body)),
            Node::Type {
                d,
                properties,
                functions,
                ..
            } => {
                let (args, parent_args): (&[DecVar], &[Expr]) = match d {
                    DecType::WithInherits {
                        args, inherits_args, ..
                    } => (args, inherits_args),
                    DecType::NoInherits { args, .. } => (args, &[]),
                };
                analysis.scoped(args, false, |a| {
                    parent_args.iter().for_each(|e| a.expr(e));
                    properties.iter().for_each(|(_, e)| a.expr(e));
                });

                for f in functions {
                    if let Node::Function { d, body, .. } = f {
                        analysis.scoped(dec_func_args(d), true, |a| a.expr(body));
                    }
                }
            }
            Node::Protocol { .. } | Node::Macro { .. } | Node::Error => {}
        }
    }

    analysis.captured.intersection(&analysis.assigned).cloned().collect()
}

#[derive(Default)]
struct Analysis {
    /// Name, declaration (None for `self`) and lambda depth of each binding.
    scopes: Vec<(String, Option<usize>, usize)>,
    depth: usize,
    captured: HashSet<usize>,
    assigned: HashSet<usize>,
}

impl Analysis {
    fn scoped(&mut self, args: &[DecVar], is_method: bool, f: impl FnOnce(&mut Self)) {
        let mark = self.scopes.len();
        if is_method {
            self.scopes.push((SELF_VARIABLE.to_string(), None, self.depth));
        }
        for d in args {
            self.bind(d);
        }
        f(self);
        self.scopes.truncate(mark);
    }

    fn bind(&mut self, d: &DecVar) {
        self.scopes
            .push((dec_name(d).to_string(), Some(var_id(d)), self.depth));
    }

    fn reference(&mut self, name: &str, assigned: bool) {
        let Some((_, id, depth)) = self.scopes.iter().rev().find(|(n, _, _)| n == name) else {
            return;
        };
        let Some(id) = *id else { return };

        if *depth < self.depth {
            self.captured.insert(id);
        }
        if assigned {
            self.assigned.insert(id);
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Variable(name, _) => self.reference(name, false),
            Expr::Assign { expr_set, expr, .. } => {
                match expr_set.as_ref() {
                    Expr::Variable(name, _) => self.reference(name, true),
                    other => self.expr(other),
                }
                self.expr(expr);
            }
            Expr::Let { variables, expr, .. } => {
                let mark = self.scopes.len();
                for (d, init) in variables {
                    self.expr(init);
                    self.bind(d);
                }
                self.expr(expr);
                self.scopes.truncate(mark);
            }
            Expr::For {
                d, iterable, expr, ..
            }
            | Expr::VecExpr {
                variable: d,
                iterable,
                expr,
                ..
            } => {
                self.expr(iterable);
                let mark = self.scopes.len();
                self.bind(d);
                self.expr(expr);
                self.scopes.truncate(mark);
            }
            Expr::Lambda { args, expr, .. } => {
                self.depth += 1;
                let mark = self.scopes.len();
                for d in args {
                    self.bind(d);
                }
                self.expr(expr);
                self.scopes.truncate(mark);
                self.depth -= 1;
            }
            _ => children(e).into_iter().for_each(|c| self.expr(c)),
        }
    }
}

/// The direct subexpressions of the expressions that bind no variables.
pub fn children(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Vector(items, _) | Expr::Block { exprs: items, .. } => items.iter().collect(),
        Expr::BinaryOp { lhs, rhs, .. } => vec![lhs, rhs],
        Expr::UnaryOp { expr, .. }
        | Expr::Property { expr, .. }
        | Expr::As { expr, .. }
        | Expr::Is { expr, .. } => vec![expr],
        Expr::FunctionCall { invoke, args, .. } => {
            let mut all = vec![invoke.as_ref()];
            all.extend(args.iter());
            all
        }
        Expr::NewType { args, .. } => args.iter().collect(),
        Expr::IfElse {
            condition,
            then_branch,
            else_branch,
            ..
        } => vec![condition, then_branch, else_branch],
        Expr::While { condition, expr, .. } => vec![condition, expr],
        Expr::Index { expr_arr, expr, .. } => vec![expr_arr, expr],
        Expr::Assign { expr_set, expr, .. } => vec![expr_set, expr],
        Expr::Let { variables, expr, .. } => {
            let mut all: Vec<&Expr> = variables.iter().map(|(_, e)| e).collect();
            all.push(expr);
            all
        }
        Expr::For { iterable, expr, .. } | Expr::VecExpr { iterable, expr, .. } => {
            vec![iterable, expr]
        }
        Expr::Lambda { expr, .. } => vec![expr],
        // Macros are expanded before the backends run.
        Expr::BlockCall { .. } | Expr::Symbol(..) | Expr::Match { .. } => vec![],
        Expr::Number(..) | Expr::String(..) | Expr::Boolean(..) | Expr::Variable(..) | Expr::Error => {
            vec![]
        }
    }
}

/// The names a lambda uses from outside, in order of appearance: the
/// variables it reads or assigns that it does not bind, and `self` if it
/// calls `base`.
pub fn free_names(args: &[DecVar], body: &Expr) -> Vec<String> {
    fn walk(e: &Expr, bound: &mut Vec<String>, free: &mut Vec<String>) {
        let use_name = |name: &str, bound: &Vec<String>, free: &mut Vec<String>| {
            if !bound.iter().any(|b| b == name) && !free.iter().any(|f| f == name) {
                free.push(name.to_string());
            }
        };

        match e {
            Expr::Variable(name, _) => use_name(name, bound, free),
            Expr::FunctionCall { invoke, args, .. } => {
                if matches!(invoke.as_ref(), Expr::Variable(name, _) if name == BASE_FUNCTION) {
                    use_name(SELF_VARIABLE, bound, free);
                }
                walk(invoke, bound, free);
                args.iter().for_each(|a| walk(a, bound, free));
            }
            Expr::Let { variables, expr, .. } => {
                let mark = bound.len();
                for (d, init) in variables {
                    walk(init, bound, free);
                    bound.push(dec_name(d).to_string());
                }
                walk(expr, bound, free);
                bound.truncate(mark);
            }
            Expr::For {
                d, iterable, expr, ..
            }
            | Expr::VecExpr {
                variable: d,
                iterable,
                expr,
                ..
            } => {
                walk(iterable, bound, free);
                bound.push(dec_name(d).to_string());
                walk(expr, bound, free);
                bound.pop();
            }
            Expr::Lambda { args, expr, .. } => {
                let mark = bound.len();
                bound.extend(args.iter().map(|d| dec_name(d).to_string()));
                walk(expr, bound, free);
                bound.truncate(mark);
            }
            _ => children(e).into_iter().for_each(|c| walk(c, bound, free)),
        }
    }

    let mut bound: Vec<String> = args.iter().map(|d| dec_name(d).to_string()).collect();
    let mut free = vec![];
    walk(body, &mut bound, &mut free);
    free
}
