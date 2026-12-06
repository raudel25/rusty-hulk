use crate::hulk_ast::{
    BinaryOp, DecFunc, DecProtocol, DecType, DecVar, Expr, ImpType, Node, Span, UnaryOp,
};
use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{
    BOOLEAN_TYPE, BUILTIN_FUNCTIONS, CURRENT_FUNCTION, GET_INDEX_FUNCTION, INDEXABLE_PROTOCOL, INVOKE_FUNCTION, ITERABLE_PROTOCOL, ITER_FUNCTION, NUMBER_TYPE, OBJECT_TYPE, STRING_TYPE,
};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    InferenceState, VarCollectorContext, VarCollectorContextRef,
};
use crate::hulk_semantic_check::semantic_visitor::create_helper::{
    create_function_value, create_invoke, create_iterable, create_vector,
};
use crate::hulk_semantic_check::semantic_visitor::dependency_graph::{
    build_graph, dependency_order, dependents_of,
};
use crate::hulk_semantic_check::semantic_visitor::inference_helper::{
    inference_binary_op, inference_binary_op_inner, inference_dec_var_expr, inference_expr,
    inference_function_call, inference_unary_op, inference_unary_op_inner,
};
use crate::hulk_semantic_check::semantic_visitor::visit_helper::{visit_dec_var, visit_imp_type};
use crate::hulk_semantic_check::SemanticError;
use crate::hulk_semantic_check::checked_program::{expr_id, Call, ExprId};
use crate::hulk_visitor::{dispatch_expr, ExprVisitor, NodeVisitor};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(PartialEq)]
enum Pass {
    /// Registers declarations, without visiting bodies.
    Collect,
    /// Visits bodies until the signatures stop changing.
    Infer,
    /// Last visit, with the final signatures. Only here errors are reported.
    Check,
}

pub struct TypeInference<'a> {
    type_context: &'a mut TypeCollectorContext,
    current_context: VarCollectorContextRef,
    current_type: Option<HulkTypeRef>,
    /// Variables of the method being visited, where its `self` is declared.
    method_context: Option<VarCollectorContextRef>,
    /// Name of the method being visited, which `base` refers to.
    current_method: Option<String>,
    /// Type expected for the lambda about to be visited (a parameter or an
    /// annotated variable), which gives its untyped arguments their types.
    expected_type: Option<HulkTypeRef>,
    pass: Pass,
    pub main_type: Option<HulkTypeRef>,
    pub errors: Vec<SemanticError>,
    /// Types that could not be inferred, with the node where they are. They
    /// are usually a consequence of other errors, so they are only reported
    /// for nodes that neither have errors nor depend on nodes that have them.
    uninferred: Vec<(usize, SemanticError)>,
    /// Index of the node being checked.
    current_node: usize,
    /// Nodes where errors were reported.
    error_nodes: HashSet<usize>,
    /// The static type of every expression, recorded in the check pass.
    pub expr_types: HashMap<ExprId, String>,
    /// How every call is resolved, recorded in the check pass.
    pub calls: HashMap<ExprId, Call>,
    /// The call expression about to be visited; `visit_function_call` does
    /// not receive it.
    next_call: ExprId,
}

/// Name of a function value whose signature is not known yet.
pub const FUNCTION_TYPE: &str = "function";
pub const NEW_FUNCTION: &str = "new";
pub const SELF_VARIABLE: &str = "self";
pub const BASE_FUNCTION: &str = "base";

/// Safety bound on the iterations of a component; inference is monotone, so
/// it should always stabilize before.
const MAX_ITERATIONS: usize = 50;

impl<'a> TypeInference<'a> {
    pub fn new(context: &'a mut TypeCollectorContext) -> Self {
        Self {
            type_context: context,
            current_context: VarCollectorContext::new(),
            pass: Pass::Collect,
            current_type: None,
            method_context: None,
            current_method: None,
            expected_type: None,
            main_type: None,
            errors: vec![],
            uninferred: vec![],
            current_node: 0,
            error_nodes: HashSet::new(),
            expr_types: HashMap::new(),
            calls: HashMap::new(),
            next_call: 0,
        }
    }

    pub fn visit(&mut self, program: &Vec<Node>) -> () {
        self.current_context = self.type_context.main_context.clone();

        for node in program.iter().filter(|n| match n {
            Node::Expression(_) => false,
            _ => true,
        }) {
            self.visit_node(node);
        }

        self.pass = Pass::Infer;

        let graph = build_graph(program);
        let sccs = dependency_order(&graph);

        // Infer every component after the ones it depends on, repeating it
        // until its signatures stop changing.
        for scc in &sccs {
            for _ in 0..MAX_ITERATIONS {
                let before = self.signatures();

                for &i in scc {
                    self.visit_node(&program[i]);
                }

                self.type_context.collect_protocols_in_types();

                if self.signatures() == before {
                    break;
                }
            }
        }

        self.pass = Pass::Check;

        for scc in &sccs {
            for &i in scc {
                self.current_node = i;
                self.visit_node(&program[i]);
            }
        }

        let tainted = dependents_of(&graph, &self.error_nodes);
        for (node, error) in std::mem::take(&mut self.uninferred) {
            if !tainted.contains(&node) {
                self.errors.push(error);
            }
        }
    }

    fn report_uninferred(&mut self, message: String, span: Span) {
        if self.pass == Pass::Check {
            self.uninferred.push((self.current_node, SemanticError::new(message, span)));
        }
    }

    /// Reports the arguments, and the return type unless it is a
    /// constructor, whose type could not be inferred.
    fn check_inferred_function(&mut self, kind: &str, name: &str, f: &HulkFunctionRef, span: &Span) {
        if self.pass != Pass::Check {
            return;
        }

        let var_context = HulkFunction::get_var_context(f);

        for (arg, annotation) in HulkFunction::get_args(f) {
            let inferred = annotation.is_some()
                || VarCollectorContext::get_variable(&var_context, arg.as_str())
                    .and_then(|state| state.get_type())
                    .is_some();

            if !inferred {
                self.report_uninferred(
                    format!("Cannot infer the type of argument {} of {} {}", arg, kind, name),
                    span.clone(),
                );
            }
        }

        if kind != "type" && HulkFunction::get_return_type(f).is_none() {
            self.report_uninferred(
                format!("Cannot infer the return type of {} {}", kind, name),
                span.clone(),
            );
        }
    }

