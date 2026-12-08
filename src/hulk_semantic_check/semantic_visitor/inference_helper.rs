use crate::hulk_ast::{BinaryOp, DecVar, Expr, UnaryOp};
use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{
    BOOLEAN_TYPE, NUMBER_TYPE, STRING_TYPE,
};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    InferenceState, VarCollectorContext, VarCollectorContextRef,
};
use crate::hulk_semantic_check::semantic_visitor::create_helper::create_indexable;
use crate::hulk_semantic_check::semantic_visitor::visit_helper::visit_dec_var;
use crate::hulk_semantic_check::SemanticError;

pub fn inference_binary_op(type_context: &TypeCollectorContext, op: &BinaryOp) -> HulkTypeRef {
    match op {
        BinaryOp::Add
        | BinaryOp::Subtract
        | BinaryOp::Multiply
        | BinaryOp::Divide
        | BinaryOp::Modulus
        | BinaryOp::Power => type_context.get_hulk_type(NUMBER_TYPE).unwrap(),
        BinaryOp::Equal
        | BinaryOp::And
        | BinaryOp::Or
        | BinaryOp::NotEqual
        | BinaryOp::Greater
        | BinaryOp::GreaterEqual
        | BinaryOp::Less
        | BinaryOp::LessEqual => type_context.get_hulk_type(BOOLEAN_TYPE).unwrap(),
        BinaryOp::SpaceConcat | BinaryOp::Concat => {
            type_context.get_hulk_type(STRING_TYPE).unwrap()
        }
    }
}

pub fn inference_binary_op_inner(
    type_context: &TypeCollectorContext,
    op: &BinaryOp,
) -> InferenceState {
    match op {
        BinaryOp::Add
        | BinaryOp::Subtract
        | BinaryOp::Multiply
        | BinaryOp::Divide
        | BinaryOp::Modulus
        | BinaryOp::Power => {
            InferenceState::Equal(type_context.get_hulk_type(NUMBER_TYPE).unwrap())
        }
        BinaryOp::And | BinaryOp::Or => {
            InferenceState::Equal(type_context.get_hulk_type(BOOLEAN_TYPE).unwrap())
        }
        BinaryOp::Equal
        | BinaryOp::NotEqual
        | BinaryOp::Greater
        | BinaryOp::GreaterEqual
        | BinaryOp::Less
        | BinaryOp::LessEqual => {
            InferenceState::Equal(type_context.get_hulk_type(NUMBER_TYPE).unwrap())
        }
        // @ also accepts numbers, but an untyped operand is inferred as a
        // String: "in principle, only String" supports it (spec).
        BinaryOp::SpaceConcat | BinaryOp::Concat => {
            InferenceState::Equal(type_context.get_hulk_type(STRING_TYPE).unwrap())
        }
    }
}

pub fn inference_unary_op(type_context: &TypeCollectorContext, op: &UnaryOp) -> HulkTypeRef {
    match op {
        UnaryOp::Negate => type_context.get_hulk_type(NUMBER_TYPE).unwrap(),
        UnaryOp::Not => type_context.get_hulk_type(BOOLEAN_TYPE).unwrap(),
    }
}

pub fn inference_unary_op_inner(
    type_context: &TypeCollectorContext,
    op: &UnaryOp,
) -> InferenceState {
    match op {
        UnaryOp::Negate => InferenceState::Equal(type_context.get_hulk_type(NUMBER_TYPE).unwrap()),
        UnaryOp::Not => InferenceState::Equal(type_context.get_hulk_type(BOOLEAN_TYPE).unwrap()),
    }
}

pub fn inference_expr(
    type_context: &mut TypeCollectorContext,
    context: &VarCollectorContextRef,
    expr: &Expr,
    inference_state: InferenceState,
) {
    inference_expr_shadowed(type_context, context, expr, inference_state, &[]);
}

