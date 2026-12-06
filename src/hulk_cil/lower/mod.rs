//! Lowers a checked HULK program to CIL.

mod builder;
mod captures;

use crate::hulk_ast::{BinaryOp as AstBinaryOp, DecType, DecVar, Expr, Node, Span, UnaryOp as AstUnaryOp};
use crate::hulk_backend::{imp_type_name, unescape};
use crate::hulk_cil::ir::{
    member, natives, BinaryOp, Function, InstrKind, Program, TypeDef, UnaryOp, CELL_TYPE,
    CELL_VALUE, ENTRY, INIT,
};
use crate::hulk_semantic_check::builtins::{
    ITERABLE_PROTOCOL, ITER_FUNCTION, BUILTIN_FUNCTIONS, COS_FUNCTION, CURRENT_FUNCTION, EQUALS_FUNCTION, EXP_FUNCTION,
    E_CONSTANT, HASH_FUNCTION, INVOKE_FUNCTION, LOG_FUNCTION, NEXT_FUNCTION, OBJECT_TYPE,
    PI_CONSTANT, PRINT_FUNCTION, RAND_FUNCTION, RANGE_FUNCTION, RANGE_TYPE, SELF_VARIABLE,
    SIN_FUNCTION, SQRT_FUNCTION, TO_STRING_FUNCTION,
};
use crate::hulk_semantic_check::checked_program::{Call, CheckedProgram};
use builder::{Binding, FnBuilder};
use captures::{cells, dec_func_args, dec_name, free_names, var_id};
use std::collections::{HashMap, HashSet};

pub fn lower(checked: &CheckedProgram) -> Program {
    let mut lowerer = Lowerer {
        checked,
        cells: cells(&checked.program),
        types: vec![],
        data: vec![],
        strings: HashMap::new(),
        functions: vec![],
        lambdas: 0,
        function_values: HashSet::new(),
    };

    lowerer.type_defs();
    lowerer.range_functions();

    for node in &checked.program {
        match node {
            Node::Function { d, body, .. } => lowerer.global_function(&d.name(), dec_func_args(d), body),
            Node::Type {
                d,
                properties,
                functions,
                ..
            } => {
                lowerer.constructor(d, properties);
                for f in functions {
                    if let Node::Function { d: method, body, .. } = f {
                        lowerer.method(d.name(), &method.name(), dec_func_args(method), body);
                    }
                }
            }
            Node::Expression(main) => lowerer.entry(main),
            Node::Protocol { .. } | Node::Macro { .. } | Node::Error => {}
        }
    }

    Program {
        types: lowerer.types,
        data: lowerer.data,
        functions: lowerer.functions,
    }
}

struct Lowerer<'a> {
    checked: &'a CheckedProgram,
    /// Variables that live in a cell.
    cells: HashSet<usize>,
    types: Vec<TypeDef>,
    data: Vec<(String, String)>,
    strings: HashMap<String, String>,
    functions: Vec<Function>,
    lambdas: usize,
    /// Functions already given a type to be used as values.
    function_values: HashSet<String>,
}

/// The label of a method as `implementation` defines it. Vectors share their
/// native methods.
fn method_label(implementation: &str, method: &str) -> String {
    if implementation.ends_with("[]") {
        member("Vector", method)
    } else {
        member(implementation, method)
    }
}

/// The methods every object inherits from `Object`.
fn object_methods() -> Vec<(String, String)> {
    [EQUALS_FUNCTION, HASH_FUNCTION, TO_STRING_FUNCTION]
        .iter()
        .map(|m| (m.to_string(), member(OBJECT_TYPE, m)))
        .collect()
}

impl<'a> Lowerer<'a> {
    // Declarations

    /// One type for every type of the checked program, and the cell type.
    fn type_defs(&mut self) {
        let mut layouts: Vec<_> = self
            .checked
            .types
            .values()
            .filter(|layout| !layout.is_protocol)
            .collect();
        layouts.sort_by(|a, b| a.name.cmp(&b.name));

        for layout in layouts {
            self.types.push(TypeDef {
                name: layout.name.clone(),
                parent: layout.parent.clone(),
                attributes: layout
                    .attributes
                    .iter()
                    .map(|a| member(&a.owner, &a.name))
                    .collect(),
                methods: layout
                    .methods
                    .iter()
                    .map(|m| (m.name.clone(), method_label(&m.implementation, &m.name)))
                    .collect(),
                conforms: layout.conforms_to.clone(),
                signature: None,
            });
        }

        self.types.push(TypeDef {
            name: CELL_TYPE.to_string(),
            parent: None,
            attributes: vec![CELL_VALUE.to_string()],
            methods: object_methods(),
            conforms: vec![OBJECT_TYPE.to_string()],
            signature: None,
        });
    }