    /// Argument and return types, annotated or inferred, if all are known.
    fn signature(f: &HulkFunctionRef) -> Option<(Vec<HulkTypeRef>, HulkTypeRef)> {
        let var_context = HulkFunction::get_var_context(f);
        let args = HulkFunction::get_args(f)
            .into_iter()
            .map(|(arg, annotation)| {
                annotation.or_else(|| {
                    VarCollectorContext::get_variable(&var_context, arg.as_str())
                        .and_then(|state| state.get_type())
                })
            })
            .collect::<Option<Vec<_>>>()?;

        Some((args, HulkFunction::get_return_type(f)?))
    }

    fn describe_signature((args, return_type): &(Vec<HulkTypeRef>, HulkTypeRef)) -> String {
        let args: Vec<String> = args.iter().map(|t| HulkType::get_name(t)).collect();

        format!("({}) -> {}", args.join(", "), HulkType::get_name(return_type))
    }

    /// A method that overrides an inherited one must keep its signature.
    fn check_override(&mut self, d: &DecFunc, f: &HulkFunctionRef) {
        if self.pass != Pass::Check {
            return;
        }

        let Some(current_type) = self.current_type.clone() else { return };
        let inherited = HulkType::get_parent(&current_type)
            .and_then(|parent| HulkType::get_function(&parent, d.name().as_str()));
        let Some(inherited) = inherited else { return };

        let (Some(own), Some(expected)) = (Self::signature(f), Self::signature(&inherited)) else {
            return;
        };

        let same = own.0.len() == expected.0.len()
            && own.0.iter().zip(&expected.0).all(|(a, b)| Rc::ptr_eq(a, b))
            && Rc::ptr_eq(&own.1, &expected.1);

        if !same {
            self.report(SemanticError::new(
                format!(
                    "Method {} of type {} must have the signature {} of the method it overrides, got {}",
                    d.name(),
                    HulkType::get_name(&current_type),
                    Self::describe_signature(&expected),
                    Self::describe_signature(&own)
                ),
                d.span(),
            ));
        }
    }

    fn check_inferred_variable(&mut self, what: &str, d: &DecVar, context: &VarCollectorContextRef) {
        let inferred = VarCollectorContext::get_variable(context, d.name().as_str())
            .and_then(|state| state.get_type())
            .is_some();

        if !inferred {
            self.report_uninferred(
                format!("Cannot infer the type of {} {}", what, d.name()),
                d.span(),
            );
        }
    }

    fn report(&mut self, error: SemanticError) {
        if self.pass == Pass::Check {
            self.error_nodes.insert(self.current_node);
            self.errors.push(error);
        }
    }

    /// What persists between visits: arguments, return types, constructors
    /// and properties of the functions and user types.
    fn signatures(&self) -> Vec<String> {
        let describe_function = |name: &str, f: &HulkFunctionRef| {
            let var_context = HulkFunction::get_var_context(f);
            let args: Vec<String> = HulkFunction::get_args(f)
                .into_iter()
                .map(|(arg, _)| {
                    VarCollectorContext::get_variable(&var_context, arg.as_str())
                        .map(|state| state.describe())
                        .unwrap_or_default()
                })
                .collect();
            let return_type = HulkFunction::get_return_type(f)
                .map(|t| HulkType::get_name(&t))
                .unwrap_or_default();

            format!("{}({})->{}", name, args.join(","), return_type)
        };

        let mut signatures: Vec<String> = self
            .type_context
            .get_functions()
            .iter()
            .map(|f| describe_function(HulkFunction::get_name(f).as_str(), f))
            .collect();

        // Generated and predefined types have no constructor.
        for t in self.type_context.get_types() {
            let Some(new_function) = HulkType::get_new_function(&t) else {
                continue;
            };
            let type_name = HulkType::get_name(&t);

            signatures.push(describe_function(type_name.as_str(), &new_function));

            for f in HulkType::get_own_functions(&t) {
                let name = format!("{}.{}", type_name, HulkFunction::get_name(&f));
                signatures.push(describe_function(name.as_str(), &f));
            }

            for (name, state) in VarCollectorContext::get_variables(&HulkType::get_property_context(&t)) {
                signatures.push(format!("{}.{}:{}", type_name, name, state.describe()));
            }
        }

        signatures.sort();
        signatures
    }

    fn visit_inherits_args(&mut self, d: &DecType, current_type: &HulkTypeRef) {
        let DecType::WithInherits {
            args,
            inherits_args,
            inherits_name,
            span,
            ..
        } = d
        else {
            return;
        };

        // A type without arguments that passes none takes its parent's ones.
        if args.is_empty() && inherits_args.is_empty() {
            return;
        }

        let parent = HulkType::get_parent(current_type).unwrap();
        let parent_new = HulkType::get_new_function(&parent);
        let args_type = self.visit_args(inherits_args, parent_new.as_ref());

        if let Some(f) = parent_new {
            self.check_call(&f, "type", inherits_name, inherits_args, &args_type, span);
            inference_function_call(
                self.type_context,
                &self.current_context,
                &f,
                inherits_args,
                &args_type,
            );
        }
    }

    /// Reports assignments to something that is not a variable, a property
    /// through self or a vector element, to self or global names, and values
    /// that do not fit the type of the target.
    fn check_assign(
        &mut self,
        target: &Expr,
        value: &Option<HulkTypeRef>,
        target_type: &Option<HulkTypeRef>,
        span: &Span,
    ) {
        if self.pass != Pass::Check {
            return;
        }

        let (description, expected) = match target {
            Expr::Variable(_, _) if self.is_method_self(target) => {
                self.report(SemanticError::new(
                    "Cannot assign to self".to_string(),
                    span.clone(),
                ));
                return;
            }
            Expr::Variable(name, _) => {
                let Some(declaring) =
                    VarCollectorContext::find_declaring_context(&self.current_context, name)
                else {
                    return;
                };

                // Only predefined constants and functions live in the main scope.
                if Rc::ptr_eq(&declaring, &self.type_context.main_context) {
                    let what = match self.type_context.has_function(name) {
                        true => "function",
                        false => "constant",
                    };

                    self.report(SemanticError::new(
                        format!("Cannot assign to {} {}", what, name),
                        span.clone(),
                    ));
                    return;
                }

                let expected = VarCollectorContext::get_variable(&declaring, name)
                    .and_then(|state| state.upper_bound());

                (format!("variable {}", name), expected)
            }
            Expr::Property { expr: inner, name, .. } => {
                // Accessing it already reports that the property is private.
                if !self.is_method_self(inner) {
                    return;
                }
                let Some(inner_type) = self.current_type.clone() else { return };

                // Assigning to a method is reported before visiting the target.
                if HulkType::get_property_state(&inner_type, name).is_none() {
                    return;
                }

                let expected = HulkType::get_property_state(&inner_type, name)
                    .and_then(|state| state.upper_bound());

                (format!("property {}", name), expected)
            }
            Expr::Index { .. } => ("vector element".to_string(), target_type.clone()),
            _ => {
                self.report(SemanticError::new(
                    "Invalid assignment target".to_string(),
                    target.span(),
                ));
                return;
            }
        };

        if let (Some(expected), Some(value)) = (expected, value) {
            if !HulkType::is_subtype_of(value, &expected) {
                self.report(SemanticError::new(
                    format!(
                        "Cannot assign {} to {} of type {}",
                        HulkType::get_name(value),
                        description,
                        HulkType::get_name(&expected)
                    ),
                    span.clone(),
                ));
            }
        }
    }

