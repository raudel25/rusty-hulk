// use crate::hulk_visitor::NodeVisitor;
// 
// use crate::hulk_semantic_check::{HulkType, SemanticError, TypeCollectorContext};
// 
// pub struct TypeCollector<'a> {
//     context: &'a mut TypeCollectorContext,
//     pub errors: Vec<SemanticError>,
// }
// 
// impl<'a> TypeCollector<'a> {
//     pub fn new(context: &'a mut TypeCollectorContext) -> Self {
//         Self {
//             context,
//             errors: vec![],
//         }
//     }
// }
// 
// impl NodeVisitor<bool> for TypeCollector<'_> {
//     fn visit_expr(&mut self, _: &crate::hulk_ast::Expr) -> bool {
//         true
//     }
// 
//     fn visit_function(
//         &mut self,
//         _: &crate::hulk_ast::DecFunc,
//         _: &crate::hulk_ast::Expr,
//         _: &crate::hulk_ast::Span,
//     ) -> bool {
//         true
//     }
// 
//     fn visit_type(
//         &mut self,
//         d: &crate::hulk_ast::DecType,
//         _: &Vec<(crate::hulk_ast::DecVar, crate::hulk_ast::Expr)>,
//         _: &Vec<crate::hulk_ast::Node>,
//         _: &crate::hulk_ast::Span,
//     ) -> bool {
//         match d {
//             crate::hulk_ast::DecType::WithInherits { name, span, .. }
//             | crate::hulk_ast::DecType::NoInherits { name, span, .. } => {
//                 let t = self.context.get_type(name);
// 
//                 if !t.is_none() {
//                     self.errors.push(SemanticError::new(
//                         format!("Type '{}' already exists", name),
//                         span.clone(),
//                     ));
//                     return false;
//                 }
// 
//                 self.context
//                     .add_type(name.clone(), HulkType::new(name.clone(), false));
// 
//                 true
//             }
//         }
//     }
// 
//     fn visit_protocol(
//         &mut self,
//         d: &crate::hulk_ast::DecProtocol,
//         _: &Vec<crate::hulk_ast::DecFunc>,
//         _: &crate::hulk_ast::Span,
//     ) -> bool {
//         match d {
//             crate::hulk_ast::DecProtocol::WithExtends { name, span, .. }
//             | crate::hulk_ast::DecProtocol::NoExtends { name, span } => {
//                 let t = self.context.get_protocol(name);
// 
//                 if !t.is_none() {
//                     self.errors.push(SemanticError::new(
//                         format!("Protocol '{}' already exists", name),
//                         span.clone(),
//                     ));
// 
//                     return false;
//                 }
// 
//                 self.context
//                     .add_protocol(name.clone(), HulkType::new(name.clone(), true));
// 
//                 true
//             }
//         }
//     }
// }
