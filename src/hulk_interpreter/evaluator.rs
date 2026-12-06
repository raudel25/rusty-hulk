use crate::hulk_ast::{BinaryOp, DecVar, Expr, ImpType, Span, UnaryOp};
use crate::hulk_backend::RuntimeError;
use crate::hulk_interpreter::builtins::{builtin_arity, builtin_name};
use crate::hulk_interpreter::environment::{Frame, Scope, ScopeRef};
use crate::hulk_interpreter::runtime_types::{dec_var_name, MethodInfo, RuntimeTypes};
use crate::hulk_interpreter::value::{format_number, unescape, Function, Instance, Value, Vector};
use crate::hulk_semantic_check::builtins::{
    BASE_FUNCTION, BOOLEAN_TYPE, CURRENT_FUNCTION, EQUALS_FUNCTION, E_CONSTANT, GET_INDEX_FUNCTION,
    HASH_FUNCTION, INVOKE_FUNCTION, NEXT_FUNCTION, NUMBER_TYPE, OBJECT_TYPE, PI_CONSTANT,
    SELF_VARIABLE, SET_INDEX_FUNCTION, SIZE_FUNCTION, STRING_TYPE, TO_STRING_FUNCTION,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::rc::Rc;

/// Maximum depth of nested calls before reporting a stack overflow.
pub const MAX_DEPTH: usize = 10_000;

pub type EvalResult<'a> = Result<Value<'a>, RuntimeError>;

pub struct Evaluator<'a, 't> {
    pub(super) types: &'t RuntimeTypes<'a>,
    pub(super) out: &'t mut dyn Write,
    globals: ScopeRef<'a>,
    scope: ScopeRef<'a>,
    frame: Frame<'a>,
    depth: usize,
    pub(super) seed: u64,
}

fn error<'a>(message: String, span: &Span) -> EvalResult<'a> {
    Err(RuntimeError::new(message, span.clone()))
}

impl<'a, 't> Evaluator<'a, 't> {
    pub fn new(types: &'t RuntimeTypes<'a>, out: &'t mut dyn Write) -> Self {
        let globals = Scope::root();
        globals.declare(PI_CONSTANT, Value::Number(std::f64::consts::PI));
        globals.declare(E_CONSTANT, Value::Number(std::f64::consts::E));

        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
            | 1;

        Self {
            types,
            out,
            scope: Scope::child(&globals),
            globals,
            frame: Frame::default(),
            depth: 0,
            seed,
        }
    }

    pub fn eval(&mut self, expr: &'a Expr) -> EvalResult<'a> {
        match expr {
            Expr::Number(value, span) => match value.parse::<f64>() {
                Ok(n) => Ok(Value::Number(n)),
                Err(_) => error(format!("Invalid number {}", value), span),
            },
            Expr::String(value, _) => Ok(Value::string(&unescape(value))),
            Expr::Boolean(value, _) => Ok(Value::Boolean(*value)),
            Expr::Variable(name, span) => self.variable(name, span),
            Expr::Vector(elements, _) => {
                let items = self.eval_all(elements)?;
                Ok(Value::Vector(Rc::new(Vector::new(items))))
            }
            Expr::BinaryOp { lhs, op, rhs, span } => self.binary(lhs, op, rhs, span),
            Expr::UnaryOp { op, expr, span } => {
                let value = self.eval(expr)?;
                match op {
                    UnaryOp::Negate => Ok(Value::Number(-self.number(&value, span)?)),
                    UnaryOp::Not => Ok(Value::Boolean(!self.boolean(&value, span)?)),
                }
            }
            Expr::FunctionCall { invoke, args, span } => self.call(invoke, args, span),
            Expr::VecExpr {
                expr,
                variable,
                iterable,
                span,
            } => {
                let mut items = vec![];
                self.iterate(variable, iterable, span, |s| {
                    items.push(s.eval(expr)?);
                    Ok(())
                })?;
                Ok(Value::Vector(Rc::new(Vector::new(items))))
            }
            Expr::Assign {
                expr_set,
                expr,
                span,
            } => self.assign(expr_set, expr, span),
            Expr::IfElse {
                condition,
                then_branch,
                else_branch,
                span,
            } => {
                let value = self.eval(condition)?;
                if self.boolean(&value, span)? {
                    self.eval(then_branch)
                } else {
                    self.eval(else_branch)
                }
            }
            Expr::For {
                d,
                iterable,
                expr,
                span,
            } => {
                let mut last = Value::Null;
                self.iterate(d, iterable, span, |s| {
                    last = s.eval(expr)?;
                    Ok(())
                })?;
                Ok(last)
            }
            Expr::While {
                condition,
                expr,
                span,
            } => {
                let mut last = Value::Null;
                loop {
                    let value = self.eval(condition)?;
                    if !self.boolean(&value, span)? {
                        break;
                    }
                    last = self.eval(expr)?;
                }
                Ok(last)
            }
            Expr::Block { exprs, .. } => {
                let mut last = Value::Null;
                for e in exprs {
                    last = self.eval(e)?;
                }
                Ok(last)
            }
            Expr::Let {
                variables, expr, ..
            } => {
                let outer = self.scope.clone();
                let result = self.eval_let(variables, expr);
                self.scope = outer;
                result
            }
            Expr::Property { expr, name, span } => {
                let receiver = self.eval(expr)?;
                self.property(&receiver, name, span)
            }
            Expr::NewType { name, args, span } => {
                let args = self.eval_all(args)?;
                self.construct(name, args, span)
            }
            Expr::Index {
                expr_arr,
                expr,
                span,
            } => {
                let vector = self.eval(expr_arr)?;
                let index = self.eval(expr)?;
                self.get_index(&vector, &index, span)
            }
            Expr::As {
                expr,
                imp_type,
                span,
            } => {
                let value = self.eval(expr)?;
                if self.conforms(&value, imp_type) {
                    Ok(value)
                } else {
                    error(
                        format!(
                            "Cannot cast {} to {}",
                            value.type_name(),
                            imp_type_name(imp_type)
                        ),
                        span,
                    )
                }
            }
            Expr::Is { expr, imp_type, .. } => {
                let value = self.eval(expr)?;
                Ok(Value::Boolean(self.conforms(&value, imp_type)))
            }
            Expr::Lambda { args, expr, .. } => Ok(Value::Function(Rc::new(Function::Lambda {
                args: args.iter().map(dec_var_name).collect(),
                body: expr,
                scope: self.scope.clone(),
                frame: self.frame.clone(),
            }))),
            Expr::Error => error("Invalid expression".to_string(), &Span::default()),
        }
    }

    fn eval_all(&mut self, exprs: &'a Vec<Expr>) -> Result<Vec<Value<'a>>, RuntimeError> {
        exprs.iter().map(|e| self.eval(e)).collect()
    }

    /// Each variable is bound in a new scope, so later ones see the earlier.
    fn eval_let(&mut self, variables: &'a Vec<(DecVar, Expr)>, body: &'a Expr) -> EvalResult<'a> {
        for (d, init) in variables {
            let value = self.eval(init)?;
            let scope = Scope::child(&self.scope);
            scope.declare(dec_var_name(d), value);
            self.scope = scope;
        }
        self.eval(body)
    }

    fn variable(&mut self, name: &'a str, span: &Span) -> EvalResult<'a> {
        if let Some(value) = self.scope.get(name) {
            return Ok(value);
        }
        if self.types.functions.contains_key(name) {
            return Ok(Value::Function(Rc::new(Function::Global(name))));
        }
        if let Some(builtin) = builtin_name(name) {
            return Ok(Value::Function(Rc::new(Function::Builtin(builtin))));
        }
        error(format!("Variable {} is not defined", name), span)
    }

    // Operators

    fn binary(&mut self, lhs: &'a Expr, op: &BinaryOp, rhs: &'a Expr, span: &Span) -> EvalResult<'a> {
        let left = self.eval(lhs)?;

        // Logical operators short-circuit.
        match op {
            BinaryOp::And | BinaryOp::Or => {
                let left = self.boolean(&left, span)?;
                if left == (*op == BinaryOp::Or) {
                    return Ok(Value::Boolean(left));
                }
                let right = self.eval(rhs)?;
                return Ok(Value::Boolean(self.boolean(&right, span)?));
            }
            _ => {}
        }

        let right = self.eval(rhs)?;

        match op {
            BinaryOp::Concat | BinaryOp::SpaceConcat => {
                let separator = if *op == BinaryOp::SpaceConcat { " " } else { "" };
                let left = self.to_string(&left, span)?;
                let right = self.to_string(&right, span)?;
                return Ok(Value::string(&format!("{}{}{}", left, separator, right)));
            }
            BinaryOp::Equal | BinaryOp::NotEqual => {
                self.check_not_null(&left, span)?;
                self.check_not_null(&right, span)?;
                return Ok(Value::Boolean(left.same(&right) == (*op == BinaryOp::Equal)));
            }
            _ => {}
        }

        let a = self.number(&left, span)?;
        let b = self.number(&right, span)?;

        Ok(match op {
            BinaryOp::Add => Value::Number(a + b),
            BinaryOp::Subtract => Value::Number(a - b),
            BinaryOp::Multiply => Value::Number(a * b),
            BinaryOp::Divide => Value::Number(a / b),
            BinaryOp::Power => Value::Number(a.powf(b)),
            BinaryOp::Modulus => Value::Number(a % b),
            BinaryOp::Less => Value::Boolean(a < b),
            BinaryOp::LessEqual => Value::Boolean(a <= b),
            BinaryOp::Greater => Value::Boolean(a > b),
            BinaryOp::GreaterEqual => Value::Boolean(a >= b),
            _ => unreachable!(),
        })
    }

    fn check_not_null(&self, value: &Value<'a>, span: &Span) -> Result<(), RuntimeError> {
        match value {
            Value::Null => Err(null_error(span)),
            _ => Ok(()),
        }
    }

    pub(super) fn number(&self, value: &Value<'a>, span: &Span) -> Result<f64, RuntimeError> {
        match value {
            Value::Number(n) => Ok(*n),
            Value::Null => Err(null_error(span)),
            other => Err(RuntimeError::new(
                format!("Expected Number, got {}", other.type_name()),
                span.clone(),
            )),
        }
    }

    fn boolean(&self, value: &Value<'a>, span: &Span) -> Result<bool, RuntimeError> {
        match value {
            Value::Boolean(b) => Ok(*b),
            Value::Null => Err(null_error(span)),
            other => Err(RuntimeError::new(
                format!("Expected Boolean, got {}", other.type_name()),
                span.clone(),
            )),
        }
    }

    /// The text of a value, using the `toString()` of objects.
    pub(super) fn to_string(&mut self, value: &Value<'a>, span: &Span) -> Result<String, RuntimeError> {
        match value {
            Value::Number(n) => Ok(format_number(*n)),
            Value::String(s) => Ok(s.to_string()),
            Value::Boolean(b) => Ok(b.to_string()),
            Value::Vector(vector) => {
                let items = vector.items.borrow().clone();
                let mut parts = vec![];
                for item in &items {
                    parts.push(self.to_string(item, span)?);
                }
                Ok(format!("[{}]", parts.join(", ")))
            }
            Value::Object(_) => {
                let text = self.call_method(value.clone(), TO_STRING_FUNCTION, vec![], span)?;
                self.to_string(&text, span)
            }
            Value::Function(_) => Ok("<function>".to_string()),
            Value::Null => Err(null_error(span)),
        }
    }

    // Calls

    fn call(&mut self, invoke: &'a Expr, args: &'a Vec<Expr>, span: &Span) -> EvalResult<'a> {
        match invoke {
            Expr::Property { expr, name, .. } => {
                let receiver = self.eval(expr)?;
                let args = self.eval_all(args)?;
                self.call_method(receiver, name, args, span)
            }
            // A variable hides the functions with its name.
            Expr::Variable(name, _) if self.scope.get(name).is_none() => {
                let args = self.eval_all(args)?;

                if name == BASE_FUNCTION && self.frame.method.is_some() {
                    return self.call_base(args, span);
                }
                if self.types.functions.contains_key(name.as_str()) {
                    return self.call_global(name, args, span);
                }
                match builtin_name(name) {
                    Some(builtin) => self.call_builtin(builtin, args, span),
                    None => error(format!("Function {} is not defined", name), span),
                }
            }
            _ => {
                let callee = self.eval(invoke)?;
                let args = self.eval_all(args)?;
                self.call_value(callee, args, span)
            }
        }
    }

    fn call_value(&mut self, callee: Value<'a>, args: Vec<Value<'a>>, span: &Span) -> EvalResult<'a> {
        match &callee {
            Value::Function(f) => self.call_function(f, args, span),
            _ => self.call_method(callee, INVOKE_FUNCTION, args, span),
        }
    }

    fn call_function(&mut self, f: &Function<'a>, args: Vec<Value<'a>>, span: &Span) -> EvalResult<'a> {
        match f {
            Function::Global(name) => self.call_global(name, args, span),
            Function::Builtin(name) => self.call_builtin(name, args, span),
            Function::Lambda {
                args: names,
                body,
                scope,
                frame,
            } => {
                let scope = Scope::child(scope);
                bind(&scope, names, args);
                self.run_body(scope, frame.clone(), body, span)
            }
        }
    }

    fn call_global(&mut self, name: &str, args: Vec<Value<'a>>, span: &Span) -> EvalResult<'a> {
        let types = self.types;
        let f = &types.functions[name];
        let scope = Scope::child(&self.globals);
        bind(&scope, &f.args, args);
        self.run_body(scope, Frame::default(), f.body, span)
    }

    /// Evaluates a body in its own scope and frame, restoring the caller's.
    fn run_body(
        &mut self,
        scope: ScopeRef<'a>,
        frame: Frame<'a>,
        body: &'a Expr,
        span: &Span,
    ) -> EvalResult<'a> {
        self.run_in(scope, frame, span, |s| s.eval(body))
    }

    fn run_in<T>(
        &mut self,
        scope: ScopeRef<'a>,
        frame: Frame<'a>,
        span: &Span,
        f: impl FnOnce(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        if self.depth >= MAX_DEPTH {
            return Err(RuntimeError::new("Stack overflow".to_string(), span.clone()));
        }

        let outer_scope = std::mem::replace(&mut self.scope, scope);
        let outer_frame = std::mem::replace(&mut self.frame, frame);
        self.depth += 1;

        let result = f(self);

        self.depth -= 1;
        self.scope = outer_scope;
        self.frame = outer_frame;

        result
    }

    // Objects

    pub(super) fn call_method(
        &mut self,
        receiver: Value<'a>,
        name: &str,
        args: Vec<Value<'a>>,
        span: &Span,
    ) -> EvalResult<'a> {
        let types = self.types;

        match &receiver {
            Value::Object(instance) => {
                if let Some(method) = types.find_method(instance.type_name, name) {
                    return self.invoke_method(method, receiver.clone(), args, span);
                }
            }
            Value::Vector(vector) => {
                let size = vector.items.borrow().len() as i64;
                match name {
                    SIZE_FUNCTION => return Ok(Value::Number(size as f64)),
                    NEXT_FUNCTION => {
                        let cursor = (vector.cursor.get() + 1).min(size);
                        vector.cursor.set(cursor);
                        return Ok(Value::Boolean(cursor < size));
                    }
                    CURRENT_FUNCTION => {
                        let cursor = Value::Number(vector.cursor.get() as f64);
                        return self.get_index(&receiver, &cursor, span);
                    }
                    GET_INDEX_FUNCTION => return self.get_index(&receiver, &args[0], span),
                    _ => {}
                }
            }
            Value::Function(f) if name == INVOKE_FUNCTION => {
                return self.call_function(f, args, span);
            }
            Value::Null => return Err(null_error(span)),
            _ => {}
        }

        self.object_method(receiver, name, args, span)
    }

    fn invoke_method(
        &mut self,
        method: &MethodInfo<'a>,
        receiver: Value<'a>,
        args: Vec<Value<'a>>,
        span: &Span,
    ) -> EvalResult<'a> {
        let scope = Scope::child(&self.globals);
        scope.declare(SELF_VARIABLE, receiver.clone());
        bind(&scope, &method.args, args);

        let frame = Frame {
            self_value: Some(receiver),
            owner: Some(method.owner),
            method: Some(method.name),
        };
        self.run_body(scope, frame, method.body, span)
    }

    /// `base(args)` calls the current method in the closest ancestor of the
    /// type that declares it.
    fn call_base(&mut self, args: Vec<Value<'a>>, span: &Span) -> EvalResult<'a> {
        let types = self.types;
        let (Some(owner), Some(method), Some(receiver)) =
            (self.frame.owner, self.frame.method, self.frame.self_value.clone())
        else {
            return error("base can only be called inside a method".to_string(), span);
        };

        let inherited = types
            .parent(owner)
            .and_then(|parent| types.find_method(parent, method));

        match inherited {
            Some(inherited) => self.invoke_method(inherited, receiver, args, span),
            None => self.object_method(receiver, method, args, span),
        }
    }

    /// The methods every value inherits from `Object`.
    fn object_method(
        &mut self,
        receiver: Value<'a>,
        name: &str,
        args: Vec<Value<'a>>,
        span: &Span,
    ) -> EvalResult<'a> {
        match name {
            TO_STRING_FUNCTION => match &receiver {
                Value::Object(instance) => Ok(Value::string(instance.type_name)),
                _ => Ok(Value::string(&self.to_string(&receiver, span)?)),
            },
            HASH_FUNCTION => Ok(Value::Number(hash(&receiver))),
            EQUALS_FUNCTION => Ok(Value::Boolean(receiver.same(&args[0]))),
            _ => error(
                format!("Method {} is not defined in {}", name, receiver.type_name()),
                span,
            ),
        }
    }

    pub(super) fn construct(&mut self, name: &'a str, args: Vec<Value<'a>>, span: &Span) -> EvalResult<'a> {
        let instance = Rc::new(Instance {
            type_name: name,
            properties: RefCell::new(HashMap::new()),
        });
        self.initialize(name, args, &instance, span)?;
        Ok(Value::Object(instance))
    }

    /// Initializes the parent first, with the arguments passed to it, and then
    /// the properties of `type_name`.
    fn initialize(
        &mut self,
        type_name: &'a str,
        args: Vec<Value<'a>>,
        instance: &Rc<Instance<'a>>,
        span: &Span,
    ) -> Result<(), RuntimeError> {
        let types = self.types;
        let Some(info) = types.types.get(type_name) else {
            return Err(RuntimeError::new(
                format!("Type {} is not defined", type_name),
                span.clone(),
            ));
        };

        let scope = Scope::child(&self.globals);
        bind(&scope, &types.constructor_args(type_name), args.clone());

        self.run_in(scope, Frame::default(), span, |s| {
            if let Some(parent) = info.parent {
                let parent_args = if info.inherits_args() {
                    args
                } else {
                    s.eval_all_slice(info.parent_args)?
                };
                s.initialize(parent, parent_args, instance, span)?;
            }

            for (name, init) in &info.properties {
                let value = s.eval(init)?;
                instance
                    .properties
                    .borrow_mut()
                    .insert((type_name, name), value);
            }

            Ok(())
        })
    }

    fn eval_all_slice(&mut self, exprs: &'a [Expr]) -> Result<Vec<Value<'a>>, RuntimeError> {
        exprs.iter().map(|e| self.eval(e)).collect()
    }

    /// Properties are only used through `self`, in the methods of the type
    /// that declares them.
    fn property(&mut self, receiver: &Value<'a>, name: &str, span: &Span) -> EvalResult<'a> {
        let (Value::Object(instance), Some(owner)) = (receiver, self.frame.owner) else {
            return error(format!("Property {} is not accessible", name), span);
        };

        match instance.properties.borrow().get(&(owner, name)) {
            Some(value) => Ok(value.clone()),
            None => error(
                format!("Property {} is not defined in {}", name, owner),
                span,
            ),
        }
    }

    // Assignments and vectors

    fn assign(&mut self, target: &'a Expr, expr: &'a Expr, span: &Span) -> EvalResult<'a> {
        match target {
            Expr::Variable(name, _) => {
                let value = self.eval(expr)?;
                if self.scope.assign(name, value.clone()) {
                    Ok(value)
                } else {
                    error(format!("Variable {} is not defined", name), span)
                }
            }
            Expr::Property { expr: receiver, name, .. } => {
                let receiver = self.eval(receiver)?;
                let value = self.eval(expr)?;
                let (Value::Object(instance), Some(owner)) = (&receiver, self.frame.owner) else {
                    return error(format!("Property {} is not accessible", name), span);
                };
                let key = (owner, name.as_str());
                let mut properties = instance.properties.borrow_mut();
                match properties.get_mut(&key) {
                    Some(slot) => *slot = value.clone(),
                    None => {
                        return error(
                            format!("Property {} is not defined in {}", name, owner),
                            span,
                        )
                    }
                }
                Ok(value)
            }
            Expr::Index { expr_arr, expr: index, .. } => {
                let vector = self.eval(expr_arr)?;
                let index = self.eval(index)?;
                let value = self.eval(expr)?;
                let Value::Vector(v) = &vector else {
                    return error(format!("Cannot index {}", vector.type_name()), span);
                };
                let i = self.index(v, &index, span)?;
                v.items.borrow_mut()[i] = value.clone();
                Ok(value)
            }
            _ => error("Invalid assignment target".to_string(), span),
        }
    }

    fn get_index(&mut self, vector: &Value<'a>, index: &Value<'a>, span: &Span) -> EvalResult<'a> {
        let Value::Vector(v) = vector else {
            return match vector {
                Value::Null => Err(null_error(span)),
                _ => error(format!("Cannot index {}", vector.type_name()), span),
            };
        };
        let i = self.index(v, index, span)?;
        let item = v.items.borrow()[i].clone();
        Ok(item)
    }

    fn index(&self, vector: &Vector<'a>, index: &Value<'a>, span: &Span) -> Result<usize, RuntimeError> {
        let n = self.number(index, span)?;
        let size = vector.items.borrow().len();

        if n.fract() != 0.0 {
            return Err(RuntimeError::new(
                format!("Index must be an integer, got {}", format_number(n)),
                span.clone(),
            ));
        }
        if n < 0.0 || n >= size as f64 {
            return Err(RuntimeError::new(
                format!(
                    "Index {} out of range for vector of size {}",
                    format_number(n),
                    size
                ),
                span.clone(),
            ));
        }

        Ok(n as usize)
    }

    // Loops

    /// Runs `body` once per element of `iterable`, with the element bound to
    /// `d` in a new scope. Vectors are walked directly; other values through
    /// their `next()` and `current()` methods.
    fn iterate(
        &mut self,
        d: &'a DecVar,
        iterable: &'a Expr,
        span: &Span,
        mut body: impl FnMut(&mut Self) -> Result<(), RuntimeError>,
    ) -> Result<(), RuntimeError> {
        let iterable = self.eval(iterable)?;
        let name = dec_var_name(d);
        let outer = self.scope.clone();

        let result = (|| {
            let mut i = 0;
            loop {
                let element = match &iterable {
                    Value::Vector(vector) => {
                        let items = vector.items.borrow();
                        if i >= items.len() {
                            break;
                        }
                        i += 1;
                        items[i - 1].clone()
                    }
                    _ => {
                        let has_next = self.call_method(iterable.clone(), NEXT_FUNCTION, vec![], span)?;
                        if !self.boolean(&has_next, span)? {
                            break;
                        }
                        self.call_method(iterable.clone(), CURRENT_FUNCTION, vec![], span)?
                    }
                };

                let scope = Scope::child(&outer);
                scope.declare(name, element);
                self.scope = scope;
                body(self)?;
            }
            Ok(())
        })();

        self.scope = outer;
        result
    }

    // Type tests

    fn conforms(&self, value: &Value<'a>, imp_type: &ImpType) -> bool {
        let types = self.types;

        match imp_type {
            ImpType::Literal { name, .. } => match (name.as_str(), value) {
                (_, Value::Null) => false,
                (OBJECT_TYPE, _) => true,
                (NUMBER_TYPE, v) => matches!(v, Value::Number(_)),
                (STRING_TYPE, v) => matches!(v, Value::String(_)),
                (BOOLEAN_TYPE, v) => matches!(v, Value::Boolean(_)),
                (name, v) if types.types.contains_key(name) => match v {
                    Value::Object(instance) => types.is_subtype(instance.type_name, name),
                    _ => false,
                },
                // Protocols are checked structurally, by method name and
                // number of arguments.
                (name, v) if types.protocols.contains_key(name) => types
                    .protocol_methods(name)
                    .iter()
                    .all(|(method, arity)| self.method_arity(v, method) == Some(*arity)),
                _ => false,
            },
            ImpType::WithVec { imp_type, .. } => match value {
                Value::Vector(vector) => self.all_conform(vector, imp_type),
                _ => false,
            },
            ImpType::WithIter { imp_type, .. } => match value {
                Value::Vector(vector) => self.all_conform(vector, imp_type),
                _ => {
                    self.method_arity(value, NEXT_FUNCTION) == Some(0)
                        && self.method_arity(value, CURRENT_FUNCTION) == Some(0)
                }
            },
            ImpType::WithFunc { args, .. } => {
                self.method_arity(value, INVOKE_FUNCTION) == Some(args.len())
            }
            ImpType::Error => false,
        }
    }

    fn all_conform(&self, vector: &Vector<'a>, imp_type: &ImpType) -> bool {
        vector
            .items
            .borrow()
            .iter()
            .all(|item| self.conforms(item, imp_type))
    }

    /// The number of arguments of a value's method, if it has it.
    fn method_arity(&self, value: &Value<'a>, name: &str) -> Option<usize> {
        let types = self.types;

        let own = match value {
            Value::Object(instance) => types
                .find_method(instance.type_name, name)
                .map(|m| m.args.len()),
            Value::Vector(_) => match name {
                SIZE_FUNCTION | NEXT_FUNCTION | CURRENT_FUNCTION => Some(0),
                GET_INDEX_FUNCTION | SET_INDEX_FUNCTION => Some(1),
                _ => None,
            },
            Value::Function(f) if name == INVOKE_FUNCTION => Some(match f.as_ref() {
                Function::Global(name) => types.functions[name].args.len(),
                Function::Builtin(name) => builtin_arity(name),
                Function::Lambda { args, .. } => args.len(),
            }),
            Value::Null => return None,
            _ => None,
        };

        own.or(match name {
            TO_STRING_FUNCTION | HASH_FUNCTION => Some(0),
            EQUALS_FUNCTION => Some(1),
            _ => None,
        })
    }
}