    /// `base(args)` inside a method calls the implementation of the same method
    /// in the closest ancestor that has one. Returns None if the call is not a
    /// `base` call (outside a method, or hidden by a variable named `base`).
    fn visit_base_call(
        &mut self,
        call_id: ExprId,
        invoke: &Expr,
        args: &Vec<Expr>,
        span: &Span,
    ) -> Option<Option<HulkTypeRef>> {
        let Expr::Variable(name, _) = invoke else { return None };

        if name != BASE_FUNCTION
            || VarCollectorContext::get_variable(&self.current_context, name).is_some()
        {
            return None;
        }

        let (Some(current_type), Some(method)) =
            (self.current_type.clone(), self.current_method.clone())
        else {
            return None;
        };

        let inherited = HulkType::get_parent(&current_type)
            .and_then(|parent| HulkType::get_function(&parent, method.as_str()));
        let args_type = self.visit_args(args, inherited.as_ref());

        let Some(f) = inherited else {
            self.report(SemanticError::new(
                format!(
                    "Method {} of type {} has no inherited implementation to call with base",
                    method,
                    HulkType::get_name(&current_type)
                ),
                span.clone(),
            ));
            return Some(None);
        };

        let implementation = HulkType::get_parent(&current_type)
            .and_then(|parent| HulkType::get_function_owner(&parent, method.as_str()));
        if let Some(implementation) = implementation {
            self.record_call(
                call_id,
                Call::Base {
                    implementation: HulkType::get_name(&implementation),
                    method: method.clone(),
                },
            );
        }
        self.check_call(&f, "method", &method, args, &args_type, span);
        inference_function_call(
            self.type_context,
            &self.current_context,
            &f,
            args,
            &args_type,
        );

        Some(HulkFunction::get_return_type(&f))
    }

    fn record_call(&mut self, call_id: ExprId, call: Call) {
        if self.pass == Pass::Check {
            self.calls.insert(call_id, call);
        }
    }

    /// A call to a variable that is not hidden and names a global or builtin
    /// function calls it directly; anything else calls a value.
    fn value_call(&self, invoke: &Expr) -> Call {
        let Expr::Variable(name, _) = invoke else { return Call::Value };

        let declared_globally = VarCollectorContext::find_declaring_context(&self.current_context, name)
            .is_some_and(|declaring| Rc::ptr_eq(&declaring, &self.type_context.main_context));

        if !declared_globally || self.type_context.get_function(name).is_none() {
            return Call::Value;
        }

        if BUILTIN_FUNCTIONS.iter().any(|(builtin, _)| builtin == name) {
            Call::Builtin(name.clone())
        } else {
            Call::Function(name.clone())
        }
    }

    /// Whether the expression is the `self` of the current method, and not a
    /// variable that hides it.
    fn is_method_self(&self, expr: &Expr) -> bool {
        let (Expr::Variable(name, _), Some(method_context)) = (expr, &self.method_context) else {
            return false;
        };

        name == SELF_VARIABLE
            && VarCollectorContext::find_declaring_context(&self.current_context, name)
                .is_some_and(|declaring| Rc::ptr_eq(&declaring, method_context))
    }

    /// Reports an operand whose type is not a subtype of any allowed type.
    fn check_operand(
        &mut self,
        symbol: &str,
        allowed: &[&str],
        actual: &Option<HulkTypeRef>,
        span: Span,
    ) {
        let Some(actual) = actual else { return };

        if self.pass != Pass::Check {
            return;
        }

        let accepted = allowed.iter().any(|name| {
            let allowed_type = self.type_context.get_hulk_type(name).unwrap();
            HulkType::is_subtype_of(actual, &allowed_type)
        });

        if !accepted {
            self.report(SemanticError::new(
                format!(
                    "Operator {} expects {}, got {}",
                    symbol,
                    allowed.join(" or "),
                    HulkType::get_name(actual)
                ),
                span,
            ));
        }
    }

    fn check_condition(&mut self, cond_type: &Option<HulkTypeRef>, span: Span) {
        let Some(cond_type) = cond_type else { return };
        let boolean = self.type_context.get_hulk_type(BOOLEAN_TYPE).unwrap();

        if self.pass == Pass::Check && !HulkType::is_subtype_of(cond_type, &boolean) {
            self.report(SemanticError::new(
                format!("Condition must be Boolean, got {}", HulkType::get_name(cond_type)),
                span,
            ));
        }
    }

    /// Reports a value that is not a subtype of the annotated type of the
    /// variable or property it is assigned to.
    fn check_annotation(
        &mut self,
        kind: &str,
        d: &DecVar,
        value: &Option<HulkTypeRef>,
        span: Span,
    ) {
        if self.pass != Pass::Check {
            return;
        }

        let (Ok((name, Some(declared))), Some(value)) = (visit_dec_var(self.type_context, d), value)
        else {
            return;
        };

        if !HulkType::is_subtype_of(value, &declared) {
            self.report(SemanticError::new(
                format!(
                    "{} {} is declared as {} but its value is {}",
                    kind,
                    name,
                    HulkType::get_name(&declared),
                    HulkType::get_name(value)
                ),
                span,
            ));
        }
    }

