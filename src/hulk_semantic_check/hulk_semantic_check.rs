use crate::hulk_ast::Node;
use crate::hulk_semantic_check::semantic_context::sematic_error::SemanticError;

// use super::{
//     hulk_pre_defined, FunctionCollector, SemanticError, TypeCollector, TypeCollectorContext,
// };
// use crate::{
//     hulk_ast::{Node, Span},
//     hulk_visitor::NodeVisitor,
// };
// 
pub fn semantic_check(program: &Vec<Node>) -> Result<(), Vec<SemanticError>> {
    Ok(())
}
//     let mut context = TypeCollectorContext::new();
// 
//     init_pre_defined(&mut context);
// 
//     let mut all_errors = Vec::new();
// 
//     if let Err(errors) = collect_types(&mut context, program) {
//         all_errors.extend(errors);
//     }
// 
//     if let Err(errors) = collect_functions(&mut context, program) {
//         all_errors.extend(errors);
//     }
// 
//     if all_errors.is_empty() {
//         Ok(())
//     } else {
//         Err(all_errors)
//     }
// }
// 
// fn init_pre_defined(context: &mut TypeCollectorContext) {
//     let (types, protocols, functions) = hulk_pre_defined();
// 
//     for hulk_type in types {
//         context.add_type_ref(hulk_type.borrow().name.clone(), hulk_type.clone());
//     }
// 
//     for protocol in protocols {
//         context.add_protocol_ref(protocol.borrow().name.clone(), protocol.clone());
//     }
// 
//     for function in functions {
//         context.add_function_ref(function.borrow().name.clone(), function.clone());
//     }
// }
// 
// fn collect_types(
//     context: &mut TypeCollectorContext,
//     program: &Vec<Node>,
// ) -> Result<(), Vec<SemanticError>> {
//     let mut visitor = TypeCollector::new(context);
// 
//     for node in program {
//         visitor.visit_node(node);
//     }
// 
//     if visitor.errors.is_empty() {
//         Ok(())
//     } else {
//         Err(visitor.errors)
//     }
// }
// 
// fn collect_functions(
//     context: &mut TypeCollectorContext,
//     program: &Vec<Node>,
// ) -> Result<(), Vec<SemanticError>> {
//     let mut visitor = FunctionCollector::new(context);
// 
//     for node in program {
//         visitor.visit_node(node);
//     }
// 
//     let mut errors: Vec<SemanticError> = vec![];
// 
//     if !visitor.errors.is_empty() {
//         errors.extend(visitor.errors.clone());
//     }
// 
//     if visitor.detect_father_cycle() {
//         errors.push(SemanticError::new(
//             "Cycle detected in types".to_string(),
//             Span::default(),
//         ));
//     }
// 
//     visitor.collect_protols_in_type();
// 
//     if errors.is_empty() {
//         Ok(())
//     } else {
//         Err(errors)
//     }
// }
