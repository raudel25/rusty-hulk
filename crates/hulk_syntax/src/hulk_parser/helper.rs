use crate::hulk_ast::{
    BinaryOp, DecFunc, DecType, DecVar, Error, Expr, ImpType, MacroParam, MacroParamKind, MatchCase,
    Node, Pattern, Span, UnaryOp,
};
use crate::hulk_parser::CustomParseError;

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

pub fn make_loop_expr(
    d: (String, Option<DecVar>, Expr),
    expr: Expr,
    start: usize,
    end: usize,
) -> Expr {
    let (loop_type, d, iterable) = d;
    match loop_type.as_str() {
        "for" => Expr::For {
            d: d.unwrap(),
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

pub fn make_function_call(invoke: Expr, args: Vec<Expr>, start: usize, end: usize) -> Expr {
    Expr::FunctionCall {
        invoke: Box::new(invoke),
        args,
        span: Span::new(start, end),
    }
}


pub fn make_new_type(name: String, args: Vec<Expr>, start: usize, end: usize) -> Expr {
    Expr::NewType {
        name,
        args,
        span: Span::new(start, end),
    }
}

pub fn make_vector(list: Vec<Expr>, start: usize, end: usize) -> Expr {
    Expr::Vector(list, Span::new(start, end))
}

pub fn make_function(d: DecFunc, body: Expr, start: usize, end: usize) -> Node {
    Node::Function {
        d,
        body: Box::new(body),
        span: Span::new(start, end),
    }
}

pub fn make_list<T>(first: T, rest: Vec<T>) -> Vec<T> {
    let mut list = vec![first];
    list.extend(rest);
    list
}

pub fn make_node_type_func(
    func: Node,
    value: (Vec<(DecVar, Expr)>, Vec<Node>),
) -> (Vec<(DecVar, Expr)>, Vec<Node>) {
    let (props, mut funcs) = value;
    // The rule is right recursive: the rest of the list is already built.
    funcs.insert(0, func);
    (props, funcs)
}

pub fn make_node_type_prop(
    prop: (DecVar, Expr),
    value: (Vec<(DecVar, Expr)>, Vec<Node>),
) -> (Vec<(DecVar, Expr)>, Vec<Node>) {
    let (mut props, funcs) = value;
    props.insert(0, prop);
    (props, funcs)
}

pub fn make_type(
    d: DecType,
    list: (Vec<(DecVar, Expr)>, Vec<Node>),
    start: usize,
    end: usize,
) -> Node {
    let (properties, functions) = list;

    Node::Type {
        d,
        properties,
        functions,
        span: Span::new(start, end),
    }
}

pub fn make_program(l: Vec<Node>, expr: Node, r: Vec<Node>) -> Vec<Node> {
    let mut list = l;
    list.push(expr);
    list.extend(r);
    list
}

pub fn new_parser_error<T: Error>(
    errors: &mut Vec<CustomParseError>,
    message: &str,
    start: usize,
    end: usize,
) -> T {
    errors.push(CustomParseError {
        message: message.to_string(),
        span: Span::new(start, end),
    });
    T::error()
}

pub fn new_parser_error_void(
    errors: &mut Vec<CustomParseError>,
    message: &str,
    start: usize,
    end: usize,
) {
    errors.push(CustomParseError {
        message: message.to_string(),
        span: Span::new(start, end),
    });
}

pub fn single_dec_var(errors: &mut Vec<CustomParseError>, expr: Expr) -> DecVar {
    match expr {
        Expr::Variable(name, span) => DecVar::NoType { name, span },
        _ => {
            errors.push(CustomParseError {
                message: "Lambda expression declaration is not valid".to_string(),
                span: expr.span(),
            });
            DecVar::Error
        }
    }
}

pub fn make_lambda(
    args: Vec<DecVar>,
    return_type: Option<ImpType>,
    expr: Expr,
    start: usize,
    end: usize,
) -> Expr {
    Expr::Lambda {
        args,
        return_type,
        expr: Box::new(expr),
        span: Span::new(start, end),
    }
}

pub fn make_block_call(invoke: Expr, args: Vec<Expr>, body: Expr, start: usize, end: usize) -> Expr {
    Expr::BlockCall {
        invoke: Box::new(invoke),
        args,
        body: Box::new(body),
        span: Span::new(start, end),
    }
}

pub fn make_macro_param(
    kind: MacroParamKind,
    name: String,
    type_v: Option<ImpType>,
    start: usize,
    end: usize,
) -> MacroParam {
    MacroParam {
        kind,
        name,
        type_v,
        span: Span::new(start, end),
    }
}

pub fn make_macro(
    name: String,
    params: Vec<MacroParam>,
    return_type: Option<ImpType>,
    body: Expr,
    start: usize,
    end: usize,
) -> Node {
    Node::Macro {
        name,
        params,
        return_type,
        body: Box::new(body),
        span: Span::new(start, end),
    }
}

pub fn make_match(expr: Expr, cases: Vec<MatchCase>, start: usize, end: usize) -> Expr {
    Expr::Match {
        expr: Box::new(expr),
        cases,
        span: Span::new(start, end),
    }
}

pub fn make_pattern_binary(lhs: Pattern, op: BinaryOp, rhs: Pattern, start: usize, end: usize) -> Pattern {
    Pattern::Binary {
        lhs: Box::new(lhs),
        op,
        rhs: Box::new(rhs),
        span: Span::new(start, end),
    }
}
