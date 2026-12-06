use crate::hulk_ast::Expr;
use crate::hulk_interpreter::environment::{Frame, ScopeRef};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Clone)]
pub enum Value<'a> {
    Number(f64),
    String(Rc<str>),
    Boolean(bool),
    Vector(Rc<Vector<'a>>),
    Object(Rc<Instance<'a>>),
    Function(Rc<FunctionValue<'a>>),
    /// The value of a loop with no iterations.
    Null,
}

pub struct Vector<'a> {
    /// The static type of the expression that created it, like `Number[]`.
    pub type_name: String,
    pub items: RefCell<Vec<Value<'a>>>,
    /// Position of `next()` and `current()` when the vector is used as an
    /// iterator explicitly; `for` does not use it.
    pub cursor: Cell<i64>,
}

impl<'a> Vector<'a> {
    pub fn new(items: Vec<Value<'a>>, type_name: String) -> Self {
        Self {
            type_name,
            items: RefCell::new(items),
            cursor: Cell::new(-1),
        }
    }
}

pub struct Instance<'a> {
    pub type_name: &'a str,
    /// Properties are private to the type that declares them, so they are
    /// keyed by (declaring type, name).
    pub properties: RefCell<HashMap<(&'a str, &'a str), Value<'a>>>,
}

pub struct FunctionValue<'a> {
    pub function: Function<'a>,
    /// The static type of the expression that created it, its signature.
    pub type_name: String,
}

pub enum Function<'a> {
    Global(&'a str),
    Builtin(&'static str),
    Lambda {
        args: Vec<&'a str>,
        body: &'a Expr,
        scope: ScopeRef<'a>,
        frame: Frame<'a>,
    },
}

impl<'a> Value<'a> {
    pub fn string(s: &str) -> Self {
        Value::String(Rc::from(s))
    }

    /// Name of the dynamic type, for error messages.
    pub fn type_name(&self) -> String {
        match self {
            Value::Number(_) => "Number".to_string(),
            Value::String(_) => "String".to_string(),
            Value::Boolean(_) => "Boolean".to_string(),
            Value::Vector(vector) => vector.type_name.clone(),
            Value::Object(instance) => instance.type_name.to_string(),
            Value::Function(f) => f.type_name.clone(),
            Value::Null => "Null".to_string(),
        }
    }

    /// Identity for reference values, equality for the others.
    pub fn same(&self, other: &Value<'a>) -> bool {
        match (self, other) {
            (Value::Number(a), Value::Number(b)) => a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Boolean(a), Value::Boolean(b)) => a == b,
            (Value::Vector(a), Value::Vector(b)) => Rc::ptr_eq(a, b),
            (Value::Object(a), Value::Object(b)) => Rc::ptr_eq(a, b),
            (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// Integers are shown without decimals: `3`, not `3.0`.
pub fn format_number(n: f64) -> String {
    if n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{}", n)
    }
}

/// Removes the quotes of a string literal and resolves its escapes.
pub fn unescape(literal: &str) -> String {
    let inner = &literal[1..literal.len() - 1];
    let mut result = String::with_capacity(inner.len());
    let mut chars = inner.chars();

    while let Some(c) = chars.next() {
        if c != '\\' {
            result.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => result.push('\n'),
            Some('t') => result.push('\t'),
            Some('r') => result.push('\r'),
            Some(other) => result.push(other),
            None => result.push('\\'),
        }
    }

    result
}