/// Infers the variables an expression evaluates to from its expected state.
/// The value of a block is its last expression, the value of an if is one of
/// its branches, and the value of a let is its body, where the variables in
/// `shadowed`, declared by the let, are not the ones of `context`.
fn inference_expr_shadowed(
    type_context: &mut TypeCollectorContext,
    context: &VarCollectorContextRef,
    expr: &Expr,
    inference_state: InferenceState,
    shadowed: &[String],
) {
    let is_shadowed = |name: &String| shadowed.contains(name);

    match expr {
        Expr::Variable(name, _) if is_shadowed(name) => {}
        Expr::Variable(name, _) => {
            VarCollectorContext::update_variable(context, name, inference_state);
        }
        Expr::Block { exprs, .. } => {
            if let Some(last) = exprs.last() {
                inference_expr_shadowed(type_context, context, last, inference_state, shadowed);
            }
        }
        Expr::IfElse {
            then_branch,
            else_branch,
            ..
        } => {
            let state = inference_state.clone();
            inference_expr_shadowed(type_context, context, then_branch, state, shadowed);
            inference_expr_shadowed(type_context, context, else_branch, inference_state, shadowed);
        }
        Expr::Let {
            variables, expr, ..
        } => {
            let mut shadowed = shadowed.to_vec();
            shadowed.extend(variables.iter().map(|(var, _)| var.name()));
            inference_expr_shadowed(type_context, context, expr, inference_state, &shadowed);
        }
        Expr::Property { expr: inner, name, .. } => {
            if let Expr::Variable(var, _) = inner.as_ref() {
                if is_shadowed(var) {
                    return;
                }
                let inner_type =
                    VarCollectorContext::get_variable(context, var).and_then(|s| s.get_type());

                if let Some(inner_type) = inner_type {
                    HulkType::update_property(&inner_type, name, inference_state);
                }
            }
        }
        Expr::Index { expr_arr, .. } => {
            let inner_type = inference_state.get_type();
            if let Some(inner_type) = inner_type {
                let indexable = create_indexable(type_context, inner_type);
                inference_expr_shadowed(
                    type_context,
                    context,
                    expr_arr,
                    InferenceState::Child(indexable),
                    shadowed,
                );
            }
        }
        _ => {}
    }
}

pub fn inference_function_call(
    type_context: &mut TypeCollectorContext,
    current_context: &VarCollectorContextRef,
    f: &HulkFunctionRef,
    args: &Vec<Expr>,
    args_type: &Vec<Option<HulkTypeRef>>,
) {
    let params = HulkFunction::get_args(f);

    if args.len() != params.len() {
        return;
    }

    // The arguments of a function are inferred only from its body, never from
    // its calls. A call does refine the arguments of the caller: an untyped
    // expression passed as a parameter is used as the type it accepts.
    let var_context = HulkFunction::get_var_context(f);

    for (i, (param, annotation)) in params.into_iter().enumerate() {
        if args_type[i].is_some() {
            continue;
        }

        let expected = annotation.or_else(|| {
            VarCollectorContext::get_variable(&var_context, param.as_str())
                .and_then(|state| state.upper_bound())
        });

        if let Some(expected) = expected {
            inference_expr(
                type_context,
                current_context,
                &args[i],
                InferenceState::Child(expected),
            );
        }
    }
}

pub fn inference_dec_var_expr(
    type_context: &mut TypeCollectorContext,
    context: &VarCollectorContextRef,
    d: &DecVar,
    value: Option<HulkTypeRef>,
) -> Result<(), SemanticError> {
    // Without annotation, the variable takes the type of its initial value.
    let mut state = if let Some(value_type) = value {
        InferenceState::Equal(value_type)
    } else {
        InferenceState::None
    };

    // The variable is declared even if its annotation is invalid, to avoid
    // cascading errors.
    let result = match visit_dec_var(type_context, d) {
        Ok((_, type_v)) => {
            if let Some(type_v) = type_v {
                state = InferenceState::Equal(type_v);
            }
            Ok(())
        }
        Err(error) => Err(error),
    };

    // Declarations are visited again on every iteration; the new initial
    // value replaces the previous one.
    VarCollectorContext::declare_variable(&context, d.name().as_str(), state);

    result
}