    /// The builtin `Range`, as the specification defines it (L925):
    /// `current = min - 1; next() => (self.current := self.current + 1) < self.max`.
    fn range_functions(&mut self) {
        let current = member(RANGE_TYPE, "current");
        let max = member(RANGE_TYPE, "max");
        let min = member(RANGE_TYPE, "min");

        let mut b = FnBuilder::new(member(RANGE_TYPE, INIT), Some(RANGE_TYPE.to_string()));
        let this = b.named_param(SELF_VARIABLE);
        let min_arg = b.param("min");
        let max_arg = b.param("max");
        let one = number(&mut b, 1.0);
        let start = b.temp();
        b.emit(InstrKind::SetAttr { object: this.clone(), attribute: min.clone(), value: min_arg.clone() });
        b.emit(InstrKind::SetAttr { object: this.clone(), attribute: max.clone(), value: max_arg });
        b.emit(InstrKind::Binary { dst: start.clone(), op: BinaryOp::Subtract, lhs: min_arg, rhs: one });
        b.emit(InstrKind::SetAttr { object: this.clone(), attribute: current.clone(), value: start });
        b.emit(InstrKind::Return(this));
        self.functions.push(b.finish());

        let mut b = FnBuilder::new(member(RANGE_TYPE, NEXT_FUNCTION), Some(RANGE_TYPE.to_string()));
        let this = b.named_param(SELF_VARIABLE);
        let value = b.temp();
        let one = number(&mut b, 1.0);
        let limit = b.temp();
        let result = b.temp();
        b.emit(InstrKind::GetAttr { dst: value.clone(), object: this.clone(), attribute: current.clone() });
        b.emit(InstrKind::Binary { dst: value.clone(), op: BinaryOp::Add, lhs: value.clone(), rhs: one });
        b.emit(InstrKind::SetAttr { object: this.clone(), attribute: current.clone(), value: value.clone() });
        b.emit(InstrKind::GetAttr { dst: limit.clone(), object: this, attribute: max });
        b.emit(InstrKind::Binary { dst: result.clone(), op: BinaryOp::Less, lhs: value, rhs: limit });
        b.emit(InstrKind::Return(result));
        self.functions.push(b.finish());

        let mut b = FnBuilder::new(member(RANGE_TYPE, CURRENT_FUNCTION), Some(RANGE_TYPE.to_string()));
        let this = b.named_param(SELF_VARIABLE);
        let value = b.temp();
        b.emit(InstrKind::GetAttr { dst: value.clone(), object: this, attribute: current });
        b.emit(InstrKind::Return(value));
        self.functions.push(b.finish());
    }

    fn global_function(&mut self, name: &str, args: &'a [DecVar], body: &'a Expr) {
        let mut b = FnBuilder::new(name.to_string(), None);
        self.bind_params(&mut b, args);
        self.finish_body(b, body);
    }

    fn method(&mut self, type_name: &str, name: &str, args: &'a [DecVar], body: &'a Expr) {
        let mut b = FnBuilder::new(member(type_name, name), Some(type_name.to_string()));
        let this = b.named_param(SELF_VARIABLE);
        b.bind(SELF_VARIABLE, Binding::Value(this));
        self.bind_params(&mut b, args);
        self.finish_body(b, body);
    }

    fn entry(&mut self, main: &'a Expr) {
        self.finish_body(FnBuilder::new(ENTRY.to_string(), None), main);
    }

    fn finish_body(&mut self, mut b: FnBuilder, body: &'a Expr) {
        let result = self.expr(&mut b, body);
        b.emit(InstrKind::Return(result));
        self.functions.push(b.finish());
    }

