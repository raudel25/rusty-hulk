use crate::hulk_ast::Span;
use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{
    BOOLEAN_TYPE, CURRENT_FUNCTION, GET_INDEX_FUNCTION, NEXT_FUNCTION, NUMBER_TYPE, OBJECT_TYPE,
    RESET_FUNCTION, SET_INDEX_FUNCTION,
};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::SemanticError;

pub fn visit_dec_var(
    context: &mut TypeCollectorContext,
    d: &crate::hulk_ast::DecVar,
) -> Result<(String, Option<HulkTypeRef>), SemanticError> {
    match d {
        crate::hulk_ast::DecVar::WithType { name, type_v,.. } => {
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
    let name = format!("[{}]", inner_name);

    let value = context.get_hulk_type(&name);

    if let Some(v) = value {
        return v;
    }

    let object = context.get_hulk_type(OBJECT_TYPE).unwrap();
    let boolean = context.get_hulk_type(BOOLEAN_TYPE).unwrap();
    let number = context.get_hulk_type(NUMBER_TYPE).unwrap();

    let value = HulkType::new_with_father(name, object.clone(), false);

    let reset = HulkFunction::new(RESET_FUNCTION.to_string(), vec![], Some(object));
    let next = HulkFunction::new(NEXT_FUNCTION.to_string(), vec![], Some(boolean.clone()));
    let current = HulkFunction::new(
        CURRENT_FUNCTION.to_string(),
        vec![],
        Some(inner_type.clone()),
    );

    let get_index = HulkFunction::new(
        GET_INDEX_FUNCTION.to_string(),
        vec![("value".to_string(), Some(number.clone()))],
        Some(inner_type.clone()),
    );
    let set_index = HulkFunction::new(
        SET_INDEX_FUNCTION.to_string(),
        vec![("value".to_string(), Some(number))],
        Some(inner_type),
    );

    HulkType::set_function(&value, reset);
    HulkType::set_function(&value, next);
    HulkType::set_function(&value, current);

    HulkType::set_function(&value, get_index);
    HulkType::set_function(&value, set_index);

    context.set_type(value.clone());

    value
}