fn bind<'a>(scope: &ScopeRef<'a>, names: &[&'a str], values: Vec<Value<'a>>) {
    for (name, value) in names.iter().zip(values) {
        scope.declare(name, value);
    }
}

fn null_error(span: &Span) -> RuntimeError {
    RuntimeError::new(
        "Cannot use the value of a loop with no iterations".to_string(),
        span.clone(),
    )
}

/// Numbers hash to themselves, strings with FNV-1a and reference values by
/// identity.
fn hash(value: &Value) -> f64 {
    match value {
        Value::Number(n) => *n,
        Value::Boolean(b) => *b as u8 as f64,
        Value::String(s) => {
            let mut h: u32 = 0x811c9dc5;
            for byte in s.bytes() {
                h ^= byte as u32;
                h = h.wrapping_mul(0x01000193);
            }
            h as f64
        }
        Value::Vector(v) => Rc::as_ptr(v) as usize as f64,
        Value::Object(o) => Rc::as_ptr(o) as usize as f64,
        Value::Function(f) => Rc::as_ptr(f) as usize as f64,
        Value::Null => 0.0,
    }
}

fn imp_type_name(imp_type: &ImpType) -> String {
    match imp_type {
        ImpType::Literal { name, .. } => name.clone(),
        ImpType::WithVec { imp_type, .. } => format!("{}[]", imp_type_name(imp_type)),
        ImpType::WithIter { imp_type, .. } => format!("{}*", imp_type_name(imp_type)),
        ImpType::WithFunc {
            args, return_type, ..
        } => format!(
            "({}) -> {}",
            args.iter().map(imp_type_name).collect::<Vec<_>>().join(", "),
            imp_type_name(return_type)
        ),
        ImpType::Error => "Error".to_string(),
    }
}