    /// `T.$init(self, args)` initializes the parent first, with the arguments
    /// passed to it or the inherited ones, and then the properties of `T`.
    fn constructor(&mut self, d: &'a DecType, properties: &'a Vec<(DecVar, Expr)>) {
        let type_name = d.name();
        let mut b = FnBuilder::new(member(type_name, INIT), Some(type_name.clone()));
        let this = b.named_param(SELF_VARIABLE);

        let (parent, parent_args): (Option<&String>, &'a [Expr]) = match d {
            DecType::WithInherits {
                inherits_name,
                inherits_args,
                ..
            } if inherits_name != OBJECT_TYPE => (Some(inherits_name), inherits_args),
            _ => (None, &[]),
        };

        // A type without arguments that passes none to its parent takes its
        // parent's arguments.
        let inherits_args = d.agrs().is_empty() && parent_args.is_empty() && parent.is_some();
        let params = if inherits_args {
            let names: Vec<String> = self.checked.types[type_name]
                .constructor
                .iter()
                .map(|(name, _)| name.clone())
                .collect();
            names.iter().map(|name| b.param(name)).collect()
        } else {
            self.bind_params(&mut b, d.agrs())
        };

        if let Some(parent) = parent {
            let values = if inherits_args {
                params
            } else {
                parent_args.iter().map(|e| self.expr(&mut b, e)).collect()
            };
            let ignored = b.temp();
            b.emit(InstrKind::Param(this.clone()));
            for value in values {
                b.emit(InstrKind::Param(value));
            }
            b.emit_at(
                InstrKind::Call { dst: ignored, function: member(parent, INIT) },
                d.span(),
            );
        }

        for (property, init) in properties {
            let value = self.expr(&mut b, init);
            b.emit(InstrKind::SetAttr {
                object: this.clone(),
                attribute: member(type_name, dec_name(property)),
                value,
            });
        }

        b.emit(InstrKind::Return(this));
        self.functions.push(b.finish());
    }

    /// Binds the arguments of a function, moving the captured ones that are
    /// assigned into cells. Returns the parameters.
    fn bind_params(&mut self, b: &mut FnBuilder, args: &'a [DecVar]) -> Vec<String> {
        args.iter()
            .map(|d| {
                let param = b.param(dec_name(d));
                if self.cells.contains(&var_id(d)) {
                    self.bind_value(b, d, param.clone());
                } else {
                    b.bind(dec_name(d), Binding::Value(param.clone()));
                }
                param
            })
            .collect()
    }

    /// Binds a variable to a value, in a cell if lambdas capture and assign it.
    fn bind_value(&mut self, b: &mut FnBuilder, d: &DecVar, value: String) {
        let name = dec_name(d);

        if self.cells.contains(&var_id(d)) {
            let cell = b.variable(name);
            b.emit(InstrKind::Allocate { dst: cell.clone(), type_name: CELL_TYPE.to_string() });
            b.emit(InstrKind::SetAttr { object: cell.clone(), attribute: CELL_VALUE.to_string(), value });
            b.bind(name, Binding::Cell(cell));
        } else {
            let local = b.variable(name);
            b.emit(InstrKind::Assign { dst: local.clone(), src: value });
            b.bind(name, Binding::Value(local));
        }
    }

    fn intern(&mut self, value: String) -> String {
        if let Some(label) = self.strings.get(&value) {
            return label.clone();
        }
        let label = format!("s{}", self.data.len());
        self.strings.insert(value.clone(), label.clone());
        self.data.push((label.clone(), value));
        label
    }

    fn static_type(&self, e: &Expr) -> String {
        self.checked
            .expr_type(e)
            .cloned()
            .unwrap_or_else(|| OBJECT_TYPE.to_string())
    }

    /// The types a value of type `name` conforms to, itself included.
    fn conforms_of(&self, name: &str) -> Vec<String> {
        let mut conforms = vec![name.to_string(), OBJECT_TYPE.to_string()];
        if let Some(layout) = self.checked.layout(name) {
            for t in &layout.conforms_to {
                if !conforms.contains(t) {
                    conforms.push(t.clone());
                }
            }
        }
        conforms
    }

    // Expressions

