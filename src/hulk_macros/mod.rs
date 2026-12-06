//! Macro expansion (L1224): a syntactic transformation of the program that
//! runs before the semantic check. Every invocation of a macro is replaced by
//! its body, instantiated with the arguments:
//!
//! - the variables the body declares are renamed to fresh names (`total$3`),
//!   so they neither hide nor capture the variables of the invocation;
//! - a value or body parameter is replaced by the expression of its argument;
//! - a symbolic parameter (`@a`) by the variable of the invocation (`@x`);
//! - a placeholder (`$iter`) names the variable the body declares with the
//!   name given in the invocation, which the invocation's code can then use;
//! - a `match` is resolved by the structure of its expression, the first case
//!   whose pattern fits.
//!
//! The result is expanded again, so macros can use macros and themselves.

use crate::hulk_ast::{
    DecVar, Expr, MacroParam, MacroParamKind, MatchCase, Node, Pattern, Span,
};
use crate::hulk_semantic_check::SemanticError;
use std::collections::HashMap;

/// How deep expansions can nest, so a macro that always expands to itself
/// is an error instead of a hang.
const MAX_DEPTH: usize = 64;

/// The program with its macros expanded and their declarations removed.
pub fn expand(program: &Vec<Node>) -> Result<Vec<Node>, Vec<SemanticError>> {
    let mut expander = Expander {
        macros: HashMap::new(),
        errors: vec![],
        fresh: 0,
        depth: 0,
    };
    expander.collect(program);

    let expanded: Vec<Node> = program
        .iter()
        .filter(|node| !matches!(node, Node::Macro { .. }))
        .map(|node| expander.node(node))
        .collect();

    if expander.errors.is_empty() {
        Ok(expanded)
    } else {
        Err(expander.errors)
    }
}

struct Macro {
    params: Vec<MacroParam>,
    body: Expr,
}

struct Expander {
    macros: HashMap<String, Macro>,
    errors: Vec<SemanticError>,
    fresh: usize,
    depth: usize,
}

/// What a name of the body of a macro stands for while it is instantiated.
#[derive(Clone)]
enum Binding {
    /// An expression: the argument of a value or body parameter, or what a
    /// pattern variable matched.
    Expr(Expr),
    /// A variable: the symbol of a symbolic parameter, the name of a
    /// placeholder or the fresh name of a variable of the body.
    Name(String),
}

impl Expander {
    fn error(&mut self, message: String, span: &Span) -> Expr {
        self.errors.push(SemanticError::new(message, span.clone()));
        Expr::Error
    }

    fn collect(&mut self, program: &Vec<Node>) {
        let functions: Vec<String> = program
            .iter()
            .filter_map(|node| match node {
                Node::Function { d, .. } => Some(d.name()),
                _ => None,
            })
            .collect();

        for node in program {
            let Node::Macro {
                name,
                params,
                body,
                span,
                ..
            } = node
            else {
                continue;
            };

            if self.macros.contains_key(name) {
                self.error(format!("Macro {} is already defined", name), span);
            } else if functions.contains(name) {
                self.error(format!("Macro {} has the same name as a function", name), span);
            } else {
                self.macros.insert(
                    name.clone(),
                    Macro {
                        params: params.clone(),
                        body: body.as_ref().clone(),
                    },
                );
            }
        }
    }

    fn node(&mut self, node: &Node) -> Node {
        match node {
            Node::Expression(e) => Node::Expression(self.expr(e)),
            Node::Function { d, body, span } => Node::Function {
                d: d.clone(),
                body: Box::new(self.expr(body)),
                span: span.clone(),
            },
            Node::Type {
                d,
                properties,
                functions,
                span,
            } => {
                let d = match d {
                    crate::hulk_ast::DecType::WithInherits {
                        name,
                        args,
                        inherits_name,
                        inherits_args,
                        span,
                    } => crate::hulk_ast::DecType::WithInherits {
                        name: name.clone(),
                        args: args.clone(),
                        inherits_name: inherits_name.clone(),
                        inherits_args: inherits_args.iter().map(|e| self.expr(e)).collect(),
                        span: span.clone(),
                    },
                    other => other.clone(),
                };
                Node::Type {
                    d,
                    properties: properties.iter().map(|(v, e)| (v.clone(), self.expr(e))).collect(),
                    functions: functions.iter().map(|f| self.node(f)).collect(),
                    span: span.clone(),
                }
            }
            other => other.clone(),
        }
    }