    /// Visits the arguments of a call to f. A lambda passed to a parameter of
    /// a known type takes its argument types from it.
    fn visit_args(
        &mut self,
        args: &Vec<Expr>,
        f: Option<&HulkFunctionRef>,
    ) -> Vec<Option<HulkTypeRef>> {
        let expected: Vec<Option<HulkTypeRef>> = match f {
            Some(f) => {
                let var_context = HulkFunction::get_var_context(f);
                HulkFunction::get_args(f)
                    .into_iter()
                    .map(|(param, annotation)| {
                        annotation.or_else(|| {
                            VarCollectorContext::get_variable(&var_context, param.as_str())
                                .and_then(|state| state.upper_bound())
                        })
                    })
                    .collect()
            }
            None => vec![],
        };

        args.iter()
            .enumerate()
            .map(|(i, arg)| self.visit_expecting(arg, expected.get(i).cloned().flatten()))
            .collect()
    }

    fn visit_expecting(&mut self, expr: &Expr, expected: Option<HulkTypeRef>) -> Option<HulkTypeRef> {
        if let Expr::Lambda { .. } = expr {
            self.expected_type = expected;
        }

        let value = self.visit_expr(expr);
        self.expected_type = None;

        value
    }

    /// Reports a call with the wrong number of arguments or with an argument
    /// that is not a subtype of the type its parameter accepts.
    fn check_call(
        &mut self,
        f: &HulkFunctionRef,
        kind: &str,
        name: &str,
        args: &Vec<Expr>,
        args_type: &Vec<Option<HulkTypeRef>>,
        span: &Span,
    ) {
        if self.pass != Pass::Check {
            return;
        }

        let params = HulkFunction::get_args(f);
        let kind = format!("{}{}", kind[..1].to_uppercase(), &kind[1..]);

        if params.len() != args.len() {
            self.report(SemanticError::new(
                format!(
                    "{} {} expects {} arguments, got {}",
                    kind,
                    name,
                    params.len(),
                    args.len()
                ),
                span.clone(),
            ));
            return;
        }

        let var_context = HulkFunction::get_var_context(f);

        for (i, (param, annotation)) in params.iter().enumerate() {
            let expected = annotation.clone().or_else(|| {
                VarCollectorContext::get_variable(&var_context, param.as_str())
                    .and_then(|state| state.upper_bound())
            });

            if let (Some(expected), Some(actual)) = (expected, &args_type[i]) {
                if !HulkType::is_subtype_of(actual, &expected) {
                    self.report(SemanticError::new(
                        format!(
                            "Argument {} of {} {} must be {}, got {}",
                            param,
                            kind.to_lowercase(),
                            name,
                            HulkType::get_name(&expected),
                            HulkType::get_name(actual)
                        ),
                        args[i].span(),
                    ));
                }
            }
        }
    }

    /// Updates the protocol of a function value with the signature inferred so
    /// far, so it can be passed where a function type is expected.
    fn refresh_function_value(&mut self, name: &str, f: &HulkFunctionRef) {
        if self.current_type.is_some() {
            return;
        }

        let context = self.type_context.main_context.clone();
        let value = VarCollectorContext::get_variable(&context, name).and_then(|s| s.get_type());
        let Some(value) = value else { return };

        let var_context = HulkFunction::get_var_context(f);
        let args: Option<Vec<HulkTypeRef>> = HulkFunction::get_args(f)
            .into_iter()
            .map(|(arg, type_arg)| {
                type_arg.or_else(|| {
                    VarCollectorContext::get_variable(&var_context, arg.as_str())
                        .and_then(|s| s.get_type())
                })
            })
            .collect();

        HulkType::clear_protocols(&value);
        HulkType::set_name(&value, FUNCTION_TYPE.to_string());

        if let (Some(args), Some(return_type)) = (args, HulkFunction::get_return_type(f)) {
            let invoke = create_invoke(self.type_context, args, return_type);
            HulkType::set_name(&value, HulkType::get_name(&invoke));
            HulkType::set_protocol(&value, invoke);
        }
    }

    fn minimum_subtype_or_object(&self, a: &HulkTypeRef, b: &HulkTypeRef) -> HulkTypeRef {
        HulkType::minimum_subtype(a, b)
            .unwrap_or_else(|| self.type_context.get_hulk_type(OBJECT_TYPE).unwrap())
    }
}