    /// Lowers an expression and returns the local that holds its value.
    fn expr(&mut self, b: &mut FnBuilder, e: &'a Expr) -> String {
        match e {
            Expr::Number(value, _) => number(b, value.parse().unwrap_or(f64::NAN)),
            Expr::String(value, _) => {
                let label = self.intern(unescape(value));
                let dst = b.temp();
                b.emit(InstrKind::Load { dst: dst.clone(), label });
                dst
            }
            Expr::Boolean(value, _) => {
                let dst = b.temp();
                b.emit(InstrKind::Boolean { dst: dst.clone(), value: *value });
                dst
            }
            Expr::Variable(name, _) => self.variable(b, e, name),
            Expr::Vector(items, _) => {
                let values: Vec<String> = items.iter().map(|item| self.expr(b, item)).collect();
                let size = number(b, values.len() as f64);
                let vector = b.temp();
                b.emit(InstrKind::Array { dst: vector.clone(), type_name: self.static_type(e), size });
                for (i, value) in values.into_iter().enumerate() {
                    let index = number(b, i as f64);
                    b.emit(InstrKind::SetIndex { vector: vector.clone(), index, value });
                }
                vector
            }
            Expr::BinaryOp { lhs, op, rhs, span } => self.binary(b, lhs, op, rhs, span),
            Expr::UnaryOp { op, expr, span } => {
                let src = self.expr(b, expr);
                let dst = b.temp();
                let op = match op {
                    AstUnaryOp::Negate => UnaryOp::Negate,
                    AstUnaryOp::Not => UnaryOp::Not,
                };
                b.emit_at(InstrKind::Unary { dst: dst.clone(), op, src }, span);
                dst
            }
            Expr::FunctionCall { invoke, args, span } => self.call(b, e, invoke, args, span),
            Expr::VecExpr {
                expr: body,
                variable,
                iterable,
                span,
            } => {
                let size = number(b, 0.0);
                let vector = b.temp();
                b.emit(InstrKind::Array { dst: vector.clone(), type_name: self.static_type(e), size });
                self.iterate(b, variable, iterable, span, |lowerer, b| {
                    let value = lowerer.expr(b, body);
                    let ignored = b.temp();
                    b.emit(InstrKind::Param(vector.clone()));
                    b.emit(InstrKind::Param(value));
                    b.emit(InstrKind::Call { dst: ignored, function: natives::PUSH.to_string() });
                });
                vector
            }
            Expr::Assign { expr_set, expr, span } => self.assign(b, expr_set, expr, span),
            Expr::IfElse {
                condition,
                then_branch,
                else_branch,
                span,
            } => {
                let cond = self.expr(b, condition);
                let result = b.temp();
                let then_label = b.label();
                let end = b.label();
                b.emit_at(InstrKind::IfGoto { cond, label: then_label.clone() }, span);
                let value = self.expr(b, else_branch);
                b.emit(InstrKind::Assign { dst: result.clone(), src: value });
                b.emit(InstrKind::Goto(end.clone()));
                b.emit(InstrKind::Label(then_label));
                let value = self.expr(b, then_branch);
                b.emit(InstrKind::Assign { dst: result.clone(), src: value });
                b.emit(InstrKind::Label(end));
                result
            }
            Expr::For {
                d,
                iterable,
                expr: body,
                span,
            } => {
                let last = b.temp();
                b.emit(InstrKind::Null { dst: last.clone() });
                self.iterate(b, d, iterable, span, |lowerer, b| {
                    let value = lowerer.expr(b, body);
                    b.emit(InstrKind::Assign { dst: last.clone(), src: value });
                });
                last
            }
            Expr::While { condition, expr: body, span } => {
                let last = b.temp();
                let start = b.label();
                let body_label = b.label();
                let end = b.label();
                b.emit(InstrKind::Null { dst: last.clone() });
                b.emit(InstrKind::Label(start.clone()));
                let cond = self.expr(b, condition);
                b.emit_at(InstrKind::IfGoto { cond, label: body_label.clone() }, span);
                b.emit(InstrKind::Goto(end.clone()));
                b.emit(InstrKind::Label(body_label));
                let value = self.expr(b, body);
                b.emit(InstrKind::Assign { dst: last.clone(), src: value });
                b.emit(InstrKind::Goto(start));
                b.emit(InstrKind::Label(end));
                last
            }
            Expr::Block { exprs, .. } => {
                let mut last = None;
                for e in exprs {
                    last = Some(self.expr(b, e));
                }
                last.unwrap_or_else(|| {
                    let dst = b.temp();
                    b.emit(InstrKind::Null { dst: dst.clone() });
                    dst
                })
            }
            Expr::Let { variables, expr, .. } => {
                let mark = b.mark();
                for (d, init) in variables {
                    let value = self.expr(b, init);
                    self.bind_value(b, d, value);
                }
                let result = self.expr(b, expr);
                b.restore(mark);
                result
            }
            Expr::Property { expr, name, .. } => {
                let object = self.expr(b, expr);
                let dst = b.temp();
                let owner = b.owner.clone().unwrap_or_default();
                b.emit(InstrKind::GetAttr { dst: dst.clone(), object, attribute: member(&owner, name) });
                dst
            }
            Expr::NewType { name, args, span } => {
                let values: Vec<String> = args.iter().map(|a| self.expr(b, a)).collect();
                self.construct(b, name, values, span)
            }
            Expr::Index { expr_arr, expr, span } => {
                let vector = self.expr(b, expr_arr);
                let index = self.expr(b, expr);
                let dst = b.temp();
                b.emit_at(InstrKind::GetIndex { dst: dst.clone(), vector, index }, span);
                dst
            }
            Expr::As { expr, imp_type, span } => {
                let value = self.expr(b, expr);
                let dst = b.temp();
                b.emit_at(
                    InstrKind::Cast { dst: dst.clone(), value, type_name: imp_type_name(imp_type) },
                    span,
                );
                dst
            }
            Expr::Is { expr, imp_type, .. } => {
                let value = self.expr(b, expr);
                let dst = b.temp();
                b.emit(InstrKind::IsType { dst: dst.clone(), value, type_name: imp_type_name(imp_type) });
                dst
            }
            Expr::Lambda { args, expr: body, .. } => self.lambda(b, e, args, body),
            // Macros are expanded before the backends run.
            Expr::BlockCall { .. } | Expr::Symbol(..) | Expr::Match { .. } | Expr::Error => {
                let dst = b.temp();
                b.emit(InstrKind::Null { dst: dst.clone() });
                dst
            }
        }
    }

