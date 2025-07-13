use crate::hulk_ast::{BinaryOp, Expr, Span, UnaryOp};
use crate::hulk_semantic_check::semantic_context::hulk_function::HulkFunction;
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::{BOOLEAN_TYPE, COMPARABLE_PROTOCOL, CURRENT_FUNCTION, GET_INDEX_FUNCTION, INDEXABLE_PROTOCOL, INVOKE_FUNCTION, ITERABLE_PROTOCOL, NEXT_FUNCTION, NUMBER_TYPE, OBJECT_TYPE, RESET_FUNCTION, SET_INDEX_FUNCTION, STRING_TYPE};
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_context::var_collector_context::{
    InferenceState, VarCollectorContext, VarCollectorContextRef,
};
use crate::hulk_semantic_check::semantic_visitor::create_helper::{create_invoke, create_iterable, create_vector};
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