impl NodeVisitor<()> for TypeInference<'_> {
    fn visit_main(&mut self, expr: &Expr) -> () {
        self.main_type = self.visit_expr(expr);
    }

    fn visit_function(&mut self, d: &DecFunc, body: &Expr, _: &Span) -> () {
        let f = match &self.current_type {
            Some(current_type) => HulkType::get_function(&current_type, d.name().as_str()).unwrap(),
            None => self.type_context.get_function(d.name().as_str()).unwrap(),
        };

        if self.pass != Pass::Collect {
            let context = HulkFunction::get_var_context(&f);
            VarCollectorContext::add_child(&self.current_context, context.clone());

            let aux = self.current_context.clone();
            let aux_method = (self.method_context.clone(), self.current_method.clone());
            if self.current_type.is_some() {
                self.method_context = Some(context.clone());
                self.current_method = Some(d.name());
            }
            self.current_context = context;
            let body_type = self.visit_expr(body);
            self.current_context = aux;
            (self.method_context, self.current_method) = aux_method;

            if let (DecFunc::WithType { .. }, Some(declared)) =
                (d, HulkFunction::get_return_type(&f))
            {
                // A returned untyped value is used as the declared type.
                let aux = self.current_context.clone();
                self.current_context = HulkFunction::get_var_context(&f);
                inference_expr(
                    self.type_context,
                    &self.current_context,
                    body,
                    InferenceState::Child(declared),
                );
                self.current_context = aux;
            }

            if let (DecFunc::WithType { .. }, Some(body_type), Some(declared)) =
                (d, &body_type, HulkFunction::get_return_type(&f))
            {
                if !HulkType::is_subtype_of(body_type, &declared) {
                    let kind = match self.current_type {
                        Some(_) => "Method",
                        None => "Function",
                    };

                    self.report(SemanticError::new(
                        format!(
                            "{} {} is declared to return {} but returns {}",
                            kind,
                            d.name(),
                            HulkType::get_name(&declared),
                            HulkType::get_name(body_type)
                        ),
                        body.span(),
                    ));
                }
            }

            if let (DecFunc::NoType { .. }, Some(body_type)) = (d, body_type) {
                let return_type = match HulkFunction::get_return_type(&f) {
                    Some(current) => self.minimum_subtype_or_object(&current, &body_type),
                    None => body_type,
                };

                HulkFunction::set_return_type(&f, return_type);
            }

            let kind = match self.current_type {
                Some(_) => "method",
                None => "function",
            };
            self.check_inferred_function(kind, d.name().as_str(), &f, &d.span());
            self.check_override(d, &f);

            self.refresh_function_value(d.name().as_str(), &f);

            return;
        }

        let context = HulkFunction::get_var_context(&f);
        for (name_arg, type_arg) in HulkFunction::get_args(&f) {
            VarCollectorContext::set_variable_with_state(
                &context,
                name_arg.as_ref(),
                match type_arg {
                    Some(type_v) => InferenceState::Equal(type_v),
                    None => InferenceState::None,
                },
            );
        }

        if let Some(current_type) = &self.current_type {
            VarCollectorContext::set_variable_with_state(
                &context,
                SELF_VARIABLE,
                InferenceState::Equal(current_type.clone()),
            );
        }

        // Global functions are also values; methods are only called, and live
        // apart from properties (a type may have both `current` and `current()`).
        if self.current_type.is_none() {
            let new_type = create_function_value(self.type_context, &f);

            VarCollectorContext::set_variable_with_state(
                &self.current_context,
                d.name().as_ref(),
                InferenceState::Equal(new_type),
            );
        }
    }

    fn visit_type(
        &mut self,
        d: &DecType,
        properties: &Vec<(DecVar, Expr)>,
        functions: &Vec<Node>,
        _: &Span,
    ) -> () {
        let current_type = self.type_context.get_type(d.name()).unwrap();

        if self.pass == Pass::Collect {
            let f = HulkType::get_new_function(&current_type).unwrap();
            let context = HulkFunction::get_var_context(&f);

            for (name_arg, type_arg) in HulkFunction::get_args(&f) {
                VarCollectorContext::set_variable_with_state(
                    &context,
                    name_arg.as_ref(),
                    match type_arg {
                        Some(type_v) => InferenceState::Equal(type_v),
                        None => InferenceState::None,
                    },
                );
            }
        }

        if self.pass != Pass::Collect {
            let f = HulkType::get_new_function(&current_type).unwrap();
            
            let new_context= HulkFunction::get_var_context(&f);
            VarCollectorContext::add_child(&self.current_context, new_context.clone());
            
            let aux = self.current_context.clone();
            self.current_context = new_context;

            self.visit_inherits_args(d, &current_type);

            let property_context = HulkType::get_property_context(&current_type);

            for (d, expr) in properties {
                let previous = VarCollectorContext::get_variable(&property_context, &d.name());
                let value = self.visit_expr(expr);

                // If the methods already fixed the type of the property, it
                // refines its initialization expression (the type arguments are
                // inferred from their use in the initializers).
                let known = previous.and_then(|state| state.upper_bound());
                if let (None, Some(known)) = (&value, known) {
                    inference_expr(
                        self.type_context,
                        &self.current_context,
                        expr,
                        InferenceState::Child(known),
                    );
                    continue;
                }

                if let Err(error) =
                    inference_dec_var_expr(self.type_context, &property_context, d, value.clone())
                {
                    self.report(error);
                }
                self.check_annotation("Property", d, &value, expr.span());
            }

            for (d, _) in properties {
                self.check_inferred_variable("property", d, &property_context);
            }
            self.check_inferred_function("type", d.name(), &f, d.span());

            self.current_context = aux;
        }

        self.current_type = Some(current_type);
        for f in functions {
            self.visit_node(f);
        }
        self.current_type = None;
    }

    fn visit_protocol(&mut self, _: &DecProtocol, _: &Vec<DecFunc>, _: &Span) -> () {
        // Protocol functions have no body and their signatures are fully typed,
        // so there is nothing to infer.
    }

    fn visit_error(&mut self) -> () {
        ()
    }
}