    fn variable(&mut self, b: &mut FnBuilder, e: &Expr, name: &str) -> String {
        let dst = b.temp();

        match b.lookup(name).cloned() {
            Some(Binding::Value(local)) => b.emit(InstrKind::Assign { dst: dst.clone(), src: local }),
            Some(Binding::Cell(cell)) => b.emit(InstrKind::GetAttr {
                dst: dst.clone(),
                object: cell,
                attribute: CELL_VALUE.to_string(),
            }),
            None if name == PI_CONSTANT => {
                b.emit(InstrKind::Number { dst: dst.clone(), value: std::f64::consts::PI })
            }
            None if name == E_CONSTANT => {
                b.emit(InstrKind::Number { dst: dst.clone(), value: std::f64::consts::E })
            }
            None => {
                let type_name = self.function_value(name, &self.static_type(e));
                b.emit(InstrKind::Allocate { dst: dst.clone(), type_name });
            }
        }

        dst
    }

    fn binary(
        &mut self,
        b: &mut FnBuilder,
        lhs: &'a Expr,
        op: &AstBinaryOp,
        rhs: &'a Expr,
        span: &Span,
    ) -> String {
        // Logical operators short-circuit.
        if let AstBinaryOp::And | AstBinaryOp::Or = op {
            let result = b.temp();
            let left = self.expr(b, lhs);
            b.emit(InstrKind::Assign { dst: result.clone(), src: left.clone() });
            let end = b.label();
            if *op == AstBinaryOp::Or {
                b.emit_at(InstrKind::IfGoto { cond: left, label: end.clone() }, span);
            } else {
                let right_label = b.label();
                b.emit_at(InstrKind::IfGoto { cond: left, label: right_label.clone() }, span);
                b.emit(InstrKind::Goto(end.clone()));
                b.emit(InstrKind::Label(right_label));
            }
            let right = self.expr(b, rhs);
            b.emit(InstrKind::Assign { dst: result.clone(), src: right });
            b.emit(InstrKind::Label(end));
            return result;
        }

        let left = self.expr(b, lhs);
        let right = self.expr(b, rhs);
        let dst = b.temp();

        let op = match op {
            AstBinaryOp::Concat | AstBinaryOp::SpaceConcat => {
                let native = if *op == AstBinaryOp::Concat {
                    natives::CONCAT
                } else {
                    natives::CONCAT_SPACE
                };
                b.emit(InstrKind::Param(left));
                b.emit(InstrKind::Param(right));
                b.emit_at(InstrKind::Call { dst: dst.clone(), function: native.to_string() }, span);
                return dst;
            }
            AstBinaryOp::Add => BinaryOp::Add,
            AstBinaryOp::Subtract => BinaryOp::Subtract,
            AstBinaryOp::Multiply => BinaryOp::Multiply,
            AstBinaryOp::Divide => BinaryOp::Divide,
            AstBinaryOp::Power => BinaryOp::Power,
            AstBinaryOp::Modulus => BinaryOp::Modulus,
            AstBinaryOp::Less => BinaryOp::Less,
            AstBinaryOp::LessEqual => BinaryOp::LessEqual,
            AstBinaryOp::Greater => BinaryOp::Greater,
            AstBinaryOp::GreaterEqual => BinaryOp::GreaterEqual,
            AstBinaryOp::Equal => BinaryOp::Equal,
            AstBinaryOp::NotEqual => BinaryOp::NotEqual,
            AstBinaryOp::And | AstBinaryOp::Or => unreachable!(),
        };
        b.emit_at(InstrKind::Binary { dst: dst.clone(), op, lhs: left, rhs: right }, span);
        dst
    }

