use crate::hulk_ast::{Node, Span};
use crate::hulk_semantic_check::semantic_context::hulk_pre_defined::hulk_pre_defined_types;
use crate::hulk_semantic_check::semantic_context::hulk_type::{HulkType, HulkTypeRef};
use crate::hulk_semantic_check::semantic_context::sematic_error::SemanticError;
use crate::hulk_semantic_check::semantic_context::type_collector_context::TypeCollectorContext;
use crate::hulk_semantic_check::semantic_visitor::function_collector::FunctionCollector;
use crate::hulk_semantic_check::semantic_visitor::type_collector::TypeCollector;
use crate::hulk_semantic_check::semantic_visitor::type_inference::TypeInference;
use crate::hulk_visitor::NodeVisitor;
use std::collections::HashSet;

pub fn semantic_check(program: &Vec<Node>) -> Result<(), Vec<SemanticError>> {
    main_type(program).map(|_| ())
}

/// Runs the semantic check and returns the name of the inferred type of the
/// main expression, if it could be inferred.
pub fn main_type(program: &Vec<Node>) -> Result<Option<String>, Vec<SemanticError>> {
    let mut context = TypeCollectorContext::new();

    hulk_pre_defined_types(&mut context);

    let mut all_errors = Vec::new();

    if let Err(errors) = collect_types(&mut context, program) {
        all_errors.extend(errors);
    }

     if let Err(errors) = collect_functions(&mut context, program) {
         all_errors.extend(errors);
     }

    let main_type = inference_type(&mut context, program);

    if all_errors.is_empty() {
        Ok(main_type.map(|t| HulkType::get_name(&t)))
    } else {
        Err(all_errors)
    }
}

fn collect_types(
    context: &mut TypeCollectorContext,
    program: &Vec<Node>,
) -> Result<(), Vec<SemanticError>> {
    let mut visitor = TypeCollector::new(context);

    for node in program {
        visitor.visit_node(node);
    }

    if visitor.errors.is_empty() {
        Ok(())
    } else {
        Err(visitor.errors)
    }
}

fn collect_functions(
    context: &mut TypeCollectorContext,
    program: &Vec<Node>,
) -> Result<(), Vec<SemanticError>> {
    let mut visitor = FunctionCollector::new(context);

    for node in program {
        visitor.visit_node(node);
    }

    let mut errors: Vec<SemanticError> = vec![];

    if !visitor.errors.is_empty() {
        errors.extend(visitor.errors.clone());
    }

    let cycles = detect_father_cycle(context);
    for cycle in cycles {
        errors.push(SemanticError::new(
            format!("Detect cycle in Hulk Types:{}", cycle.join(", ")),
            Span::default(),
        ))
    }

    if errors.is_empty() {
        collect_protols_in_type(context);
        Ok(())
    } else {
        Err(errors)
    }
}

fn inference_type(context: &mut TypeCollectorContext, program: &Vec<Node>) -> Option<HulkTypeRef> {
    let mut visitor = TypeInference::new(context);

    visitor.visit(program);

    visitor.main_type
}

fn detect_father_cycle(context: &mut TypeCollectorContext) -> Vec<Vec<String>> {
    let mut cycles = vec![];

    let mut black: HashSet<String> = HashSet::new();

    for t in &context.get_types() {
        if black.contains(&HulkType::get_name(t)) {
            continue;
        }

        let mut grey: HashSet<String> = HashSet::new();
        HulkType::detect_father_cycle(t, &mut black, &mut grey);

        if grey.len() > 0 {
            cycles.push(grey.iter().cloned().collect());
        }
    }

    for p in &context.get_protocols() {
        if black.contains(&HulkType::get_name(p)) {
            continue;
        }

        let mut grey: HashSet<String> = HashSet::new();
        HulkType::detect_father_cycle(p, &mut black, &mut grey);

        if grey.len() > 0 {
            cycles.push(grey.iter().cloned().collect());
        }
    }

    cycles
}

fn collect_protols_in_type(context: &mut TypeCollectorContext) {
    for t in &context.get_types() {
        for p in &context.get_protocols() {
            if HulkType::has_protocol(t, HulkType::get_name(p).as_str()) {
                continue;
            }
            if HulkType::can_collect_protocol_in_type(t, p) {
                HulkType::set_protocol(&t, p.clone())
            }
        }
    }
}