impl ExprVisitor<Option<HulkTypeRef>> for TypeInference<'_> {
    fn visit_expr(&mut self, expr: &Expr) -> Option<HulkTypeRef> {
        if let Expr::FunctionCall { .. } = expr {
            self.next_call = expr_id(expr);
        }

        let type_v = dispatch_expr(self, expr);

        if let (Pass::Check, Some(t)) = (&self.pass, &type_v) {
            self.expr_types.insert(expr_id(expr), HulkType::get_name(t));
        }

        type_v
    }

    fn visit_number(&mut self, _: &String) -> Option<HulkTypeRef> {
        self.type_context.get_hulk_type(NUMBER_TYPE)
    }

    fn visit_variable(&mut self, name: &String, span: &Span) -> Option<HulkTypeRef> {
        if let Some(type_inf) =
            VarCollectorContext::get_variable(&self.current_context, name.as_str())
        {
            return type_inf.get_type();
        }

        self.report(SemanticError::new(
            format!("Variable {} is not defined", name),
            span.clone(),
        ));

        None
    }

    fn visit_string(&mut self, _: &String) -> Option<HulkTypeRef> {
        self.type_context.get_hulk_type(STRING_TYPE)
    }

    fn visit_boolean(&mut self, _: &bool) -> Option<HulkTypeRef> {
        self.type_context.get_hulk_type(BOOLEAN_TYPE)
    }

    fn visit_vector(&mut self, elements: &Vec<Expr>, _: &Span) -> Option<HulkTypeRef> {
        if elements.is_empty() {
            return Some(create_vector(
                self.type_context,
                self.type_context.get_hulk_type(OBJECT_TYPE).unwrap(),
            ));
        }

        let mut element_type: Option<HulkTypeRef> = None;

        // Unknown elements are ignored while the known ones give a type.
        for element in elements {
            match (self.visit_expr(element), &element_type) {
                (Some(value), None) => element_type = Some(value),
                (Some(value), Some(current)) => {
                    element_type = Some(self.minimum_subtype_or_object(current, &value))
                }
                (None, _) => {}
            }
        }

        element_type.map(|element_type| create_vector(self.type_context, element_type))
    }

    fn visit_binary(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        op: &BinaryOp,
        _: &Span,
    ) -> Option<HulkTypeRef> {
        let lhs_type = self.visit_expr(lhs);
        let rhs_type = self.visit_expr(rhs);

        let (symbol, allowed) = binary_operands(op);
        self.check_operand(symbol, allowed, &lhs_type, lhs.span());
        self.check_operand(symbol, allowed, &rhs_type, rhs.span());

        let inference_inner = inference_binary_op_inner(self.type_context, op);
        inference_expr(
            self.type_context,
            &self.current_context,
            lhs,
            inference_inner.clone(),
        );
        inference_expr(
            self.type_context,
            &self.current_context,
            rhs,
            inference_inner,
        );

        Some(inference_binary_op(self.type_context, op))
    }

    fn visit_unary(&mut self, inner: &Expr, op: &UnaryOp, _: &Span) -> Option<HulkTypeRef> {
        let inner_type = self.visit_expr(inner);

        let (symbol, allowed) = match op {
            UnaryOp::Negate => ("-", &[NUMBER_TYPE][..]),
            UnaryOp::Not => ("!", &[BOOLEAN_TYPE][..]),
        };
        self.check_operand(symbol, allowed, &inner_type, inner.span());

        let inference_inner = inference_unary_op_inner(self.type_context, op);
        inference_expr(
            self.type_context,
            &self.current_context,
            inner,
            inference_inner,
        );

        Some(inference_unary_op(self.type_context, op))
    }

    fn visit_function_call(
        &mut self,
        invoke: &Expr,
        args: &Vec<Expr>,
        span: &Span,
    ) -> Option<HulkTypeRef> {
        let call_id = self.next_call;

        // obj.m(args) calls the method m of the type of obj.
        if let Expr::Property { expr: obj, name, .. } = invoke {
            let obj_type = self.visit_expr(obj);
            let obj_type_name = obj_type.as_ref().map(|t| HulkType::get_name(t));
            let method = obj_type.and_then(|t| HulkType::get_function(&t, name.as_str()));
            let args_type = self.visit_args(args, method.as_ref());

            if let Some(f) = method {
                if let Some(receiver_type) = &obj_type_name {
                    self.record_call(
                        call_id,
                        Call::Method {
                            receiver_type: receiver_type.clone(),
                            method: name.clone(),
                        },
                    );
                }
                self.check_call(&f, "method", name, args, &args_type, span);
                inference_function_call(
                    self.type_context,
                    &self.current_context,
                    &f,
                    args,
                    &args_type,
                );

                return HulkFunction::get_return_type(&f);
            }

            if let Some(t) = obj_type_name {
                self.report(SemanticError::new(
                    format!("Type {} has no method {}", t, name),
                    span.clone(),
                ));
            }

            return None;
        }

        if let Some(return_type) = self.visit_base_call(call_id, invoke, args, span) {
            return return_type;
        }

        let invoke_expr = invoke;
        let invoke = match invoke {
            Expr::Variable(name, span)
                if VarCollectorContext::get_variable(&self.current_context, name.as_str())
                    .is_none() =>
            {
                self.report(SemanticError::new(
                    format!("Function {} is not defined", name),
                    span.clone(),
                ));
                None
            }
            _ => self.visit_expr(invoke),
        };
        let f = invoke
            .as_ref()
            .and_then(|t| HulkType::get_function(t, INVOKE_FUNCTION));
        let args_type = self.visit_args(args, f.as_ref());

        if let Some(invoke_type) = invoke {
            if let Some(f) = f {
                let call = self.value_call(invoke_expr);
                self.record_call(call_id, call);
                let name = match invoke_expr {
                    Expr::Variable(name, _) => name.clone(),
                    _ => HulkType::get_name(&invoke_type),
                };
                self.check_call(&f, "function", &name, args, &args_type, span);
                inference_function_call(
                    self.type_context,
                    &self.current_context,
                    &f,
                    args,
                    &args_type,
                );

                return HulkFunction::get_return_type(&f);
            }

            self.report(SemanticError::new(
                format!(
                    "Expression of type {} is not callable",
                    HulkType::get_name(&invoke_type)
                ),
                span.clone(),
            ));
        }

        None
    }

    fn visit_vec_expr(
        &mut self,
        var: &DecVar,
        body: &Expr,
        iterable: &Expr,
        _: &Span,
    ) -> Option<HulkTypeRef> {
        if let Some(body_type) = self.visit_for(var, iterable, body, &Span::default()) {
            return Some(create_vector(self.type_context, body_type));
        }

        None
    }

    fn visit_assign(&mut self, expr_set: &Expr, expr: &Expr, span: &Span) -> Option<HulkTypeRef> {
        let inference_val = self.visit_expr(expr);

        if let Expr::Property { expr: inner, name, .. } = expr_set {
            let is_method = self.is_method_self(inner)
                && self.current_type.as_ref().is_some_and(|t| {
                    HulkType::get_property_state(t, name).is_none()
                        && HulkType::get_function(t, name).is_some()
                });

            if is_method {
                self.report(SemanticError::new(
                    format!("Cannot assign to method {}", name),
                    span.clone(),
                ));
                return inference_val;
            }
        }

        let inference_set = self.visit_expr(expr_set);

        self.check_assign(expr_set, &inference_val, &inference_set, span);

        if let Some(set_type) = inference_set {
            inference_expr(
                self.type_context,
                &self.current_context,
                expr,
                InferenceState::Child(set_type),
            );
        }

        if let Some(val_type) = inference_val.clone() {
            inference_expr(
                self.type_context,
                &self.current_context,
                expr_set,
                InferenceState::Parent(val_type),
            );
        }

        inference_val
    }

    fn visit_if_else(
        &mut self,
        cond: &Expr,
        then: &Expr,
        els: &Expr,
        _: &Span,
    ) -> Option<HulkTypeRef> {
        let cond_type = self.visit_expr(cond);
        self.check_condition(&cond_type, cond.span());
        let then_type = self.visit_expr(then);
        let els_type = self.visit_expr(els);

        inference_expr(
            self.type_context,
            &self.current_context,
            cond,
            InferenceState::Equal(self.type_context.get_hulk_type(BOOLEAN_TYPE).unwrap()),
        );

        // While a branch is unknown (e.g. a recursive call not inferred yet), use
        // the other one.
        match (then_type, els_type) {
            (Some(then_type), Some(els_type)) => {
                Some(self.minimum_subtype_or_object(&then_type, &els_type))
            }
            (Some(known), None) | (None, Some(known)) => Some(known),
            (None, None) => None,
        }
    }

    fn visit_for(
        &mut self,
        d: &DecVar,
        iterable: &Expr,
        body: &Expr,
        _: &Span,
    ) -> Option<HulkTypeRef> {
        let child = VarCollectorContext::new_child(&self.current_context);

        let iterable_type = self.visit_expr(iterable);

        // An enumerable is iterated through the iterable its iter() returns
        // (L990).
        let iterable_protocol = self.type_context.get_hulk_type(ITERABLE_PROTOCOL).unwrap();
        let enumerated = iterable_type
            .as_ref()
            .filter(|t| !HulkType::is_subtype_of(t, &iterable_protocol))
            .and_then(|t| HulkType::get_function(t, ITER_FUNCTION))
            .and_then(|iter_f| HulkFunction::get_return_type(&iter_f))
            .filter(|t| HulkType::is_subtype_of(t, &iterable_protocol));
        let is_enumerable = enumerated.is_some();
        let iterable_type = enumerated.or(iterable_type);

        if let Some(t) = &iterable_type {
            if self.pass == Pass::Check && !HulkType::is_subtype_of(t, &iterable_protocol) {
                self.report(SemanticError::new(
                    format!("Expression of type {} is not iterable", HulkType::get_name(t)),
                    iterable.span(),
                ));
            }
        }

        let element_type = iterable_type
            .and_then(|t| HulkType::get_function(&t, CURRENT_FUNCTION))
            .and_then(|current_f| HulkFunction::get_return_type(&current_f));

        let state = match visit_dec_var(self.type_context, d) {
            Ok((_, Some(type_v))) => InferenceState::Equal(type_v),
            Ok((_, None)) => match &element_type {
                Some(element_type) => InferenceState::Equal(element_type.clone()),
                None => InferenceState::None,
            },
            Err(error) => {
                self.report(error);
                InferenceState::None
            }
        };
        self.check_annotation("Variable", d, &element_type, iterable.span());

        // An untyped iterable is inferred as an iterable of the variable.
        if !is_enumerable {
            let inference_state = InferenceState::Child(create_iterable(
                self.type_context,
                match state.get_type() {
                    Some(type_v) => type_v,
                    None => self.type_context.get_hulk_type(OBJECT_TYPE).unwrap(),
                },
            ));
            inference_expr(
                self.type_context,
                &self.current_context,
                iterable,
                inference_state,
            );
        }

        VarCollectorContext::set_variable_with_state(&child, d.name().as_str(), state);

        let aux = self.current_context.clone();
        self.current_context = child.clone();
        let body_type = self.visit_expr(body);
        self.current_context = aux;

        self.check_inferred_variable("variable", d, &child);

        body_type
    }

    fn visit_while(&mut self, cond: &Expr, body: &Expr, _: &Span) -> Option<HulkTypeRef> {
        let cond_type = self.visit_expr(cond);
        self.check_condition(&cond_type, cond.span());
        inference_expr(
            self.type_context,
            &self.current_context,
            cond,
            InferenceState::Equal(self.type_context.get_hulk_type(BOOLEAN_TYPE).unwrap()),
        );

        self.visit_expr(body)
    }

    fn visit_block(&mut self, exprs: &Vec<Expr>, _: &Span) -> Option<HulkTypeRef> {
        let mut last_type: Option<HulkTypeRef> = None;
        for expr in exprs {
            last_type = self.visit_expr(expr);
        }

        last_type
    }

    fn visit_let(
        &mut self,
        vars: &Vec<(DecVar, Expr)>,
        body: &Expr,
        _: &Span,
    ) -> Option<HulkTypeRef> {
        let aux = self.current_context.clone();

        // let a = 1, b = a in ... is let a = 1 in let b = a in ...: each value
        // sees the variables declared before it.
        for (d, expr) in vars {
            let annotation = visit_dec_var(self.type_context, d).ok().and_then(|(_, t)| t);
            let value = self.visit_expecting(expr, annotation);
            let child_context = VarCollectorContext::new_child(&self.current_context);

            if let Err(error) =
                inference_dec_var_expr(self.type_context, &child_context, d, value.clone())
            {
                self.report(error);
            }
            self.check_annotation("Variable", d, &value, expr.span());
            self.check_inferred_variable("variable", d, &child_context);

            self.current_context = child_context;
        }

        let body_type = self.visit_expr(body);
        self.current_context = aux;

        body_type
    }

    fn visit_property(&mut self, name: &String, inner: &Expr, span: &Span) -> Option<HulkTypeRef> {
        let inner_type = self.visit_expr(inner)?;

        if HulkType::get_property_state(&inner_type, name.as_str()).is_none() {
            let message = match HulkType::get_function(&inner_type, name.as_str()) {
                Some(_) => format!(
                    "Method {} of type {} must be called",
                    name,
                    HulkType::get_name(&inner_type)
                ),
                None => format!(
                    "Type {} has no property {}",
                    HulkType::get_name(&inner_type),
                    name
                ),
            };

            self.report(SemanticError::new(message, span.clone()));
            return None;
        }

        // Properties are private: only the methods of the type that declares
        // them reach them, through self (not even inheritors).
        if !self.is_method_self(inner) {
            self.report(SemanticError::new(
                format!(
                    "Property {} of type {} is private",
                    name,
                    HulkType::get_name(&inner_type)
                ),
                span.clone(),
            ));
        } else if let Some(owner) = HulkType::get_property_owner(&inner_type, name.as_str()) {
            if !Rc::ptr_eq(&owner, &inner_type) {
                self.report(SemanticError::new(
                    format!(
                        "Property {} is private to type {}",
                        name,
                        HulkType::get_name(&owner)
                    ),
                    span.clone(),
                ));
            }
        }

        HulkType::get_property(&inner_type, name.as_ref())
    }

    fn visit_new_type(&mut self, name: &String, args: &Vec<Expr>, span: &Span) -> Option<HulkTypeRef> {
        let type_v = self.type_context.get_type(name);
        let new_function = type_v.as_ref().and_then(|t| HulkType::get_new_function(t));
        let args_type = self.visit_args(args, new_function.as_ref());

        if type_v.is_none() {
            let message = if self.type_context.has_protocol(name) {
                format!("Protocol {} cannot be instantiated", name)
            } else {
                format!("Type {} is not defined", name)
            };

            self.report(SemanticError::new(message, span.clone()));
        }

        if [NUMBER_TYPE, STRING_TYPE, BOOLEAN_TYPE].contains(&name.as_str()) {
            self.report(SemanticError::new(
                format!("Type {} cannot be instantiated", name),
                span.clone(),
            ));
        }

        if let Some(type_v) = type_v.clone() {
            if let Some(f) = HulkType::get_new_function(&type_v) {
                self.check_call(&f, "type", name, args, &args_type, span);
                inference_function_call(
                    self.type_context,
                    &self.current_context,
                    &f,
                    args,
                    &args_type,
                );

                return Some(type_v);
            }
        }

        None
    }

    fn visit_index(&mut self, arr: &Expr, idx: &Expr, _: &Span) -> Option<HulkTypeRef> {
        let arr_type = self.visit_expr(arr);
        let idx_type = self.visit_expr(idx);

        if let Some(t) = &idx_type {
            let number = self.type_context.get_hulk_type(NUMBER_TYPE).unwrap();

            if self.pass == Pass::Check && !HulkType::is_subtype_of(t, &number) {
                self.report(SemanticError::new(
                    format!("Index must be Number, got {}", HulkType::get_name(t)),
                    idx.span(),
                ));
            }
        }

        if let Some(t) = &arr_type {
            if self.pass == Pass::Check && HulkType::get_function(t, GET_INDEX_FUNCTION).is_none() {
                self.report(SemanticError::new(
                    format!("Expression of type {} is not indexable", HulkType::get_name(t)),
                    arr.span(),
                ));
            }
        }

        inference_expr(
            self.type_context,
            &self.current_context,
            idx,
            InferenceState::Equal(self.type_context.get_hulk_type(NUMBER_TYPE).unwrap()),
        );

        if let Some(arr_type) = arr_type {
            if let Some(get_f) = HulkType::get_function(&arr_type, GET_INDEX_FUNCTION) {
                return HulkFunction::get_return_type(&get_f);
            }
        }

        inference_expr(
            self.type_context,
            &self.current_context,
            arr,
            InferenceState::Child(self.type_context.get_hulk_type(INDEXABLE_PROTOCOL).unwrap()),
        );

        None
    }

    fn visit_as(&mut self, inner: &Expr, imp_type: &ImpType, _: &Span) -> Option<HulkTypeRef> {
        self.visit_expr(inner);

        match visit_imp_type(self.type_context, imp_type) {
            Ok(value) => Some(value),
            Err(error) => {
                self.report(error);
                None
            }
        }
    }

    fn visit_is(&mut self, inner: &Expr, imp_type: &ImpType, _: &Span) -> Option<HulkTypeRef> {
        self.visit_expr(inner);

        if let Err(error) = visit_imp_type(self.type_context, imp_type) {
            self.report(error);
        }

        self.type_context.get_hulk_type(BOOLEAN_TYPE)
    }

    fn visit_lambda(
        &mut self,
        args: &Vec<DecVar>,
        return_type: &Option<ImpType>,
        inner: &Expr,
    ) -> Option<HulkTypeRef> {
        let child = VarCollectorContext::new_child(&self.current_context);
        let mut args_name = vec![];

        // Untyped arguments take the types of the expected functor, if any.
        let expected_args: Vec<Option<HulkTypeRef>> = self
            .expected_type
            .take()
            .and_then(|t| HulkType::get_function(&t, INVOKE_FUNCTION))
            .map(|invoke| HulkFunction::get_args(&invoke))
            .filter(|expected| expected.len() == args.len())
            .map(|expected| expected.into_iter().map(|(_, t)| t).collect())
            .unwrap_or_default();

        for (i, arg) in args.iter().enumerate() {
            let var_type = match visit_dec_var(self.type_context, arg) {
                Ok((_, var_type)) => var_type.or_else(|| expected_args.get(i).cloned().flatten()),
                Err(error) => {
                    self.report(error);
                    None
                }
            };

            // Declared even with an invalid annotation, to avoid cascading errors.
            args_name.push(arg.name());
            VarCollectorContext::set_variable_with_state(
                &child,
                arg.name().as_ref(),
                match var_type {
                    None => InferenceState::None,
                    Some(var_type) => InferenceState::Equal(var_type),
                },
            )
        }

        let aux = self.current_context.clone();
        self.current_context = child;

        let mut inner_type = self.visit_expr(inner);

        if let Some(return_type) = return_type {
            match visit_imp_type(self.type_context, return_type) {
                Ok(declared) => {
                    if let Some(body_type) = &inner_type {
                        if self.pass == Pass::Check && !HulkType::is_subtype_of(body_type, &declared) {
                            self.report(SemanticError::new(
                                format!(
                                    "Lambda is declared to return {} but returns {}",
                                    HulkType::get_name(&declared),
                                    HulkType::get_name(body_type)
                                ),
                                inner.span(),
                            ));
                        }
                    }

                    // A returned untyped value is used as the declared type.
                    inference_expr(
                        self.type_context,
                        &self.current_context,
                        inner,
                        InferenceState::Child(declared.clone()),
                    );
                    inner_type = Some(declared);
                }
                Err(error) => self.report(error),
            }
        }

        for arg in args {
            let context = self.current_context.clone();
            self.check_inferred_variable("lambda argument", arg, &context);
        }

        let args = args_name
            .iter()
            .map(|arg| {
                let type_v = VarCollectorContext::get_variable(&self.current_context, arg.as_str())
                    .unwrap()
                    .get_type();
                (arg.clone(), type_v)
            })
            .collect();

        let f = HulkFunction::new(INVOKE_FUNCTION.to_string(), args, inner_type.clone());
        if let Some(inner_type) = inner_type {
            HulkFunction::set_return_type(&f, inner_type);
        }
        HulkFunction::set_var_context(&f, self.current_context.clone());

        let new_type = create_function_value(self.type_context, &f);

        self.current_context = aux;
        Some(new_type)
    }

    fn visit_error(&mut self) -> Option<HulkTypeRef> {
        None
    }
}