    fn assign(&mut self, b: &mut FnBuilder, target: &'a Expr, expr: &'a Expr, span: &Span) -> String {
        match target {
            Expr::Variable(name, _) => {
                let value = self.expr(b, expr);
                match b.lookup(name).cloned() {
                    Some(Binding::Value(local)) => {
                        b.emit(InstrKind::Assign { dst: local, src: value.clone() })
                    }
                    Some(Binding::Cell(cell)) => b.emit(InstrKind::SetAttr {
                        object: cell,
                        attribute: CELL_VALUE.to_string(),
                        value: value.clone(),
                    }),
                    None => {}
                }
                value
            }
            Expr::Property { expr: object, name, .. } => {
                let object = self.expr(b, object);
                let value = self.expr(b, expr);
                let owner = b.owner.clone().unwrap_or_default();
                b.emit(InstrKind::SetAttr { object, attribute: member(&owner, name), value: value.clone() });
                value
            }
            Expr::Index { expr_arr, expr: index, .. } => {
                let vector = self.expr(b, expr_arr);
                let index = self.expr(b, index);
                let value = self.expr(b, expr);
                b.emit_at(InstrKind::SetIndex { vector, index, value: value.clone() }, span);
                value
            }
            _ => self.expr(b, expr),
        }
    }

    // Calls

    fn call(
        &mut self,
        b: &mut FnBuilder,
        e: &'a Expr,
        invoke: &'a Expr,
        args: &'a Vec<Expr>,
        span: &Span,
    ) -> String {
        let call = self
            .checked
            .call(e)
            .cloned()
            .expect("every call is resolved by the semantic check");

        // The receiver or the callee is evaluated before the arguments.
        let receiver = match (&call, invoke) {
            (Call::Method { .. }, Expr::Property { expr, .. }) => Some(self.expr(b, expr)),
            (Call::Value, _) => Some(self.expr(b, invoke)),
            (Call::Base { .. }, _) => Some(self.variable(b, invoke, SELF_VARIABLE)),
            _ => None,
        };
        let values: Vec<String> = args.iter().map(|a| self.expr(b, a)).collect();

        match call {
            Call::Function(name) => self.emit_call(b, &name, values, span),
            Call::Builtin(name) => self.builtin(b, &name, values, span),
            Call::Method { receiver_type, method } => {
                self.emit_vcall(b, &receiver_type, &method, receiver.unwrap(), values, span)
            }
            Call::Base { implementation, method } => {
                let mut all = vec![receiver.unwrap()];
                all.extend(values);
                self.emit_call(b, &method_label(&implementation, &method), all, span)
            }
            Call::Value => {
                let type_name = self.static_type(invoke);
                self.emit_vcall(b, &type_name, INVOKE_FUNCTION, receiver.unwrap(), values, span)
            }
        }
    }

    fn emit_call(&mut self, b: &mut FnBuilder, function: &str, args: Vec<String>, span: &Span) -> String {
        let dst = b.temp();
        for arg in args {
            b.emit(InstrKind::Param(arg));
        }
        b.emit_at(InstrKind::Call { dst: dst.clone(), function: function.to_string() }, span);
        dst
    }

    fn emit_vcall(
        &mut self,
        b: &mut FnBuilder,
        type_name: &str,
        method: &str,
        receiver: String,
        args: Vec<String>,
        span: &Span,
    ) -> String {
        let dst = b.temp();
        b.emit(InstrKind::Param(receiver));
        for arg in args {
            b.emit(InstrKind::Param(arg));
        }
        b.emit_at(
            InstrKind::VCall { dst: dst.clone(), type_name: type_name.to_string(), method: method.to_string() },
            span,
        );
        dst
    }

