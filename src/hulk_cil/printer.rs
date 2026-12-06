use crate::hulk_cil::ir::{BinaryOp, Function, InstrKind, Program, TypeDef, UnaryOp};
use std::fmt::{self, Display, Formatter};

impl Display for Program {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        writeln!(f, ".TYPES")?;
        for t in &self.types {
            writeln!(f)?;
            write!(f, "{}", t)?;
        }

        writeln!(f, "\n.DATA\n")?;
        for (label, value) in &self.data {
            writeln!(f, "{} = {:?} ;", label, value)?;
        }

        writeln!(f, "\n.CODE")?;
        for function in &self.functions {
            writeln!(f)?;
            write!(f, "{}", function)?;
        }

        Ok(())
    }
}

impl Display for TypeDef {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        write!(f, "type {}", self.name)?;
        if let Some(parent) = &self.parent {
            write!(f, " inherits {}", parent)?;
        }
        if let Some(signature) = &self.signature {
            write!(f, " : {}", signature)?;
        }
        writeln!(f, " {{")?;

        for attribute in &self.attributes {
            writeln!(f, "    attribute {} ;", attribute)?;
        }
        for (name, label) in &self.methods {
            writeln!(f, "    method {} : {} ;", name, label)?;
        }
        writeln!(f, "    conforms {} ;", self.conforms.join(", "))?;

        writeln!(f, "}}")
    }
}

impl Display for Function {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        writeln!(f, "function {} {{", self.name)?;

        for param in &self.params {
            writeln!(f, "    PARAM {} ;", param)?;
        }
        for local in &self.locals {
            writeln!(f, "    LOCAL {} ;", local)?;
        }

        for instr in &self.body {
            match &instr.kind {
                InstrKind::Label(label) => writeln!(f, "  LABEL {} ;", label)?,
                kind => writeln!(f, "    {} ;", kind)?,
            }
        }

        writeln!(f, "}}")
    }
}

impl Display for InstrKind {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        match self {
            InstrKind::Assign { dst, src } => write!(f, "{} = {}", dst, src),
            InstrKind::Number { dst, value } => write!(f, "{} = {}", dst, value),
            InstrKind::Boolean { dst, value } => {
                write!(f, "{} = {}", dst, if *value { "TRUE" } else { "FALSE" })
            }
            InstrKind::Null { dst } => write!(f, "{} = NULL", dst),
            InstrKind::Load { dst, label } => write!(f, "{} = LOAD {}", dst, label),
            InstrKind::Binary { dst, op, lhs, rhs } => {
                write!(f, "{} = {} {} {}", dst, lhs, op, rhs)
            }
            InstrKind::Unary { dst, op, src } => {
                let op = match op {
                    UnaryOp::Negate => "NEG",
                    UnaryOp::Not => "NOT",
                };
                write!(f, "{} = {} {}", dst, op, src)
            }
            InstrKind::Same { dst, lhs, rhs } => write!(f, "{} = SAME {} {}", dst, lhs, rhs),
            InstrKind::Label(label) => write!(f, "LABEL {}", label),
            InstrKind::Goto(label) => write!(f, "GOTO {}", label),
            InstrKind::IfGoto { cond, label } => write!(f, "IF {} GOTO {}", cond, label),
            InstrKind::Return(value) => write!(f, "RETURN {}", value),
            InstrKind::Param(value) => write!(f, "PARAM {}", value),
            InstrKind::Call { dst, function } => write!(f, "{} = CALL {}", dst, function),
            InstrKind::VCall {
                dst,
                type_name,
                method,
            } => write!(f, "{} = VCALL {} {}", dst, type_name, method),
            InstrKind::Allocate { dst, type_name } => {
                write!(f, "{} = ALLOCATE {}", dst, type_name)
            }
            InstrKind::GetAttr {
                dst,
                object,
                attribute,
            } => write!(f, "{} = GETATTR {} {}", dst, object, attribute),
            InstrKind::SetAttr {
                object,
                attribute,
                value,
            } => write!(f, "SETATTR {} {} {}", object, attribute, value),
            InstrKind::Array {
                dst,
                type_name,
                size,
            } => write!(f, "{} = ARRAY {} {}", dst, type_name, size),
            InstrKind::GetIndex { dst, vector, index } => {
                write!(f, "{} = GETINDEX {} {}", dst, vector, index)
            }
            InstrKind::SetIndex {
                vector,
                index,
                value,
            } => write!(f, "SETINDEX {} {} {}", vector, index, value),
            InstrKind::Length { dst, vector } => write!(f, "{} = LENGTH {}", dst, vector),
            InstrKind::IsType {
                dst,
                value,
                type_name,
            } => write!(f, "{} = ISTYPE {} {}", dst, value, type_name),
            InstrKind::Cast {
                dst,
                value,
                type_name,
            } => write!(f, "{} = CAST {} {}", dst, value, type_name),
            InstrKind::Print(value) => write!(f, "PRINT {}", value),
        }
    }
}

impl Display for BinaryOp {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        let op = match self {
            BinaryOp::Add => "+",
            BinaryOp::Subtract => "-",
            BinaryOp::Multiply => "*",
            BinaryOp::Divide => "/",
            BinaryOp::Power => "^",
            BinaryOp::Modulus => "%",
            BinaryOp::Less => "<",
            BinaryOp::LessEqual => "<=",
            BinaryOp::Greater => ">",
            BinaryOp::GreaterEqual => ">=",
            BinaryOp::Equal => "==",
            BinaryOp::NotEqual => "!=",
        };
        write!(f, "{}", op)
    }
}