    /// Expands the invocations of macros in an expression of the program.
    fn expr(&mut self, e: &Expr) -> Expr {
        match e {
            Expr::FunctionCall { invoke, args, span } => match macro_name(invoke, &self.macros) {
                Some(name) => self.invoke(&name, args, None, span),
                None => map_children(e, &mut |c| self.expr(c)),
            },
            Expr::BlockCall {
                invoke,
                args,
                body,
                span,
            } => match macro_name(invoke, &self.macros) {
                Some(name) => self.invoke(&name, args, Some(body), span),
                None => self.error("Only macros take a body block".to_string(), span),
            },
            Expr::Symbol(name, span) => {
                self.error(format!("@{} can only be an argument of a macro", name), span)
            }
            Expr::Match { span, .. } => self.error("match can only be used in a macro".to_string(), span),
            _ => map_children(e, &mut |c| self.expr(c)),
        }
    }

    /// Replaces an invocation by the body of the macro, instantiated with its
    /// arguments, and expands the result.
    fn invoke(&mut self, name: &str, args: &[Expr], block: Option<&Expr>, span: &Span) -> Expr {
        if self.depth >= MAX_DEPTH {
            return self.error(format!("Expansion of macro {} is too deep", name), span);
        }

        let (params, body) = {
            let m = &self.macros[name];
            (m.params.clone(), m.body.clone())
        };
        let (body_params, params): (Vec<&MacroParam>, Vec<&MacroParam>) =
            params.iter().partition(|p| p.kind == MacroParamKind::Body);

        if params.len() != args.len() {
            return self.error(
                format!("Macro {} expects {} arguments, got {}", name, params.len(), args.len()),
                span,
            );
        }
        match (body_params.first(), block) {
            (Some(_), None) => return self.error(format!("Macro {} needs a body block", name), span),
            (None, Some(_)) => return self.error(format!("Macro {} does not take a body block", name), span),
            _ => {}
        }

        let mut bindings: HashMap<String, Binding> = HashMap::new();
        if let (Some(param), Some(block)) = (body_params.first(), block) {
            bindings.insert(param.name.clone(), Binding::Expr(block.clone()));
        }
        for (param, arg) in params.iter().zip(args) {
            let binding = match (&param.kind, arg) {
                (MacroParamKind::Symbol, Expr::Symbol(symbol, _)) => Binding::Name(symbol.clone()),
                (MacroParamKind::Symbol, _) => {
                    return self.error(
                        format!(
                            "Argument {} of macro {} must be a symbol, like @{}",
                            param.name, name, param.name
                        ),
                        &arg.span(),
                    )
                }
                (MacroParamKind::Placeholder, Expr::Variable(variable, _)) => Binding::Name(variable.clone()),
                (MacroParamKind::Placeholder, _) => {
                    return self.error(
                        format!(
                            "Argument {} of macro {} must be a name for its placeholder",
                            param.name, name
                        ),
                        &arg.span(),
                    )
                }
                (_, Expr::Symbol(symbol, span)) => {
                    return self.error(format!("@{} can only be an argument of a macro", symbol), span)
                }
                _ => Binding::Expr(arg.clone()),
            };
            bindings.insert(param.name.clone(), binding);
        }

        let placeholders: Vec<String> = params
            .iter()
            .filter(|p| p.kind == MacroParamKind::Placeholder)
            .map(|p| p.name.clone())
            .collect();
        let mut instance = Instance {
            expander: self,
            placeholders,
        };
        let expansion = instance.expr(&body, &mut vec![bindings]);

        self.depth += 1;
        let expanded = self.expr(&expansion);
        self.depth -= 1;
        expanded
    }

    fn fresh_name(&mut self, name: &str) -> String {
        self.fresh += 1;
        format!("{}${}", name, self.fresh)
    }
}

/// The name of the macro an invocation calls, if it calls one.
fn macro_name(invoke: &Expr, macros: &HashMap<String, Macro>) -> Option<String> {
    match invoke {
        Expr::Variable(name, _) if macros.contains_key(name) => Some(name.clone()),
        _ => None,
    }
}

/// The instantiation of the body of a macro.
struct Instance<'e> {
    expander: &'e mut Expander,
    /// Parameters that name a variable the body declares.
    placeholders: Vec<String>,
}

type Scopes = Vec<HashMap<String, Binding>>;

fn lookup<'s>(scopes: &'s Scopes, name: &str) -> Option<&'s Binding> {
    scopes.iter().rev().find_map(|scope| scope.get(name))
}