    fn builtin(&mut self, b: &mut FnBuilder, name: &str, args: Vec<String>, span: &Span) -> String {
        let native = match name {
            PRINT_FUNCTION => {
                let value = args[0].clone();
                let text = self.emit_vcall(b, OBJECT_TYPE, TO_STRING_FUNCTION, value.clone(), vec![], span);
                b.emit_at(InstrKind::Print(text), span);
                return value;
            }
            RANGE_FUNCTION => return self.construct(b, RANGE_TYPE, args, span),
            SQRT_FUNCTION => natives::SQRT,
            SIN_FUNCTION => natives::SIN,
            COS_FUNCTION => natives::COS,
            EXP_FUNCTION => natives::EXP,
            LOG_FUNCTION => natives::LOG,
            RAND_FUNCTION => natives::RAND,
            _ => unreachable!("unknown builtin {}", name),
        };
        self.emit_call(b, native, args, span)
    }

    fn construct(&mut self, b: &mut FnBuilder, type_name: &str, args: Vec<String>, span: &Span) -> String {
        let object = b.temp();
        b.emit(InstrKind::Allocate { dst: object.clone(), type_name: type_name.to_string() });
        let mut all = vec![object.clone()];
        all.extend(args);
        self.emit_call(b, &member(type_name, INIT), all, span);
        object
    }

    // Loops

    /// Runs `body` for every element of `iterable`, bound to `d`. Vectors are
    /// walked by index; other values through `next()` and `current()`.
    fn iterate(
        &mut self,
        b: &mut FnBuilder,
        d: &'a DecVar,
        iterable: &'a Expr,
        span: &Span,
        body: impl FnOnce(&mut Self, &mut FnBuilder),
    ) {
        let mut iterable_type = self.static_type(iterable);
        let mut value = self.expr(b, iterable);

        // An enumerable is iterated through the iterable its iter() returns
        // (L990).
        if !iterable_type.ends_with("[]") && !self.checked.conforms(&iterable_type, ITERABLE_PROTOCOL) {
            let returned = self
                .checked
                .layout(&iterable_type)
                .and_then(|layout| layout.methods.iter().find(|m| m.name == ITER_FUNCTION))
                .map(|m| m.signature.return_type.clone())
                .unwrap_or_else(|| ITERABLE_PROTOCOL.to_string());
            value = self.emit_vcall(b, &iterable_type, ITER_FUNCTION, value, vec![], span);
            iterable_type = returned;
        }

        let is_vector = b.temp();
        if iterable_type.ends_with("[]") {
            b.emit(InstrKind::Boolean { dst: is_vector.clone(), value: true });
        } else {
            b.emit(InstrKind::Param(value.clone()));
            b.emit(InstrKind::Call { dst: is_vector.clone(), function: natives::IS_VECTOR.to_string() });
        }

        let index = number(b, -1.0);
        let one = number(b, 1.0);
        let element = b.temp();
        let flag = b.temp();
        let size = b.temp();
        let [start, vector_next, protocol_get, vector_get, body_label, end] =
            [(); 6].map(|_| b.label());

        b.emit(InstrKind::Label(start.clone()));
        b.emit(InstrKind::IfGoto { cond: is_vector, label: vector_next.clone() });

        b.emit(InstrKind::Param(value.clone()));
        b.emit_at(
            InstrKind::VCall { dst: flag.clone(), type_name: iterable_type.clone(), method: NEXT_FUNCTION.to_string() },
            span,
        );
        b.emit_at(InstrKind::IfGoto { cond: flag.clone(), label: protocol_get.clone() }, span);
        b.emit(InstrKind::Goto(end.clone()));
        b.emit(InstrKind::Label(protocol_get));
        b.emit(InstrKind::Param(value.clone()));
        b.emit_at(
            InstrKind::VCall { dst: element.clone(), type_name: iterable_type, method: CURRENT_FUNCTION.to_string() },
            span,
        );
        b.emit(InstrKind::Goto(body_label.clone()));

        b.emit(InstrKind::Label(vector_next));
        b.emit(InstrKind::Binary { dst: index.clone(), op: BinaryOp::Add, lhs: index.clone(), rhs: one });
        b.emit(InstrKind::Length { dst: size.clone(), vector: value.clone() });
        b.emit(InstrKind::Binary { dst: flag.clone(), op: BinaryOp::Less, lhs: index.clone(), rhs: size });
        b.emit(InstrKind::IfGoto { cond: flag, label: vector_get.clone() });
        b.emit(InstrKind::Goto(end.clone()));
        b.emit(InstrKind::Label(vector_get));
        b.emit_at(InstrKind::GetIndex { dst: element.clone(), vector: value, index }, span);

        b.emit(InstrKind::Label(body_label));
        let mark = b.mark();
        self.bind_value(b, d, element);
        body(self, b);
        b.restore(mark);
        b.emit(InstrKind::Goto(start));
        b.emit(InstrKind::Label(end));
    }

