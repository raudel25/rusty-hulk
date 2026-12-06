use crate::hulk_ast::{Expr, Node};
use std::collections::HashMap;

/// Identifies an expression of the checked AST by its address. It is stable:
/// the `CheckedProgram` owns the program, and moving it moves neither the
/// buffer of its nodes nor their boxed expressions.
pub type ExprId = usize;

pub fn expr_id(expr: &Expr) -> ExprId {
    expr as *const Expr as usize
}

/// A program that passed the semantic check, with what the backends need to
/// know about it. Types are referred to by name, as in the error messages:
/// `Number[]`, `Number*`, `(Number) -> Boolean`.
pub struct CheckedProgram {
    /// The program with its macros expanded.
    pub program: Vec<Node>,
    /// The static type of every expression.
    pub expr_types: HashMap<ExprId, String>,
    /// How every `Expr::FunctionCall` is resolved.
    pub calls: HashMap<ExprId, Call>,
    /// Every type and protocol, including the builtin ones, vectors,
    /// iterables and function signatures.
    pub types: HashMap<String, TypeLayout>,
    /// The global functions declared in the program.
    pub functions: HashMap<String, Signature>,
    pub main_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    /// A global function declared in the program.
    Function(String),
    /// A builtin function, like `print` or `range`.
    Builtin(String),
    /// `obj.method(args)`, dispatched on the dynamic type of `obj`.
    Method { receiver_type: String, method: String },
    /// `base(args)`: a static call to `method` as `implementation` defines it.
    Base { implementation: String, method: String },
    /// Calling a value: a lambda, a function used as a value or an object
    /// with an `invoke` method.
    Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Signature {
    pub args: Vec<(String, String)>,
    pub return_type: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    /// The type that declares the attribute.
    pub owner: String,
    pub name: String,
    pub type_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Method {
    pub name: String,
    /// The type whose definition of the method is used.
    pub implementation: String,
    pub signature: Signature,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypeLayout {
    pub name: String,
    pub is_protocol: bool,
    pub parent: Option<String>,
    /// Inherited attributes come first, in the same order as in the parent,
    /// so every attribute has the same position in all descendants.
    pub attributes: Vec<Attribute>,
    /// Inherited methods keep the position they have in the parent; an
    /// override only changes the implementation.
    pub methods: Vec<Method>,
    /// Constructor arguments, including inherited ones, and their types.
    pub constructor: Vec<(String, String)>,
    /// The ancestors and protocols the type conforms to, itself included,
    /// sorted by name.
    pub conforms_to: Vec<String>,
}

impl CheckedProgram {
    pub fn expr_type(&self, expr: &Expr) -> Option<&String> {
        self.expr_types.get(&expr_id(expr))
    }

    pub fn call(&self, expr: &Expr) -> Option<&Call> {
        self.calls.get(&expr_id(expr))
    }

    pub fn layout(&self, name: &str) -> Option<&TypeLayout> {
        self.types.get(name)
    }

    /// Whether a value of type `type_name` can be used as a `target`.
    pub fn conforms(&self, type_name: &str, target: &str) -> bool {
        type_name == target
            || self
                .types
                .get(type_name)
                .is_some_and(|layout| layout.conforms_to.iter().any(|t| t == target))
    }
}
