use crate::hulk_semantic_check::semantic_context::hulk_function::{HulkFunction, HulkFunctionRef};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{
    BOOLEAN_TYPE, CURRENT_FUNCTION, GET_INDEX_FUNCTION, INDEXABLE_PROTOCOL, INVOKE_FUNCTION,
    ITERABLE_PROTOCOL, NEXT_FUNCTION, NUMBER_TYPE, OBJECT_TYPE, SET_INDEX_FUNCTION, SIZE_FUNCTION,
};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_visitor::type_inference::FUNCTION_TYPE;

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

    let number = context.get_hulk_type(NUMBER_TYPE).unwrap();
    let size = HulkFunction::new(SIZE_FUNCTION.to_string(), vec![], Some(number));
    HulkType::set_function(&value, size);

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
    let name = format!("({}) -> {}", args_name.join(", "), return_name);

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

pub fn create_invoke_from_f(
    context: &mut TypeCollectorContext,
    f: &HulkFunctionRef,
) -> Option<HulkTypeRef> {
    let args: Vec<Option<HulkTypeRef>> = HulkFunction::get_args(f)
        .into_iter()
        .map(|arg| arg.1)
        .collect();
    let return_type = HulkFunction::get_return_type(f);

    if return_type.is_none() || args.iter().any(|arg| arg.is_none()) {
        return None;
    }

    Some(create_invoke(
        context,
        args.into_iter().map(|arg| arg.unwrap()).collect(),
        return_type.unwrap(),
    ))
}

/// Creates the value of a function: a type whose `invoke` is the function and
/// that implements the protocol of its signature, when it is fully typed. It is
/// named after its signature, or `function` while it is unknown.
pub fn create_function_value(context: &mut TypeCollectorContext, f: &HulkFunctionRef) -> HulkTypeRef {
    let value = HulkType::new(FUNCTION_TYPE.to_string(), false);

    if let Some(invoke) = create_invoke_from_f(context, f) {
        HulkType::set_name(&value, HulkType::get_name(&invoke));
        HulkType::set_protocol(&value, invoke);
    }

    HulkType::set_function_with_name(&value, INVOKE_FUNCTION.to_string(), f.clone());

    value
}

pub fn create_indexable(
    context: &mut TypeCollectorContext,
    inner_type: HulkTypeRef,
) -> HulkTypeRef {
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
    let boolean = context.get_hulk_type(BOOLEAN_TYPE).unwrap();

    let next = HulkFunction::new(NEXT_FUNCTION.to_string(), vec![], Some(boolean));
    let current = HulkFunction::new(
        CURRENT_FUNCTION.to_string(),
        vec![],
        Some(inner_type.clone()),
    );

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
