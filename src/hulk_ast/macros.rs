use super::{BinaryOp, Expr, ImpType, Span, UnaryOp};

/// How a macro receives an argument (L1224).
#[derive(Debug, Clone, PartialEq)]
pub enum MacroParamKind {
    /// `x`: the expression of the argument, interpolated where `x` is used.
    Value,
    /// `*x`: the block after the invocation, `m(args) { ... }`.
    Body,
    /// `@x`: a variable of the invocation, passed as `@name`.
    Symbol,
    /// `$x`: a name for a variable that the macro declares.
    Placeholder,
}

#[derive(Debug, Clone)]
pub struct MacroParam {
    pub kind: MacroParamKind,
    pub name: String,
    pub type_v: Option<ImpType>,
    pub span: Span,
}

/// A pattern of a `case` in a `match`.
#[derive(Debug, Clone)]
pub enum Pattern {
    /// `x` or `x: T`: matches any expression and binds it to `x`.
    Var {
        name: String,
        type_v: Option<ImpType>,
        span: Span,
    },
    /// A number, string or boolean that must appear as is.
    Literal(Expr),
    Binary {
        lhs: Box<Pattern>,
        op: BinaryOp,
        rhs: Box<Pattern>,
        span: Span,
    },
    Unary {
        op: UnaryOp,
        inner: Box<Pattern>,
        span: Span,
    },
}

/// `case (pattern) => body;`, or `default => body;` without a pattern.
#[derive(Debug, Clone)]
pub struct MatchCase {
    pub pattern: Option<Pattern>,
    pub body: Expr,
    pub span: Span,
}
