use crate::hulk_ast::{BinaryOp, Expr, Span, UnaryOp};
use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{BOOLEAN_TYPE, COMPARABLE_PROTOCOL, CURRENT_FUNCTION, GET_INDEX_FUNCTION, INDEXABLE_PROTOCOL, INVOKE_FUNCTION, ITERABLE_PROTOCOL, NEXT_FUNCTION, NUMBER_TYPE, OBJECT_TYPE, RESET_FUNCTION, SET_INDEX_FUNCTION, STRING_TYPE};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    InferenceState, VarCollectorContext, VarCollectorContextRef,
};
use crate::hulk_semantic_check::SemanticError;

pub fn visit_dec_var(
    context: &mut TypeCollectorContext,
    d: &crate::hulk_ast::DecVar,
) -> Result<(String, Option<HulkTypeRef>), SemanticError> {
    match d {
        crate::hulk_ast::DecVar::WithType { name, type_v, .. } => {
            let r = visit_imp_type(context, type_v);
            if r.is_err() {
                return Err(r.err().unwrap());
            }

            Ok((name.clone(), Some(r.clone()?)))
        }
        crate::hulk_ast::DecVar::NoType { name, .. } => Ok((name.clone(), None)),
        _ => Err(SemanticError::new("Error".to_string(), Span::default())),
    }
}

pub fn visit_imp_type(
    context: &mut TypeCollectorContext,
    imp_type: &crate::hulk_ast::ImpType,
) -> Result<HulkTypeRef, SemanticError> {
    match imp_type {
        crate::hulk_ast::ImpType::WithVec { imp_type, .. } => {
            let inner_type = visit_imp_type(context, imp_type)?;

            Ok(create_vector(context, inner_type))
        }

        crate::hulk_ast::ImpType::WithIter { imp_type, .. } => {
            let inner_type = visit_imp_type(context, imp_type)?;

            Ok(create_iterable(context, inner_type))
        }

        crate::hulk_ast::ImpType::WithFunc {
            args, return_type, ..
        } => {
            let return_type = visit_imp_type(context, return_type)?;
            let args = args
                .iter()
                .map(|arg| visit_imp_type(context, arg))
                .collect::<Result<Vec<_>, _>>()?;

            Ok(create_invoke(context, args, return_type))
        }

        crate::hulk_ast::ImpType::Literal { name, span } => {
            context.get_hulk_type(name).ok_or_else(|| {
                SemanticError::new(format!("Hulk Type {} is not defined", name), span.clone())
            })
        }

        _ => Err(SemanticError::new("Error".to_string(), Span::default())),
    }
}

pub fn create_vector(context: &mut TypeCollectorContext, inner_type: HulkTypeRef) -> HulkTypeRef {
    let inner_name = HulkType::get_name(&inner_type);
    let name = format!("{}[]", inner_name);

    let value = context.get_hulk_type(&name);

    if let Some(v) = value {
        return v;
    }

    let object = context.get_hulk_type(OBJECT_TYPE).unwrap();
    let value = HulkType::new_with_father(name, object, false);

    add_iter_functions(context, &value, &inner_type);
    add_index_functions(context, &value, &inner_type);

    let iterable = create_iterable(context, inner_type.clone());
    HulkType::set_protocol(&value, iterable);
    let indexable = create_indexable(context, inner_type);
    HulkType::set_protocol(&value, indexable);


    context.set_type(value.clone());

    value
}

pub fn create_iterable(context: &mut TypeCollectorContext, inner_type: HulkTypeRef) -> HulkTypeRef {
    let inner_name = HulkType::get_name(&inner_type);
    let name = format!("{}*", inner_name);

    let value = context.get_hulk_type(&name);

    if let Some(v) = value {
        return v;
    }

    let iterable = context.get_hulk_type(ITERABLE_PROTOCOL).unwrap();
    let value = HulkType::new_with_father(name, iterable, true);

    add_iter_functions(context, &value, &inner_type);

    context.set_protocol(value.clone());

    value
}

pub fn create_invoke(
    context: &mut TypeCollectorContext,
    args: Vec<HulkTypeRef>,
    return_type: HulkTypeRef,
) -> HulkTypeRef {
    let return_name = HulkType::get_name(&return_type);
    let args_name = args
        .iter()
        .map(|arg| HulkType::get_name(arg))
        .collect::<Vec<String>>();
    let name = format!("({})->{}", args_name.join(", "), return_name);

    let value = context.get_hulk_type(&name);

    if let Some(v) = value {
        return v;
    }

    let value = HulkType::new(name, true);

    let mut args_func = vec![];

    for i in 0..args.len() {
        args_func.push((String::from(format!("arg{}", i)), Some(args[i].clone())));
    }

    let invoke = HulkFunction::new(INVOKE_FUNCTION.to_string(), args_func, Some(return_type));

    HulkType::set_function(&value, invoke);

    context.set_protocol(value.clone());

    value
}

pub fn create_indexable(context: &mut TypeCollectorContext, inner_type: HulkTypeRef) -> HulkTypeRef {
    let inner_name = HulkType::get_name(&inner_type);
    let name = format!("{}[{}]", inner_name, NUMBER_TYPE);

    let value = context.get_hulk_type(&name);

    if let Some(v) = value {
        return v;
    }

    let iterable = context.get_hulk_type(INDEXABLE_PROTOCOL).unwrap();
    let value = HulkType::new_with_father(name, iterable, true);

    add_index_functions(context, &value, &inner_type);

    context.set_protocol(value.clone());

    value
}

fn add_iter_functions(
    context: &TypeCollectorContext,
    value: &HulkTypeRef,
    inner_type: &HulkTypeRef,
) {
    let object = context.get_hulk_type(OBJECT_TYPE).unwrap();
    let boolean = context.get_hulk_type(BOOLEAN_TYPE).unwrap();

    let reset = HulkFunction::new(RESET_FUNCTION.to_string(), vec![], Some(object));
    let next = HulkFunction::new(NEXT_FUNCTION.to_string(), vec![], Some(boolean));
    let current = HulkFunction::new(
        CURRENT_FUNCTION.to_string(),
        vec![],
        Some(inner_type.clone()),
    );

    HulkType::set_function(&value, reset);
    HulkType::set_function(&value, next);
    HulkType::set_function(&value, current);
}

fn add_index_functions(
    context: &TypeCollectorContext,
    value: &HulkTypeRef,
    inner_type: &HulkTypeRef,
) {
    let number = context.get_hulk_type(NUMBER_TYPE).unwrap();

    let get_index = HulkFunction::new(
        GET_INDEX_FUNCTION.to_string(),
        vec![("value".to_string(), Some(number.clone()))],
        Some(inner_type.clone()),
    );
    let set_index = HulkFunction::new(
        SET_INDEX_FUNCTION.to_string(),
        vec![("value".to_string(), Some(number))],
        Some(inner_type.clone()),
    );

    HulkType::set_function(&value, get_index);
    HulkType::set_function(&value, set_index);
}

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