impl Instance<'_> {
    /// The new name of a variable the body declares: the name given to a
    /// placeholder, or a fresh one.
    fn declare(&mut self, d: &DecVar, scopes: &Scopes) -> (DecVar, String, String) {
        let old = d.name();
        let new = match lookup(scopes, &old) {
            Some(Binding::Name(name)) if self.placeholders.contains(&old) => name.clone(),
            _ => self.expander.fresh_name(&old),
        };
        let renamed = match d {
            DecVar::WithType { type_v, span, .. } => DecVar::WithType {
                name: new.clone(),
                type_v: type_v.clone(),
                span: span.clone(),
            },
            DecVar::NoType { span, .. } => DecVar::NoType {
                name: new.clone(),
                span: span.clone(),
            },
            DecVar::Error => DecVar::Error,
        };
        (renamed, old, new)
    }

    fn expr(&mut self, e: &Expr, scopes: &mut Scopes) -> Expr {
        match e {
            Expr::Variable(name, span) => match lookup(scopes, name) {
                Some(Binding::Expr(expr)) => expr.clone(),
                Some(Binding::Name(new)) => Expr::Variable(new.clone(), span.clone()),
                None => e.clone(),
            },
            Expr::Symbol(name, span) => match lookup(scopes, name) {
                Some(Binding::Name(new)) => Expr::Symbol(new.clone(), span.clone()),
                _ => e.clone(),
            },
            Expr::Let { variables, expr, span } => {
                let mut renamed = vec![];
                scopes.push(HashMap::new());
                for (d, init) in variables {
                    let init = self.expr(init, scopes);
                    let (d, old, new) = self.declare(d, scopes);
                    scopes.last_mut().unwrap().insert(old, Binding::Name(new));
                    renamed.push((d, init));
                }
                let body = self.expr(expr, scopes);
                scopes.pop();
                Expr::Let {
                    variables: renamed,
                    expr: Box::new(body),
                    span: span.clone(),
                }
            }
            Expr::For { d, iterable, expr, span } => {
                let iterable = self.expr(iterable, scopes);
                let (d, old, new) = self.declare(d, scopes);
                scopes.push(HashMap::from([(old, Binding::Name(new))]));
                let body = self.expr(expr, scopes);
                scopes.pop();
                Expr::For {
                    d,
                    iterable: Box::new(iterable),
                    expr: Box::new(body),
                    span: span.clone(),
                }
            }
            Expr::VecExpr {
                expr,
                variable,
                iterable,
                span,
            } => {
                let iterable = self.expr(iterable, scopes);
                let (variable, old, new) = self.declare(variable, scopes);
                scopes.push(HashMap::from([(old, Binding::Name(new))]));
                let body = self.expr(expr, scopes);
                scopes.pop();
                Expr::VecExpr {
                    expr: Box::new(body),
                    variable,
                    iterable: Box::new(iterable),
                    span: span.clone(),
                }
            }
            Expr::Lambda {
                args,
                return_type,
                expr,
                span,
            } => {
                let mut scope = HashMap::new();
                let args = args
                    .iter()
                    .map(|d| {
                        let (d, old, new) = self.declare(d, scopes);
                        scope.insert(old, Binding::Name(new));
                        d
                    })
                    .collect();
                scopes.push(scope);
                let body = self.expr(expr, scopes);
                scopes.pop();
                Expr::Lambda {
                    args,
                    return_type: return_type.clone(),
                    expr: Box::new(body),
                    span: span.clone(),
                }
            }
            Expr::Match { expr, cases, span } => {
                let subject = self.expr(expr, scopes);
                self.match_cases(&subject, cases, span, scopes)
            }
            _ => map_children(e, &mut |c| self.expr(c, scopes)),
        }
    }

    /// The body of the first case whose pattern fits the subject, with the
    /// pattern variables bound to what they matched.
    fn match_cases(&mut self, subject: &Expr, cases: &[MatchCase], span: &Span, scopes: &mut Scopes) -> Expr {
        for case in cases {
            let mut bound = HashMap::new();
            let fits = match &case.pattern {
                Some(pattern) => fits(pattern, subject, &mut bound),
                None => true,
            };
            if fits {
                scopes.push(bound.into_iter().map(|(n, e)| (n, Binding::Expr(e))).collect());
                let body = self.expr(&case.body, scopes);
                scopes.pop();
                return body;
            }
        }
        self.expander
            .error("No case of the match fits and there is no default".to_string(), span)
    }
}

