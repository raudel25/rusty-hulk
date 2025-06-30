// use std::collections::HashSet;
// 
// use crate::hulk_visitor::NodeVisitor;
// 
// use super::{visit_dec_var, visit_imp_type, HulkFunction, HulkType, HulkTypeRef, SemanticError, TypeCollectorContext};
// 
// pub struct FunctionCollector<'a> {
//     context: &'a mut TypeCollectorContext,
//     current_type: Option<HulkTypeRef>,
//     pub errors: Vec<SemanticError>,
// }
// 
// impl<'a> FunctionCollector<'a> {
//     pub fn new(context: &'a mut TypeCollectorContext) -> Self {
//         Self {
//             context,
//             current_type: None,
//             errors: vec![],
//         }
//     }
// 
//     fn visit_dec_func(&mut self, d: &crate::hulk_ast::DecFunc) -> bool {
//         let mut ok = true;
//         if self
//             .current_type
//             .clone()
//             .unwrap()
//             .borrow()
//             .get_function(d.name())
//             .is_some()
//         {
//             self.errors.push(SemanticError::new(
//                 format!(
//                     "Function declared outside of a {} {}",
//                     if self.current_type.clone().unwrap().borrow().is_protocol {
//                         "protocol"
//                     } else {
//                         "type"
//                     },
//                     self.current_type.clone().unwrap().borrow().name
//                 ),
//                 d.span().clone(),
//             ));
//             ok = false;
//         }
// 
//         let type_v = match d {
//             crate::hulk_ast::DecFunc::WithType { type_v, span, .. } => {
//                 let r = visit_imp_type(self.context, type_v, span);
//                 if r.is_err() {
//                     self.errors.push(r.clone().err().unwrap());
//                     ok = false;
// 
//                     None
//                 } else {
//                     Some(r.unwrap())
//                 }
//             }
//             crate::hulk_ast::DecFunc::NoType { .. } => None,
//         };
// 
//         match d {
//             crate::hulk_ast::DecFunc::WithType { name, args, .. }
//             | crate::hulk_ast::DecFunc::NoType { name, args, .. } => {
//                 let mut value = vec![];
// 
//                 args.iter().for_each(|d| {
//                     let r = visit_dec_var(self.context, d);
//                     if r.is_err() {
//                         self.errors.push(r.err().unwrap());
//                         ok = false;
//                     } else {
//                         value.push(r.unwrap())
//                     }
//                 });
// 
//                 let value = HulkFunction::new(name.clone(), value, type_v);
// 
//                 self.current_type
//                     .clone()
//                     .unwrap()
//                     .borrow_mut()
//                     .add_function(value);
//             }
//         }
//         ok
//     }
// 
//     pub fn detect_father_cycle(&self) -> bool {
//         let mut err = false;
// 
//         let mut mask: HashSet<String> = HashSet::new();
// 
//         for t in &self.context.get_types() {
//             if mask.contains(&t.borrow().name) {
//                 continue;
//             }
// 
//             err = err || t.borrow().detect_father_cycle(&mut mask);
//         }
// 
//         for p in &self.context.get_protocols() {
//             if mask.contains(&p.borrow().name) {
//                 continue;
//             }
// 
//             err = err || p.borrow().detect_father_cycle(&mut mask);
//         }
// 
//         err
//     }
// 
//     pub fn collect_protols_in_type(&self) {
//         for t in &self.context.get_types() {
//             for p in &self.context.get_protocols() {
//                 if t.borrow().get_protocol(&p.borrow().name).is_some() {
//                     continue;
//                 }
// 
//                 if HulkType::can_collect_protocol_in_type(t, p) {
//                     t.borrow_mut().add_protocol(p.clone());
//                 }
//             }
//         }
//     }
// }
// 
// impl<'a> NodeVisitor<bool> for FunctionCollector<'a> {
//     fn visit_expr(&mut self, _: &crate::hulk_ast::Expr) -> bool {
//         true
//     }
// 
//     fn visit_function(
//         &mut self,
//         d: &crate::hulk_ast::DecFunc,
//         _: &crate::hulk_ast::Expr,
//         _: &crate::hulk_ast::Span,
//     ) -> bool {
//         self.visit_dec_func(d)
//     }
// 
//     fn visit_type(
//         &mut self,
//         d: &crate::hulk_ast::DecType,
//         _: &Vec<(crate::hulk_ast::DecVar, crate::hulk_ast::Expr)>,
//         functions: &Vec<crate::hulk_ast::Node>,
//         _: &crate::hulk_ast::Span,
//     ) -> bool {
//         let mut ok = true;
// 
//         let name = d.name().clone();
// 
//         self.current_type = self.context.get_type(&name);
// 
//         functions.iter().for_each(|f| ok = ok || self.visit_node(f));
// 
//         ok = ok
//             || match d {
//                 crate::hulk_ast::DecType::WithInherits {
//                     inherits_name,
//                     span,
//                     ..
//                 } => {
//                     let father = self.context.get_type(inherits_name);
// 
//                     if father.is_none() {
//                         self.errors.push(SemanticError::new(
//                             format!("Type '{}' does not exist", inherits_name),
//                             span.clone(),
//                         ));
//                         return false;
//                     }
// 
//                     self.current_type
//                         .clone()
//                         .unwrap()
//                         .borrow_mut()
//                         .set_father(father.unwrap());
// 
//                     return true;
//                 }
//                 crate::hulk_ast::DecType::NoInherits { .. } => true,
//             };
// 
//         ok
//     }
// 
//     fn visit_protocol(
//         &mut self,
//         d: &crate::hulk_ast::DecProtocol,
//         functions: &Vec<crate::hulk_ast::DecFunc>,
//         _: &crate::hulk_ast::Span,
//     ) -> bool {
//         let mut ok = true;
// 
//         let name = d.name().clone();
// 
//         self.current_type = self.context.get_protocol(&name);
// 
//         functions
//             .iter()
//             .for_each(|f| ok = ok || self.visit_dec_func(f));
// 
//         ok = ok
//             || match d {
//                 crate::hulk_ast::DecProtocol::WithExtends {
//                     extends_name, span, ..
//                 } => {
//                     let father = self.context.get_protocol(&extends_name);
// 
//                     if father.is_none() {
//                         self.errors.push(SemanticError::new(
//                             format!("Protocol '{}' does not exist", extends_name),
//                             span.clone(),
//                         ));
//                         return false;
//                     }
// 
//                     self.current_type
//                         .clone()
//                         .unwrap()
//                         .borrow_mut()
//                         .set_father(father.unwrap());
// 
//                     return true;
//                 }
//                 &crate::hulk_ast::DecProtocol::NoExtends { .. } => true,
//             };
// 
//         ok
//     }
// }
