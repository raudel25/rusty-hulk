use std::collections::HashSet;

use crate::hulk_ast::Span;

use super::{HulkFunction, HulkType, HulkTypeRef, SemanticError, TypeCollectorContext};

pub fn visit_dec_var(
    context: &mut TypeCollectorContext,
    d: &crate::hulk_ast::DecVar,
) -> Result<(String, Option<HulkTypeRef>), SemanticError> {
    match d {
        crate::hulk_ast::DecVar::WithType { name, type_v, span } => {
            let r = visit_imp_type(context, type_v, span);
            if r.is_err() {
                return Err(r.err().unwrap());
            }

            Ok((name.clone(), Some(r.clone().unwrap())))
        }
        crate::hulk_ast::DecVar::NoType { name, .. } => Ok((name.clone(), None)),
    }
}

pub fn visit_imp_type(
    context: &mut TypeCollectorContext,
    imp_type: &crate::hulk_ast::ImpType,
    _: &Span,
) -> Result<HulkTypeRef, SemanticError> {
    match imp_type {
        crate::hulk_ast::ImpType::WithVec { imp_type, span } => {
            let inner_type = visit_imp_type(context, imp_type, span)?;

            Ok(create_vector(context, inner_type))
        }

        crate::hulk_ast::ImpType::Literal { name, span } => {
            context.get_hulk_type(name).ok_or_else(|| {
                SemanticError::new(format!("Type {} is not defined", name), span.clone())
            })
        }
    }
}

pub fn create_vector(context: &mut TypeCollectorContext, inner_type: HulkTypeRef) -> HulkTypeRef {
    let inner_name = &inner_type.borrow().name;
    let name = format!("[{}]", inner_name);

    let r = context.get_type(name.as_str());

    if r.is_some() {
        return r.unwrap();
    }

    let mut value = HulkType::new(name.clone(), false);

    let boolean = context.get_type("Boolean").unwrap();
    let iterable = context.get_protocol("Iterable").unwrap();

    let next = HulkFunction::new_ref(HulkFunction::new(
        "next".to_string(),
        vec![],
        Some(boolean.clone()),
    ));
    let current = HulkFunction::new_ref(HulkFunction::new(
        "next".to_string(),
        vec![],
        Some(inner_type.clone()),
    ));
    let reset = HulkFunction::new_ref(HulkFunction::new(
        "reset".to_string(),
        vec![],
        Some(boolean),
    ));

    value.add_function_ref(next);
    value.add_function_ref(current);
    value.add_function_ref(reset);

    value.add_protocol(iterable);

    let value = HulkType::new_ref(value);

    context.add_type_ref(name, value.clone());

    value
}

pub fn detect_father_cycle(context: &TypeCollectorContext) -> bool {
    let mut err = false;

    let mut mask: HashSet<String> = HashSet::new();

    for t in &context.get_types() {
        if mask.contains(&t.borrow().name) {
            continue;
        }

        err = err || t.borrow().detect_father_cycle(&mut mask);
    }

    for p in &context.get_protocols() {
        if mask.contains(&p.borrow().name) {
            continue;
        }

        err = err || p.borrow().detect_father_cycle(&mut mask);
    }

    err
}

// pub fn collect_protols_in_type(context: &TypeCollectorContext) {
//     for t in &context.get_types() {
//         for p in &context.get_protocols() {
//             if t.borrow().get_protocol(&p.borrow().name).is_some() {
//                 continue;
//             }

//             if HulkType::can_collect_protocol_in_type(t, p) {
//                 t.borrow_mut().add_protocol(p.clone());
//             }
//         }
//     }
// }
