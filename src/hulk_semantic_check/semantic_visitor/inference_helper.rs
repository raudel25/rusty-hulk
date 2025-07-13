use crate::hulk_ast::{BinaryOp, Expr, UnaryOp};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{BOOLEAN_TYPE, COMPARABLE_PROTOCOL, NUMBER_TYPE, STRING_TYPE};
use crate::hulk_semantic_check::semantic_context::hulk_type::HulkTypeRef;
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{InferenceState, VarCollectorContext, VarCollectorContextRef};
use crate::hulk_semantic_check::semantic_visitor::create_helper::create_indexable;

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
        BinaryOp::Equal | BinaryOp::NotEqual => InferenceState::None,
        BinaryOp::Greater | BinaryOp::GreaterEqual | BinaryOp::Less | BinaryOp::LessEqual => {
            InferenceState::Child(type_context.get_hulk_type(COMPARABLE_PROTOCOL).unwrap())
        }
        BinaryOp::SpaceConcat | BinaryOp::Concat => InferenceState::None,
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
    match expr {
        Expr::Variable(name, _) => {
            VarCollectorContext::set_variable_with_state(context, name, inference_state);
        }
        Expr::Index { expr_arr, .. } => {
            let inner_type=inference_state.get_type();
            if let Some(inner_type) = inner_type {
                let indexable=create_indexable(type_context, inner_type);
                inference_expr(type_context, context, expr_arr, InferenceState::Child(indexable));
            }
        }
        _ => {}
    }
}