    // Functions as values

    /// A lambda is an object of a new type, with the variables it captures as
    /// attributes and an `invoke` method: the cells of the ones that are
    /// assigned, the values of the others.
    fn lambda(&mut self, b: &mut FnBuilder, e: &Expr, args: &'a [DecVar], body: &'a Expr) -> String {
        let type_name = format!("$Lambda{}", self.lambdas);
        self.lambdas += 1;
        let signature = self.static_type(e);

        let captures: Vec<(String, Binding)> = free_names(args, body)
            .into_iter()
            .filter_map(|name| b.lookup(&name).cloned().map(|binding| (name, binding)))
            .collect();

        let mut f = FnBuilder::new(member(&type_name, INVOKE_FUNCTION), b.owner.clone());
        let closure = f.named_param("closure");
        let params: Vec<String> = args.iter().map(|d| f.param(dec_name(d))).collect();
        for (name, binding) in &captures {
            let local = f.variable(name);
            f.emit(InstrKind::GetAttr {
                dst: local.clone(),
                object: closure.clone(),
                attribute: member(&type_name, name),
            });
            f.bind(
                name,
                match binding {
                    Binding::Value(_) => Binding::Value(local),
                    Binding::Cell(_) => Binding::Cell(local),
                },
            );
        }
        for (d, param) in args.iter().zip(params) {
            if self.cells.contains(&var_id(d)) {
                self.bind_value(&mut f, d, param);
            } else {
                f.bind(dec_name(d), Binding::Value(param));
            }
        }
        self.finish_body(f, body);

        let mut methods = object_methods();
        methods.push((INVOKE_FUNCTION.to_string(), member(&type_name, INVOKE_FUNCTION)));
        self.types.push(TypeDef {
            name: type_name.clone(),
            parent: None,
            attributes: captures.iter().map(|(name, _)| member(&type_name, name)).collect(),
            methods,
            conforms: self.conforms_of(&signature),
            signature: Some(signature),
        });

        let object = b.temp();
        b.emit(InstrKind::Allocate { dst: object.clone(), type_name: type_name.clone() });
        for (name, binding) in captures {
            b.emit(InstrKind::SetAttr {
                object: object.clone(),
                attribute: member(&type_name, &name),
                value: binding.local().clone(),
            });
        }
        object
    }

    /// The type of a global or builtin function used as a value, whose
    /// `invoke` calls it.
    fn function_value(&mut self, name: &str, signature: &str) -> String {
        let type_name = format!("$Function_{}", name);
        if !self.function_values.insert(name.to_string()) {
            return type_name;
        }

        let arity = match self.checked.functions.get(name) {
            Some(f) => f.args.len(),
            None => BUILTIN_FUNCTIONS
                .iter()
                .find(|(builtin, _)| *builtin == name)
                .map_or(0, |(_, arity)| *arity),
        };

        let mut f = FnBuilder::new(member(&type_name, INVOKE_FUNCTION), None);
        f.named_param("closure");
        let params: Vec<String> = (0..arity).map(|i| f.param(&format!("a{}", i))).collect();
        let result = if self.checked.functions.contains_key(name) {
            self.emit_call(&mut f, name, params, &Span::default())
        } else {
            self.builtin(&mut f, name, params, &Span::default())
        };
        f.emit(InstrKind::Return(result));
        self.functions.push(f.finish());

        let mut methods = object_methods();
        methods.push((INVOKE_FUNCTION.to_string(), member(&type_name, INVOKE_FUNCTION)));
        self.types.push(TypeDef {
            name: type_name.clone(),
            parent: None,
            attributes: vec![],
            methods,
            conforms: self.conforms_of(signature),
            signature: Some(signature.to_string()),
        });

        type_name
    }
}

fn number(b: &mut FnBuilder, value: f64) -> String {
    let dst = b.temp();
    b.emit(InstrKind::Number { dst: dst.clone(), value });
    dst
}