/// Whether an expression has the structure of a pattern, binding the pattern
/// variables to the subexpressions they match.
fn fits(pattern: &Pattern, e: &Expr, bound: &mut HashMap<String, Expr>) -> bool {
    match (pattern, e) {
        (Pattern::Var { name, .. }, _) => {
            bound.entry(name.clone()).or_insert_with(|| e.clone());
            true
        }
        (Pattern::Literal(Expr::Number(a, _)), Expr::Number(b, _)) => {
            matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(x), Ok(y)) if x == y)
        }
        (Pattern::Literal(Expr::String(a, _)), Expr::String(b, _)) => a == b,
        (Pattern::Literal(Expr::Boolean(a, _)), Expr::Boolean(b, _)) => a == b,
        (
            Pattern::Binary { lhs, op, rhs, .. },
            Expr::BinaryOp {
                lhs: e_lhs,
                op: e_op,
                rhs: e_rhs,
                ..
            },
        ) => op == e_op && fits(lhs, e_lhs, bound) && fits(rhs, e_rhs, bound),
        (Pattern::Unary { op, inner, .. }, Expr::UnaryOp { op: e_op, expr, .. }) => {
            op == e_op && fits(inner, expr, bound)
        }
        _ => false,
    }
}

/// A copy of an expression whose direct subexpressions are replaced by `f`.
fn map_children(e: &Expr, f: &mut impl FnMut(&Expr) -> Expr) -> Expr {
    let mut b = |e: &Expr| Box::new(f(e));
    match e {
        Expr::Number(..) | Expr::Variable(..) | Expr::String(..) | Expr::Boolean(..) | Expr::Symbol(..) | Expr::Error => {
            e.clone()
        }
        Expr::Vector(items, span) => Expr::Vector(items.iter().map(|i| *b(i)).collect(), span.clone()),
        Expr::BinaryOp { lhs, op, rhs, span } => Expr::BinaryOp {
            lhs: b(lhs),
            op: op.clone(),
            rhs: b(rhs),
            span: span.clone(),
        },
        Expr::UnaryOp { op, expr, span } => Expr::UnaryOp {
            op: op.clone(),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::FunctionCall { invoke, args, span } => Expr::FunctionCall {
            invoke: b(invoke),
            args: args.iter().map(|a| *b(a)).collect(),
            span: span.clone(),
        },
        Expr::BlockCall {
            invoke,
            args,
            body,
            span,
        } => Expr::BlockCall {
            invoke: b(invoke),
            args: args.iter().map(|a| *b(a)).collect(),
            body: b(body),
            span: span.clone(),
        },
        Expr::VecExpr {
            expr,
            variable,
            iterable,
            span,
        } => Expr::VecExpr {
            expr: b(expr),
            variable: variable.clone(),
            iterable: b(iterable),
            span: span.clone(),
        },
        Expr::Assign { expr_set, expr, span } => Expr::Assign {
            expr_set: b(expr_set),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::IfElse {
            condition,
            then_branch,
            else_branch,
            span,
        } => Expr::IfElse {
            condition: b(condition),
            then_branch: b(then_branch),
            else_branch: b(else_branch),
            span: span.clone(),
        },
        Expr::For { d, iterable, expr, span } => Expr::For {
            d: d.clone(),
            iterable: b(iterable),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::While { condition, expr, span } => Expr::While {
            condition: b(condition),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::Block { exprs, span } => Expr::Block {
            exprs: exprs.iter().map(|e| *b(e)).collect(),
            span: span.clone(),
        },
        Expr::Let { variables, expr, span } => Expr::Let {
            variables: variables.iter().map(|(d, e)| (d.clone(), *b(e))).collect(),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::Property { expr, name, span } => Expr::Property {
            expr: b(expr),
            name: name.clone(),
            span: span.clone(),
        },
        Expr::NewType { name, args, span } => Expr::NewType {
            name: name.clone(),
            args: args.iter().map(|a| *b(a)).collect(),
            span: span.clone(),
        },
        Expr::Index { expr_arr, expr, span } => Expr::Index {
            expr_arr: b(expr_arr),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::As { expr, imp_type, span } => Expr::As {
            expr: b(expr),
            imp_type: imp_type.clone(),
            span: span.clone(),
        },
        Expr::Is { expr, imp_type, span } => Expr::Is {
            expr: b(expr),
            imp_type: imp_type.clone(),
            span: span.clone(),
        },
        Expr::Lambda {
            args,
            return_type,
            expr,
            span,
        } => Expr::Lambda {
            args: args.clone(),
            return_type: return_type.clone(),
            expr: b(expr),
            span: span.clone(),
        },
        Expr::Match { expr, cases, span } => Expr::Match {
            expr: b(expr),
            cases: cases
                .iter()
                .map(|c| MatchCase {
                    pattern: c.pattern.clone(),
                    body: *b(&c.body),
                    span: c.span.clone(),
                })
                .collect(),
            span: span.clone(),
        },
    }
}
