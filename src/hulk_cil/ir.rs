//! The CIL: a three-address code with `.TYPES`, `.DATA` and `.CODE` sections,
//! after the BANNER IR of the HULK book. Every value is a 64-bit word: a
//! Number is an `f64`, and Booleans, pointers and the null value are encoded
//! in the NaN space, so the dynamic type of any word can be known.
//!
//! Operands are always local names; constants are loaded into locals first.
//! Generated names start with `$` and member labels contain a `.`, neither of
//! which can appear in a HULK identifier, so they never clash with the
//! program's names.

use crate::hulk_ast::Span;

pub struct Program {
    pub types: Vec<TypeDef>,
    /// String literals: label and value.
    pub data: Vec<(String, String)>,
    pub functions: Vec<Function>,
}

pub struct TypeDef {
    pub name: String,
    pub parent: Option<String>,
    /// Attribute labels (`Owner.name`), inherited ones first.
    pub attributes: Vec<String>,
    /// Method name and the label of the function that implements it.
    pub methods: Vec<(String, String)>,
    /// The types and protocols it conforms to, for `ISTYPE` and `CAST`.
    pub conforms: Vec<String>,
    /// For the types of functions and lambdas, their signature: they print as
    /// `<function>` and are named by it in errors.
    pub signature: Option<String>,
}

pub struct Function {
    pub name: String,
    pub params: Vec<String>,
    pub locals: Vec<String>,
    pub body: Vec<Instr>,
}

pub struct Instr {
    pub kind: InstrKind,
    /// The expression whose runtime error this instruction reports.
    pub span: Option<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Modulus,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnaryOp {
    Negate,
    Not,
}

pub enum InstrKind {
    Assign { dst: String, src: String },
    Number { dst: String, value: f64 },
    Boolean { dst: String, value: bool },
    Null { dst: String },
    Load { dst: String, label: String },
    Binary { dst: String, op: BinaryOp, lhs: String, rhs: String },
    Unary { dst: String, op: UnaryOp, src: String },
    /// Identity of references, equality of numbers, booleans and strings.
    Same { dst: String, lhs: String, rhs: String },
    Label(String),
    Goto(String),
    IfGoto { cond: String, label: String },
    Return(String),
    Param(String),
    Call { dst: String, function: String },
    /// Calls `method` on the first parameter, by its dynamic type.
    VCall { dst: String, type_name: String, method: String },
    Allocate { dst: String, type_name: String },
    GetAttr { dst: String, object: String, attribute: String },
    SetAttr { object: String, attribute: String, value: String },
    Array { dst: String, type_name: String, size: String },
    GetIndex { dst: String, vector: String, index: String },
    SetIndex { vector: String, index: String, value: String },
    Length { dst: String, vector: String },
    IsType { dst: String, value: String, type_name: String },
    Cast { dst: String, value: String, type_name: String },
    Print(String),
}

/// Names of the program's entry point and the runtime.
pub const ENTRY: &str = "$entry";
pub const CELL_TYPE: &str = "$Cell";
pub const CELL_VALUE: &str = "$Cell.value";
pub const INIT: &str = "$init";

/// Functions implemented by the runtime.
pub mod natives {
    pub const SQRT: &str = "$sqrt";
    pub const SIN: &str = "$sin";
    pub const COS: &str = "$cos";
    pub const EXP: &str = "$exp";
    pub const LOG: &str = "$log";
    pub const RAND: &str = "$rand";
    pub const CONCAT: &str = "$concat";
    pub const CONCAT_SPACE: &str = "$concat_space";
    pub const IS_VECTOR: &str = "$is_vector";
    pub const PUSH: &str = "$push";

    pub const OBJECT_TO_STRING: &str = "Object.toString";
    pub const OBJECT_HASH: &str = "Object.hash";
    pub const OBJECT_EQUALS: &str = "Object.equals";

    pub const STRING_SIZE: &str = "String.size";

    pub const VECTOR_SIZE: &str = "Vector.size";
    pub const VECTOR_NEXT: &str = "Vector.next";
    pub const VECTOR_CURRENT: &str = "Vector.current";
    pub const VECTOR_GET_INDEX: &str = "Vector.getIndex";
}

/// The label of a method or attribute of a type.
pub fn member(type_name: &str, name: &str) -> String {
    format!("{}.{}", type_name, name)
}