/// Symbol of a binary operator and the types its operands accept.
fn binary_operands(op: &BinaryOp) -> (&'static str, &'static [&'static str]) {
    const NUMBER: &[&str] = &[NUMBER_TYPE];
    const BOOLEAN: &[&str] = &[BOOLEAN_TYPE];
    const CONCAT: &[&str] = &[STRING_TYPE, NUMBER_TYPE];

    match op {
        BinaryOp::Add => ("+", NUMBER),
        BinaryOp::Subtract => ("-", NUMBER),
        BinaryOp::Multiply => ("*", NUMBER),
        BinaryOp::Divide => ("/", NUMBER),
        BinaryOp::Modulus => ("%", NUMBER),
        BinaryOp::Power => ("^", NUMBER),
        BinaryOp::Less => ("<", NUMBER),
        BinaryOp::LessEqual => ("<=", NUMBER),
        BinaryOp::Greater => (">", NUMBER),
        BinaryOp::GreaterEqual => (">=", NUMBER),
        BinaryOp::And => ("&", BOOLEAN),
        BinaryOp::Or => ("|", BOOLEAN),
        BinaryOp::Concat => ("@", CONCAT),
        BinaryOp::SpaceConcat => ("@@", CONCAT),
        BinaryOp::Equal => ("==", NUMBER),
        BinaryOp::NotEqual => ("!=", NUMBER),
    }
}
