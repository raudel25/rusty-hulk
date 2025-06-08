use crate::hulk_visitor::NodeVisitor;

use super::{HulkFunction, HulkTypeRef, SemanticError, TypeCollectorContext};

pub struct FunctionCollector<'a> {
    context: &'a mut TypeCollectorContext,
    current_type: Option<HulkTypeRef>,
    errors: Vec<SemanticError>,
}

impl<'a> FunctionCollector<'a> {
    pub fn new(context: &'a mut TypeCollectorContext) -> Self {
        Self {
            context,
            current_type: None,
            errors: vec![],
        }
    }

    pub fn get_errors(self) -> Vec<SemanticError> {
        self.errors
    }

    fn visit_dec_var(&self, d: &crate::hulk_ast::DecVar) -> (String, Option<HulkTypeRef>) {
        match d {
            crate::hulk_ast::DecVar::WithType { name, type_v, span } => todo!(),
            crate::hulk_ast::DecVar::NoType { name, span } => todo!(),
        }
    }

    fn visit_dec_func(&mut self, d: &crate::hulk_ast::DecFunc, is_protocol: bool) -> bool {
        if self
            .current_type
            .clone()
            .unwrap()
            .borrow()
            .get_function(d.name())
            .is_some()
        {
            self.errors.push(SemanticError::new(
                format!(
                    "Function declared outside of a {}",
                    if is_protocol { "protocol" } else { "type" }
                ),
                d.span().clone(),
            ));
            return false;
        }

        match d {
            crate::hulk_ast::DecFunc::WithType {
                name,
                args,
                type_v,
                span: _,
            } => {
                let value = HulkFunction::new(
                    name.clone(),
                    args.iter()
                        .map(|d| self.visit_dec_var(d))
                        .collect::<Vec<_>>(),
                    None,
                );

                self.current_type
                    .clone()
                    .unwrap()
                    .borrow_mut()
                    .add_function(value);

                true
            }
            crate::hulk_ast::DecFunc::NoType { name, args, span } => {
                if is_protocol {
                    self.errors.push(SemanticError::new(
                        format!(
                            "Return type of a function '{}' cannot be declared in a protocol",
                            name
                        ),
                        span.clone(),
                    ));

                    let value = HulkFunction::new(
                        name.clone(),
                        args.iter()
                            .map(|d| self.visit_dec_var(d))
                            .collect::<Vec<_>>(),
                        None,
                    );

                    self.current_type
                        .clone()
                        .unwrap()
                        .borrow_mut()
                        .add_function(value);

                    return false;
                }

                true
            }
        }
    }
}

impl<'a> NodeVisitor<bool> for FunctionCollector<'a> {
    fn visit_expr(&mut self, _: &crate::hulk_ast::Expr) -> bool {
        true
    }

    fn visit_function(
        &mut self,
        d: &crate::hulk_ast::DecFunc,
        _: &crate::hulk_ast::Expr,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        self.visit_dec_func(d, false)
    }

    fn visit_type(
        &mut self,
        d: &crate::hulk_ast::DecType,
        _: &Vec<(crate::hulk_ast::DecVar, crate::hulk_ast::Expr)>,
        functions: &Vec<crate::hulk_ast::Node>,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        let mut ok = true;

        let name = d.name().clone();

        self.current_type = self.context.get_type(&name);

        functions.iter().for_each(|f| ok = ok || self.visit_node(f));

        ok = ok
            || match d {
                crate::hulk_ast::DecType::WithInherits {
                    inherits_name,
                    span,
                    ..
                } => {
                    let father = self.context.get_type(inherits_name);

                    if father.is_none() {
                        self.errors.push(SemanticError::new(
                            format!("Type '{}' does not exist", inherits_name),
                            span.clone(),
                        ));
                        return false;
                    }

                    self.current_type
                        .clone()
                        .unwrap()
                        .borrow_mut()
                        .set_father(father.unwrap());

                    return true;
                }
                crate::hulk_ast::DecType::NoInherits { .. } => true,
            };

        ok
    }

    fn visit_protocol(
        &mut self,
        d: &crate::hulk_ast::DecProtocol,
        functions: &Vec<crate::hulk_ast::DecFunc>,
        _: &crate::hulk_ast::Span,
    ) -> bool {
        let mut ok = true;

        let name = d.name().clone();

        self.current_type = self.context.get_protocol(&name);

        functions
            .iter()
            .for_each(|f| ok = ok || self.visit_dec_func(f, true));

        ok = ok
            || match d {
                crate::hulk_ast::DecProtocol::WithExtends {
                    extends_name, span, ..
                } => {
                    let father = self.context.get_protocol(&extends_name);

                    if father.is_none() {
                        self.errors.push(SemanticError::new(
                            format!("Protocol '{}' does not exist", extends_name),
                            span.clone(),
                        ));
                        return false;
                    }

                    self.current_type
                        .clone()
                        .unwrap()
                        .borrow_mut()
                        .set_father(father.unwrap());

                    return true;
                }
                &crate::hulk_ast::DecProtocol::NoExtends { .. } => true,
            };

        ok
    }
}
